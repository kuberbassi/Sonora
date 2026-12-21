#![cfg(windows)]

use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use windows::core::{HSTRING, Interface};
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::{ISystemMediaTransportControlsInterop, RoInitialize, RO_INIT_SINGLETHREADED};

struct SmtcState {
    smtc: SystemMediaTransportControls,
    last_artwork: Option<String>,
}

// SystemMediaTransportControls is a COM/WinRT agile object safe to invoke behind a Mutex.
unsafe impl Send for SmtcState {}

static SMTC: Mutex<Option<SmtcState>> = Mutex::new(None);

pub fn install<R: Runtime>(app: &AppHandle<R>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0);

    let init_res = (|| -> windows::core::Result<SystemMediaTransportControls> {
        unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
            let interop = windows::core::factory::<
                SystemMediaTransportControls,
                ISystemMediaTransportControlsInterop,
            >()?;
            let smtc: SystemMediaTransportControls = interop.GetForWindow(hwnd)?;
            smtc.SetIsEnabled(true)?;
            smtc.SetIsPlayEnabled(true)?;
            smtc.SetIsPauseEnabled(true)?;
            smtc.SetIsNextEnabled(true)?;
            smtc.SetIsPreviousEnabled(true)?;
            smtc.SetPlaybackStatus(MediaPlaybackStatus::Stopped)?;

            let app_cb = app.clone();
            let handler = TypedEventHandler::<
                SystemMediaTransportControls,
                SystemMediaTransportControlsButtonPressedEventArgs,
            >::new(move |_sender, args| {
                if let Some(a) = args.as_ref() {
                    if let Ok(btn) = a.Button() {
                        let action = match btn {
                            SystemMediaTransportControlsButton::Play
                            | SystemMediaTransportControlsButton::Pause => Some("toggle"),
                            SystemMediaTransportControlsButton::Next => Some("next"),
                            SystemMediaTransportControlsButton::Previous => Some("previous"),
                            _ => None,
                        };
                        if let Some(act) = action {
                            let _ = app_cb.emit("sonora://media-action", act);
                        }
                    }
                }
                Ok(())
            });
            let _ = smtc.ButtonPressed(&handler);
            let _ = interop.cast::<windows::core::IUnknown>();
            Ok(smtc)
        }
    })();

    if let Ok(smtc) = init_res {
        if let Ok(mut guard) = SMTC.lock() {
            *guard = Some(SmtcState {
                smtc,
                last_artwork: None,
            });
        }
    }
}

pub fn update(
    title: Option<&str>,
    artist: Option<&str>,
    artwork_url: Option<&str>,
    playing: bool,
) {
    let Ok(mut guard) = SMTC.lock() else {
        return;
    };
    let Some(state) = guard.as_mut() else {
        return;
    };

    let status = match (title, playing) {
        (None, _) => MediaPlaybackStatus::Stopped,
        (Some(_), true) => MediaPlaybackStatus::Playing,
        (Some(_), false) => MediaPlaybackStatus::Paused,
    };
    let _ = state.smtc.SetPlaybackStatus(status);

    let Ok(updater) = state.smtc.DisplayUpdater() else {
        return;
    };
    let _ = updater.SetType(MediaPlaybackType::Music);
    if let Ok(props) = updater.MusicProperties() {
        let _ = props.SetTitle(&HSTRING::from(title.unwrap_or("Sonora")));
        let _ = props.SetArtist(&HSTRING::from(artist.unwrap_or("")));
    }

    let clean_art = artwork_url
        .map(str::trim)
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"));
    let art_changed = state.last_artwork.as_deref() != clean_art;
    if art_changed {
        state.last_artwork = clean_art.map(ToString::to_string);
        if let Some(url) = clean_art {
            if let Ok(uri) = Uri::CreateUri(&HSTRING::from(url)) {
                if let Ok(stream_ref) = RandomAccessStreamReference::CreateFromUri(&uri) {
                    let _ = updater.SetThumbnail(&stream_ref);
                }
            }
        }
    }
    let _ = updater.Update();
}
