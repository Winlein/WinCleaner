use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use winreg::enums::*;
use winreg::RegKey;

/// Broad container folders. The rule applies to the folder itself and to
/// anything that *contains* a protected path, but not to what lives inside —
/// otherwise Temp and browser caches would become untouchable.
fn broad_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for var in ["LOCALAPPDATA", "APPDATA", "USERPROFILE", "ProgramData"] {
        if let Ok(p) = std::env::var(var) {
            out.push(PathBuf::from(p));
        }
    }
    if let Ok(w) = std::env::var("SystemRoot") {
        out.push(PathBuf::from(&w));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(p) = std::env::var(var) {
            out.push(PathBuf::from(p));
        }
    }
    out
}

/// App folders whose *contents* are also off limits (except cache subdirs).
fn strict_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut push_env = |var: &str, rest: &str| {
        if let Ok(base) = std::env::var(var) {
            out.push(PathBuf::from(base).join(rest));
        }
    };

    // --- CRITICAL: removing these uninstalls or breaks applications ---
    push_env("LOCALAPPDATA", "Programs");
    push_env("LOCALAPPDATA", "Packages");
    push_env("LOCALAPPDATA", "SquirrelTemp");
    push_env("APPDATA", "discord");
    push_env("USERPROFILE", ".cache\\opencode");
    push_env("ProgramFiles", "Riot Vanguard");
    push_env("ProgramFiles", "MantaRay");
    if let Ok(w) = std::env::var("SystemRoot") {
        out.push(PathBuf::from(&w).join("System32"));
        out.push(PathBuf::from(&w).join("WinSxS"));
    }

    // User exceptions are handled separately in `is_protected`: they must be
    // absolute, not subject to the cache-named exception below.

    // The user's own folders in their native variables (any drive layout)
    if let Ok(docs) = std::env::var("USERPROFILE") {
        let home = PathBuf::from(&docs);
        for sub in ["Documents", "Desktop", "Downloads", "Pictures", "Videos", "Music"] {
            out.push(home.join(sub));
        }
        out.push(home.join(".ssh"));
        out.push(home.join(".gnupg"));
    }

    out.retain(|p| !p.as_os_str().is_empty());
    out
}

/// Normalises a path for comparison against the protected roots.
///
/// Resolving `.`/`..` here is a safety measure, not cosmetics: without it a
/// path like `%TEMP%\..\..\Documents` compares as a literal string, matches no
/// root, and would pass `is_protected` while the OS still resolves it to the
/// real folder. The `\\?\` verbatim prefix is stripped for the same reason.
fn norm(p: &Path) -> String {
    let raw = p.to_string_lossy().replace('/', "\\");
    let raw = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let mut parts: Vec<String> = Vec::new();
    for part in raw.split('\\') {
        match part {
            "" | "." => continue,
            ".." => {
                // never step above the volume root, e.g. `C:\..`
                if parts.len() > 1 {
                    parts.pop();
                }
                continue;
            }
            other => parts.push(other.to_lowercase()),
        }
    }
    parts.join("\\")
}

/// User-defined exceptions from `%LOCALAPPDATA%\WinCleaner\exceptions.txt`.
/// One path per line, `#` starts a comment, `%VAR%` is expanded.
/// This is what makes the app adapt to a PC the developer never saw.
pub fn user_exceptions() -> Vec<PathBuf> {
    let Ok(base) = std::env::var("LOCALAPPDATA") else {
        return Vec::new();
    };
    let file = PathBuf::from(base).join("WinCleaner").join("exceptions.txt");
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if let Some(path) = expand_env(line) {
            out.push(path);
        }
    }
    out
}

/// One entry of the exceptions file, as the settings screen shows it.
#[derive(serde::Serialize, Clone)]
pub struct ExceptionEntry {
    /// The raw line, so editing keeps variables like `%USERPROFILE%` intact.
    pub raw: String,
    /// The same line with variables expanded, for display.
    pub resolved: String,
    pub exists: bool,
    pub is_dir: bool,
}

fn exceptions_file() -> Option<PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    Some(PathBuf::from(base).join("WinCleaner").join("exceptions.txt"))
}

fn read_exceptions_raw() -> Vec<String> {
    let Some(file) = exceptions_file() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Vec::new();
    };
    text.lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("//"))
        .collect()
}

