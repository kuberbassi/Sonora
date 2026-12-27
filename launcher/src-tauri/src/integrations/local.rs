use crate::state::{AppState, err_str};
use sonora_core::{
    sonora_mix::{AutomixOptions, Ending, MixPlan, Opening},
    LocalLibraryBundle, QueuePreloadPlan,
};
use sonora_dsp::{AutoEqEntry, AutoEqProfile};
use sonora_model::Track;
use tauri::State;

#[tauri::command]
pub async fn list_local_library(state: State<'_, AppState>) -> Result<LocalLibraryBundle, String> {
    state.core.list_local_library().map_err(err_str)
}

#[tauri::command]
pub async fn pick_local_folder() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        let res = tokio::task::spawn_blocking(|| -> Option<String> {
            use windows::Win32::System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            };
            use windows::Win32::UI::Shell::{
                FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
                SIGDN_FILESYSPATH,
            };
            unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let init_ok = hr.is_ok();
                let picked = (|| -> windows::core::Result<Option<String>> {
                    let dialog: IFileOpenDialog =
                        CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                    let opts = dialog.GetOptions()?;
                    dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
                    if dialog.Show(None).is_err() {
                        return Ok(None);
                    }
                    let item = dialog.GetResult()?;
                    let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH)?;
                    let s = pwstr.to_string().ok();
                    CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
                    Ok(s)
                })()
                .ok()
                .flatten();
                if init_ok {
                    CoUninitialize();
                }
                picked
            }
        })
        .await
        .map_err(err_str)?;
        Ok(res)
    }
    #[cfg(not(windows))]
    {
        Ok(None)
    }
}

#[tauri::command]
pub async fn add_local_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<LocalLibraryBundle, String> {
    state.core.add_local_folder(&path).await.map_err(err_str)
}

#[tauri::command]
pub async fn remove_local_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<LocalLibraryBundle, String> {
    state.core.remove_local_folder(&path).map_err(err_str)
}

#[tauri::command]
pub async fn scan_local_folders(state: State<'_, AppState>) -> Result<LocalLibraryBundle, String> {
    state.core.scan_local_folders().await.map_err(err_str)
}

#[tauri::command]
pub fn evaluate_queue_preload(
    state: State<'_, AppState>,
    unmetered: bool,
    boost: bool,
) -> Result<QueuePreloadPlan, String> {
    state
        .core
        .evaluate_queue_preload(unmetered, boost)
        .map_err(err_str)
}

#[tauri::command]
pub fn plan_automix(
    state: State<'_, AppState>,
    duration_ms: i64,
    ending: Option<Ending>,
    opening: Option<Opening>,
    options: Option<AutomixOptions>,
) -> MixPlan {
    state.core.plan_automix(
        duration_ms,
        ending.as_ref(),
        opening.as_ref(),
        &options.unwrap_or_default(),
    )
}

#[tauri::command]
pub fn evaluate_smart_downloads(
    state: State<'_, AppState>,
    mix_tracks: Vec<Vec<Track>>,
    limit: usize,
    hide_explicit: bool,
) -> Result<Vec<Track>, String> {
    state
        .core
        .evaluate_smart_download_candidates(&mix_tracks, limit, hide_explicit)
        .map_err(err_str)
}

#[tauri::command]
pub async fn autoeq_search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<AutoEqEntry>, String> {
    state
        .core
        .search_autoeq(&query, limit.unwrap_or(60))
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn autoeq_load(
    state: State<'_, AppState>,
    entry: AutoEqEntry,
) -> Result<AutoEqProfile, String> {
    state.core.load_autoeq_profile(&entry).await.map_err(err_str)
}
