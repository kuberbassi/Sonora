use sonora_model::{ResolvedStream, SubsonicServerConfig};
use sonora_ytm::YtmClient;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

const CACHE_TTL: Duration = Duration::from_secs(15 * 60);
/// Bounded 256 KB upstream range piece matching our probe and googlevideo's chunk limit
/// (OPUS 251 & low-bitrate AAC endpoints reject >=512 KB or open `bytes=0-` with 403 Forbidden).
const PROXY_CHUNK_BYTES: u64 = 256 * 1024;
const CORS_HEADERS: &str = "\
Access-Control-Allow-Origin: *\r\n\
Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n\
Access-Control-Allow-Headers: Range, Origin, Accept, Content-Type, Access-Control-Request-Private-Network\r\n\
Access-Control-Allow-Private-Network: true\r\n\
Access-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges, Content-Type\r\n\
Cross-Origin-Resource-Policy: cross-origin\r\n";

#[derive(Clone)]
pub struct StreamProxyState {
    pub ytm: Arc<YtmClient>,
    pub cache: Arc<Mutex<HashMap<String, (Instant, ResolvedStream)>>>,
    pub downloads: Arc<Mutex<HashMap<String, (PathBuf, String)>>>,
    pub cookie: Arc<Mutex<Option<String>>>,
    pub lossless_url: Arc<Mutex<Option<String>>>,
    pub prefer_lossless: Arc<Mutex<bool>>,
    pub jiosaavn_enabled: Arc<Mutex<bool>>,
    pub subsonic_cfg: Arc<Mutex<Option<SubsonicServerConfig>>>,
}

fn build_direct_stream(
    video_id: &str,
    url: String,
    mime_type: &str,
    bitrate_kbps: u32,
    source_label: &str,
    lossless: bool,
) -> ResolvedStream {
    ResolvedStream {
        video_id: video_id.to_string(),
        url,
        mime_type: mime_type.to_string(),
        bitrate_kbps,
        user_agent: sonora_ytm::USER_AGENT.to_string(),
        source_label: source_label.to_string(),
        lossless,
        loudness_db: None,
        duration_sec: None,
        sample_rate_hz: None,
        origin: None,
    }
}

pub fn resolve_direct_non_ytm_stream(
    video_id: &str,
    subsonic_cfg: Option<&SubsonicServerConfig>,
) -> Option<ResolvedStream> {
    if sonora_ytm::podcasts::is_rss_episode(video_id) {
        let url = sonora_ytm::podcasts::rss_audio_url(video_id)?;
        let lower = url.to_ascii_lowercase();
        let mime = if lower.contains(".m4a") {
            "audio/mp4"
        } else if lower.contains(".ogg") || lower.contains(".opus") {
            "audio/ogg"
        } else {
            "audio/mpeg"
        };
        return Some(build_direct_stream(
            video_id,
            url,
            mime,
            128,
            "RSS Podcast",
            false,
        ));
    }
    if sonora_ytm::audiobooks::is_book_chapter_id(video_id) {
        let url = sonora_ytm::audiobooks::chapter_stream_url(video_id)?;
        return Some(build_direct_stream(
            video_id,
            url,
            "audio/mpeg",
            128,
            "LibriVox · Archive.org",
            false,
        ));
    }
    if sonora_ytm::subsonic::is_subsonic_track_id(video_id) {
        let cfg = subsonic_cfg?;
        let url = sonora_ytm::subsonic::stream_url(cfg, video_id).ok()?;
        return Some(build_direct_stream(
            video_id,
            url,
            "audio/flac",
            0,
            "Subsonic · Raw",
            true,
        ));
    }
    None
}

impl StreamProxyState {
    pub fn get_cached(&self, video_id: &str) -> Option<ResolvedStream> {
        if sonora_ytm::subsonic::is_subsonic_track_id(video_id) {
            return None;
        }
        let guard = self.cache.lock().ok()?;
        let (at, stream) = guard.get(video_id)?;
        (at.elapsed() < CACHE_TTL).then(|| stream.clone())
    }

    pub fn put_cached(&self, video_id: &str, stream: ResolvedStream) {
        if sonora_ytm::subsonic::is_subsonic_track_id(video_id) {
            return;
        }
        if let Ok(mut guard) = self.cache.lock() {
            guard.retain(|_, (at, _)| at.elapsed() < CACHE_TTL);
            if guard.len() >= 64 {
                if let Some(oldest_key) = guard
                    .iter()
                    .min_by_key(|(_, (at, _))| *at)
                    .map(|(k, _)| k.clone())
                {
                    guard.remove(&oldest_key);
                }
            }
            guard.insert(video_id.to_string(), (Instant::now(), stream));
        }
    }

    pub fn evict_cached(&self, video_id: &str) {
        if let Ok(mut guard) = self.cache.lock() {
            guard.remove(video_id);
        }
    }
}

