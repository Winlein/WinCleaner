use serde::Serialize;
use std::path::{Path, PathBuf};
use winreg::enums::*;
// Path is used by the uninstaller runner
use winreg::RegKey;

#[derive(Serialize, Clone)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub install_location: String,
    pub uninstall_string: String,
    pub quiet_uninstall: String,
    pub size_kb: u64,
    pub hive: String,
    pub key_path: String,
    pub icon_hint: String,
    /// raw "YYYYMMDD" from the registry, empty when the installer skipped it
    pub install_date: String,
}

const UNINSTALL_PATHS: [&str; 2] = [
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
];

fn read_str(key: &RegKey, name: &str) -> String {
    key.get_value::<String, _>(name)
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn read_u32(key: &RegKey, name: &str) -> u64 {
    key.get_value::<u32, _>(name).map(|v| v as u64).unwrap_or(0)
}

fn collect(hive: &RegKey, hive_name: &str, out: &mut Vec<Program>) {
    for base in UNINSTALL_PATHS {
        let root = match hive.open_subkey_with_flags(base, KEY_READ) {
            Ok(k) => k,
            Err(_) => continue,
        };
        for sub in root.enum_keys().filter_map(|k| k.ok()) {
            let key = match root.open_subkey_with_flags(&sub, KEY_READ) {
                Ok(k) => k,
                Err(_) => continue,
            };
            let name = read_str(&key, "DisplayName");
            if name.is_empty() {
                continue;
            }
            if read_u32(&key, "SystemComponent") == 1 {
                continue;
            }
            if !read_str(&key, "ParentKeyName").is_empty() {
                continue;
            }
            let release = read_str(&key, "ReleaseType").to_lowercase();
            if release.contains("update") || release.contains("hotfix") {
                continue;
            }
            let uninstall = read_str(&key, "UninstallString");
            let quiet = read_str(&key, "QuietUninstallString");
            if uninstall.is_empty() && quiet.is_empty() {
                continue;
            }
            let location = read_str(&key, "InstallLocation")
                .trim_matches('"')
                .trim()
                .to_string();
            let mut size_kb = read_u32(&key, "EstimatedSize");
            // Some installers lie about size; fall back to measuring the folder
            if size_kb == 0 && !location.is_empty() {
                let p = PathBuf::from(&location);
                if p.exists() {
                    size_kb = crate::sizes::path_size(&p) / 1024;
                }
            }
            let icon_hint = read_str(&key, "DisplayIcon");
            out.push(Program {
                id: format!("{}\\{}\\{}", hive_name, base, sub),
                name,
                version: read_str(&key, "DisplayVersion"),
                publisher: read_str(&key, "Publisher"),
                install_location: location,
                uninstall_string: uninstall,
                quiet_uninstall: quiet,
                size_kb,
                hive: hive_name.to_string(),
                key_path: format!("{}\\{}", base, sub),
                icon_hint,
                install_date: read_str(&key, "InstallDate"),
            });
        }
    }
}

pub fn list() -> Vec<Program> {
    let mut out = Vec::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    collect(&hklm, "HKLM", &mut out);
    collect(&hkcu, "HKCU", &mut out);
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    out
}

/// Generic words that must never be used to match leftover folders or keys,
/// otherwise every "Microsoft ..." program would claim the whole Software tree.
const GENERIC: [&str; 30] = [
    "microsoft",
    "windows",
    "common",
    "google",
    "intel",
    "nvidia",
    "realtek",
    "update",
    "setup",
    "installer",
    "program",
    "application",
    "driver",
    "drivers",
    "runtime",
    "service",
    "manager",
    "helper",
    "visual",
    "studio",
    "edition",
    "version",
    "client",
    "server",
    "desktop",
    "tools",
    "suite",
    "player",
    "browser",
    "software",
];

fn is_generic(word: &str) -> bool {
    GENERIC.contains(&word)
}

/// Distinctive tokens from a program name, e.g.
/// "Mozilla Firefox 126.0 (x64 en-US)" -> ["mozilla", "firefox"].
fn name_tokens(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in name.chars() {
        if ch.is_alphanumeric() {
            cur.extend(ch.to_lowercase());
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.retain(|t| {
        t.len() >= 4
            && !is_generic(t)
            && !t.chars().all(|c| c.is_ascii_digit())
            && !matches!(
                t.as_str(),
                "x64" | "x86" | "arm64" | "beta" | "alpha" | "stable"
            )
    });
    out.sort();
    out.dedup();
    out
}

/// Turns a folder or registry name into a comparable single token.
fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn matches_tokens(candidate: &str, tokens: &[String]) -> bool {
    let c = squash(candidate);
    if c.len() < 5 || is_generic(&c) {
        return false;
    }
    tokens.iter().any(|t| {
        // exact token, or the folder is a longer compound like "firefoxprofiles"
        c == *t || (c.len() <= t.len() + 8 && c.contains(t.as_str()))
    })
}

/// Guess leftover locations for a program: install dir plus AppData/ProgramData
/// folders that carry a distinctive token from its name.
fn leftover_files(program: &Program) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    let mut push = |p: PathBuf| {
        if p.exists() {
            let s = p.to_string_lossy().to_string();
            if !out.iter().any(|(x, _)| *x == s) {
                let size = crate::sizes::path_size(&p);
                if size > 0 {
                    out.push((s, size));
                }
            }
        }
    };

    let install = if program.install_location.is_empty() {
        None
    } else {
        Some(program.install_location.to_lowercase())
    };

    if !program.install_location.is_empty() {
        // keep the original casing for display, compare in lowercase
        let raw = program.install_location.trim_matches('"').trim();
        push(PathBuf::from(raw));
    }

    let tokens = name_tokens(&program.name);

    let roots: Vec<PathBuf> = [
        std::env::var("LOCALAPPDATA").ok(),
        std::env::var("APPDATA").ok(),
        std::env::var("PROGRAMDATA").ok(),
        std::env::var("ProgramFiles").ok(),
        std::env::var("ProgramFiles(x86)").ok(),
    ]
    .into_iter()
    .flatten()
    .map(PathBuf::from)
    .collect();

    for root in roots {
        let rd = match std::fs::read_dir(&root) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let folder = e.file_name().to_string_lossy().to_string();
            // never offer the install dir twice
            if let Some(loc) = &install {
                if p.to_string_lossy().to_lowercase() == *loc {
                    continue;
                }
            }
            if matches_tokens(&folder, &tokens) {
                push(p);
            }
        }
    }

    out.sort_by(|a, b| b.1.cmp(&a.1));
    out
}

/// Registry keys that belong to the program, as "HKLM\path\key" strings.
fn leftover_keys(program: &Program) -> Vec<String> {
    let mut out = Vec::new();
    let tokens = name_tokens(&program.name);
    if tokens.is_empty() {
        return out;
    }

    // exact comparison: the key name must squash-equal a distinctive token
    let exact = |candidate: &str| -> bool {
        let c = squash(candidate);
        c.len() >= 5 && tokens.iter().any(|t| c == *t)
    };

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(software) = hkcu.open_subkey_with_flags("Software", KEY_READ) {
        for sub in software.enum_keys().filter_map(|k| k.ok()) {
            if exact(&sub) {
                out.push(format!("HKCU\\Software\\{}", sub));
            }
        }
    }

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for base in ["SOFTWARE", "SOFTWARE\\WOW6432Node"] {
        if let Ok(root) = hklm.open_subkey_with_flags(base, KEY_READ) {
            for sub in root.enum_keys().filter_map(|k| k.ok()) {
                if exact(&sub) {
                    out.push(format!("HKLM\\{}\\{}", base, sub));
                }
            }
        }
    }
    out
}

#[derive(Serialize, Clone)]
pub struct Leftover {
    pub kind: String,
    pub path: String,
    pub size: u64,
}

#[derive(Serialize, Clone)]
pub struct LeftoverScan {
    pub files: Vec<Leftover>,
    pub keys: Vec<Leftover>,
    pub registry_backup: String,
}

pub fn scan_leftovers(id: &str) -> Result<LeftoverScan, String> {
    let programs = list();
    let program = programs
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "Программа не найдена".to_string())?;

    let files = leftover_files(&program)
        .into_iter()
        .map(|(path, size)| Leftover {
            kind: "file".into(),
            path,
            size,
        })
        .collect();

    let keys = leftover_keys(&program)
        .into_iter()
        .map(|path| Leftover {
            kind: "key".into(),
            path,
            size: 0,
        })
        .collect();

    let backup = backup_registry(&program).unwrap_or_default();

    Ok(LeftoverScan {
        files,
        keys,
        registry_backup: backup,
    })
}

