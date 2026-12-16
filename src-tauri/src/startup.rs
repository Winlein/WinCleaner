use serde::Serialize;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use winreg::enums::*;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Clone)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: String,
    pub source: String,
    pub enabled: bool,
    pub file_exists: bool,
    /// true when this entry can be switched back on after being disabled
    pub restorable: bool,
    /// file whose icon represents this entry (exe, lnk, ico)
    pub icon_hint: String,
    /// "safe" | "caution" | "system" — how risky it is to switch off
    pub risk: String,
    /// one sentence explaining what this entry is and whether to touch it
    pub advice: String,
}

/// Classifies a startup entry so the list can label it in plain language.
fn classify(
    name: &str,
    command: &str,
    source: &str,
) -> (String, String) {
    let cmd = command.to_lowercase();
    let nm = name.to_lowercase();

    // Anything living in the Windows folder is part of the OS or a driver.
    let in_windows = cmd.contains("\\windows\\system32")
        || cmd.contains("\\windows\\syswow64")
        || cmd.contains("\\windows\\sysnative");

    let system_words = [
        "windows", "microsoft", "defender", "securityhealth", "searchhost",
        "shellexperience", "textinput", "ctfmon", "onedrive", "security",
        "antivirus", "ransomware", "sysmon", "wsc", "audio", "realtek",
        "rtkaud", "rthdcpl", "nvidia", "nvdisplay", "amd", "igfx", "hkcmd",
        "intel", "dell", "hp ", "lenovo", "asus", "msi ",
    ];
    let looks_system = in_windows
        || system_words.iter().any(|w| nm.contains(w) || cmd.contains(w));

    // User-facing apps that are safe to remove from startup.
    let safe_words = [
        "discord", "steam", "telegram", "spotify", "epic", "gog", "battle",
        "uplay", "ubisoft", "origin", "ea desktop", "launcher", "updater",
        "update", "skype", "zoom", "slack", "teams", "obs", "keepass",
        "wallpaper", "lightshot", "sharex", "dropbox", "mega", "yandex",
        "chrome", "firefox", "brave", "opera", "edge",
    ];
    let looks_safe = safe_words.iter().any(|w| nm.contains(w) || cmd.contains(w));

    let is_task = source == "scheduled-task";

    if looks_system && !looks_safe {
        (
            "system".into(),
            if is_task {
                crate::lang::t(
                    "Системная задача Windows: обновления, обслуживание или драйвер. Отключение может сломать обновление или защиту — не рекомендуется.",
                    "Windows system task: updates, maintenance or a driver. Disabling it can break updates or protection — not recommended.",
                )
            } else {
                crate::lang::t(
                    "Системный компонент Windows или драйвер. Лучше не трогать: может перестать работать звук, сеть или защита.",
                    "Windows system component or driver. Best left alone: sound, network or protection may stop working.",
                )
            },
        )
    } else if looks_safe {
        (
            "safe".into(),
            crate::lang::t(
                "Обычная пользовательская программа. Если она не нужна при старте — отключайте, запустить её можно вручную.",
                "Regular user program. If you do not need it at startup, disable it — you can still launch it manually.",
            ),
        )
    } else {
        (
            "caution".into(),
            crate::lang::t(
                "Сторонняя программа. Отключать можно, но сначала убедитесь, что знаете, зачем она нужна.",
                "Third-party program. You can disable it, but make sure you know what it is for first.",
            ),
        )
    }
}

/// Parked registry Run entries, so "off" can be undone.
const BACKUP_KEY: &str = r"Software\WinCleaner\DisabledStartup";

fn extract_exe(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    if let Some(rest) = c.strip_prefix('"') {
        return rest.split('"').next().map(|s| s.to_string());
    }
    if let Some(pos) = c.to_lowercase().find(".exe") {
        return Some(c[..pos + 4].to_string());
    }
    None
}