pub fn spawn_stream_proxy(state: StreamProxyState) -> std::io::Result<u16> {
    let std_listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    std_listener.set_nonblocking(true)?;
    let port = std_listener.local_addr()?.port();

    // Run on a dedicated Tokio thread so binding/accept never races with Tauri runtime setup.
    std::thread::Builder::new()
        .name("sonora-audio-proxy".into())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let Ok(listener) = TcpListener::from_std(std_listener) else {
                    return;
                };
                loop {
                    let Ok((socket, _)) = listener.accept().await else {
                        continue;
                    };
                    let _ = socket.set_nodelay(true);
                    let st = state.clone();
                    tokio::spawn(async move {
                        let _ = handle_connection(socket, st).await;
                    });
                }
            });
        })?;

    Ok(port)
}

async fn write_empty_response(
    socket: &mut TcpStream,
    status: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let resp = format!("HTTP/1.1 {status}\r\n{CORS_HEADERS}Content-Length: 0\r\nConnection: close\r\n\r\n");
    socket.write_all(resp.as_bytes()).await?;
    Ok(())
}

async fn handle_connection(
    mut socket: TcpStream,
    state: StreamProxyState,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut reader = BufReader::new(&mut socket);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).await? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let raw_target = parts[1];

    let mut range_header: Option<String> = None;
    let mut content_length: usize = 0;
    let mut req_ct: Option<String> = None;
    let mut req_api_key: Option<String> = None;
    let mut req_x_ua: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("range") {
                range_header = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("content-length") {
                content_length = val.parse::<usize>().unwrap_or(0).min(512 * 1024);
            } else if key.eq_ignore_ascii_case("content-type") {
                req_ct = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("x-goog-api-key") {
                req_api_key = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("x-user-agent") {
                req_x_ua = Some(val.to_string());
            }
        }
    }

    let mut req_body = Vec::new();
    if content_length > 0 {
        req_body.resize(content_length, 0);
        if reader.read_exact(&mut req_body).await.is_err() {
            return Ok(());
        }
    }

    if method == "OPTIONS" {
        return write_empty_response(&mut socket, "204 No Content").await;
    }

    let (path_only, query_str) = raw_target.split_once('?').unwrap_or((raw_target, ""));

    if path_only == "/yt-worker.html" {
        let body = include_str!("../assets/yt_worker.html").as_bytes();
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n{CORS_HEADERS}Connection: close\r\n\r\n",
            body.len()
        );
        socket.write_all(head.as_bytes()).await?;
        socket.write_all(body).await?;
        return Ok(());
    }
    if path_only == "/yt-worker.js" {
        let body = include_str!("../assets/yt_worker.js").as_bytes();
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/javascript; charset=utf-8\r\nContent-Length: {}\r\n{CORS_HEADERS}Connection: close\r\n\r\n",
            body.len()
        );
        socket.write_all(head.as_bytes()).await?;
        socket.write_all(body).await?;
        return Ok(());
    }
    if path_only == "/yt-worker/proxy" {
        return handle_worker_http_proxy(
            &mut socket,
            &state,
            method,
            query_str,
            req_ct.as_deref(),
            req_api_key.as_deref(),
            req_x_ua.as_deref(),
            req_body,
        )
        .await;
    }

    if path_only == "/radio" {
        return handle_radio_proxy(&mut socket, &state, query_str, method == "HEAD").await;
    }

    let is_video = path_only.starts_with("/video/");
    if !is_video && !path_only.starts_with("/stream/") {
        return write_empty_response(&mut socket, "404 Not Found").await;
    }

    let video_id = path_only
        .trim_start_matches("/video/")
        .trim_start_matches("/stream/")
        .to_string();
    let cache_key = if is_video {
        format!("video:{video_id}")
    } else {
        video_id.clone()
    };
    let mut title_hint: Option<String> = None;
    let mut artist_hint: Option<String> = None;
    for (k, v) in url::form_urlencoded::parse(query_str.as_bytes()) {
        if k == "title" {
            title_hint = Some(v.into_owned());
        } else if k == "artist" {
            artist_hint = Some(v.into_owned());
        }
    }

    // 1. Offline downloaded file fast-path with byte-range seeking (audio mode only)
    if !is_video {
        let offline = state
            .downloads
            .lock()
            .ok()
            .and_then(|map| map.get(&video_id).cloned())
            .filter(|(p, _)| p.exists());

        if let Some((path, mime)) = offline {
            return serve_local_file(&mut socket, &path, &mime, range_header.as_deref(), method == "HEAD")
                .await;
        }
    }

    // 2. Parse client Range (`bytes=start-end?`) and serve bounded 256 KB upstream pieces
    let (req_start, req_end_opt, was_ranged) = parse_client_range(range_header.as_deref());
    let first_piece_end = req_end_opt
        .map(|e| e.min(req_start.saturating_add(PROXY_CHUNK_BYTES - 1)))
        .unwrap_or_else(|| req_start.saturating_add(PROXY_CHUNK_BYTES - 1));

    let mut resolved = match resolve_kind_for_proxy(
        &state,
        &cache_key,
        &video_id,
        is_video,
        title_hint.as_deref(),
        artist_hint.as_deref(),
        false,
    )
    .await
    {
        Some(s) => s,
        None => return write_empty_response(&mut socket, "502 Bad Gateway").await,
    };

    // Live YouTube HLS playlists (.m3u8) cannot be played directly by Chromium/WebView2 or Symphonia.
    // Relay the live audio segments continuously as ADTS AAC instead of proxying the playlist text.
    if !is_video && is_hls_stream(&resolved) {
        return handle_hls_live_proxy(&mut socket, &state, &resolved, method == "HEAD").await;
    }

    let mut upstream_opt = fetch_upstream_chunk(&state, &resolved, req_start, first_piece_end).await;
    if upstream_opt.is_none() {
        state.evict_cached(&cache_key);
        let fallback_lossless = !resolved.lossless;
        if let Some(fresh) = if is_video {
            resolve_kind_for_proxy(
                &state,
                &cache_key,
                &video_id,
                true,
                title_hint.as_deref(),
                artist_hint.as_deref(),
                true,
            )
            .await
        } else {
            resolve_for_proxy_mode(
                &state,
                &video_id,
                title_hint.as_deref(),
                artist_hint.as_deref(),
                true,
                if resolved.lossless { false } else { fallback_lossless },
            )
            .await
        } {
            resolved = fresh;
            upstream_opt = fetch_upstream_chunk(&state, &resolved, req_start, first_piece_end).await;
        }
    }

    let mut upstream = match upstream_opt {
        Some(r) => r,
        None => return write_empty_response(&mut socket, "502 Bad Gateway").await,
    };

    let upstream_status = upstream.status().as_u16();
    let raw_ct = upstream
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    let content_type = if raw_ct.starts_with("audio/") || raw_ct.starts_with("video/") {
        raw_ct
    } else {
        resolved.mime_type.clone()
    };

    let total_len = parse_total_from_headers(upstream.headers(), &resolved.url);
    let resp_end = match (req_end_opt, total_len) {
        (Some(e), Some(tot)) if tot > 0 => Some(e.min(tot - 1)),
        (Some(e), None) => Some(e),
        (None, Some(tot)) if tot > 0 => Some(tot - 1),
        _ => None,
    };

    let send_206 = was_ranged || upstream_status == 206;
    let out_status = if send_206 && total_len.is_some() && resp_end.is_some() {
        "206 Partial Content"
    } else {
        "200 OK"
    };

    let mut head = format!(
        "HTTP/1.1 {out_status}\r\n\
         Content-Type: {content_type}\r\n\
         Accept-Ranges: bytes\r\n\
         {CORS_HEADERS}\
         Connection: close\r\n"
    );
    if let (Some(tot), Some(end_idx)) = (total_len, resp_end) {
        let len = end_idx.saturating_sub(req_start) + 1;
        head.push_str(&format!("Content-Length: {len}\r\n"));
        if out_status.starts_with("206") {
            head.push_str(&format!("Content-Range: bytes {req_start}-{end_idx}/{tot}\r\n"));
        }
    } else if let Some(clen) = upstream
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
    {
        head.push_str(&format!("Content-Length: {clen}\r\n"));
    }
    head.push_str("\r\n");
    socket.write_all(head.as_bytes()).await?;

    if method != "HEAD" {
        let mut cursor = req_start;
        while let Ok(Some(chunk)) = upstream.chunk().await {
            if socket.write_all(&chunk).await.is_err() {
                return Ok(());
            }
            cursor = cursor.saturating_add(chunk.len() as u64);
        }

        // If the upstream honoured a bounded 206 range, seamlessly fetch subsequent <= 256 KB pieces
        // with transient retry + cache-evicting stream URL renewal if a mid-stream URL expires (403).
        if upstream_status == 206 {
            if let Some(final_end) = resp_end {
                let mut refreshed_mid_stream = false;
                while cursor <= final_end {
                    let next_end = final_end.min(cursor.saturating_add(PROXY_CHUNK_BYTES - 1));
                    let mut next_resp_opt =
                        fetch_upstream_chunk(&state, &resolved, cursor, next_end).await;
                    if next_resp_opt.is_none() {
                        tokio::time::sleep(Duration::from_millis(120)).await;
                        next_resp_opt =
                            fetch_upstream_chunk(&state, &resolved, cursor, next_end).await;
                    }
                    if next_resp_opt.is_none() {
                        tokio::time::sleep(Duration::from_millis(350)).await;
                        next_resp_opt =
                            fetch_upstream_chunk(&state, &resolved, cursor, next_end).await;
                    }
                    if next_resp_opt.is_none() && !refreshed_mid_stream {
                        refreshed_mid_stream = true;
                        state.evict_cached(&cache_key);
                        if let Some(fresh) = if is_video {
                            resolve_kind_for_proxy(
                                &state,
                                &cache_key,
                                &video_id,
                                true,
                                title_hint.as_deref(),
                                artist_hint.as_deref(),
                                true,
                            )
                            .await
                        } else {
                            resolve_for_proxy_mode(
                                &state,
                                &video_id,
                                title_hint.as_deref(),
                                artist_hint.as_deref(),
                                true,
                                resolved.lossless,
                            )
                            .await
                        } {
                            let fresh_total = fresh
                                .url
                                .split('&')
                                .find_map(|p| p.strip_prefix("clen="))
                                .and_then(|v| v.parse::<u64>().ok());
                            let same_layout = fresh.mime_type == resolved.mime_type
                                && (fresh_total.is_none() || total_len.is_none() || fresh_total == total_len);
                            if same_layout {
                                resolved = fresh;
                                next_resp_opt =
                                    fetch_upstream_chunk(&state, &resolved, cursor, next_end).await;
                            }
                        }
                    }
                    let Some(mut next_resp) = next_resp_opt else {
                        break;
                    };
                    let mut got_any = false;
                    while let Ok(Some(chunk)) = next_resp.chunk().await {
                        if chunk.is_empty() {
                            continue;
                        }
                        got_any = true;
                        if socket.write_all(&chunk).await.is_err() {
                            return Ok(());
                        }
                        cursor = cursor.saturating_add(chunk.len() as u64);
                    }
                    if !got_any {
                        break;
                    }
                }
            }
        }
    }
    Ok(())
}

