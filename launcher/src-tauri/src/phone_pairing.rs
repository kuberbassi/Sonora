use crate::state::{AppState, err_str, now_ms, sync_proxy_settings};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::Value;
use sonora_model::PhonePairingOffer;
use sonora_ytm::crypto::extract_sapisid;
use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

const LIFETIME_SEC: u64 = 120;
const ACK_MSG: &[u8] = b"signed-in";

#[derive(Default, Clone, serde::Serialize)]
struct PairingOutcome {
    ytm: bool,
    spotify: bool,
    lastfm: bool,
    discord: bool,
    connect: bool,
}

fn aad_for(purpose: &str) -> Aad<Vec<u8>> {
    Aad::from(format!("Sonora pairing v1/{purpose}").into_bytes())
}

pub fn seal_packet(key_bytes: &[u8; 32], plaintext: &[u8], purpose: &str) -> Result<Vec<u8>, String> {
    let rng = SystemRandom::new();
    let mut nonce_bytes = [0u8; 12];
    rng.fill(&mut nonce_bytes).map_err(|_| "rng failed".to_string())?;

    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes).map_err(|_| "bad aes key".to_string())?;
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);

    let mut in_out = plaintext.to_vec();
    key.seal_in_place_append_tag(nonce, aad_for(purpose), &mut in_out)
        .map_err(|_| "aes-gcm seal failed".to_string())?;

    let mut out = Vec::with_capacity(12 + in_out.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&in_out);
    Ok(out)
}

pub fn open_packet(key_bytes: &[u8; 32], packet: &[u8], purpose: &str) -> Result<Vec<u8>, String> {
    if !(29..=65536).contains(&packet.len()) {
        return Err("invalid pairing packet length".into());
    }
    let mut nonce_bytes = [0u8; 12];
    nonce_bytes.copy_from_slice(&packet[..12]);
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes).map_err(|_| "bad aes key".to_string())?;
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);

    let mut buf = packet[12..].to_vec();
    let plain = key
        .open_in_place(nonce, aad_for(purpose), &mut buf)
        .map_err(|_| "aes-gcm authentication failed".to_string())?;
    Ok(plain.to_vec())
}

fn lan_priority(ip: Ipv4Addr) -> u8 {
    let [a, b, _, _] = ip.octets();
    // Prioritize standard home/hotspot Wi-Fi/LAN subnets over virtual/Docker 172.17-31 adapters.
    if a == 192 && b == 168 {
        0
    } else if a == 10 {
        1
    } else {
        2
    }
}

fn push_unique_private_v4(out: &mut Vec<Ipv4Addr>, addr: IpAddr) {
    if let IpAddr::V4(v4) = addr
        && v4.is_private()
        && !v4.is_loopback()
        && !v4.is_link_local()
        && !out.contains(&v4)
    {
        out.push(v4);
    }
}

fn detect_private_lan_ips() -> Result<(String, Vec<String>), String> {
    let mut found: Vec<Ipv4Addr> = Vec::new();
    for probe in [
        "1.1.1.1:80",
        "192.168.1.1:80",
        "192.168.0.1:80",
        "192.168.43.1:80",
        "192.168.137.1:80",
        "10.0.0.1:80",
        "172.20.10.1:80",
    ] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
            && sock.connect(probe).is_ok()
            && let Ok(local) = sock.local_addr()
        {
            push_unique_private_v4(&mut found, local.ip());
        }
    }
    if let Some(host) = std::env::var_os("COMPUTERNAME")
        .or_else(|| std::env::var_os("HOSTNAME"))
        .and_then(|s| s.into_string().ok())
    {
        let clean = host.trim();
        if !clean.is_empty()
            && let Ok(addrs) = (clean, 0).to_socket_addrs()
        {
            for sa in addrs {
                push_unique_private_v4(&mut found, sa.ip());
            }
        }
    }
    if found.is_empty() {
        return Err(
            "Connect your laptop to Wi-Fi or LAN on the same home network as your phone.".into(),
        );
    }
    found.sort_by_key(|ip| lan_priority(*ip));
    let mut iter = found.into_iter().map(|ip| ip.to_string());
    let primary = iter.next().unwrap();
    let also: Vec<String> = iter.take(5).collect();
    Ok((primary, also))
}

