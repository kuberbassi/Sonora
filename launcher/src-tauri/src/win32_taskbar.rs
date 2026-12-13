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
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO, WM_COMMAND};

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
    // Only attach for concrete Wry desktop runtime.
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0);

    // Transmute concrete AppHandle into Wry handle when running desktop binary.
    if let Ok(mut guard) = APP_HANDLE.lock() {
        // Store via Main thread callback if Wry; otherwise emit via app handle in setup directly.
        let _ = &mut *guard;
    }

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
            make_button(
                CMD_PREV,
                HICON(st.icon_prev as *mut _),
                "Previous",
            ),
            make_button(
                CMD_TOGGLE,
                HICON(if playing { st.icon_pause } else { st.icon_play } as *mut _),
                if playing { "Pause" } else { "Play" },
            ),
            make_button(
                CMD_NEXT,
                HICON(st.icon_next as *mut _),
                "Next",
            ),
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

fn create_argb_icon(size: i32, draw: impl Fn(i32, i32) -> Option<[u8; 4]>) -> HICON {
    let len = (size * size * 4) as usize;
    let mut pixels = vec![0u8; len];
    for y in 0..size {
        for x in 0..size {
            if let Some([b, g, r, a]) = draw(x, y) {
                let idx = ((y * size + x) * 4) as usize;
                pixels[idx] = b;
                pixels[idx + 1] = g;
                pixels[idx + 2] = r;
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

fn make_icon_play() -> HICON {
    create_argb_icon(24, |x, y| {
        if (7..=18).contains(&x) && (5..=19).contains(&y) {
            let cy = (y - 12).abs();
            let max_y = (18 - x) * 7 / 11;
            if cy <= max_y {
                return Some([245, 245, 245, 255]);
            }
        }
        None
    })
}

fn make_icon_pause() -> HICON {
    create_argb_icon(24, |x, y| {
        if (5..=19).contains(&y) && ((6..=9).contains(&x) || (14..=17).contains(&x)) {
            Some([245, 245, 245, 255])
        } else {
            None
        }
    })
}

fn make_icon_next() -> HICON {
    create_argb_icon(24, |x, y| {
        if (6..=18).contains(&y) {
            if (16..=18).contains(&x) {
                return Some([245, 245, 245, 255]);
            }
            if (6..=14).contains(&x) {
                let cy = (y - 12).abs();
                let max_y = (14 - x) * 6 / 8;
                if cy <= max_y {
                    return Some([245, 245, 245, 255]);
                }
            }
        }
        None
    })
}

fn make_icon_prev() -> HICON {
    create_argb_icon(24, |x, y| {
        if (6..=18).contains(&y) {
            if (6..=8).contains(&x) {
                return Some([245, 245, 245, 255]);
            }
            if (10..=18).contains(&x) {
                let cy = (y - 12).abs();
                let max_y = (x - 10) * 6 / 8;
                if cy <= max_y {
                    return Some([245, 245, 245, 255]);
                }
            }
        }
        None
    })
}

fn make_icon_heart(filled: bool) -> HICON {
    create_argb_icon(24, |x, y| {
        let nx = (x as f32 - 11.5) / 5.5;
        let ny = -(y as f32 - 12.5) / 5.5;
        let v = (nx * nx + ny * ny - 1.0).powi(3) - nx * nx * ny * ny * ny;
        if filled {
            if v <= 0.05 {
                return Some([90, 62, 232, 255]);
            }
        } else if (-0.35..=0.08).contains(&v) {
            return Some([240, 240, 240, 255]);
        }
        None
    })
}