async fn resolve_kind_for_proxy(
    state: &StreamProxyState,
    cache_key: &str,
    video_id: &str,
    is_video: bool,
    title: Option<&str>,
    artist: Option<&str>,
    bypass_cache: bool,
) -> Option<ResolvedStream> {
    if !is_video {
        return resolve_for_proxy(state, video_id, title, artist, bypass_cache).await;
    }
    if !bypass_cache {
        if let Some(cached) = state.get_cached(cache_key) {
            return Some(cached);
        }
    }
    let cookie = state.cookie.lock().ok().and_then(|g| g.clone());
    let resolved = state
        .ytm
        .resolve_video_stream(video_id, cookie.as_deref())
        .await
        .ok()?;
    state.put_cached(cache_key, resolved.clone());
    Some(resolved)
}

async fn handle_worker_http_proxy(
    socket: &mut TcpStream,
    state: &StreamProxyState,
    method: &str,
    query_str: &str,
    req_ct: Option<&str>,
    req_api_key: Option<&str>,
    req_x_ua: Option<&str>,
    body: Vec<u8>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let target = url::form_urlencoded::parse(query_str.as_bytes())
        .find(|(k, _)| k == "url")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    let Ok(parsed) = url::Url::parse(&target) else {
        return write_empty_response(socket, "400 Bad Request").await;
    };
    let host_ok = matches!(parsed.host_str(), Some("www.youtube.com") | Some("jnn-pa.googleapis.com"));
    if parsed.scheme() != "https" || !host_ok {
        return write_empty_response(socket, "403 Forbidden").await;
    }

    let req_method = if method.eq_ignore_ascii_case("POST") {
        reqwest::Method::POST
    } else {
        reqwest::Method::GET
    };
    let mut builder = state
        .ytm
        .http_client()
        .request(req_method, target)
        .timeout(Duration::from_secs(10))
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        );
    if let Some(ct) = req_ct {
        builder = builder.header("Content-Type", ct);
    }
    if let Some(k) = req_api_key {
        builder = builder.header("x-goog-api-key", k);
    }
    if let Some(xua) = req_x_ua {
        builder = builder.header("x-user-agent", xua);
    }
    if !body.is_empty() {
        builder = builder.body(body);
    }
    let Ok(resp) = builder.send().await else {
        return write_empty_response(socket, "502 Bad Gateway").await;
    };
    let status = resp.status().as_u16();
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    let bytes = resp.bytes().await.unwrap_or_default();
    let head = format!(
        "HTTP/1.1 {status} OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\n{CORS_HEADERS}Connection: close\r\n\r\n",
        bytes.len()
    );
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(&bytes).await?;
    Ok(())
}