async fn read_framed(stream: &mut TcpStream, max_len: usize) -> Result<Vec<u8>, String> {
    let len = stream.read_i32().await.map_err(err_str)?;
    if len < 29 || (len as usize) > max_len {
        return Err("framing size out of bounds".into());
    }
    let mut buf = vec![0u8; len as usize];
    stream.read_exact(&mut buf).await.map_err(err_str)?;
    Ok(buf)
}

async fn write_framed(stream: &mut TcpStream, data: &[u8]) -> Result<(), String> {
    stream.write_i32(data.len() as i32).await.map_err(err_str)?;
    stream.write_all(data).await.map_err(err_str)?;
    stream.flush().await.map_err(err_str)?;
    Ok(())
}

pub async fn begin_pairing(app: AppHandle) -> Result<PhonePairingOffer, String> {
    let (host, also) = detect_private_lan_ips()?;
    let listener = TcpListener::bind("0.0.0.0:0").await.map_err(err_str)?;
    let port = listener.local_addr().map_err(err_str)?.port();

    let rng = SystemRandom::new();
    let mut key = [0u8; 32];
    rng.fill(&mut key).map_err(|_| "rng failed".to_string())?;

    let expires = now_ms() + (LIFETIME_SEC as i64) * 1000;
    let key_b64 = URL_SAFE_NO_PAD.encode(key);
    let raw_payload = format!("1|{host}|{port}|{expires}|{key_b64}");
    let payload = URL_SAFE_NO_PAD.encode(raw_payload.as_bytes());
    let also_part = if also.is_empty() {
        String::new()
    } else {
        format!("&also={}", also.join(","))
    };
    let link = format!("sonora://pair/?take=discord,lastfm,spotify,connect&kind=desktop{also_part}#{payload}");

    let (tx, mut rx) = watch::channel(false);
    {
        let st = app.state::<AppState>();
        let mut guard = st.pairing_cancel.lock().map_err(|_| "lock poisoned".to_string())?;
        if let Some(prev) = guard.take() {
            let _ = prev.send(true);
        }
        *guard = Some(tx);
    }

    let deadline = Instant::now() + Duration::from_secs(LIFETIME_SEC);
    tauri::async_runtime::spawn(async move {
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            tokio::select! {
                _ = rx.changed() => break,
                _ = tokio::time::sleep(remaining) => break,
                accepted = listener.accept() => {
                    let Ok((mut socket, _)) = accepted else { continue };
                    if let Ok(outcome) = handle_phone_socket(&app, &mut socket, &key, deadline).await {
                        let _ = app.emit("sonora://phone-paired", &outcome);
                        if outcome.spotify {
                            let _ = app.emit("sonora://spotify-connected", true);
                        }
                        break;
                    }
                }
            }
        }
    });

    Ok(PhonePairingOffer {
        link,
        host,
        port,
        expires_in_sec: LIFETIME_SEC as u32,
    })
}

