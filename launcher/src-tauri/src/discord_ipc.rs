use serde_json::{Value, json};
use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct DiscordIpc {
    #[cfg(windows)]
    pipe: Option<std::fs::File>,
    connected_app_id: Option<String>,
}

fn clamp_discord_text(raw: &str, fallback: &str) -> String {
    let clean = raw.trim();
    let s = if clean.chars().count() < 2 { fallback } else { clean };
    s.chars().take(124).collect()
}

fn safe_discord_asset(url: Option<&str>) -> String {
    if let Some(u) = url.map(str::trim) {
        if (u.starts_with("https://") || u.starts_with("http://")) && u.len() <= 250 {
            return u.to_string();
        }
    }
    "https://sonora.kuberbassi.com/icon-512.png".to_string()
}

fn build_presence_payload(
    title: Option<&str>,
    artist: Option<&str>,
    artwork_url: Option<&str>,
    playing: bool,
    elapsed_ms: u64,
    duration_ms: u64,
    video_id: Option<&str>,
    pid: u32,
) -> Value {
    if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
        let details = clamp_discord_text(t, "Listening on Sonora");
        let state_raw = artist.unwrap_or("Sonora").trim();
        let state = if !playing {
            format!("{} (Paused)", clamp_discord_text(state_raw, "Sonora"))
                .chars()
                .take(124)
                .collect()
        } else {
            clamp_discord_text(state_raw, "Sonora")
        };
        let large_img = safe_discord_asset(artwork_url);
        let mut activity = json!({
            "type": 2,
            "status_display_type": 2,
            "details": details,
            "state": state,
            "assets": {
                "large_image": large_img,
                "small_image": "https://raw.githubusercontent.com/kuberbassi/Sonora/main/site/img/sonora-logo-current.png",
                "small_text": if playing { "Sonora Desktop" } else { "Paused" }
            },
            "buttons": [
                {
                    "label": if video_id.is_some() { "Listen on Sonora" } else { "Open Sonora" },
                    "url": video_id
                        .map(|v| format!("https://sonora.kuberbassi.com/player/#/song/{v}"))
                        .unwrap_or_else(|| "https://sonora.kuberbassi.com/".to_string())
                }
            ]
        });
        if playing && duration_ms > 0 {
            let now_s = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let start_s = now_s.saturating_sub(elapsed_ms / 1000);
            let end_s = start_s + (duration_ms / 1000).max(1);
            activity["timestamps"] = json!({ "start": start_s, "end": end_s });
        }
        json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": pid,
                "activity": activity
            },
            "nonce": format!("sonora-{pid}")
        })
    } else {
        json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": pid },
            "nonce": format!("sonora-clear-{pid}")
        })
    }
}

impl DiscordIpc {
    pub fn update_presence(
        &mut self,
        app_id: &str,
        title: Option<&str>,
        artist: Option<&str>,
        artwork_url: Option<&str>,
        playing: bool,
        elapsed_ms: u64,
        duration_ms: u64,
        video_id: Option<&str>,
    ) {
        let id = app_id.trim();
        if id.is_empty() {
            return;
        }
        if !self.ensure_connected(id) {
            return;
        }

        let payload = build_presence_payload(
            title,
            artist,
            artwork_url,
            playing,
            elapsed_ms,
            duration_ms,
            video_id,
            std::process::id(),
        );

        if self.send_frame(1, &payload).is_err() {
            self.disconnect();
        }
    }

    pub fn disconnect(&mut self) {
        #[cfg(windows)]
        {
            self.pipe = None;
        }
        self.connected_app_id = None;
    }

    fn ensure_connected(&mut self, app_id: &str) -> bool {
        #[cfg(windows)]
        {
            if self.pipe.is_some() && self.connected_app_id.as_deref() == Some(app_id) {
                return true;
            }
            self.disconnect();
            for slot in 0..10 {
                let pipe_name = format!(r"\\.\pipe\discord-ipc-{slot}");
                let Ok(file) = std::fs::OpenOptions::new().read(true).write(true).open(pipe_name)
                else {
                    continue;
                };
                self.pipe = Some(file);
                self.connected_app_id = Some(app_id.to_string());
                let handshake = json!({ "v": 1, "client_id": app_id });
                if self.send_frame(0, &handshake).is_ok() {
                    return true;
                }
                self.disconnect();
            }
        }
        false
    }

    fn send_frame(&mut self, opcode: u32, payload: &Value) -> std::io::Result<()> {
        #[cfg(windows)]
        if let Some(ref mut pipe) = self.pipe {
            let body = serde_json::to_vec(payload)?;
            let mut packet = Vec::with_capacity(8 + body.len());
            packet.extend_from_slice(&opcode.to_le_bytes());
            packet.extend_from_slice(&(body.len() as u32).to_le_bytes());
            packet.extend_from_slice(&body);
            pipe.write_all(&packet)?;
            pipe.flush()?;
            // Read response header so the pipe buffer never stalls across updates.
            let mut hdr = [0u8; 8];
            if pipe.read_exact(&mut hdr).is_ok() {
                let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
                if len > 0 && len < 65_536 {
                    let mut sink = vec![0u8; len];
                    let _ = pipe.read_exact(&mut sink);
                }
            }
            return Ok(());
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::NotConnected,
            "Discord IPC unavailable",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::build_presence_payload;

    #[test]
    fn presence_payload_omits_duplicate_large_text() {
        let payload = build_presence_payload(
            Some("Crazy Habibi Vs Decent Munda"),
            Some("Guru Randhawa, Benny Dayal"),
            Some("https://i.ytimg.com/vi/abc12345678/hqdefault.jpg"),
            true,
            119_000,
            183_000,
            Some("abc12345678"),
            42,
        );
        let activity = &payload["args"]["activity"];
        assert_eq!(activity["type"], 2);
        assert_eq!(activity["details"], "Crazy Habibi Vs Decent Munda");
        assert_eq!(activity["state"], "Guru Randhawa, Benny Dayal");
        assert!(activity["assets"].get("large_text").is_none());
        assert!(activity["assets"]["large_image"].as_str().is_some());
        assert!(activity["assets"]["small_image"].as_str().is_some());
        assert!(activity["timestamps"]["start"].as_u64().is_some());
        assert!(activity["timestamps"]["end"].as_u64().is_some());
    }
}