fn read_run_keys(out: &mut Vec<StartupEntry>) {
    let targets: [(&str, &str); 6] = [
        ("HKCU", r"Software\Microsoft\Windows\CurrentVersion\Run"),
        ("HKCU", r"Software\Microsoft\Windows\CurrentVersion\RunOnce"),
        ("HKLM", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
        ("HKLM", r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce"),
        ("HKLM", r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
        ("HKLM", r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce"),
    ];

    for (hive_name, path) in targets {
        let hive = if hive_name == "HKCU" {
            RegKey::predef(HKEY_CURRENT_USER)
        } else {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        };
        let key = match hive.open_subkey_with_flags(path, KEY_READ) {
            Ok(k) => k,
            Err(_) => continue,
        };
        let runonce = path.ends_with("RunOnce");
        for (name, value) in key.enum_values().filter_map(|v| v.ok()) {
            let cmd = value.to_string();
            if cmd.trim().is_empty() {
                continue;
            }
            let exe = extract_exe(&cmd);
            let hint = exe.clone().unwrap_or_default();
            let source = if runonce {
                "registry-runonce".to_string()
            } else {
                "registry-run".to_string()
            };
            let (risk, advice) = classify(&name, &cmd, &source);
            // Task Manager stores its own on/off switch here
            let approved_off = startup_approved_disabled(hive_name, path, &name);
            out.push(StartupEntry {
                id: format!("{}|{}|{}", hive_name, path, name),
                name,
                command: cmd,
                location: format!("{}\\{}", hive_name, path),
                source,
                enabled: !approved_off.unwrap_or(false),
                file_exists: exe.map(|e| Path::new(&e).exists()).unwrap_or(true),
                restorable: true,
                icon_hint: hint,
                risk,
                advice,
            });
        }
    }
}

#[link(name = "shlwapi")]
extern "system" {
    fn SHLoadIndirectString(
        source: *const u16,
        out_buf: *mut u16,
        out_len: u32,
        reserved: *mut std::ffi::c_void,
    ) -> i32;
}

/// Expands an indirect resource string such as
/// `@%SystemRoot%\system32\audiosrv.dll,-200` into the display name Windows
/// shows in Services.msc. Done natively instead of spawning PowerShell: a
/// machine with 80 services would otherwise launch 80 processes on refresh.
fn resolve_indirect_string(raw: &str) -> Option<String> {
    let wide: Vec<u16> = raw
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut buf = vec![0u16; 512];
    let hr = unsafe {
        SHLoadIndirectString(
            wide.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            std::ptr::null_mut(),
        )
    };
    if hr != 0 {
        return None;
    }
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    if end == 0 {
        return None;
    }
    let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Resolves all indirect service names at once (no external processes).
fn resolve_service_names(raw_names: &[String]) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for raw in raw_names {
        if let Some(name) = resolve_indirect_string(raw) {
            map.insert(raw.trim().to_string(), name);
        }
    }
    map
}

/// Services with start type "Automatic": they launch at boot and are a real
/// part of what runs at startup, but most cleaners never show them.
fn auto_services(out: &mut Vec<StartupEntry>) {
    let base = r"SYSTEM\CurrentControlSet\Services";
    let root = match RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(base, KEY_READ) {
        Ok(k) => k,
        Err(_) => return,
    };

    struct Raw {
        key_name: String,
        display: String,
        image: String,
    }
    let mut raws: Vec<Raw> = Vec::new();

    for sub in root.enum_keys().filter_map(|k| k.ok()) {
        let key = match root.open_subkey_with_flags(&sub, KEY_READ) {
            Ok(k) => k,
            Err(_) => continue,
        };
        // Start: 0 boot, 1 system, 2 automatic, 3 manual, 4 disabled
        let start: u32 = match key.get_value("Start") {
            Ok(v) => v,
            Err(_) => continue,
        };
        if start > 2 {
            continue;
        }
        // Only real services. Type 0x10 is "own process", 0x20 "shared";
        // anything with the low nibble 0x01 is a kernel driver and must not
        // appear here (a `.sys` image is a driver even if Type looks wrong).
        let kind: u32 = key.get_value("Type").unwrap_or(0);
        if kind & 0x0F == 0x01 {
            continue;
        }
        let image: String = key.get_value("ImagePath").unwrap_or_default();
        if image.trim().is_empty() || image.to_lowercase().ends_with(".sys") {
            continue;
        }
        let display: String = key.get_value("DisplayName").unwrap_or_default();
        raws.push(Raw {
            key_name: sub,
            display,
            image,
        });
    }

    // resolve the "@dll,-id" names in one go
    let indirect: Vec<String> = raws
        .iter()
        .filter(|r| r.display.trim().starts_with('@'))
        .map(|r| r.display.trim().to_string())
        .collect();
    let resolved = resolve_service_names(&indirect);

    for r in raws {
        let raw_display = r.display.trim();
        let name = if raw_display.is_empty() {
            r.key_name.clone()
        } else if raw_display.starts_with('@') {
            resolved
                .get(raw_display)
                .cloned()
                .unwrap_or_else(|| r.key_name.clone())
        } else {
            raw_display.to_string()
        };
        // services often live in a shared host, so the exe is just a hint
        let exe = r.image.trim_matches('"').trim().to_string();
        let (mut risk, mut advice) = classify(&name, &exe, "service-auto");
        // Many services are registered as `%SystemRoot%\system32\svchost.exe`,
        // so the path must be expanded before deciding that it is a system one.
        let expanded = expand_env(&exe).to_lowercase();
        if expanded.contains(r"\windows\system32")
            || expanded.contains(r"\windows\syswow64")
            || expanded.contains(r"\windows\systemapps")
        {
            if risk != "safe" {
                risk = "system".into();
                advice = crate::lang::t(
                    "Служба Windows с автоматическим запуском. Отключение меняет работу системы — не рекомендуется без понимания.",
                    "A Windows service that starts automatically. Disabling it changes system behaviour — not recommended without knowing why.",
                );
            }
        }
        out.push(StartupEntry {
            id: format!("service|{}", r.key_name),
            name,
            command: exe,
            location: format!(r"HKLM\{}", base),
            source: "service-auto".into(),
            enabled: true,
            file_exists: true,
            restorable: true,
            icon_hint: String::new(),
            risk,
            advice,
        });
    }
}

/// Expands `%SystemRoot%`-style variables so paths can be compared on disk.
fn expand_env(raw: &str) -> String {
    let mut out = raw.to_string();
    for var in ["SystemRoot", "SYSTEMROOT", "windir", "WINDIR", "ProgramFiles", "ProgramFiles(x86)", "ProgramData"] {
        if let Ok(v) = std::env::var(var) {
            out = out
                .replace(&format!("%{}%", var), &v)
                .replace(&format!("%{}%", var.to_uppercase()), &v);
        }
    }
    out
}

/// Task Manager can disable Run entries without deleting them. The state is
/// kept in StartupApproved as a binary blob: 0x03 in the first byte means
/// "disabled by the user", 0x02/0x06 means enabled.
fn startup_approved_disabled(hive_name: &str, path: &str, name: &str) -> Option<bool> {
    let approved = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
    let sub = if path.ends_with("RunOnce") {
        None
    } else if path.contains("Startup") {
        Some(format!("{}\\StartupFolder", approved))
    } else if path.contains("WOW6432Node") {
        Some(format!("{}\\Run32", approved))
    } else {
        Some(format!("{}\\Run", approved))
    };
    let sub = sub?;
    let hive = if hive_name == "HKCU" {
        RegKey::predef(HKEY_CURRENT_USER)
    } else {
        RegKey::predef(HKEY_LOCAL_MACHINE)
    };
    let key = hive.open_subkey_with_flags(&sub, KEY_READ).ok()?;
    // StartupApproved values are REG_BINARY blobs
    let raw: winreg::RegValue = key.get_raw_value(name).ok()?;
    let first = *raw.bytes.first()?;
    Some(first == 0x03)
}

/// Policy-based autorun slots that most cleaners miss.
fn read_policy_slots(out: &mut Vec<StartupEntry>) {
    let slots: [(&str, &str); 4] = [
        (
            "HKCU",
            r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
        ),
        (
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
        ),
        (
            "HKCU",
            r"Software\Microsoft\Windows\CurrentVersion\Group Policy\Scripts\Startup",
        ),
        (
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Group Policy\Scripts\Startup",
        ),
    ];

    for (hive_name, path) in slots {
        let hive = if hive_name == "HKCU" {
            RegKey::predef(HKEY_CURRENT_USER)
        } else {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        };
        let key = match hive.open_subkey_with_flags(path, KEY_READ) {
            Ok(k) => k,
            Err(_) => continue,
        };
        for (name, value) in key.enum_values().filter_map(|v| v.ok()) {
            let cmd = value.to_string();
            if cmd.trim().is_empty() {
                continue;
            }
            let (risk, advice) = classify(&name, &cmd, "policy");
            out.push(StartupEntry {
                id: format!("{}|{}|{}", hive_name, path, name),
                name,
                command: cmd,
                location: format!("{}\\{}", hive_name, path),
                source: "policy".into(),
                enabled: true,
                file_exists: true,
                restorable: true,
                icon_hint: String::new(),
                risk,
                advice,
            });
        }
    }
}

fn startup_folders(out: &mut Vec<StartupEntry>) {
    let mut dirs: Vec<(PathBuf, &str)> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        dirs.push((
            PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
            "HKCU",
        ));
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        dirs.push((
            PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
            "HKLM",
        ));
    }

    for (dir, hive) in dirs {
        let rd = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let cmd = p.to_string_lossy().to_string();
            let (risk, advice) = classify(&name, &cmd, "startup-folder");
            out.push(StartupEntry {
                id: format!("folder|{}", cmd),
                name,
                command: cmd.clone(),
                location: dir.to_string_lossy().to_string(),
                source: format!("startup-folder-{}", hive),
                enabled: true,
                file_exists: true,
                restorable: true,
                icon_hint: cmd,
                risk,
                advice,
            });
        }
    }
}

/// Logon/boot-triggered scheduled tasks that launch a program.
/// Uses PowerShell + JSON instead of `schtasks` CSV, because schtasks output is
/// localized and its CSV quoting breaks on commands that contain quotes.
fn scheduled_tasks(out: &mut Vec<StartupEntry>) {
    let script = r#"
$ErrorActionPreference='SilentlyContinue'
Get-ScheduledTask | Where-Object {
  $_.Triggers -ne $null -and ($_.Triggers | Where-Object {
     $_.CimClass.CimClassName -match 'LogonTrigger|BootTrigger'
  })
} | ForEach-Object {
  $a = $_.Actions | Select-Object -First 1
  if ($a -and $a.Execute) {
    [pscustomobject]@{
      Name  = $_.TaskName
      Path  = $_.TaskPath
      State = [string]$_.State
      Exec  = [string]$a.Execute
      Args  = [string]$a.Arguments
    }
  }
} | ConvertTo-Json -Compress -Depth 3
"#;

    let res = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(res) = res else { return };
    let text = String::from_utf8_lossy(&res.stdout).to_string();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }

    let parsed: serde_json::Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => return,
    };

    // ConvertTo-Json emits a bare object when only one item matches.
    let items: Vec<&serde_json::Value> = match &parsed {
        serde_json::Value::Array(a) => a.iter().collect(),
        other => vec![other],
    };

    for item in items {
        let name = item.get("Name").and_then(|v| v.as_str()).unwrap_or("");
        let path = item.get("Path").and_then(|v| v.as_str()).unwrap_or("\\");
        let state = item.get("State").and_then(|v| v.as_str()).unwrap_or("");
        let exec = item.get("Exec").and_then(|v| v.as_str()).unwrap_or("");
        let args = item.get("Args").and_then(|v| v.as_str()).unwrap_or("");

        if name.is_empty() || exec.is_empty() {
            continue;
        }

        let low = expand_env(exec).to_lowercase();
        // System tasks are shown too — labelled as system — so the list is
        // complete. The user decides, with a clear warning.
        // A task stored under \Microsoft\Windows\ belongs to the OS even when
        // it launches cmd.exe or a third-party helper.
        let is_os = low.contains(r"\windows\system32")
            || low.contains(r"\windows\syswow64")
            || path.to_lowercase().starts_with(r"\microsoft\windows");

        let cmd = if args.is_empty() {
            exec.to_string()
        } else {
            format!("{} {}", exec, args)
        };

        let (mut risk, mut advice) = classify(name, &cmd, "scheduled-task");
        if is_os && risk != "safe" {
            risk = "system".into();
            advice = crate::lang::t(
                "Задача из состава Windows. Обычно нужна для обновлений, обслуживания диска или защитника — отключение не рекомендуется.",
                "A built-in Windows task. Usually needed for updates, disk maintenance or Defender — disabling it is not recommended.",
            );
        }

        out.push(StartupEntry {
            id: format!("task|{}{}", path, name),
            name: name.to_string(),
            command: cmd,
            location: "Планировщик заданий".into(),
            source: "scheduled-task".into(),
            enabled: !state.eq_ignore_ascii_case("Disabled"),
            file_exists: true,
            restorable: true,
            icon_hint: exec.to_string(),
            risk,
            advice,
        });
    }
}

