use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub allow_downloads: bool,
    pub check_valid_lossless: bool,
    pub defaults: BTreeMap<String, String>,
    pub qualities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub artwork: Option<String>,
    pub stream_url: Option<String>,
    pub format: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlacStreamInfo {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub duration_ms: u64,
}

pub fn is_loopback_host(host: &str) -> bool {
    let low = host.trim().to_ascii_lowercase();
    if low == "localhost" || low == "::1" || low == "[::1]" {
        return true;
    }
    if let Ok(ip) = low.parse::<std::net::Ipv4Addr>() {
        return ip.is_loopback();
    }
    false
}

/// Validates an add-on URL matching Android AddonProtocol rules:
/// HTTPS always, plain HTTP only for loopback devices, no userinfo, no fragment.
pub fn validate_addon_url(raw: &str) -> Result<Url, String> {
    let parsed = Url::parse(raw.trim()).map_err(|_| "Invalid add-on URL".to_string())?;
    let host_str = parsed.host_str().unwrap_or("");
    let host_ok = !host_str.is_empty()
        && (parsed.scheme() == "https"
            || (parsed.scheme() == "http" && is_loopback_host(host_str)));
    if !host_ok || !parsed.username().is_empty() || parsed.password().is_some() || parsed.fragment().is_some() {
        return Err(
            "Enter an HTTPS add-on URL without credentials or fragment (plain HTTP only on localhost)."
                .into(),
        );
    }
    Ok(parsed)
}

/// Prevents remote add-on redirects from turning requests toward localhost services (SSRF guard).
pub fn redirect_allowed(initial: &Url, next: &Url) -> bool {
    let next_local = next.host_str().is_some_and(is_loopback_host);
    let init_local = initial.host_str().is_some_and(is_loopback_host);
    !next_local || init_local
}

pub fn normalize_addon_base(raw: &str) -> Result<String, String> {
    let mut url = validate_addon_url(raw)?;
    let trimmed = url.path().trim_end_matches('/');
    let mut segs: Vec<&str> = if trimmed.is_empty() {
        Vec::new()
    } else {
        trimmed.trim_start_matches('/').split('/').collect()
    };
    if segs.last().is_some_and(|s| s.to_ascii_lowercase().ends_with(".json")) {
        segs.pop();
    }
    let next_path = if segs.is_empty() {
        "/".to_string()
    } else {
        format!("/{}/", segs.join("/"))
    };
    url.set_path(&next_path);
    url.set_query(None);
    Ok(url.to_string())
}

