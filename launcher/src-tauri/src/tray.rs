use tauri::image::Image;
use tauri::menu::{IconMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::{App, Emitter, Manager};

use crate::state::{AppState, TrayItems};

const ICON_SIZE: u32 = 16;

/// Truncate `s` cleanly to at most `max_chars` characters, preferring a word boundary.
pub fn truncate_ellipsis(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    let count = trimmed.chars().count();
    if count <= max_chars || max_chars < 4 {
        return trimmed.chars().take(max_chars).collect();
    }
    let keep = max_chars - 3;
    let raw: String = trimmed.chars().take(keep).collect();
    let cut = if let Some(idx) = raw.rfind(' ') {
        if raw[..idx].chars().count() >= keep / 2 {
            raw[..idx].trim_end().to_string()
        } else {
            raw
        }
    } else {
        raw
    };
    format!("{cut}...")
}

/// Extract the concise primary track title without noisy "(feat. ...)" / "[Official ...]" tails
/// when space is constrained in tray tooltips and menus.
fn clean_title(raw: &str) -> &str {
    let s = raw.trim();
    for pat in [" (feat.", " (with ", " [", " (Official"] {
        if let Some(idx) = s.find(pat) {
            if idx >= 4 {
                return s[..idx].trim();
            }
        }
    }
    s
}

/// Extract the primary artist name before comma-separated featured collaborators.
fn primary_artist(raw: &str) -> &str {
    let s = raw.trim();
    if let Some(idx) = s.find(',') {
        let head = s[..idx].trim();
        if !head.is_empty() {
            return head;
        }
    }
    s
}

pub fn format_window_title(title: Option<&str>, artist: Option<&str>) -> String {
    match (title.map(str::trim), artist.map(str::trim)) {
        (Some(t), Some(a)) if !t.is_empty() && !a.is_empty() => {
            let short_t = truncate_ellipsis(t, 44);
            let short_a = truncate_ellipsis(primary_artist(a), 24);
            format!("{short_t} - {short_a} - Sonora")
        }
        (Some(t), _) if !t.is_empty() => format!("{} - Sonora", truncate_ellipsis(t, 56)),
        _ => "Sonora".to_string(),
    }
}

pub fn format_tray_tooltip(title: Option<&str>, artist: Option<&str>) -> String {
    match (title.map(str::trim), artist.map(str::trim)) {
        (Some(t), Some(a)) if !t.is_empty() && !a.is_empty() => {
            let short_t = truncate_ellipsis(clean_title(t), 26);
            let short_a = truncate_ellipsis(primary_artist(a), 18);
            format!("Sonora: {short_t} - {short_a}")
        }
        (Some(t), _) if !t.is_empty() => format!("Sonora: {}", truncate_ellipsis(clean_title(t), 38)),
        _ => "Sonora: Ready".to_string(),
    }
}

pub fn format_menu_now_playing(title: Option<&str>, artist: Option<&str>) -> String {
    match (title.map(str::trim), artist.map(str::trim)) {
        (Some(t), Some(a)) if !t.is_empty() && !a.is_empty() => {
            let short_t = truncate_ellipsis(clean_title(t), 22);
            let short_a = truncate_ellipsis(primary_artist(a), 14);
            format!("{short_t} - {short_a}")
        }
        (Some(t), _) if !t.is_empty() => truncate_ellipsis(clean_title(t), 32),
        _ => "Sonora: Ready".to_string(),
    }
}

/// Rasterize a 16x16 RGBA glyph from a boolean coverage callback with a soft dark halo
/// so the icon reads crisply on both Windows dark and light system menus.
fn render_glyph<F>(shape: F) -> Image<'static>
where
    F: Fn(f32, f32) -> bool,
{
    let w = ICON_SIZE as usize;
    let h = ICON_SIZE as usize;
    let mut mask = vec![0.0_f32; w * h];
    let ss = 4;
    let inv = 1.0 / (ss * ss) as f32;

    for y in 0..h {
        for x in 0..w {
            let mut hits = 0;
            for sy in 0..ss {
                for sx in 0..ss {
                    let px = x as f32 + (sx as f32 + 0.5) / ss as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / ss as f32;
                    if shape(px, py) {
                        hits += 1;
                    }
                }
            }
            mask[y * w + x] = hits as f32 * inv;
        }
    }

    let mut rgba = vec![0_u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let fg = mask[y * w + x];
            let mut halo = 0.0_f32;
            for dy in -1_isize..=1 {
                for dx in -1_isize..=1 {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                        halo = halo.max(mask[ny as usize * w + nx as usize]);
                    }
                }
            }
            let bg = (halo - fg).max(0.0) * 0.55;
            let a = (fg + bg).min(1.0);
            let idx = (y * w + x) * 4;
            if a > 0.01 {
                // Pre-blended white over charcoal halo for legible contrast on dark and light surfaces
                let c = (242.0 * (fg / a)).round().clamp(0.0, 255.0) as u8;
                rgba[idx] = c;
                rgba[idx + 1] = c;
                rgba[idx + 2] = c;
                rgba[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    Image::new_owned(rgba, ICON_SIZE, ICON_SIZE)
}

fn glyph_play() -> Image<'static> {
    render_glyph(|x, y| {
        if !(3.2..=12.8).contains(&y) || x < 4.5 {
            return false;
        }
        let dy = (y - 8.0).abs();
        let max_x = 4.5 + (4.8 - dy) * 1.65;
        x <= max_x
    })
}

fn glyph_pause() -> Image<'static> {
    render_glyph(|x, y| {
        (3.4..=12.6).contains(&y) && ((4.2..=6.6).contains(&x) || (9.4..=11.8).contains(&x))
    })
}

fn glyph_prev() -> Image<'static> {
    render_glyph(|x, y| {
        if !(3.6..=12.4).contains(&y) {
            return false;
        }
        if (3.0..=4.8).contains(&x) {
            return true;
        }
        if x < 5.6 || x > 12.6 {
            return false;
        }
        let dy = (y - 8.0).abs();
        x >= 5.6 + dy * 1.45
    })
}

