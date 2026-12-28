use super::*;
use std::path::PathBuf;
#[cfg(test)]
use std::{os::windows::process::CommandExt, process::Command};

pub fn paths(name: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        paths.push(exe.with_file_name(name));
        // The optional signed local updater launches a cached executable.
        // Keep using the installed engine rather than copying DLLs to AppData.
        if exe.parent() == Some(hub::root().join("Releases").as_path()) {
            if let Some(dir) = std::env::var_os("LUMA_INSTALLED_RUNTIME_DIR").map(PathBuf::from) {
                if dir.is_absolute() {
                    paths.push(dir.join(name));
                }
            }
        }
    }
    #[cfg(test)]
    {
        let version = if name == "libmpv-2.dll" {
            "mpv-afd386480c"
        } else {
            "webview2-1.0.2903.40"
        };
        paths.push(hub::root().join("Runtime").join(version).join(name));
    }
    paths
}
pub fn has_playback() -> bool {
    paths("libmpv-2.dll").iter().any(|p| p.is_file())
}
pub fn setup() {
    unsafe {
        MessageBoxW(null_mut(), w("Run the latest Fynvi installer again to repair the playback and WebView2 components. Your personal settings and Jellyfin session will be kept.").as_ptr(), w("Fynvi · Repair installation").as_ptr(), MB_OK | MB_ICONINFORMATION);
    }
}
#[cfg(test)]
fn provision() -> std::io::Result<std::process::Output> {
    // Encode the bundled command as UTF-16LE Base64 so Windows PowerShell
    // receives the exact script, including quotes and line breaks.
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let script = format!(
        "try {{\n{}\n}} catch {{ [Console]::Error.WriteLine($_.Exception.Message); exit 1 }}",
        include_str!("../runtime.ps1").trim_start_matches('\u{feff}')
    );
    let bytes: Vec<_> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as usize) << 16
            | (*chunk.get(1).unwrap_or(&0) as usize) << 8
            | *chunk.get(2).unwrap_or(&0) as usize;
        for i in 0..4 {
            encoded.push(if i > chunk.len() {
                '='
            } else {
                alphabet[(n >> (18 - 6 * i)) & 63] as char
            });
        }
    }
    Command::new(PathBuf::from(system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
        .creation_flags(0x08000000)
        .output()
}
#[test]
fn managed_setup_command() {
    if std::env::var_os("LUMA_TEST_MANAGED_RUNTIME").is_some() {
        let result = provision().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(paths("libmpv-2.dll").iter().any(|p| p.is_file()));
        assert!(paths("WebView2Loader.dll").iter().any(|p| p.is_file()));
    }
}
