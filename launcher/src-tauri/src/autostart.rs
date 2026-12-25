//! Per-user launch-at-login registration for Windows Desktop (HKCU\...\Run).
//! Uses the built-in Windows `reg.exe` utility so zero extra Cargo dependencies are required.

pub const AUTOSTART_FLAG: &str = "--autostart";
#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "Sonora";

/// Returns true when the current process was started automatically at login.
pub fn was_started_with_autostart() -> bool {
    std::env::args().any(|a| a == AUTOSTART_FLAG)
}

/// Formats the exact registry command string for a given executable path.
pub fn format_run_command(exe_path: &std::path::Path) -> String {
    format!("\"{}\" {}", exe_path.display(), AUTOSTART_FLAG)
}

#[cfg(windows)]
pub fn is_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg")
        .args(["query", RUN_KEY, "/v", VALUE_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(windows)]
pub fn set_enabled(enabled: bool) -> Result<bool, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("Could not resolve executable path: {e}"))?;
        let cmd_val = format_run_command(&exe);
        let out = std::process::Command::new("reg")
            .args(["add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &cmd_val, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to register launch at login: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Registry update failed: {}", err.trim()));
        }
        Ok(true)
    } else {
        let out = std::process::Command::new("reg")
            .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to disable launch at login: {e}"))?;
        // Deleting a missing value is already disabled.
        if !out.status.success() && is_enabled() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Registry delete failed: {}", err.trim()));
        }
        Ok(false)
    }
}

#[cfg(not(windows))]
pub fn set_enabled(_enabled: bool) -> Result<bool, String> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn formats_quoted_autostart_command() {
        let cmd = format_run_command(Path::new(r"C:\Users\Test User\AppData\Local\Sonora\sonora-launcher.exe"));
        assert_eq!(cmd, "\"C:\\Users\\Test User\\AppData\\Local\\Sonora\\sonora-launcher.exe\" --autostart");
    }
}