async fn resolve_for_proxy(
    state: &StreamProxyState,
    video_id: &str,
    title: Option<&str>,
    artist: Option<&str>,
    bypass_cache: bool,
) -> Option<ResolvedStream> {
    let lossless = state.prefer_lossless.lock().map(|g| *g).unwrap_or(false);
    resolve_for_proxy_mode(state, video_id, title, artist, bypass_cache, lossless).await
}

async fn resolve_for_proxy_mode(
    state: &StreamProxyState,
    video_id: &str,
    title: Option<&str>,
    artist: Option<&str>,
    bypass_cache: bool,
    lossless: bool,
) -> Option<ResolvedStream> {
    if !bypass_cache {
        if let Some(cached) = state.get_cached(video_id) {
            return Some(cached);
        }
    }
    let subsonic_cfg = state.subsonic_cfg.lock().ok().and_then(|g| g.clone());
    if sonora_ytm::subsonic::is_subsonic_track_id(video_id) {
        return resolve_direct_non_ytm_stream(video_id, subsonic_cfg.as_ref());
    }
    if let Some(direct) = resolve_direct_non_ytm_stream(video_id, subsonic_cfg.as_ref()) {
        state.put_cached(video_id, direct.clone());
        return Some(direct);
    }
    let cookie = state.cookie.lock().ok().and_then(|g| g.clone());
    let addon = state.lossless_url.lock().ok().and_then(|g| g.clone());
    let saavn = state.jiosaavn_enabled.lock().map(|g| *g).unwrap_or(true);
    let hint = match (title, artist) {
        (Some(t), Some(a)) if !t.is_empty() => Some((t, a)),
        _ => None,
    };
    let resolved = state
        .ytm
        .resolve_stream_with_quality(video_id, cookie.as_deref(), addon.as_deref(), lossless, saavn, hint)
        .await
        .ok()?;
    state.put_cached(video_id, resolved.clone());
    Some(resolved)
}