pub fn list() -> Vec<StartupEntry> {
    let mut out = Vec::new();
    read_run_keys(&mut out);
    read_policy_slots(&mut out);
    startup_folders(&mut out);
    scheduled_tasks(&mut out);
    auto_services(&mut out);

    // entries the user switched off, shown greyed out so they can come back
    if let Ok(backup) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(BACKUP_KEY, KEY_READ)
    {
        for (name, value) in backup.enum_values().filter_map(|v| v.ok()) {
            let raw = value.to_string();

            // services are parked as "service|<original start>|<service name>"
            if let Some(rest) = name.strip_prefix("svc:") {
                let service = rest.to_string();
                out.push(StartupEntry {
                    id: format!("disabled|svc||{}", service),
                    name: service.clone(),
                    command: format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{}", service),
                    location: format!(r"HKLM\{}", BACKUP_KEY),
                    source: "disabled".into(),
                    enabled: false,
                    file_exists: true,
                    restorable: true,
                    icon_hint: String::new(),
                    risk: "caution".into(),
                    advice: crate::lang::t(
                        "Служба была отключена этой программой. Кнопка «Включить» вернёт её исходный тип запуска.",
                        "This service was disabled by this app. “Enable” restores its original start type.",
                    ),
                });
                let _ = raw;
                continue;
            }

            // New format: the key is `run:{hive}|{path}|{name}` so identical
            // value names in different keys cannot overwrite each other.
            // Legacy format: key is the plain value name.
            let (hive, path, value_name) = if let Some(rest) = name.strip_prefix("run:") {
                let mut k = rest.splitn(3, '|');
                let hive = k.next().unwrap_or("HKCU").to_string();
                let path = k.next().unwrap_or("").to_string();
                let value_name = k.next().unwrap_or("").to_string();
                (hive, path, value_name)
            } else {
                let mut it = raw.splitn(3, '|');
                let hive = it.next().unwrap_or("HKCU").to_string();
                let path = it.next().unwrap_or("").to_string();
                (hive, path, name.clone())
            };

            let mut v = raw.splitn(3, '|');
            let _ = v.next();
            let _ = v.next();
            let cmd = v.next().unwrap_or("").to_string();
            if path.is_empty() || value_name.is_empty() {
                continue;
            }
            let hint = extract_exe(&cmd).unwrap_or_default();
            let (risk, advice) = classify(&value_name, &cmd, "disabled");
            out.push(StartupEntry {
                id: format!("disabled|{}|{}|{}", hive, path, value_name),
                name: value_name,
                command: cmd,
                location: format!("{}\\{}", hive, path),
                source: "disabled".into(),
                enabled: false,
                file_exists: true,
                restorable: true,
                icon_hint: hint,
                risk,
                advice,
            });
        }
    }

    out.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

fn disable_registry(hive: &str, path: &str, name: &str) -> Result<(), String> {
    let hk = match hive {
        "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        _ => return Err("Неизвестная ветка реестра".into()),
    };
    let key = hk
        .open_subkey_with_flags(path, KEY_SET_VALUE | KEY_READ)
        .map_err(|e| {
            format!(
                "Нет доступа. Запустите программу от имени администратора ({})",
                e
            )
        })?;

    let value: String = key
        .get_value(name)
        .map_err(|e| format!("Не удалось прочитать запись: {}", e))?;

    // Park the command so it can be restored later. The key must be composite:
    // the same value name (e.g. "Updater") is often registered in both HKCU and
    // HKLM, and a plain-name key would overwrite the other entry's command.
    let (backup, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(BACKUP_KEY)
        .map_err(|e| format!("Не удалось сохранить копию: {}", e))?;
    let _ = backup.set_value(
        format!("run:{}|{}|{}", hive, path, name),
        &format!("{}|{}|{}", hive, path, value),
    );

    key.delete_value(name)
        .map_err(|e| format!("Не удалось отключить: {}", e))
}

fn startup_quarantine() -> Option<PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    let dir = PathBuf::from(base).join("WinCleaner").join("startup-quarantine");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// The quarantined file name alone cannot say where it came from: two startup
/// folders may both hold `startup.lnk`. A small tab-separated manifest maps
/// every parked file back to its original path.
fn quarantine_manifest(dir: &Path) -> PathBuf {
    dir.join("manifest.tsv")
}

fn read_manifest(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(text) = std::fs::read_to_string(quarantine_manifest(dir)) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| {
            let (file, orig) = l.split_once('\t')?;
            Some((file.to_string(), PathBuf::from(orig)))
        })
        .collect()
}

fn write_manifest(dir: &Path, rows: &[(String, PathBuf)]) {
    let mut text = String::new();
    for (file, orig) in rows {
        text.push_str(file);
        text.push('\t');
        text.push_str(&orig.to_string_lossy());
        text.push('\n');
    }
    let _ = std::fs::write(quarantine_manifest(dir), text);
}

pub fn disable(id: &str) -> Result<(), String> {
    let parts: Vec<&str> = id.split('|').collect();
    match parts.as_slice() {
        ["folder", path] => {
            let p = PathBuf::from(path);
            if !p.exists() {
                return Err("Файл уже удалён".into());
            }
            // moved, not deleted: the entry can be switched back on
            let dir = startup_quarantine().ok_or("Не удалось открыть карантин")?;
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "startup.lnk".to_string());
            let target = dir.join(format!("{}__{}", std::process::id(), name));
            let moved = std::fs::rename(&p, &target)
                .or_else(|_| std::fs::copy(&p, &target).map(|_| ()).and_then(|_| std::fs::remove_file(&p)))
                .map_err(|e| format!("Не удалось переместить: {}", e));
            if moved.is_ok() {
                if let Some(file) = target.file_name().map(|n| n.to_string_lossy().to_string()) {
                    let mut rows = read_manifest(&dir);
                    rows.push((file, p.clone()));
                    write_manifest(&dir, &rows);
                }
            }
            moved
        }
        ["task", name] => set_task_state(name, false),
        ["service", name] => set_service_start(name, false),
        [hive, path, name] => disable_registry(hive, path, name),
        _ => Err("Некорректный идентификатор".into()),
    }
}