fn parse_flag(v: Option<&Value>) -> Option<bool> {
    match v {
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::Number(n)) => match n.as_i64() {
            Some(1) => Some(true),
            Some(0) => Some(false),
            _ => None,
        },
        Some(Value::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

pub fn parse_manifest(text: &str) -> Result<AddonManifest, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("Invalid manifest JSON: {e}"))?;
    let id = root
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Manifest is missing required id".to_string())?
        .chars()
        .take(200)
        .collect::<String>();

    if let Some(resources) = root.get("resources").and_then(Value::as_array) {
        if !resources.is_empty()
            && !resources.iter().any(|r| {
                r.as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case("search"))
            })
        {
            return Err("This add-on does not support searching music".into());
        }
    }

    let mut defaults = BTreeMap::new();
    let mut qualities = Vec::new();
    if let Some(settings) = root.get("settings").and_then(Value::as_array) {
        for s in settings.iter().take(32) {
            let Some(key) = s.get("key").and_then(Value::as_str).map(str::trim).filter(|k| !k.is_empty()) else {
                continue;
            };
            if let Some(def) = s.get("default") {
                let val_str = match def {
                    Value::String(x) => Some(x.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    Value::Bool(b) => Some(b.to_string()),
                    _ => None,
                };
                if let Some(vs) = val_str {
                    defaults.insert(key.chars().take(80).collect(), vs.chars().take(500).collect());
                }
            }
            if key == "quality" {
                if let Some(opts) = s.get("options").and_then(Value::as_array) {
                    for o in opts.iter().take(32) {
                        match o.get("value") {
                            Some(Value::String(v)) => qualities.push(v.clone()),
                            Some(Value::Number(n)) => qualities.push(n.to_string()),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    let name = root
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&id)
        .chars()
        .take(120)
        .collect();
    let version = root
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(40)
        .collect();

    Ok(AddonManifest {
        id,
        name,
        version,
        allow_downloads: parse_flag(root.get("allowDownloads")).unwrap_or(true),
        check_valid_lossless: parse_flag(root.get("checkValidLossless")).unwrap_or(false),
        defaults,
        qualities,
    })
}

/// Parses a native FLAC header (`fLaC` + STREAMINFO metadata block, >= 42 bytes).
/// Rejects spoofed containers and non-FLAC payloads.
pub fn parse_flac_streaminfo(bytes: &[u8]) -> Result<FlacStreamInfo, String> {
    if bytes.len() < 42 || &bytes[0..4] != b"fLaC" {
        return Err("Not a valid native FLAC stream".into());
    }
    let block_type = bytes[4] & 0x7F;
    let block_len = ((bytes[5] as usize) << 16) | ((bytes[6] as usize) << 8) | (bytes[7] as usize);
    if block_type != 0 || block_len < 34 {
        return Err("Missing FLAC STREAMINFO block".into());
    }
    let s = &bytes[8..42];
    let min_block_size = u16::from_be_bytes([s[0], s[1]]);
    let max_block_size = u16::from_be_bytes([s[2], s[3]]);
    let sample_rate_hz = ((s[10] as u32) << 12) | ((s[11] as u32) << 4) | ((s[12] as u32) >> 4);
    let channels = ((s[12] >> 1) & 0x07) + 1;
    let bits_per_sample = (((s[12] & 0x01) << 4) | (s[13] >> 4)) + 1;
    let total_samples = (((s[13] & 0x0F) as u64) << 32)
        | ((s[14] as u64) << 24)
        | ((s[15] as u64) << 16)
        | ((s[16] as u64) << 8)
        | (s[17] as u64);
    if sample_rate_hz == 0 {
        return Err("FLAC STREAMINFO reported zero sample rate".into());
    }
    let duration_ms = total_samples.saturating_mul(1000) / u64::from(sample_rate_hz);
    Ok(FlacStreamInfo {
        min_block_size,
        max_block_size,
        sample_rate_hz,
        channels,
        bits_per_sample,
        total_samples,
        duration_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addon_url_and_ssrf_redirect_guards_match_android() {
        assert!(validate_addon_url("https://addon.example.com/manifest.json").is_ok());
        assert!(validate_addon_url("http://127.0.0.1:8787/manifest.json").is_ok());
        assert!(validate_addon_url("http://addon.example.com/manifest.json").is_err());
        assert!(validate_addon_url("https://user:pass@addon.example.com/").is_err());
        assert_eq!(
            normalize_addon_base("https://addon.example.com/monochrome/manifest.json").unwrap(),
            "https://addon.example.com/monochrome/"
        );

        let remote = Url::parse("https://addon.example.com/").unwrap();
        let local = Url::parse("http://127.0.0.1:8080/secret").unwrap();
        assert!(!redirect_allowed(&remote, &local));
        assert!(redirect_allowed(&local, &local));
    }

    #[test]
    fn parses_real_flac_streaminfo_header_and_rejects_spoof() {
        // fLaC + STREAMINFO(type=0, len=34) -> 48000 Hz, 2ch, 24-bit, 480000 samples (10s)
        let mut hdr = [0u8; 42];
        hdr[0..4].copy_from_slice(b"fLaC");
        hdr[4] = 0x00;
        hdr[7] = 34;
        // sample_rate = 48000 (0x0BB80), channels-1 = 1 (001), bps-1 = 23 (10111)
        hdr[18] = 0x0B;
        hdr[19] = 0xB8;
        hdr[20] = 0x03; // 0000 | 001 | 1
        hdr[21] = 0x70; // 0111 | 0000
        let total: u32 = 480_000;
        hdr[22..26].copy_from_slice(&total.to_be_bytes());

        let info = parse_flac_streaminfo(&hdr).unwrap();
        assert_eq!(info.sample_rate_hz, 48_000);
        assert_eq!(info.channels, 2);
        assert_eq!(info.bits_per_sample, 24);
        assert_eq!(info.duration_ms, 10_000);

        assert!(parse_flac_streaminfo(b"ID3\x03\x00\x00not a flac file at all").is_err());
    }
}