fn glyph_next() -> Image<'static> {
    render_glyph(|x, y| {
        if !(3.6..=12.4).contains(&y) {
            return false;
        }
        if (11.2..=13.0).contains(&x) {
            return true;
        }
        if x < 3.4 || x > 10.4 {
            return false;
        }
        let dy = (y - 8.0).abs();
        x <= 10.4 - dy * 1.45
    })
}

fn glyph_show() -> Image<'static> {
    render_glyph(|x, y| {
        let in_outer = (2.8..=13.2).contains(&x) && (3.2..=12.8).contains(&y);
        let in_inner = (4.4..=11.6).contains(&x) && (6.0..=11.2).contains(&y);
        in_outer && !in_inner
    })
}

fn glyph_quit() -> Image<'static> {
    render_glyph(|x, y| {
        if !(3.8..=12.2).contains(&x) || !(3.8..=12.2).contains(&y) {
            return false;
        }
        (x - y).abs() <= 1.25 || (x + y - 16.0).abs() <= 1.25
    })
}

fn should_hide_on_tray_click(is_visible: bool, is_minimized: bool) -> bool {
    is_visible && !is_minimized
}

fn restore_main_window(win: &tauri::WebviewWindow) {
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
}

pub fn build_tray(app: &mut App) -> tauri::Result<()> {
    let play_icon = glyph_play();
    let pause_icon = glyph_pause();

    let now_playing = MenuItem::with_id(app, "now", "Sonora: Ready", false, None::<&str>)?;
    let toggle = IconMenuItem::with_id(app, "toggle", "Play", true, Some(play_icon.clone()), None::<&str>)?;
    let prev = IconMenuItem::with_id(app, "prev", "Previous", true, Some(glyph_prev()), None::<&str>)?;
    let next = IconMenuItem::with_id(app, "next", "Next", true, Some(glyph_next()), None::<&str>)?;
    let show = IconMenuItem::with_id(app, "show", "Show Sonora", true, Some(glyph_show()), None::<&str>)?;
    let quit = IconMenuItem::with_id(app, "quit", "Quit Sonora", true, Some(glyph_quit()), None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &now_playing,
            &PredefinedMenuItem::separator(app)?,
            &toggle,
            &prev,
            &next,
            &PredefinedMenuItem::separator(app)?,
            &show,
            &quit,
        ],
    )?;

    if let Ok(mut guard) = app.state::<AppState>().tray.lock() {
        *guard = Some(TrayItems {
            now_playing,
            toggle,
            play_icon,
            pause_icon,
        });
    }

    let tray_icon = app.default_window_icon().cloned();
    let mut builder = tauri::tray::TrayIconBuilder::with_id("sonora-tray")
        .menu(&menu)
        .tooltip("Sonora")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => {
                let _ = app.emit("sonora://media-action", "toggle");
            }
            "prev" => {
                let _ = app.emit("sonora://media-action", "previous");
            }
            "next" => {
                let _ = app.emit("sonora://media-action", "next");
            }
            "show" => {
                if let Some(win) = app.get_webview_window("main") {
                    restore_main_window(&win);
                }
            }
            "quit" => {
                crate::shutdown_cleanly(app);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                if let Some(win) = tray.app_handle().get_webview_window("main") {
                    let visible = win.is_visible().unwrap_or(false);
                    let minimized = win.is_minimized().unwrap_or(false);
                    if should_hide_on_tray_click(visible, minimized) {
                        let _ = win.hide();
                    } else {
                        restore_main_window(&win);
                    }
                }
            }
        });
    if let Some(icon) = tray_icon {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_click_restores_hidden_or_minimized_window() {
        assert!(should_hide_on_tray_click(true, false));
        assert!(!should_hide_on_tray_click(true, true));
        assert!(!should_hide_on_tray_click(false, false));
        assert!(!should_hide_on_tray_click(false, true));
    }

    #[test]
    fn tray_formats_concise_single_line_without_em_dash() {
        let title = Some("Get Lucky (feat. Pharrell Williams and Nile Rodgers)");
        let artist = Some("Daft Punk, Pharrell Williams, Nile Rodgers");
        let tip = format_tray_tooltip(title, artist);
        let hdr = format_menu_now_playing(title, artist);
        let win = format_window_title(title, artist);

        assert!(!tip.contains('\u{2014}'));
        assert!(!hdr.contains('\u{2014}'));
        assert!(!win.contains('\u{2014}'));
        assert_eq!(tip, "Sonora: Get Lucky - Daft Punk");
        assert_eq!(hdr, "Get Lucky - Daft Punk");
        assert!(tip.chars().count() <= 50);
        assert!(hdr.chars().count() <= 39);
    }

    #[test]
    fn tray_truncates_very_long_titles_at_word_boundary() {
        let out = truncate_ellipsis("Super Extraordinarily Long Symphony Movement", 24);
        assert!(out.ends_with("..."));
        assert!(out.chars().count() <= 24);
    }
}