/// Puts a quarantined startup-folder file back where it came from.
fn restore_quarantined(original: &str) -> Result<(), String> {
    let dir = startup_quarantine().ok_or("Не удалось открыть карантин")?;
    let wanted = PathBuf::from(original);
    let rows = read_manifest(&dir);
    let Some((file, _)) = rows
        .iter()
        .find(|(_, orig)| orig == &wanted)
        .map(|(f, o)| (f.clone(), o.clone()))
    else {
        return Err("Файл не найден в карантине".into());
    };
    let src = dir.join(&file);
    if !src.exists() {
        return Err("Файл не найден в карантине".into());
    }
    if let Some(parent) = wanted.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::rename(&src, &wanted)
        .or_else(|_| std::fs::copy(&src, &wanted).map(|_| ()).and_then(|_| std::fs::remove_file(&src)))
        .map_err(|e| format!("Не удалось вернуть файл: {}", e))?;
    let left: Vec<(String, PathBuf)> = rows.into_iter().filter(|(f, _)| f != &file).collect();
    write_manifest(&dir, &left);
    Ok(())
}

pub fn restore(id: &str) -> Result<(), String> {
    let parts: Vec<&str> = id.split('|').collect();
    match parts.as_slice() {
        ["task", name] => set_task_state(name, true),
        ["folder", path] => restore_quarantined(path),
        ["disabled", hive, path, name] if *hive == "svc" => {
            // the parked value is "<orig start>|<service name>"
            let backup = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey_with_flags(BACKUP_KEY, KEY_READ | KEY_WRITE)
                .map_err(|_| "Сохранённая копия не найдена".to_string())?;
            let raw: String = backup
                .get_value(format!("svc:{}", name))
                .map_err(|_| "Сохранённая копия не найдена".to_string())?;
            let orig: u32 = raw
                .split('|')
                .nth(1)
                .and_then(|v| v.parse().ok())
                .unwrap_or(2);
            let svc_path = format!(r"SYSTEM\CurrentControlSet\Services\{}", name);
            let key = RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey_with_flags(&svc_path, KEY_SET_VALUE)
                .map_err(|e| format!("Нет доступа: {}", e))?;
            key.set_value("Start", &orig)
                .map_err(|e| format!("Не удалось вернуть службу: {}", e))?;
            let _ = backup.delete_value(format!("svc:{}", name));
            let _ = path;
            Ok(())
        }
        ["service", name] => set_service_start(name, true),
        ["disabled", hive, path, name] => {
            let backup = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey_with_flags(BACKUP_KEY, KEY_READ | KEY_WRITE)
                .map_err(|_| "Сохранённая копия не найдена".to_string())?;
            // New composite key first, legacy plain-name key as fallback for
            // entries parked by an older build.
            let composite = format!("run:{}|{}|{}", hive, path, name);
            let raw: String = backup
                .get_value(&composite)
                .or_else(|_| backup.get_value(*name))
                .map_err(|_| "Сохранённая копия не найдена".to_string())?;
            let cmd = raw.splitn(3, '|').nth(2).unwrap_or("").to_string();
            if cmd.is_empty() {
                return Err("В сохранённой копии нет команды".into());
            }

            let hk = match *hive {
                "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
                "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
                _ => return Err("Неизвестная ветка реестра".into()),
            };
            let key = hk
                .open_subkey_with_flags(*path, KEY_SET_VALUE)
                .map_err(|e| format!("Нет доступа: {}", e))?;
            key.set_value(*name, &cmd)
                .map_err(|e| format!("Не удалось вернуть запись: {}", e))?;
            let _ = backup.delete_value(&composite);
            let _ = backup.delete_value(*name);
            Ok(())
        }
        _ => Err("Эта запись не поддерживает восстановление".into()),
    }
}

