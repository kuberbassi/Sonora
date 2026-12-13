use crate::state::{AppState, err_str, now_ms, sync_proxy_settings};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::Value;
use sonora_model::PhonePairingOffer;
use sonora_ytm::crypto::extract_sapisid;
use std::net::UdpSocket;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

const LIFETIME_SEC: u64 = 120;
const ACK_MSG: &[u8] = b"signed-in";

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

fn detect_private_lan_ip() -> Result<String, String> {
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(err_str)?;
    sock.connect("1.1.1.1:80").map_err(err_str)?;
    let ip = sock.local_addr().map_err(err_str)?.ip();
    match ip {
        std::net::IpAddr::V4(v4) if v4.is_private() => Ok(v4.to_string()),
        _ => Err("Connect your laptop to Wi-Fi or LAN on the same home network as your phone.".into()),
    }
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
    let host = detect_private_lan_ip()?;
    let listener = TcpListener::bind("0.0.0.0:0").await.map_err(err_str)?;
    let port = listener.local_addr().map_err(err_str)?.port();

    let rng = SystemRandom::new();
    let mut key = [0u8; 32];
    rng.fill(&mut key).map_err(|_| "rng failed".to_string())?;

    let expires = now_ms() + (LIFETIME_SEC as i64) * 1000;
    let key_b64 = URL_SAFE_NO_PAD.encode(key);
    let raw_payload = format!("1|{host}|{port}|{expires}|{key_b64}");
    let payload = URL_SAFE_NO_PAD.encode(raw_payload.as_bytes());
    let link = format!("sonora://pair/?take=discord,lastfm#{payload}");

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
                    if handle_phone_socket(&app, &mut socket, &key, deadline).await.is_ok() {
                        let _ = app.emit("sonora://phone-paired", true);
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
) -> Result<(), String> {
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
    {
        let db = st.db.lock().map_err(|_| "db lock poisoned".to_string())?;
        db.set_setting("ytm_cookie", cookie.trim()).map_err(err_str)?;
    }
    sync_proxy_settings(&st);

    let ack = seal_packet(key, ACK_MSG, "ack")?;
    write_framed(socket, &ack).await?;

    // Wait up to 2s for optional Last.fm & Discord extras
    if let Ok(Ok(extras_pkt)) =
        tokio::time::timeout(Duration::from_millis(2000), read_framed(socket, 65536)).await
    {
        if let Ok(plain) = open_packet(key, &extras_pkt, "extras") {
            if let Ok(root) = serde_json::from_slice::<Value>(&plain) {
                let mut took = Vec::new();
                if let Some(lfm) = root.get("lastfm") {
                    let sess = lfm.get("session").and_then(Value::as_str).unwrap_or("").trim();
                    let user = lfm.get("username").and_then(Value::as_str).unwrap_or("").trim();
                    if !sess.is_empty() && !user.is_empty() {
                        if let Ok(db) = st.db.lock() {
                            let _ = db.set_setting("lastfm_session", sess);
                            let _ = db.set_setting("lastfm_user", user);
                            if let Some(k) = lfm.get("apiKey").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                                let _ = db.set_setting("lastfm_key", k.trim());
                            }
                            if let Some(sec) = lfm.get("secret").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                                let _ = db.set_setting("lastfm_secret", sec.trim());
                            }
                            took.push("lastfm");
                        }
                    }
                }
                if root
                    .pointer("/discord/token")
                    .and_then(Value::as_str)
                    .is_some_and(|t| !t.trim().is_empty())
                {
                    let mut cfg = st.config.write().await;
                    cfg.discord_rpc_enabled = true;
                    let _ = cfg.save(&st.config_path);
                    took.push("discord");
                }
                took.sort_unstable();
                if let Ok(eack) = seal_packet(key, took.join(",").as_bytes(), "extras-ack") {
                    let _ = write_framed(socket, &eack).await;
                }
            }
        }
    }

    Ok(())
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
