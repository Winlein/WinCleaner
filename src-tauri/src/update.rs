//! Update check against a small JSON manifest.
//!
//! The app has no server of its own, so the manifest address is user-supplied
//! (Settings → Updates) and defaults to empty, which disables checking. The
//! manifest is plain JSON:
//!
//! ```json
//! { "version": "0.3.0", "url": "https://example.com/WinCleaner-Setup.exe",
//!   "notes": "Что нового" }
//! ```
//!
//! Downloading is done by `curl.exe`, which ships with Windows 10 1803+ and
//! avoids adding an HTTP client dependency just for one request.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize, Clone)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub url: String,
    pub notes: String,
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    notes: String,
}

fn settings_file() -> Option<PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    let dir = PathBuf::from(base).join("WinCleaner");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("settings.json"))
}

fn read_settings() -> serde_json::Value {
    settings_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn write_settings(v: &serde_json::Value) -> Result<(), String> {
    let p = settings_file().ok_or("Не удалось открыть папку настроек")?;
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    std::fs::write(p, text).map_err(|e| format!("Не удалось записать настройки: {}", e))
}

pub fn manifest_url() -> String {
    read_settings()
        .get("update_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

pub fn set_manifest_url(url: &str) -> Result<(), String> {
    let url = url.trim();
    // Only http(s) is accepted: the value is passed to curl, and a `file://`
    // manifest or an unexpected scheme would read local files instead.
    if !url.is_empty() && !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("Ссылка должна начинаться с http:// или https://".into());
    }
    let mut v = read_settings();
    v["update_url"] = serde_json::Value::String(url.to_string());
    write_settings(&v)
}

/// Compares versions segment by segment, ignoring any `-beta` style suffix.
/// Returns true when `candidate` is strictly newer than `current`.
fn is_newer(candidate: &str, current: &str) -> bool {
    fn parts(v: &str) -> Vec<u64> {
        v.split(['.', '-', '+'])
            .map(|p| p.trim_start_matches('v'))
            .take_while(|p| p.chars().all(|c| c.is_ascii_digit()))
            .filter_map(|p| p.parse::<u64>().ok())
            .collect()
    }
    let a = parts(candidate);
    let b = parts(current);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn fetch(url: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("curl.exe")
        .args(["-fsSL", "--max-time", "12", "-A", "WinCleaner-updater", url])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("Не удалось запустить curl: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "Не удалось получить файл обновления (curl: {})",
            out.status.code().unwrap_or(-1)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn check() -> Result<UpdateInfo, String> {
    let url = manifest_url();
    if url.is_empty() {
        return Err("Адрес обновлений не задан".into());
    }
    let body = fetch(&url)?;
    let m: Manifest = serde_json::from_str(&body)
        .map_err(|_| "Файл обновления имеет неверный формат".to_string())?;
    let latest = m.version.trim().to_string();
    if latest.is_empty() {
        return Err("В файле обновления нет номера версии".into());
    }
    Ok(UpdateInfo {
        current: CURRENT.to_string(),
        available: is_newer(&latest, CURRENT),
        latest,
        url: m.url,
        notes: m.notes,
    })
}

/// Short pause so the caller can show progress before the process starts.
pub fn _warmup() {
    std::thread::sleep(Duration::from_millis(1));
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn newer_versions_are_detected() {
        assert!(is_newer("0.3.0", "0.2.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(is_newer("0.2.1", "0.2.0"));
        assert!(is_newer("v0.3.0", "0.2.0"));
        assert!(is_newer("0.3.0-beta", "0.2.0"));
    }

    #[test]
    fn same_or_older_is_not_newer() {
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
        assert!(!is_newer("", "0.2.0"));
    }

    #[test]
    fn shorter_version_is_padded() {
        assert!(is_newer("0.3", "0.2.9"));
        assert!(!is_newer("0.2", "0.2.0"));
    }
}