/// Switches a service between "Automatic" (2) and "Disabled" (4).
/// The previous start type is parked so the change can be undone.
fn set_service_start(service: &str, enable: bool) -> Result<(), String> {
    let path = format!(r"SYSTEM\CurrentControlSet\Services\{}", service);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey_with_flags(&path, KEY_READ | KEY_SET_VALUE)
        .map_err(|_| "Нет доступа к службе. Запустите программу от имени администратора".to_string())?;

    let current: u32 = key.get_value("Start").unwrap_or(2);

    // A kernel driver (`Type` has bit 0x1 set, e.g. disk.sys) must never be
    // switched off: `Start=4` on a boot driver makes Windows unbootable. The
    // live list already filters drivers, but this command takes an id from the
    // webview and must not trust it.
    let kind: u32 = key.get_value("Type").unwrap_or(0x10);
    if kind & 0x1 == 0x1 {
        return Err(
            "Это драйвер устройства, а не служба. Отключение сделает систему незагружаемой — отказано."
                .into(),
        );
    }

    let (target, new_value) = if enable { (None, 2u32) } else { (Some(current), 4u32) };

    // remember the original value so "Enable" can restore it exactly
    if let Some(orig) = target {
        let (backup, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(BACKUP_KEY)
            .map_err(|e| format!("Не удалось сохранить копию: {}", e))?;
        let _ = backup.set_value(
            format!("svc:{}", service),
            &format!("service|{}|{}", orig, service),
        );
    }

    key.set_value("Start", &new_value)
        .map_err(|e| format!("Не удалось изменить службу: {}", e))?;

    // stop a running service right away; it will not start next boot
    if !enable {
        let _ = std::process::Command::new("sc.exe")
            .args(["stop", service])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    Ok(())
}

fn set_task_state(task: &str, enable: bool) -> Result<(), String> {
    let flag = if enable { "/ENABLE" } else { "/DISABLE" };
    let out = std::process::Command::new("schtasks")
        .args(["/Change", "/TN", task, flag])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Не удалось запустить schtasks: {}", e))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if err.is_empty() {
        Err("Не удалось изменить задачу. Возможно, нужны права администратора".into())
    } else {
        Err(err)
    }
}

pub fn open_location(id: &str) {
    let parts: Vec<&str> = id.split('|').collect();
    match parts.as_slice() {
        ["folder", path] => {
            if let Some(parent) = PathBuf::from(path).parent() {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(parent)
                    .spawn();
            }
        }
        // registry entries: jump to the key in regedit
        [_, hive, path, _] => {
            let full = format!("{}\\{}", hive, path);
            let _ = std::process::Command::new("regedit.exe")
                .args(["/lastkey", &full])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        _ => {}
    }
}
