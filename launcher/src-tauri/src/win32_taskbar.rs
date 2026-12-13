#![cfg(windows)]

use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, THUMBBUTTON,
    THUMBBUTTONFLAGS, THUMBBUTTONMASK, THB_FLAGS, THB_ICON, THB_TOOLTIP, THBF_ENABLED,
    TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO, WM_COMMAND,
};

const CMD_PREV: u32 = 41001;
const CMD_TOGGLE: u32 = 41002;
const CMD_NEXT: u32 = 41003;
const CMD_LIKE: u32 = 41004;
const SUBCLASS_ID: usize = 0x534F_4E4F;

pub struct TaskbarState {
    hwnd: isize,
    added: bool,
    icon_prev: isize,
    icon_play: isize,
    icon_pause: isize,
    icon_next: isize,
    icon_heart: isize,
    icon_heart_filled: isize,
}

static STATE: Mutex<Option<TaskbarState>> = Mutex::new(None);
static APP_HANDLE: Mutex<Option<tauri::AppHandle<tauri::Wry>>> = Mutex::new(None);

pub fn install<R: Runtime>(app: &AppHandle<R>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0);

    let icon_prev = make_icon_prev().0 as isize;
    let icon_play = make_icon_play().0 as isize;
    let icon_pause = make_icon_pause().0 as isize;
    let icon_next = make_icon_next().0 as isize;
    let icon_heart = make_icon_heart(false).0 as isize;
    let icon_heart_filled = make_icon_heart(true).0 as isize;

    if let Ok(mut guard) = STATE.lock() {
        *guard = Some(TaskbarState {
            hwnd: raw_hwnd.0 as isize,
            added: false,
            icon_prev,
            icon_play,
            icon_pause,
            icon_next,
            icon_heart,
            icon_heart_filled,
        });
    }

    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0);
    }
    sync_buttons(false, false);
}

pub fn set_wry_handle(handle: AppHandle<tauri::Wry>) {
    if let Ok(mut guard) = APP_HANDLE.lock() {
        *guard = Some(handle);
    }
}

pub fn sync_buttons(playing: bool, liked: bool) {
    let Ok(mut guard) = STATE.lock() else {
        return;
    };
    let Some(st) = guard.as_mut() else {
        return;
    };
    let hwnd = HWND(st.hwnd as *mut _);

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(tb): Result<ITaskbarList3, _> = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) else {
            return;
        };
        if tb.HrInit().is_err() {
            return;
        }

        let buttons = [
            make_button(CMD_PREV, HICON(st.icon_prev as *mut _), "Previous"),
            make_button(
                CMD_TOGGLE,
                HICON(if playing { st.icon_pause } else { st.icon_play } as *mut _),
                if playing { "Pause" } else { "Play" },
            ),
            make_button(CMD_NEXT, HICON(st.icon_next as *mut _), "Next"),
            make_button(
                CMD_LIKE,
                HICON(if liked { st.icon_heart_filled } else { st.icon_heart } as *mut _),
                if liked { "Unlike" } else { "Like" },
            ),
        ];

        if !st.added {
            if tb.ThumbBarAddButtons(hwnd, &buttons).is_ok() {
                st.added = true;
            }
        } else {
            let _ = tb.ThumbBarUpdateButtons(hwnd, &buttons);
        }
    }
}

