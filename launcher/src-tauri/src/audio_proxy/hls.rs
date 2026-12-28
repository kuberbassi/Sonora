use super::*;

pub(super) fn is_hls_stream(resolved: &ResolvedStream) -> bool {
    let mime = resolved.mime_type.to_lowercase();
    let url = resolved.url.to_lowercase();
    mime.contains("mpegurl") || url.contains(".m3u8") || resolved.source_label.starts_with("LIVE")
}

pub(super) fn resolve_hls_uri(base: &str, uri: &str) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        return uri.to_string();
    }
    url::Url::parse(base)
        .and_then(|b| b.join(uri))
        .map(|u| u.to_string())
        .unwrap_or_else(|_| uri.to_string())
}

pub(super) fn parse_hls_attr<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=");
    let idx = line.find(&needle)?;
    let rest = &line[idx + needle.len()..];
    if let Some(quoted) = rest.strip_prefix('"') {
        let end = quoted.find('"')?;
        Some(&quoted[..end])
    } else {
        let end = rest.find(',').unwrap_or(rest.len());
        Some(rest[..end].trim())
    }
}

pub(super) fn pick_hls_media_playlists(master_url: &str, body: &str) -> Vec<String> {
    if !body.contains("#EXT-X-STREAM-INF") && !body.contains("#EXT-X-MEDIA") {
        return vec![master_url.to_string()];
    }
    let mut audio_uris: Vec<String> = Vec::new();
    let mut variants: Vec<(u64, String)> = Vec::new();
    let mut lines = body.lines();
    while let Some(raw) = lines.next() {
        let line = raw.trim();
        if line.starts_with("#EXT-X-MEDIA:") && line.contains("TYPE=AUDIO") {
            if let Some(uri) = parse_hls_attr(line, "URI") {
                if !uri.is_empty() {
                    let abs = resolve_hls_uri(master_url, uri);
                    if !audio_uris.contains(&abs) {
                        audio_uris.push(abs);
                    }
                }
            }
        } else if line.starts_with("#EXT-X-STREAM-INF:") {
            let bw = parse_hls_attr(line, "BANDWIDTH")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(u64::MAX);
            for next in lines.by_ref() {
                let candidate = next.trim();
                if candidate.is_empty() || candidate.starts_with('#') {
                    continue;
                }
                variants.push((bw, resolve_hls_uri(master_url, candidate)));
                break;
            }
        }
    }
    variants.sort_by_key(|(bw, _)| *bw);
    let mut out = audio_uris;
    for (_, u) in variants {
        if !out.contains(&u) {
            out.push(u);
        }
    }
    if out.is_empty() {
        out.push(master_url.to_string());
    }
    out
}

#[cfg(test)]
pub(super) fn pick_hls_media_playlist(master_url: &str, body: &str) -> Option<String> {
    if !body.contains("#EXT-X-STREAM-INF") && !body.contains("#EXT-X-MEDIA") {
        return None;
    }
    pick_hls_media_playlists(master_url, body).into_iter().next()
}

pub(super) fn extract_hls_segments(playlist_url: &str, body: &str) -> (u64, f64, Vec<(u64, String)>) {
    let mut media_seq = 0u64;
    let mut target_dur = 2.0f64;
    let mut segs = Vec::new();
    let mut idx = 0u64;
    for raw in body.lines() {
        let line = raw.trim();
        if let Some(v) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            media_seq = v.trim().parse::<u64>().unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            target_dur = v.trim().parse::<f64>().unwrap_or(2.0).clamp(1.0, 8.0);
        } else if !line.is_empty() && !line.starts_with('#') {
            segs.push((media_seq.saturating_add(idx), resolve_hls_uri(playlist_url, line)));
            idx += 1;
        }
    }
    (media_seq, target_dur, segs)
}

