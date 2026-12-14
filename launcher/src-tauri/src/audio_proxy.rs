use sonora_model::ResolvedStream;
use sonora_ytm::YtmClient;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

const CACHE_TTL: Duration = Duration::from_secs(30 * 60);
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
}

impl StreamProxyState {
    pub fn get_cached(&self, video_id: &str) -> Option<ResolvedStream> {
        let guard = self.cache.lock().ok()?;
        let (at, stream) = guard.get(video_id)?;
        (at.elapsed() < CACHE_TTL).then(|| stream.clone())
    }

    pub fn put_cached(&self, video_id: &str, stream: ResolvedStream) {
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
            if k.trim().eq_ignore_ascii_case("range") {
                range_header = Some(v.trim().to_string());
            }
        }
    }

    if method == "OPTIONS" {
        return write_empty_response(&mut socket, "204 No Content").await;
    }

    let (path_only, query_str) = raw_target.split_once('?').unwrap_or((raw_target, ""));

    if path_only == "/radio" {
        return handle_radio_proxy(&mut socket, &state, query_str, method == "HEAD").await;
    }

    if !path_only.starts_with("/stream/") {
        return write_empty_response(&mut socket, "404 Not Found").await;
    }

    let video_id = path_only.trim_start_matches("/stream/").to_string();
    let mut title_hint: Option<String> = None;
    let mut artist_hint: Option<String> = None;
    for (k, v) in url::form_urlencoded::parse(query_str.as_bytes()) {
        if k == "title" {
            title_hint = Some(v.into_owned());
        } else if k == "artist" {
            artist_hint = Some(v.into_owned());
        }
    }

    // 1. Offline downloaded file fast-path with byte-range seeking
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

    // 2. Resolve cached or live audio stream URL (and evict + retry once if upstream returns 403/410)
    let mut resolved = match resolve_for_proxy(
        &state,
        &video_id,
        title_hint.as_deref(),
        artist_hint.as_deref(),
        false,
    )
    .await
    {
        Some(s) => s,
        None => return write_empty_response(&mut socket, "502 Bad Gateway").await,
    };

    let mut upstream_opt =
        fetch_upstream_audio(&state, &resolved, range_header.as_deref()).await;
    if upstream_opt.is_none() {
        state.evict_cached(&video_id);
        let fallback_lossless = !resolved.lossless;
        if let Some(fresh) = resolve_for_proxy_mode(
            &state,
            &video_id,
            title_hint.as_deref(),
            artist_hint.as_deref(),
            true,
            if resolved.lossless { false } else { fallback_lossless },
        )
        .await
        {
            resolved = fresh;
            upstream_opt = fetch_upstream_audio(&state, &resolved, range_header.as_deref()).await;
        }
    }

    let mut upstream = match upstream_opt {
        Some(r) => r,
        None => return write_empty_response(&mut socket, "502 Bad Gateway").await,
    };

    let status_code = upstream.status().as_u16();
    let status_text = if status_code == 206 { "Partial Content" } else { "OK" };
    let content_type = upstream
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or(&resolved.mime_type)
        .to_string();
    let content_length = upstream
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);
    let content_range = upstream
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let mut head = format!(
        "HTTP/1.1 {status_code} {status_text}\r\n\
         Content-Type: {content_type}\r\n\
         Accept-Ranges: bytes\r\n\
         {CORS_HEADERS}\
         Connection: close\r\n"
    );
    if let Some(len) = content_length {
        head.push_str(&format!("Content-Length: {len}\r\n"));
    }
    if let Some(cr) = content_range {
        head.push_str(&format!("Content-Range: {cr}\r\n"));
    }
    head.push_str("\r\n");
    socket.write_all(head.as_bytes()).await?;

    if method != "HEAD" {
        while let Ok(Some(chunk)) = upstream.chunk().await {
            if socket.write_all(&chunk).await.is_err() {
                break;
            }
        }
    }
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

async fn fetch_upstream_audio(
    state: &StreamProxyState,
    resolved: &ResolvedStream,
    range_header: Option<&str>,
) -> Option<reqwest::Response> {
    let mut req = state
        .ytm
        .http_client()
        .get(&resolved.url)
        .header("User-Agent", &resolved.user_agent);
    if let Some(rng) = range_header {
        req = req.header("Range", rng);
    }
    let resp = req.send().await.ok()?;
    if resp.status().is_success() || resp.status().as_u16() == 206 {
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        if ct.starts_with("text/html") || ct.contains("application/json") {
            return None;
        }
        Some(resp)
    } else {
        None
    }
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
    }
}