fn parse_client_range(header: Option<&str>) -> (u64, Option<u64>, bool) {
    let Some(spec) = header.and_then(|r| r.trim().strip_prefix("bytes=")) else {
        return (0, None, false);
    };
    let (s_str, e_str) = spec.split_once('-').unwrap_or((spec, ""));
    let start = s_str.trim().parse::<u64>().unwrap_or(0);
    let end = e_str.trim().parse::<u64>().ok().filter(|&e| e >= start);
    (start, end, true)
}

fn parse_total_from_headers(headers: &reqwest::header::HeaderMap, resolved_url: &str) -> Option<u64> {
    if let Some(cr) = headers.get("content-range").and_then(|v| v.to_str().ok()) {
        if let Some(tot) = cr.rsplit('/').next().and_then(|s| s.trim().parse::<u64>().ok()) {
            if tot > 0 {
                return Some(tot);
            }
        }
    }
    if let Ok(u) = url::Url::parse(resolved_url) {
        for (k, v) in u.query_pairs() {
            if k == "clen" {
                if let Ok(n) = v.parse::<u64>() {
                    if n > 0 {
                        return Some(n);
                    }
                }
            }
        }
    }
    headers
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
}

async fn fetch_upstream_chunk(
    state: &StreamProxyState,
    resolved: &ResolvedStream,
    start: u64,
    end: u64,
) -> Option<reqwest::Response> {
    let mut req = state
        .ytm
        .http_client()
        .get(&resolved.url)
        .timeout(Duration::from_secs(12))
        .header("User-Agent", &resolved.user_agent)
        .header("Range", format!("bytes={start}-{end}"));
    if let Some(ref orig) = resolved.origin {
        req = req.header("Origin", orig).header("Referer", format!("{orig}/"));
    }
    let resp = req.send().await.ok()?;
    if resp.status().is_success() || resp.status().as_u16() == 206 {
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        if ct.starts_with("text/") || ct.contains("json") || ct.contains("html") {
            return None;
        }
        Some(resp)
    } else {
        None
    }
}

fn is_hls_stream(resolved: &ResolvedStream) -> bool {
    let mime = resolved.mime_type.to_lowercase();
    let url = resolved.url.to_lowercase();
    mime.contains("mpegurl") || url.contains(".m3u8") || resolved.source_label.starts_with("LIVE")
}

fn resolve_hls_uri(base: &str, uri: &str) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        return uri.to_string();
    }
    url::Url::parse(base)
        .and_then(|b| b.join(uri))
        .map(|u| u.to_string())
        .unwrap_or_else(|_| uri.to_string())
}

fn parse_hls_attr<'a>(line: &'a str, key: &str) -> Option<&'a str> {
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