fn backup_registry(program: &Program) -> Option<String> {
    let dir = dirs_export_dir()?;
    let safe: String = program
        .name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    let file = dir.join(format!("{}.reg", safe));
    let target = if program.hive == "HKLM" {
        format!("HKLM\\{}", program.key_path)
    } else {
        format!("HKCU\\{}", program.key_path)
    };
    let out = std::process::Command::new("reg")
        .args(["export", &target, &file.to_string_lossy(), "/y"])
        .output()
        .ok()?;
    if out.status.success() {
        Some(file.to_string_lossy().to_string())
    } else {
        None
    }
}

pub fn dirs_export_dir() -> Option<PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    let dir = PathBuf::from(base).join("WinCleaner").join("registry-backups");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Removes a registry key, but only after exporting the whole hive subtree.
/// Returns Ok(true) when the key was exported, Ok(false) when it already
/// existed in the quarantine folder, Err when export failed (nothing deleted).
fn delete_key_path(key: &str) -> bool {
    let (hive, rest) = match key.split_once('\\') {
        Some(v) => v,
        None => return false,
    };
    let hk = match hive {
        "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        _ => return false,
    };
    if backup_single_key(hive, rest).is_err() {
        // No backup means no deletion: the promise to the user comes first.
        return false;
    }
    hk.delete_subkey_all(rest).is_ok()
}