pub fn cleanup() {
    if let Ok(mut guard) = STATE.lock() {
        if let Some(st) = guard.take() {
            unsafe {
                let _ = RemoveWindowSubclass(HWND(st.hwnd as *mut _), Some(subclass_proc), SUBCLASS_ID);
                for raw in [
                    st.icon_prev,
                    st.icon_play,
                    st.icon_pause,
                    st.icon_next,
                    st.icon_heart,
                    st.icon_heart_filled,
                ] {
                    if raw != 0 {
                        let _ = DestroyIcon(HICON(raw as *mut _));
                    }
                }
            }
        }
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _ref_data: usize,
) -> LRESULT {
    if msg == WM_COMMAND {
        let cmd_id = (wparam.0 & 0xFFFF) as u32;
        let action = match cmd_id {
            CMD_PREV => Some("previous"),
            CMD_TOGGLE => Some("toggle"),
            CMD_NEXT => Some("next"),
            CMD_LIKE => Some("like"),
            _ => None,
        };
        if let Some(act) = action {
            if let Ok(guard) = APP_HANDLE.lock() {
                if let Some(app) = guard.as_ref() {
                    let _ = app.emit("sonora://media-action", act);
                }
            }
            return LRESULT(0);
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

fn make_button(id: u32, hicon: HICON, tip: &str) -> THUMBBUTTON {
    let mut sz_tip = [0u16; 260];
    for (i, unit) in tip.encode_utf16().take(259).enumerate() {
        sz_tip[i] = unit;
    }
    THUMBBUTTON {
        dwMask: THUMBBUTTONMASK(THB_ICON.0 | THB_TOOLTIP.0 | THB_FLAGS.0),
        iId: id,
        iBitmap: 0,
        hIcon: hicon,
        szTip: sz_tip,
        dwFlags: THUMBBUTTONFLAGS(THBF_ENABLED.0),
    }
}

fn create_argb_icon(size: i32, draw: impl Fn(f32, f32) -> Option<[u8; 4]>) -> HICON {
    let len = (size * size * 4) as usize;
    let mut pixels = vec![0u8; len];
    for y in 0..size {
        for x in 0..size {
            if let Some([r, g, b, a]) = draw(x as f32 + 0.5, y as f32 + 0.5) {
                let idx = ((y * size + x) * 4) as usize;
                // Pre-multiplied BGRA for crisp Windows alpha blending
                let alpha = a as f32 / 255.0;
                pixels[idx] = (b as f32 * alpha) as u8;
                pixels[idx + 1] = (g as f32 * alpha) as u8;
                pixels[idx + 2] = (r as f32 * alpha) as u8;
                pixels[idx + 3] = a;
            }
        }
    }

    unsafe {
        let color_bmp: HBITMAP = CreateBitmap(size, size, 1, 32, Some(pixels.as_ptr() as *const _));
        let mask_len = ((size * size) / 8).max(1) as usize;
        let mask = vec![0u8; mask_len];
        let mask_bmp: HBITMAP = CreateBitmap(size, size, 1, 1, Some(mask.as_ptr() as *const _));
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&info).unwrap_or_default();
        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
        icon
    }
}

fn cov(dist_px: f32, rgb: [u8; 3]) -> Option<[u8; 4]> {
    let alpha = ((0.6 - dist_px) / 1.2).clamp(0.0, 1.0);
    (alpha > 0.02).then_some([rgb[0], rgb[1], rgb[2], (alpha * 255.0) as u8])
}

fn tri_sdf(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
    let edges = [(ax, ay, bx, by), (bx, by, cx, cy), (cx, cy, ax, ay)];
    let mut inside = true;
    let mut min_d = f32::MAX;
    let sign = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    for (x1, y1, x2, y2) in edges {
        let dx = x2 - x1;
        let dy = y2 - y1;
        let cross = dx * (py - y1) - dy * (px - x1);
        if cross * sign < 0.0 {
            inside = false;
        }
        let l2 = dx * dx + dy * dy;
        let t = (((px - x1) * dx + (py - y1) * dy) / l2).clamp(0.0, 1.0);
        let qx = x1 + t * dx;
        let qy = y1 + t * dy;
        min_d = min_d.min(((px - qx).powi(2) + (py - qy).powi(2)).sqrt());
    }
    if inside { -min_d } else { min_d }
}

fn box_sdf(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = (x1 - x0) * 0.5;
    let hy = (y1 - y0) * 0.5;
    let dx = (px - cx).abs() - hx;
    let dy = (py - cy).abs() - hy;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

fn make_icon_play() -> HICON {
    create_argb_icon(32, |x, y| cov(tri_sdf(x, y, 10.0, 7.0, 24.0, 16.0, 10.0, 25.0), [245, 245, 245]))
}

fn make_icon_pause() -> HICON {
    create_argb_icon(32, |x, y| {
        let d = box_sdf(x, y, 8.5, 7.5, 13.0, 24.5).min(box_sdf(x, y, 19.0, 7.5, 23.5, 24.5));
        cov(d, [245, 245, 245])
    })
}

fn make_icon_next() -> HICON {
    create_argb_icon(32, |x, y| {
        let d = tri_sdf(x, y, 8.0, 8.0, 20.0, 16.0, 8.0, 24.0).min(box_sdf(x, y, 21.5, 8.0, 24.5, 24.0));
        cov(d, [245, 245, 245])
    })
}

fn make_icon_prev() -> HICON {
    create_argb_icon(32, |x, y| {
        let d = tri_sdf(x, y, 24.0, 8.0, 12.0, 16.0, 24.0, 24.0).min(box_sdf(x, y, 7.5, 8.0, 10.5, 24.0));
        cov(d, [245, 245, 245])
    })
}

fn heart_sdf(px: f32, py: f32) -> f32 {
    // Exact geometric Inigo Quilez sdHeart centered in 32x32 icon box
    let scale = 15.0_f32;
    let x = (px - 16.0).abs() / scale;
    let y = (24.5 - py) / scale;
    let d = if x + y > 1.0 {
        let dx = x - 0.25;
        let dy = y - 0.75;
        (dx * dx + dy * dy).sqrt() - std::f32::consts::FRAC_1_SQRT_2 * 0.5
    } else {
        let d1 = x * x + (y - 1.0) * (y - 1.0);
        let m = 0.5 * (x + y).max(0.0);
        let d2 = (x - m) * (x - m) + (y - m) * (y - m);
        d1.min(d2).sqrt() * if x - y < 0.0 { -1.0 } else { 1.0 }
    };
    d * scale
}

fn make_icon_heart(filled: bool) -> HICON {
    create_argb_icon(32, |x, y| {
        let d_px = heart_sdf(x, y);
        if filled {
            cov(d_px, [240, 72, 72])
        } else {
            cov(d_px.abs() - 0.95, [245, 245, 245])
        }
    })
}