pub(super) async fn fetch_hls_text(
    client: &reqwest::Client,
    url: &str,
    user_agent: &str,
    origin: Option<&str>,
) -> Option<String> {
    let mut req = client
        .get(url)
        .timeout(Duration::from_secs(6))
        .header("User-Agent", user_agent);
    if let Some(orig) = origin {
        req = req.header("Origin", orig).header("Referer", format!("{orig}/"));
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.text().await.ok()
}

pub(super) fn extract_hls_init_map(playlist_url: &str, body: &str) -> Option<String> {
    for raw in body.lines() {
        let line = raw.trim();
        if line.starts_with("#EXT-X-MAP:") {
            if let Some(uri) = parse_hls_attr(line, "URI") {
                if !uri.is_empty() {
                    return Some(resolve_hls_uri(playlist_url, uri));
                }
            }
        }
    }
    None
}

pub(super) fn looks_like_fmp4(data: &[u8]) -> bool {
    if data.len() < 8 {
        return false;
    }
    matches!(&data[4..8], b"ftyp" | b"moof" | b"styp" | b"sidx" | b"moov")
}

pub(super) fn looks_like_adts(data: &[u8]) -> bool {
    data.len() >= 7 && data[0] == 0xFF && (data[1] & 0xF0) == 0xF0
}

#[derive(Default)]
pub(super) struct TsDemuxState {
    pmt_pid: Option<u16>,
    aac_pid: Option<u16>,
}

/// Extracts elementary ADTS AAC (stream_type 0x0F) payloads from 188-byte MPEG-TS packets,
/// retaining PAT/PMT PIDs across consecutive live segments.
pub(super) fn demux_ts_to_adts_aac_stateful(data: &[u8], st: &mut TsDemuxState) -> Vec<u8> {
    if data.len() < 188 * 2 || data[0] != 0x47 || data[188] != 0x47 {
        if looks_like_adts(data) || looks_like_fmp4(data) {
            return data.to_vec();
        }
        return Vec::new();
    }
    let mut out = Vec::with_capacity(data.len() / 2);

    let mut offset = 0usize;
    while offset + 188 <= data.len() {
        let pkt = &data[offset..offset + 188];
        offset += 188;
        if pkt[0] != 0x47 {
            continue;
        }
        let pusi = (pkt[1] & 0x40) != 0;
        let pid = (((pkt[1] & 0x1F) as u16) << 8) | pkt[2] as u16;
        let afc = (pkt[3] >> 4) & 0x03;
        if afc == 0 || afc == 2 {
            continue;
        }
        let mut pos = 4usize;
        if afc == 3 {
            let af_len = pkt[pos] as usize;
            pos = pos.saturating_add(1 + af_len);
            if pos >= 188 {
                continue;
            }
        }
        let payload = &pkt[pos..];

        if pid == 0x0000 && st.pmt_pid.is_none() && pusi && !payload.is_empty() {
            let ptr = payload[0] as usize;
            let sec_start = 1 + ptr;
            if sec_start + 12 <= payload.len() && payload[sec_start] == 0x00 {
                let sec_len = (((payload[sec_start + 1] & 0x0F) as usize) << 8)
                    | payload[sec_start + 2] as usize;
                let end = (sec_start + 3 + sec_len).saturating_sub(4).min(payload.len());
                let mut i = sec_start + 8;
                while i + 4 <= end {
                    let prog_num = ((payload[i] as u16) << 8) | payload[i + 1] as u16;
                    let candidate_pid = (((payload[i + 2] & 0x1F) as u16) << 8) | payload[i + 3] as u16;
                    if prog_num != 0 {
                        st.pmt_pid = Some(candidate_pid);
                        break;
                    }
                    i += 4;
                }
            }
            continue;
        }

        if Some(pid) == st.pmt_pid && st.aac_pid.is_none() && pusi && !payload.is_empty() {
            let ptr = payload[0] as usize;
            let sec_start = 1 + ptr;
            if sec_start + 12 <= payload.len() && payload[sec_start] == 0x02 {
                let sec_len = (((payload[sec_start + 1] & 0x0F) as usize) << 8)
                    | payload[sec_start + 2] as usize;
                let end = (sec_start + 3 + sec_len).saturating_sub(4).min(payload.len());
                let prog_info_len = (((payload[sec_start + 10] & 0x0F) as usize) << 8)
                    | payload[sec_start + 11] as usize;
                let mut i = sec_start + 12 + prog_info_len;
                while i + 5 <= end {
                    let stream_type = payload[i];
                    let elem_pid = (((payload[i + 1] & 0x1F) as u16) << 8) | payload[i + 2] as u16;
                    let es_info_len = (((payload[i + 3] & 0x0F) as usize) << 8) | payload[i + 4] as usize;
                    if stream_type == 0x0F {
                        st.aac_pid = Some(elem_pid);
                        break;
                    }
                    i += 5 + es_info_len;
                }
            }
            continue;
        }

        if Some(pid) == st.aac_pid {
            if pusi && payload.len() >= 9 && payload[0] == 0x00 && payload[1] == 0x00 && payload[2] == 0x01 {
                let pes_hdr_len = payload[8] as usize;
                let data_start = 9 + pes_hdr_len;
                if data_start < payload.len() {
                    out.extend_from_slice(&payload[data_start..]);
                }
            } else {
                out.extend_from_slice(payload);
            }
        }
    }
    out
}

pub(super) async fn fetch_hls_bytes(
    client: &reqwest::Client,
    url: &str,
    user_agent: &str,
    origin: Option<&str>,
) -> Option<Vec<u8>> {
    let mut req = client
        .get(url)
        .timeout(Duration::from_secs(8))
        .header("User-Agent", user_agent);
    if let Some(orig) = origin {
        req = req.header("Origin", orig).header("Referer", format!("{orig}/"));
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.bytes().await.ok().map(|b| b.to_vec())
}

pub(super) async fn handle_hls_live_proxy(
    socket: &mut TcpStream,
    state: &StreamProxyState,
    resolved: &ResolvedStream,
    head_only: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let client = state.ytm.http_client();
    let origin = resolved.origin.as_deref();
    let Some(master_body) =
        fetch_hls_text(client, &resolved.url, &resolved.user_agent, origin).await
    else {
        return write_empty_response(socket, "502 Bad Gateway").await;
    };
    let candidates = pick_hls_media_playlists(&resolved.url, &master_body);

    // Pick the first candidate playlist whose live edge yields decodable audio BEFORE sending 200 OK
    // so WebView2 fails fast instead of hanging at 0:00 / 0:00 forever.
    let mut chosen: Option<(String, String, Vec<(u64, String)>, Option<Vec<u8>>, &'static str)> = None;
    for media_url in candidates {
        let Some(pl_body) = fetch_hls_text(client, &media_url, &resolved.user_agent, origin).await else {
            continue;
        };
        let (_seq, _dur, segs) = extract_hls_segments(&media_url, &pl_body);
        if segs.is_empty() {
            continue;
        }
        let init_bytes = match extract_hls_init_map(&media_url, &pl_body) {
            Some(map_url) => fetch_hls_bytes(client, &map_url, &resolved.user_agent, origin).await,
            None => None,
        };
        let content_type = if init_bytes.as_ref().is_some_and(|b| looks_like_fmp4(b)) {
            "audio/mp4"
        } else {
            "audio/aac"
        };
        chosen = Some((media_url, pl_body, segs, init_bytes, content_type));
        break;
    }

    let Some((media_url, initial_pl_body, initial_segs, init_bytes, content_type)) = chosen else {
        return write_empty_response(socket, "502 Bad Gateway").await;
    };

    let mut demux_state = TsDemuxState::default();
    let initial_skip = initial_segs.len().saturating_sub(3);
    let mut initial_payloads: Vec<(u64, Vec<u8>)> = Vec::new();
    let mut effective_ct = content_type;
    for (seq, seg_url) in initial_segs.into_iter().skip(initial_skip) {
        let Some(raw) = fetch_hls_bytes(client, &seg_url, &resolved.user_agent, origin).await else {
            continue;
        };
        let audio = if looks_like_fmp4(&raw) {
            effective_ct = "audio/mp4";
            raw
        } else {
            demux_ts_to_adts_aac_stateful(&raw, &mut demux_state)
        };
        if !audio.is_empty() {
            initial_payloads.push((seq, audio));
        }
    }
    if initial_payloads.is_empty() && init_bytes.is_none() {
        return write_empty_response(socket, "502 Bad Gateway").await;
    }

    let head = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: {effective_ct}\r\n\
         {CORS_HEADERS}\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n"
    );
    socket.write_all(head.as_bytes()).await?;
    if head_only {
        return Ok(());
    }

    if let Some(init) = init_bytes {
        if socket.write_all(&init).await.is_err() {
            return Ok(());
        }
    }
    let mut last_seq: Option<u64> = None;
    for (seq, bytes) in initial_payloads {
        if socket.write_all(&bytes).await.is_err() {
            return Ok(());
        }
        last_seq = Some(seq);
    }
    if initial_pl_body.contains("#EXT-X-ENDLIST") {
        return Ok(());
    }

    let mut empty_polls = 0u32;
    loop {
        let Some(playlist_body) =
            fetch_hls_text(client, &media_url, &resolved.user_agent, origin).await
        else {
            empty_polls += 1;
            if empty_polls > 8 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(800)).await;
            continue;
        };
        let (_media_seq, target_dur, segs) = extract_hls_segments(&media_url, &playlist_body);
        if segs.is_empty() {
            empty_polls += 1;
            if empty_polls > 8 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(800)).await;
            continue;
        }
        empty_polls = 0;

        let to_send: Vec<(u64, String)> = match last_seq {
            None => segs.into_iter().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect(),
            Some(prev) => segs.into_iter().filter(|(seq, _)| *seq > prev).collect(),
        };

        for (seq, seg_url) in to_send {
            let Some(raw_bytes) = fetch_hls_bytes(client, &seg_url, &resolved.user_agent, origin).await else {
                continue;
            };
            let audio_bytes = if effective_ct == "audio/mp4" || looks_like_fmp4(&raw_bytes) {
                raw_bytes
            } else {
                demux_ts_to_adts_aac_stateful(&raw_bytes, &mut demux_state)
            };
            if !audio_bytes.is_empty() && socket.write_all(&audio_bytes).await.is_err() {
                return Ok(());
            }
            last_seq = Some(seq);
        }

        if playlist_body.contains("#EXT-X-ENDLIST") {
            break;
        }
        let sleep_ms = ((target_dur * 500.0) as u64).clamp(600, 3000);
        tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
    }
    Ok(())
}