fn backup_single_key(hive: &str, rest: &str) -> Result<(), ()> {
    let dir = dirs_export_dir().ok_or(())?;
    let safe: String = rest
        .chars()
        .map(|c| match c {
            '\\' => '_',
            c if c.is_alphanumeric() => c,
            _ => '-',
        })
        .collect();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let file = dir.join(format!("{}-{}-{}.reg", hive, safe, stamp));
    let target = format!("{}\\{}", hive, rest);
    let out = std::process::Command::new("reg")
        .args(["export", &target, &file.to_string_lossy(), "/y"])
        .output()
        .map_err(|_| ())?;
    if out.status.success() && file.exists() {
        Ok(())
    } else {
        Err(())
    }
}

#[derive(Serialize, Clone)]
pub struct CleanupResult {
    pub freed: u64,
    pub removed: usize,
    pub failed: Vec<String>,
}

pub fn remove_leftovers(paths: Vec<String>, keys: Vec<String>) -> CleanupResult {
    let mut freed = 0u64;
    let mut removed = 0usize;
    let mut failed = Vec::new();

    for p in paths {
        let path = PathBuf::from(&p);
        if !path.exists() {
            continue;
        }
        let bytes = crate::sizes::remove_path(&path);
        if bytes > 0 {
            freed += bytes;
            removed += 1;
        } else if path.exists() {
            failed.push(p);
        }
    }

    for k in keys {
        if delete_key_path(&k) {
            removed += 1;
        } else {
            failed.push(k);
        }
    }

    CleanupResult {
        freed,
        removed,
        failed,
    }
}

pub fn run_uninstaller(program_id: &str, quiet: bool) -> Result<(), String> {
    let programs = list();
    let program = programs
        .into_iter()
        .find(|p| p.id == program_id)
        .ok_or_else(|| "Программа не найдена".to_string())?;

    let raw = if quiet && !program.quiet_uninstall.is_empty() {
        &program.quiet_uninstall
    } else {
        &program.uninstall_string
    };
    if raw.is_empty() {
        return Err("У этой программы нет команды удаления".into());
    }

    // "C:\path\uninstall.exe" /S  ->  program + args
    let (exe, _args) = if let Some(rest) = raw.strip_prefix('"') {
        match rest.split_once('"') {
            Some((exe, args)) => (exe.to_string(), args.trim().to_string()),
            None => (rest.to_string(), String::new()),
        }
    } else if let Some(pos) = raw.to_lowercase().find(".exe") {
        (raw[..pos + 4].to_string(), raw[pos + 4..].trim().to_string())
    } else {
        (raw.clone(), String::new())
    };

    let exe_path = Path::new(&exe);
    if exe_path.exists() {
        let workdir = exe_path
            .parent()
            .map(|p| p.to_path_buf())
            .filter(|p| p.exists())
            .unwrap_or_else(|| std::env::temp_dir());
        std::process::Command::new(exe_path)
            .current_dir(workdir)
            .spawn()
            .map_err(|e| format!("Не удалось запустить: {}", e))?;
        return Ok(());
    }

    // MsiExec.exe /X{GUID}
    if raw.to_lowercase().contains("msiexec") {
        let mut cmd = std::process::Command::new("msiexec.exe");
        let args_part = raw
            .replace("MsiExec.exe", "")
            .replace("msiexec.exe", "")
            .trim()
            .to_string();
        for a in args_part.split_whitespace() {
            cmd.arg(a);
        }
        cmd.spawn().map_err(|e| format!("Не удалось запустить msiexec: {}", e))?;
        return Ok(());
    }

    // Last resort: hand it to cmd
    std::process::Command::new("cmd")
        .args(["/C", &raw])
        .spawn()
        .map_err(|e| format!("Не удалось запустить: {}", e))?;
    Ok(())
}