/// The exceptions with their state on disk, so the UI can flag a stale path.
pub fn exceptions() -> Vec<ExceptionEntry> {
    read_exceptions_raw()
        .into_iter()
        .map(|raw| {
            let resolved = expand_env(&raw);
            let (exists, is_dir) = match resolved.as_ref() {
                Some(p) => match std::fs::metadata(p) {
                    Ok(m) => (true, m.is_dir()),
                    Err(_) => (false, false),
                },
                None => (false, false),
            };
            ExceptionEntry {
                resolved: resolved
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default(),
                exists,
                is_dir,
                raw,
            }
        })
        .collect()
}

/// Adds a path to the file, refusing duplicates and unknown variables.
pub fn add_exception(raw: &str) -> Result<(), String> {
    let line = raw.trim().trim_end_matches('\\').to_string();
    if line.is_empty() {
        return Err("Пустой путь".into());
    }
    // A typo in `%VAR%` would silently protect nothing, so it is rejected here.
    if expand_env(&line).is_none() {
        return Err("Неизвестная переменная в пути".into());
    }

    let file = exceptions_file().ok_or("Не удалось открыть папку настроек")?;
    ensure_exceptions_template();
    let existing = read_exceptions_raw();
    if existing.iter().any(|e| e.eq_ignore_ascii_case(&line)) {
        return Err("Этот путь уже в списке".into());
    }

    // Append without disturbing the comments already in the file.
    let mut text = std::fs::read_to_string(&file).unwrap_or_default();
    if !text.ends_with('\n') && !text.is_empty() {
        text.push('\n');
    }
    text.push_str(&line);
    text.push('\n');
    std::fs::write(&file, text).map_err(|e| format!("Не удалось записать: {}", e))
}

/// Removes a path, leaving comments and other entries untouched.
pub fn remove_exception(raw: &str) -> Result<(), String> {
    let file = exceptions_file().ok_or("Не удалось открыть папку настроек")?;
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Err("Файл исключений не найден".into());
    };
    let wanted = raw.trim();
    let mut kept: Vec<&str> = Vec::new();
    let mut removed = false;
    for line in text.lines() {
        if !removed && line.trim().eq_ignore_ascii_case(wanted) {
            removed = true;
            continue;
        }
        kept.push(line);
    }
    if !removed {
        return Err("Такого пути в списке нет".into());
    }
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    std::fs::write(&file, out).map_err(|e| format!("Не удалось записать: {}", e))
}

/// Opens the exceptions file in Notepad, for bulk editing.
pub fn edit_exceptions_file() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    ensure_exceptions_template();
    let file = exceptions_file().ok_or("Не удалось открыть папку настроек")?;
    std::process::Command::new("notepad.exe")
        .arg(&file)
        .creation_flags(0x0800_0000)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Не удалось открыть редактор: {}", e))
}

/// Expands `%VAR%` segments; returns None when a variable is unknown.
fn expand_env(raw: &str) -> Option<PathBuf> {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('%')?;
        let name = &after[..end];
        match std::env::var(name) {
            Ok(v) => out.push_str(&v),
            Err(_) => return None,
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

/// Creates a commented template so the user knows the file exists.
pub fn ensure_exceptions_template() {
    let Ok(base) = std::env::var("LOCALAPPDATA") else {
        return;
    };
    let dir = PathBuf::from(base).join("WinCleaner");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let file = dir.join("exceptions.txt");
    if file.exists() {
        return;
    }
    let text = "\
# WinCleaner — список исключений
# Пути из этого файла НИКОГДА не предлагаются к удалению.
# Одна строка = один путь. Поддерживаются переменные %USERPROFILE% и т.п.
# Строки, начинающиеся с #, игнорируются.
#
# Примеры:
# %USERPROFILE%\\Documents
# D:\\Мои проекты
# %APPDATA%\\SomeApp
";
    let _ = std::fs::write(file, text);
}

/// Install locations of every registered program. Rule 1 of the list:
/// a folder with an Uninstall entry must never be touched.
///
/// The cache has a short TTL rather than a process lifetime: a program
/// installed *after* the first scan would otherwise be unprotected until the
/// app is restarted, which is exactly when a cleanup is most tempting.
fn installer_locations() -> Vec<String> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    static CACHE: OnceLock<Mutex<(Instant, Vec<String>)>> = OnceLock::new();
    let cell = CACHE.get_or_init(|| Mutex::new((Instant::now() - Duration::from_secs(3600), Vec::new())));

    let mut guard = match cell.lock() {
        Ok(g) => g,
        // A poisoned lock still holds a usable list; rebuild rather than panic.
        Err(p) => p.into_inner(),
    };
    if guard.0.elapsed() < Duration::from_secs(60) {
        return guard.1.clone();
    }
    let fresh = compute_installer_locations();
    *guard = (Instant::now(), fresh.clone());
    fresh
}

fn compute_installer_locations() -> Vec<String> {
    const BASES: [&str; 2] = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ];
    let mut out: Vec<String> = Vec::new();

    for hive in [
        RegKey::predef(HKEY_LOCAL_MACHINE),
        RegKey::predef(HKEY_CURRENT_USER),
    ] {
        for base in BASES {
            let Ok(root) = hive.open_subkey_with_flags(base, KEY_READ) else {
                continue;
            };
            for sub in root.enum_keys().filter_map(|k| k.ok()) {
                let Ok(key) = root.open_subkey_with_flags(&sub, KEY_READ) else {
                    continue;
                };
                let Ok(raw) = key.get_value::<String, _>("InstallLocation") else {
                    continue;
                };
                let cleaned = raw.trim().trim_matches('"').trim();
                if cleaned.len() > 3 {
                    let n = norm(Path::new(cleaned));
                    if !n.is_empty() && n != "c:" {
                        out.push(n);
                    }
                }
            }
        }
    }
    out
}