fn pick_hls_media_playlists(master_url: &str, body: &str) -> Vec<String> {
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
fn pick_hls_media_playlist(master_url: &str, body: &str) -> Option<String> {
    if !body.contains("#EXT-X-STREAM-INF") && !body.contains("#EXT-X-MEDIA") {
        return None;
    }
    pick_hls_media_playlists(master_url, body).into_iter().next()
}

fn extract_hls_segments(playlist_url: &str, body: &str) -> (u64, f64, Vec<(u64, String)>) {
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

async fn fetch_hls_text(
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

fn extract_hls_init_map(playlist_url: &str, body: &str) -> Option<String> {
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

fn looks_like_fmp4(data: &[u8]) -> bool {
    if data.len() < 8 {
        return false;
    }
    matches!(&data[4..8], b"ftyp" | b"moof" | b"styp" | b"sidx" | b"moov")
}

fn looks_like_adts(data: &[u8]) -> bool {
    data.len() >= 7 && data[0] == 0xFF && (data[1] & 0xF0) == 0xF0
}

#[derive(Default)]
struct TsDemuxState {
    pmt_pid: Option<u16>,
    aac_pid: Option<u16>,
}

/// Extracts elementary ADTS AAC (stream_type 0x0F) payloads from 188-byte MPEG-TS packets,
/// retaining PAT/PMT PIDs across consecutive live segments.
fn demux_ts_to_adts_aac_stateful(data: &[u8], st: &mut TsDemuxState) -> Vec<u8> {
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

async fn fetch_hls_bytes(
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

async fn handle_hls_live_proxy(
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

async fn resolve_radio_target_url(client: &reqwest::Client, url: &str) -> String {
    let low = url.to_lowercase();
    if low.ends_with(".pls") || low.ends_with(".m3u") || low.ends_with(".m3u8") {
        if let Ok(r) = client.get(url).timeout(std::time::Duration::from_secs(4)).send().await {
            if let Ok(body) = r.text().await {
                for line in body.lines() {
                    let t = line.trim();
                    if let Some((_, val)) = t.split_once('=') {
                        if val.trim().starts_with("http") {
                            return val.trim().to_string();
                        }
                    } else if t.starts_with("http://") || t.starts_with("https://") {
                        return t.to_string();
                    }
                }
            }
        }
    }
    url.to_string()
}

async fn handle_radio_proxy(
    socket: &mut TcpStream,
    state: &StreamProxyState,
    query_str: &str,
    head_only: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let target_url = url::form_urlencoded::parse(query_str.as_bytes())
        .find_map(|(k, v)| (k == "url").then(|| v.into_owned()))
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"));

    let Some(raw_url) = target_url else {
        return write_empty_response(socket, "400 Bad Request").await;
    };
    let url = resolve_radio_target_url(state.ytm.http_client(), &raw_url).await;

    let Ok(mut upstream) = state
        .ytm
        .http_client()
        .get(&url)
        .header("User-Agent", sonora_ytm::USER_AGENT)
        .header("Accept", "audio/*,*/*;q=0.8")
        .send()
        .await
    else {
        return write_empty_response(socket, "502 Bad Gateway").await;
    };

    if !upstream.status().is_success() {
        return write_empty_response(socket, "502 Bad Gateway").await;
    }

    let raw_ct = upstream
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("audio/mpeg");
    let content_type = if raw_ct.starts_with("audio/") || raw_ct.contains("ogg") || raw_ct.contains("aac") {
        raw_ct.to_string()
    } else {
        "audio/mpeg".to_string()
    };

    let head = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: {content_type}\r\n\
         {CORS_HEADERS}\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n"
    );
    socket.write_all(head.as_bytes()).await?;

    if !head_only {
        while let Ok(Some(chunk)) = upstream.chunk().await {
            if socket.write_all(&chunk).await.is_err() {
                break;
            }
        }
    }
    Ok(())
}

async fn serve_local_file(
    socket: &mut TcpStream,
    path: &PathBuf,
    mime: &str,
    range: Option<&str>,
    head_only: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut file = tokio::fs::File::open(path).await?;
    let total = file.metadata().await?.len();
    let (start, end, partial) = match range.and_then(|r| r.strip_prefix("bytes=")) {
        Some(spec) => {
            let (s_str, e_str) = spec.split_once('-').unwrap_or((spec, ""));
            let s = s_str.parse::<u64>().unwrap_or(0).min(total.saturating_sub(1));
            let e = e_str
                .parse::<u64>()
                .ok()
                .map(|v| v.min(total.saturating_sub(1)))
                .unwrap_or_else(|| total.saturating_sub(1));
            (s, e.max(s), true)
        }
        None => (0, total.saturating_sub(1), false),
    };

    let len = if total == 0 { 0 } else { end - start + 1 };
    let header = if partial {
        format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Type: {mime}\r\nContent-Length: {len}\r\nContent-Range: bytes {start}-{end}/{total}\r\nAccept-Ranges: bytes\r\n{CORS_HEADERS}Connection: close\r\n\r\n"
        )
    } else {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\n{CORS_HEADERS}Connection: close\r\n\r\n"
        )
    };
    socket.write_all(header.as_bytes()).await?;

    if !head_only && len > 0 {
        file.seek(std::io::SeekFrom::Start(start)).await?;
        let mut remaining = len;
        let mut buf = [0u8; 32 * 1024];
        while remaining > 0 {
            let to_read = (remaining as usize).min(buf.len());
            let n = file.read(&mut buf[..to_read]).await?;
            if n == 0 {
                break;
            }
            if socket.write_all(&buf[..n]).await.is_err() {
                break;
            }
            remaining -= n as u64;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hls_helpers_pick_audio_playlist_and_extract_segments() {
        let master = "#EXTM3U\n\
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"main\",URI=\"audio_234.m3u8\"\n\
#EXT-X-STREAM-INF:BANDWIDTH=800000\n\
video_high.m3u8\n\
#EXT-X-STREAM-INF:BANDWIDTH=200000\n\
video_low.m3u8\n";
        assert_eq!(
            pick_hls_media_playlist("https://manifest.googlevideo.com/api/manifest/hls_variant/master.m3u8", master),
            Some("https://manifest.googlevideo.com/api/manifest/hls_variant/audio_234.m3u8".to_string())
        );

        let fallback_master = "#EXTM3U\n\
#EXT-X-STREAM-INF:BANDWIDTH=800000\n\
high.m3u8\n\
#EXT-X-STREAM-INF:BANDWIDTH=200000\n\
low.m3u8\n";
        assert_eq!(
            pick_hls_media_playlist("https://example.com/live/master.m3u8", fallback_master),
            Some("https://example.com/live/low.m3u8".to_string())
        );

        let media = "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:42\n#EXTINF:2.0,\nseg42.ts\n#EXTINF:2.0,\nhttps://cdn.example.com/seg43.ts\n";
        let (seq, dur, segs) = extract_hls_segments("https://example.com/live/index.m3u8", media);
        assert_eq!(seq, 42);
        assert!((dur - 2.0).abs() < 0.01);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0], (42, "https://example.com/live/seg42.ts".to_string()));
        assert_eq!(segs[1], (43, "https://cdn.example.com/seg43.ts".to_string()));
    }

    #[tokio::test]
    async fn subsonic_resolution_tracks_current_server_and_never_caches_credentials() {
        let st = StreamProxyState {
            ytm: Arc::new(YtmClient::new(None).unwrap()),
            cache: Arc::new(Mutex::new(HashMap::new())),
            downloads: Arc::new(Mutex::new(HashMap::new())),
            cookie: Arc::new(Mutex::new(None)),
            lossless_url: Arc::new(Mutex::new(None)),
            prefer_lossless: Arc::new(Mutex::new(false)),
            jiosaavn_enabled: Arc::new(Mutex::new(false)),
            subsonic_cfg: Arc::new(Mutex::new(None)),
        };
        let cfg = SubsonicServerConfig {
            url: "https://one.example".into(), user: "user".into(), token: "token".into(),
            salt: "salt".into(), server_type: None,
        };
        *st.subsonic_cfg.lock().unwrap() = Some(cfg.clone());
        let first = resolve_for_proxy_mode(&st, "subsonic:123", None, None, false, false).await.unwrap();
        assert!(first.url.starts_with("https://one.example/"));
        st.put_cached("subsonic:123", first);
        assert!(st.cache.lock().unwrap().is_empty());
        *st.subsonic_cfg.lock().unwrap() = Some(SubsonicServerConfig { url: "https://two.example".into(), ..cfg });
        let second = resolve_for_proxy_mode(&st, "subsonic:123", None, None, false, false).await.unwrap();
        assert!(second.url.starts_with("https://two.example/"));
        *st.subsonic_cfg.lock().unwrap() = None;
        assert!(resolve_for_proxy_mode(&st, "subsonic:123", None, None, false, false).await.is_none());
    }

    #[tokio::test]
    #[ignore]
    async fn live_proxy_streams_audio_and_radio_with_cors_pna() {
        let ytm = Arc::new(YtmClient::new(None).unwrap());
        let st = StreamProxyState {
            ytm: ytm.clone(),
            cache: Arc::new(Mutex::new(HashMap::new())),
            downloads: Arc::new(Mutex::new(HashMap::new())),
            cookie: Arc::new(Mutex::new(None)),
            lossless_url: Arc::new(Mutex::new(Some(
                "https://sonora-lossless-addon.kuber-bassi.workers.dev".into(),
            ))),
            prefer_lossless: Arc::new(Mutex::new(false)),
            jiosaavn_enabled: Arc::new(Mutex::new(true)),
            subsonic_cfg: Arc::new(Mutex::new(None)),
        };
        let port = spawn_stream_proxy(st).unwrap();
        let url = format!(
            "http://127.0.0.1:{port}/stream/F2cugaURDHc?title=Tell%20Me&artist=Karan%20Aujla"
        );
        let resp = ytm
            .http_client()
            .get(&url)
            .header("Origin", "http://tauri.localhost")
            .header("Range", "bytes=0-4095")
            .send()
            .await
            .unwrap();
        assert_eq!(
            resp.headers()
                .get("access-control-allow-private-network")
                .and_then(|v| v.to_str().ok()),
            Some("true")
        );
        let bytes = resp.bytes().await.unwrap();
        assert!(bytes.len() >= 1024);

        // Verify Chromium-style open-ended Range: bytes=0- works via chunked 512 KB proxy without 403
        for vid in ["F2cugaURDHc", "34Na4j8AVgA"] {
            let full_url = format!("http://127.0.0.1:{port}/stream/{vid}");
            let mut resp0 = ytm
                .http_client()
                .get(&full_url)
                .header("Origin", "http://tauri.localhost")
                .header("Range", "bytes=0-")
                .send()
                .await
                .unwrap();
            let status = resp0.status();
            let ct = resp0
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            let mut total_read = 0usize;
            while total_read < 700 * 1024 {
                match resp0.chunk().await {
                    Ok(Some(c)) if !c.is_empty() => total_read += c.len(),
                    _ => break,
                }
            }
            println!("Chunked open-range {vid}: HTTP {status} ct={ct} multi_chunk_read={total_read}B");
            assert!(status.is_success() || status.as_u16() == 206);
            assert!(ct.starts_with("audio/"), "expected audio/* ct, got {ct}");
            assert!(total_read > 524_288, "expected multi-chunk read > 512KB, got {total_read}B");
        }

        let stations = ytm.fetch_radio_stations(None).await.unwrap();
        assert!(!stations.is_empty());
        let encoded_station: String =
            url::form_urlencoded::byte_serialize(stations[0].stream_url.as_bytes()).collect();
        let radio_url = format!("http://127.0.0.1:{port}/radio?url={encoded_station}");
        let rresp = ytm
            .http_client()
            .head(&radio_url)
            .send()
            .await
            .unwrap();
        println!("Radio proxy status: {} for {}", rresp.status(), stations[0].name);
        assert!(rresp.status().is_success() || rresp.status().as_u16() == 502);

        let lyr = ytm.fetch_lyrics("Blinding Lights", "The Weeknd", None, Some(200)).await.unwrap();
        assert!(lyr.is_some(), "expected lyrics for Blinding Lights");
        println!("Lyrics source: {:?}", lyr.map(|l| (l.source, l.synced_lines.len())));

        // Verify music video audio + /video/ MP4 stream proxy
        let vid_audio_url = format!("http://127.0.0.1:{port}/stream/7npe1UxdKgo");
        let va_resp = ytm
            .http_client()
            .get(&vid_audio_url)
            .header("Range", "bytes=0-131071")
            .send()
            .await
            .unwrap();
        assert!(va_resp.status().is_success() || va_resp.status().as_u16() == 206);
        let vid_video_url = format!("http://127.0.0.1:{port}/video/7npe1UxdKgo");
        let vv_resp = ytm
            .http_client()
            .get(&vid_video_url)
            .header("Range", "bytes=0-131071")
            .send()
            .await
            .unwrap();
        let vv_ct = vv_resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        println!("Video stream 7npe1UxdKgo: {} ct={vv_ct}", vv_resp.status());
        assert!(vv_resp.status().is_success() || vv_resp.status().as_u16() == 206);
        assert!(vv_ct.starts_with("video/"));
    }

    #[test]
    fn hls_fmp4_and_candidate_fallback_helpers_work() {
        let master = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"audio_hi.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=900000
video_hi.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=128000
video_lo.m3u8
";
        let cands = pick_hls_media_playlists("https://example.com/hls/master.m3u8", master);
        assert_eq!(
            cands,
            vec![
                "https://example.com/hls/audio_hi.m3u8",
                "https://example.com/hls/video_lo.m3u8",
                "https://example.com/hls/video_hi.m3u8",
            ]
        );
        let pl = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:2.0,\nseg1.m4s\n";
        assert_eq!(
            extract_hls_init_map("https://example.com/hls/audio.m3u8", pl).as_deref(),
            Some("https://example.com/hls/init.mp4")
        );
        assert!(looks_like_fmp4(&[0, 0, 0, 24, b'f', b't', b'y', b'p']));
        assert!(!looks_like_fmp4(&[0x47, 0x40, 0x00, 0x10, 0, 0, 0, 0]));
        assert!(looks_like_adts(&[0xFF, 0xF1, 0x50, 0x80, 0x00, 0x1F, 0xFC]));
        assert!(!looks_like_adts(&[0x47, 0x40, 0x00, 0x10, 0, 0, 0]));

        let mut st = TsDemuxState::default();
        assert!(demux_ts_to_adts_aac_stateful(&[0x47; 400], &mut st).is_empty());
    }
}