async fn handle_phone_socket(
    app: &AppHandle,
    socket: &mut TcpStream,
    key: &[u8; 32],
    deadline: Instant,
) -> Result<PairingOutcome, String> {
    let packet = tokio::time::timeout(Duration::from_millis(2500), read_framed(socket, 65536))
        .await
        .map_err(|_| "timeout reading session".to_string())??;
    let clear = open_packet(key, &packet, "session")?;

    if Instant::now() >= deadline {
        if let Ok(nack) = seal_packet(key, b"expired", "nack") {
            let _ = write_framed(socket, &nack).await;
        }
        return Err("expired".into());
    }

    let cookie = String::from_utf8(clear).map_err(|_| "invalid utf8 cookie".to_string())?;
    if cookie.len() > 32768
        || cookie.contains('\n')
        || cookie.contains('\r')
        || extract_sapisid(&cookie).is_none()
    {
        if let Ok(nack) = seal_packet(key, b"session", "nack") {
            let _ = write_framed(socket, &nack).await;
        }
        return Err("invalid session cookie".into());
    }

    let st = app.state::<AppState>();
    let previous_enrollment = {
        let db = st.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let previous = db.get_setting(crate::device_connect::ENROLLMENT_KEY).map_err(err_str)?;
        db.set_setting(crate::device_connect::ENROLLMENT_KEY, "").map_err(err_str)?;
        db.set_setting("connect_history_last_contact", "").map_err(err_str)?;
        crate::secrets::set_secret(&db, "ytm_cookie", cookie.trim())?;
        previous
    };
    let _ = st.core.set_ytm_session_cookie(Some(cookie.trim()));
    st.connect_changed.notify_one();
    sync_proxy_settings(&st);

    let ack = seal_packet(key, ACK_MSG, "ack")?;
    write_framed(socket, &ack).await?;

    // Wait up to 2s for optional Spotify, Last.fm & Discord extras
    let mut outcome = PairingOutcome {
        ytm: true,
        ..Default::default()
    };
    if let Ok(Ok(extras_pkt)) =
        tokio::time::timeout(Duration::from_millis(2000), read_framed(socket, 65536)).await
        && let Ok(plain) = open_packet(key, &extras_pkt, "extras")
        && let Ok(root) = serde_json::from_slice::<Value>(&plain)
    {
        let mut took = Vec::new();
        if let Some(secret) = root.pointer("/connect/group").and_then(Value::as_str)
            && let Ok(sealed) = crate::device_connect::seal_enrollment(secret, previous_enrollment.as_deref())
            && let Ok(db) = st.db.lock()
            && db.set_setting(crate::device_connect::ENROLLMENT_KEY, &sealed).is_ok()
        {
            took.push("connect");
            outcome.connect = true;
            st.connect_changed.notify_one();
        }
        if let Some(dc) = root
            .pointer("/spotify/sp_dc")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 8192 && !s.contains(['\n', '\r', ';']))
            && let Ok(db) = st.db.lock()
            && crate::secrets::set_secret(&db, "spotify_sp_dc", dc).is_ok()
        {
            let _ = st.core.set_spotify_session_cookie(Some(dc));
            took.push("spotify");
            outcome.spotify = true;
        }
        if let Some(lfm) = root.get("lastfm") {
            let sess = lfm.get("session").and_then(Value::as_str).unwrap_or("").trim();
            let user = lfm.get("username").and_then(Value::as_str).unwrap_or("").trim();
            if !sess.is_empty()
                && !user.is_empty()
                && let Ok(db) = st.db.lock()
            {
                let _ = crate::secrets::set_secret(&db, "lastfm_session", sess);
                let _ = db.set_setting("lastfm_user", user);
                if let Some(k) = lfm.get("apiKey").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                    let _ = crate::secrets::set_secret(&db, "lastfm_key", k.trim());
                }
                if let Some(sec) = lfm.get("secret").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                    let _ = crate::secrets::set_secret(&db, "lastfm_secret", sec.trim());
                }
                took.push("lastfm");
                outcome.lastfm = true;
            }
        }
        if let Some(tok) = root
            .pointer("/discord/token")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty() && t.len() <= 512)
        {
            if let Ok(db) = st.db.lock() {
                let _ = crate::secrets::set_secret(&db, "discord_token", tok);
            }
            let mut cfg = st.config.write().await;
            cfg.discord_rpc_enabled = true;
            let _ = cfg.save(&st.config_path);
            took.push("discord");
            outcome.discord = true;
        }
        took.sort_unstable();
        if let Ok(eack) = seal_packet(key, took.join(",").as_bytes(), "extras-ack") {
            let _ = write_framed(socket, &eack).await;
        }
    }

    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes_gcm_pairing_packets_roundtrip_and_authenticate_purpose() {
        let key = [7u8; 32];
        let sealed = seal_packet(&key, b"SAPISID=abc/def; SID=123", "session").unwrap();
        let opened = open_packet(&key, &sealed, "session").unwrap();
        assert_eq!(opened, b"SAPISID=abc/def; SID=123");
        assert!(open_packet(&key, &sealed, "ack").is_err());
    }
}