/// Folder names that are never junk, wherever they live on disk.
/// Only generic Windows/Steam names belong here — machine-specific paths
/// go into `exceptions.txt`.
const PROTECTED_NAMES: [&str; 7] = [
    "steamapps",
    "steam",
    "userdata",
    "currentversion",
    "windows",
    "winsxs",
    "system32",
];

/// Is this path protected, or an ancestor/descendant of a protected path?
/// Deleting a protected folder itself is refused, but its cache subfolders
/// (e.g. `Discord\Cache`) are still allowed.
pub fn is_protected(path: &Path) -> bool {
    let target = norm(path);
    if target.is_empty() || target.len() <= 3 {
        return true; // drive root
    }

    let base_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_cache = is_cache_name(&base_name);

    // Names that are never junk regardless of location
    if PROTECTED_NAMES.contains(&base_name.as_str()) && !is_cache {
        return true;
    }

    // A path the user added to the settings screen is protected with
    // everything inside it. It deliberately bypasses the cache-name exception:
    // excluding `D:\MyProjects` must also cover `D:\MyProjects\Cache`, which
    // is a project folder that merely looks like a cache.
    for exc in user_exceptions() {
        let e = norm(&exc);
        if e.is_empty() {
            continue;
        }
        if target == e || target.starts_with(&format!("{}\\", e)) {
            return true;
        }
    }

    for prot in broad_roots() {
        let p = norm(&prot);
        if p.is_empty() {
            continue;
        }
        // the container itself, or a folder that contains it
        if target == p || p.starts_with(&format!("{}\\", target)) {
            return true;
        }
    }

    for prot in strict_roots() {
        let p = norm(&prot);
        if p.is_empty() {
            continue;
        }
        if target == p || p.starts_with(&format!("{}\\", target)) {
            return true;
        }
        // inside a protected app folder: only cache directories get through
        if target.starts_with(&format!("{}\\", p)) && !is_cache {
            return true;
        }
    }

    for loc in installer_locations() {
        if &target == &loc || loc.starts_with(&format!("{}\\", target)) {
            return true;
        }
        if target.starts_with(&format!("{}\\", loc)) && !is_cache {
            return true;
        }
    }

    // Steam libraries keep game data in nested folders
    if target.contains("\\steamapps\\") {
        return true;
    }

    false
}

/// Cache folder names that may be deleted wholesale even inside app folders.
const CACHE_NAMES: [&str; 16] = [
    "cache",
    "cache2",
    "code cache",
    "gpucache",
    "shadercache",
    "dawncache",
    "dawnwebgpucache",
    "dawn_graphitecache",
    "grshadercache",
    "service worker",
    "cachestorage",
    "dxcache",
    "scriptcache",
    "appcache",
    "htmlcache",
    "depotcache",
];

pub fn is_cache_name(name: &str) -> bool {
    let n = name.to_lowercase();
    CACHE_NAMES.contains(&n.as_str()) || n.starts_with("cache")
}

/// Rule 5: never delete a whole folder that contains executables or
/// libraries, unless it is a recognised cache directory.
pub fn looks_like_program(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if is_cache_name(&name) {
        return false;
    }

    let mut seen = 0usize;
    for entry in walkdir::WalkDir::new(path)
        .max_depth(2)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let ext = entry
            .path()
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if matches!(ext.as_str(), "exe" | "dll" | "scr" | "cpl" | "sys") {
            return true;
        }
        seen += 1;
        if seen > 400 {
            break;
        }
    }
    false
}

