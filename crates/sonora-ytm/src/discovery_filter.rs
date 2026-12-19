//! Conservative metadata checks for discovery results, not image classification.

const ADULT: &[&str] = &[
    "pornhub", "xvideos", "xnxx", "xhamster", "porn video", "porn movie",
    "hentai video", "hentai porn", "xxx video", "sex video",
    "sex clip", "sex mms", "leaked mms", "nude video", "naked video",
    "adult porn", "adult sex", "desi sex video", "nangi video",
];
const NON_MUSIC: &[&str] = &[
    "full movie", "movie trailer", "web series full episode", "full web series",
    "full tv episode", "comedy skit", "prank video", "gameplay walkthrough",
    "news bulletin", "wrestling highlights",
];

fn normalized(value: &str) -> String {
    let mut out = String::from(" ");
    let mut space = true;
    for c in value.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    if !space { out.push(' '); }
    out
}

pub fn hide(title: &str, artist: &str, is_video: bool) -> bool {
    let title = normalized(title);
    let artist = normalized(artist);
    let matches = |phrases: &[&str]| phrases.iter().any(|p| {
        let pattern = format!(" {p} ");
        title.contains(&pattern) || artist.contains(&pattern)
    });
    let movie_song = title.contains(" full movie song ") || title.contains(" full movie songs ");
    matches(ADULT) || (is_video && NON_MUSIC.iter().any(|p| {
        !(*p == "full movie" && movie_song) && matches(&[*p])
    }))
}

#[cfg(test)]
mod tests {
    use super::hide;

    #[test]
    fn filters_clear_signals_without_targeting_language_or_normal_music() {
        for title in ["Desi sex video", "XNXX clip", "Porn video"] {
            assert!(hide(title, "Unknown", true), "{title}");
        }
        assert!(hide("Action film full movie", "Channel", true));
        assert!(!hide("Action film full movie", "Artist", false));
        for title in ["Haryanvi Song Official Video", "Bhojpuri Music Video", "Sex on Fire", "SexyBack", "XXX."] {
            assert!(!hide(title, "Artist", true), "{title}");
        }
        assert!(!hide("XXX movie song", "Music artist", true));
        assert!(!hide("Popular hit full movie song", "Music artist", true));
        assert!(hide("Popular hit full movie", "Film channel", true));
        assert!(hide("Porn video full movie song", "Unknown", true));
    }

    #[test]
    fn home_filter_keeps_regional_music_and_removes_matching_video() {
        let mut page: crate::BrowsePage = serde_json::from_value(serde_json::json!({
            "title": null, "subtitle": null, "thumbnail_url": null, "tracks": [],
            "sections": [{"title": "Haryanvi and Bhojpuri", "items": [
                {"title":"Haryanvi Official Video", "subtitle":"Artist", "video_id":"one", "is_explicit":false, "is_video":true},
                {"title":"Porn video", "subtitle":"Unknown", "video_id":"two", "is_explicit":false, "is_video":true}
            ]}]
        })).unwrap();
        crate::filter_discovery(&mut page);
        assert_eq!(page.sections.len(), 1);
        assert_eq!(page.sections[0].items.len(), 1);
        assert_eq!(page.sections[0].items[0].title, "Haryanvi Official Video");
    }
}
