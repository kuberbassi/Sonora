use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use url::Url;

const SUPPORTED_LINK_HOSTS: &[&str] = &[
    "music.apple.com",
    "itunes.apple.com",
    "deezer.com",
    "deezer.page.link",
    "link.deezer.com",
    "tidal.com",
    "listen.tidal.com",
    "music.amazon.",
    "soundcloud.com",
    "on.soundcloud.com",
    "song.link",
    "album.link",
    "odesli.co",
    "unitune.art",
    "pandora.com",
    "napster.com",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedLinkFound {
    pub title: String,
    pub artist: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParsedMusicLink {
    YouTubeVideo { id: String },
    YouTubePlaylist { id: String },
    YouTubeChannel { id: String },
    SpotifyTrack { id: String },
    SpotifyAlbum { id: String },
    SpotifyPlaylist { id: String },
    DeezerTrack { id: u64 },
    External { url: String },
}

pub fn external_link_in_text(text: &str) -> Option<String> {
    let raw = text
        .split_whitespace()
        .find(|w| w.starts_with("https://") || w.starts_with("http://"))?;
    let parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let ok = SUPPORTED_LINK_HOSTS.iter().any(|h| {
        if h.ends_with('.') {
            host.starts_with(h)
        } else {
            host == *h || host.ends_with(&format!(".{h}"))
        }
    });
    ok.then(|| raw.to_string())
}

pub fn parse_music_link(raw: &str) -> Option<ParsedMusicLink> {
    let trimmed = raw.trim();
    if let Some(id) = trimmed.strip_prefix("spotify:track:") {
        return (!id.is_empty()).then(|| ParsedMusicLink::SpotifyTrack { id: id.to_string() });
    }
    if let Some(id) = trimmed.strip_prefix("spotify:album:") {
        return (!id.is_empty()).then(|| ParsedMusicLink::SpotifyAlbum { id: id.to_string() });
    }
    if let Some(id) = trimmed.strip_prefix("spotify:playlist:") {
        return (!id.is_empty()).then(|| ParsedMusicLink::SpotifyPlaylist { id: id.to_string() });
    }

    let url = Url::parse(trimmed).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let segs: Vec<&str> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    if host == "youtu.be" {
        return segs
            .first()
            .map(|id| ParsedMusicLink::YouTubeVideo { id: (*id).to_string() });
    }
    if host == "youtube.com" || host == "music.youtube.com" || host == "m.youtube.com" {
        if let Some(v) = url.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.to_string()) {
            return Some(ParsedMusicLink::YouTubeVideo { id: v });
        }
        if let Some(list) = url.query_pairs().find(|(k, _)| k == "list").map(|(_, v)| v.to_string()) {
            return Some(ParsedMusicLink::YouTubePlaylist { id: list });
        }
        if segs.len() >= 2 && segs[0] == "channel" {
            return Some(ParsedMusicLink::YouTubeChannel { id: segs[1].to_string() });
        }
    }
    if host == "open.spotify.com" {
        if segs.len() >= 2 {
            let (kind, id) = if segs[0].starts_with("intl-") && segs.len() >= 3 {
                (segs[1], segs[2])
            } else {
                (segs[0], segs[1])
            };
            return match kind {
                "track" => Some(ParsedMusicLink::SpotifyTrack { id: id.to_string() }),
                "album" => Some(ParsedMusicLink::SpotifyAlbum { id: id.to_string() }),
                "playlist" => Some(ParsedMusicLink::SpotifyPlaylist { id: id.to_string() }),
                _ => None,
            };
        }
    }
    if host == "deezer.com" || host.ends_with(".deezer.com") {
        let track_pos = segs.iter().position(|&s| s == "track")?;
        let id = segs.get(track_pos + 1)?.parse::<u64>().ok()?;
        return Some(ParsedMusicLink::DeezerTrack { id });
    }

    external_link_in_text(trimmed).map(|u| ParsedMusicLink::External { url: u })
}

pub fn parse_unitune_found(body: &str) -> Option<ResolvedLinkFound> {
    let root: Value = serde_json::from_str(body).ok()?;
    let key = root.get("entityUniqueId").and_then(Value::as_str)?;
    let entity = root.get("entitiesByUniqueId")?.get(key)?;
    let title = entity.get("title").and_then(Value::as_str)?.trim();
    if title.is_empty() {
        return None;
    }
    let artist = entity
        .get("artistName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some(ResolvedLinkFound {
        title: title.to_string(),
        artist,
    })
}

pub fn parse_unitune_platforms(body: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(root) = serde_json::from_str::<Value>(body) else {
        return out;
    };
    let Some(map) = root.get("linksByPlatform").and_then(Value::as_object) else {
        return out;
    };
    for (platform, entry) in map {
        let Some(link) = entry.get("url").and_then(Value::as_str) else {
            continue;
        };
        let Ok(parsed) = Url::parse(link) else {
            continue;
        };
        if parsed.scheme() == "https" && parsed.host_str().is_some() && parsed.username().is_empty() && parsed.password().is_none() {
            out.insert(platform.clone(), link.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_youtube_spotify_deezer_and_external_links() {
        assert_eq!(
            parse_music_link("https://music.youtube.com/watch?v=abc123&list=PL1"),
            Some(ParsedMusicLink::YouTubeVideo { id: "abc123".into() })
        );
        assert_eq!(
            parse_music_link("https://open.spotify.com/intl-en/playlist/37i9dQZF1DXcBWIGoYBM5M?si=1"),
            Some(ParsedMusicLink::SpotifyPlaylist { id: "37i9dQZF1DXcBWIGoYBM5M".into() })
        );
        assert_eq!(
            parse_music_link("https://www.deezer.com/en/track/3135556"),
            Some(ParsedMusicLink::DeezerTrack { id: 3135556 })
        );
        assert_eq!(
            external_link_in_text("Check out https://music.apple.com/us/album/foo/123 now"),
            Some("https://music.apple.com/us/album/foo/123".into())
        );
        assert_eq!(external_link_in_text("No link at https://evil.example.com/"), None);
    }

    #[test]
    fn parses_unitune_payload_and_filters_unsafe_platform_urls() {
        let body = r#"{
            "entityUniqueId":"YT::1",
            "entitiesByUniqueId":{"YT::1":{"title":"Unity","artistName":"TheFatRat"}},
            "linksByPlatform":{
                "spotify":{"url":"https://open.spotify.com/track/123"},
                "bad":{"url":"http://insecure.example/x"},
                "cred":{"url":"https://user:pass@open.spotify.com/track/1"}
            }
        }"#;
        assert_eq!(
            parse_unitune_found(body),
            Some(ResolvedLinkFound { title: "Unity".into(), artist: "TheFatRat".into() })
        );
        let platforms = parse_unitune_platforms(body);
        assert_eq!(platforms.len(), 1);
        assert!(platforms.contains_key("spotify"));
    }
}