/// Rule 4: do not delete what a running program is holding open.
/// Uses CreateFileW with no sharing, which fails when the file is in use.
pub fn is_locked(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            sec: *mut std::ffi::c_void,
            disposition: u32,
            flags: u32,
            template: *mut std::ffi::c_void,
        ) -> *mut std::ffi::c_void;
        fn CloseHandle(h: *mut std::ffi::c_void) -> i32;
    }

    const GENERIC_READ: u32 = 0x8000_0000;
    const OPEN_EXISTING: u32 = 3;
    const INVALID: isize = -1;

    let check = |p: &Path| -> bool {
        let wide: Vec<u16> = p
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let h = CreateFileW(
                wide.as_ptr(),
                GENERIC_READ,
                0, // no sharing: fails when another process has the file open
                std::ptr::null_mut(),
                OPEN_EXISTING,
                0x0200_0000, // FILE_FLAG_BACKUP_SEMANTICS, allows directories
                std::ptr::null_mut(),
            );
            if h as isize == INVALID {
                let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                // 32 = sharing violation, 5 = access denied (system file)
                matches!(err, 32 | 33)
            } else {
                CloseHandle(h);
                false
            }
        }
    };

    if check(path) {
        return true;
    }

    // For folders, sample the files inside
    let mut visited = 0usize;
    for entry in walkdir::WalkDir::new(path)
        .max_depth(3)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        if check(entry.path()) {
            return true;
        }
        visited += 1;
        if visited >= 60 {
            break;
        }
    }
    false
}

/// Seconds since the newest change inside a path (0 when unknown).
pub fn age_seconds(path: &Path) -> u64 {
    let mut newest: u64 = 0;
    let now = std::time::SystemTime::now();

    let modified = |p: &Path| -> Option<u64> {
        let md = std::fs::metadata(p).ok()?;
        let t = md.modified().ok()?;
        now.duration_since(t).ok().map(|d| d.as_secs())
    };

    if let Some(age) = modified(path) {
        // for a directory this reflects the last write to its contents
        newest = age;
    }

    if path.is_dir() {
        // A folder's own mtime is bumped when entries are *created or removed*,
        // not when a file inside is written. Program temp trees nest deeper than
        // that (session\scratch\child\...), so the walk has to go far enough to
        // see a file that is being written right now — otherwise a live temp
        // folder looks stale and gets offered for deletion.
        for entry in walkdir::WalkDir::new(path)
            .max_depth(6)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
            .take(4000)
        {
            if let Some(age) = modified(entry.path()) {
                if age < newest || newest == 0 {
                    newest = age;
                }
            }
        }
    }

    newest
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// `..` must be resolved before comparing: otherwise a path like
    /// `%TEMP%\..\..\..\Documents` looks unrelated to `%USERPROFILE%\Documents`
    /// while the OS still opens the real folder.
    #[test]
    fn parent_dir_cannot_escape_into_documents() {
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| r"C:\Users\test".into());
        for sub in ["Desktop", "Documents", "Downloads"] {
            let sneaky = format!(r"{}\AppData\Local\Temp\..\..\..\{}", home, sub);
            assert!(is_protected(Path::new(&sneaky)), "{} must be protected", sneaky);
        }
    }

    /// A verbatim (`\\?\`) prefix reaches the same folder through a different
    /// string, so it must not slip past the comparison either.
    #[test]
    fn verbatim_prefix_is_normalised() {
        let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let sneaky = format!(r"\\?\{}\System32", win);
        assert!(is_protected(Path::new(&sneaky)));
    }

    #[test]
    fn windows_folders_are_protected() {
        let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        assert!(is_protected(&Path::new(&win).join("System32")));
        assert!(is_protected(&Path::new(&win).join("WinSxS")));
    }

    #[test]
    fn drive_root_is_protected() {
        assert!(is_protected(Path::new(r"C:\")));
    }

    #[test]
    fn normal_cache_folders_are_not_protected() {
        let tmp = std::env::temp_dir().join("wincleaner_unit_test_cache");
        assert!(!is_protected(&tmp), "a temp cache folder must stay deletable");
    }

    #[test]
    fn steam_library_is_protected() {
        assert!(is_protected(Path::new(
            r"D:\SteamLibrary\steamapps\common\Some Game"
        )));
    }
}
