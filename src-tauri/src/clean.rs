use crate::sizes::path_size;
use serde::Serialize;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone)]
pub struct JunkItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub kind: String,
    pub admin: bool,
    /// true when the item should not be selected by default: system folders
    /// or very large caches that the user should look at explicitly
    pub risky: bool,
    /// a running program holds this file open, so a retry is needed
    pub locked: bool,
    /// "C:" / "D:" … so the UI can filter by disk
    pub drive: String,
    /// plain-language explanation of what this folder actually is
    pub desc: String,
}

#[derive(Serialize, Clone)]
pub struct JunkGroup {
    pub id: String,
    pub name: String,
    pub hint: String,
    pub items: Vec<JunkItem>,
    pub total: u64,
    pub risky: bool,
}

#[derive(Serialize, Clone)]
pub struct CleanResult {
    pub freed: u64,
    pub removed: usize,
    pub failed: Vec<String>,
    pub requeued: usize,
    /// Paths refused by the safety checks (protection, `..`, NUL) — different
    /// from "locked by a program", and the UI needs to say so.
    pub refused: usize,
    /// Paths skipped because the volume has no Recycle Bin while the user asked
    /// for a reversible delete. Separate from `refused`: the fix is different
    /// (untick "to Recycle Bin" or pick another disk), so the message differs.
    pub no_bin: usize,
    /// Folders where some files were removed and some stayed because a running
    /// program holds them. Without this the UI said "removed" while the folder
    /// was still there after the rescan, which looked like nothing happened.
    pub partial: usize,
}

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|s| !s.is_empty())
}

#[link(name = "kernel32")]
extern "system" {
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetLogicalDrives() -> u32;
}

const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOVABLE: u32 = 2;

/// Letters of local disks (fixed + removable), used by the drive picker.
pub fn fixed_drives() -> Vec<String> {
    let mut out = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root: Vec<u16> = format!("{}:\\", letter)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        if kind == DRIVE_FIXED || kind == DRIVE_REMOVABLE {
            out.push(format!("{}:", letter));
        }
    }
    out
}

fn is_admin_path(path: &Path) -> bool {
    // Use the real system drive: Windows is not always on `C:`, and a literal
    // "c:\\windows" prefix would silently stop flagging admin-only folders.
    let sys_root = std::env::var("SystemRoot")
        .unwrap_or_else(|_| r"C:\Windows".into())
        .to_lowercase();
    let program_data = std::env::var("ProgramData")
        .unwrap_or_else(|_| r"C:\ProgramData".into())
        .to_lowercase();
    let s = path.to_string_lossy().to_lowercase();
    s.starts_with(&sys_root) || s.starts_with(&program_data)
}

struct Collector {
    seq: usize,
    groups: Vec<JunkGroup>,
}

/// Steam install path from the registry, so any drive layout works.
fn steam_roots() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();

    let try_hive = |hive: winreg::RegKey, out: &mut Vec<PathBuf>| {
        for key in [
            r"SOFTWARE\Valve\Steam",
            r"SOFTWARE\WOW6432Node\Valve\Steam",
        ] {
            if let Ok(k) = hive.open_subkey_with_flags(key, winreg::enums::KEY_READ) {
                for name in ["InstallPath", "SteamPath"] {
                    if let Ok(p) = k.get_value::<String, _>(name) {
                        let pb = PathBuf::from(p);
                        if pb.exists() && !out.contains(&pb) {
                            out.push(pb);
                        }
                    }
                }
            }
        }
    };

    try_hive(winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER), &mut out);
    try_hive(winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE), &mut out);

    // Fall back to the usual Program Files locations of the current machine
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(base) = std::env::var(var) {
            let p = PathBuf::from(base).join("Steam");
            if p.exists() && !out.contains(&p) {
                out.push(p);
            }
        }
    }

    out.retain(|p| p.join("steam.exe").exists() || p.join("steamapps").exists());
    out
}

impl Collector {
    fn new() -> Self {
        Self {
            seq: 0,
            groups: Vec::new(),
        }
    }

    /// Registers a group. Its title and hint are stored per language at the
    /// end of the scan, so switching language updates the list.
    fn group(&mut self, id: &str, name: &str, hint: &str) -> usize {
        if let Some(pos) = self.groups.iter().position(|g| g.id == id) {
            return pos;
        }
        self.groups.push(JunkGroup {
            id: id.to_string(),
            name: name.to_string(),
            hint: hint.to_string(),
            items: Vec::new(),
            total: 0,
            risky: false,
        });
        self.groups.len() - 1
    }

    /// Items worth a second look before deleting: system folders and big caches.
    fn is_risky(name: &str, path: &Path, size: u64) -> bool {
        if is_admin_path(path) {
            return true;
        }
        let lower = name.to_lowercase();
        // app/tool caches that may hold project data, e.g. %TEMP%\Adobe
        if lower.contains("adobe")
            || lower.contains("dump")
            || lower.contains("cbs")
            || lower.contains("softwaredistribution")
            || lower.contains("delivery optimization")
            // deleting icon/thumbs without restarting explorer leaves white icons
            || lower.contains("iconcache")
            || lower.contains("thumbcache")
        {
            return true;
        }
        // anything above 1 GB deserves an explicit confirmation
        size > 1024 * 1024 * 1024
    }

    /// Adds every existing path; `label` overrides the display name.
    fn add(&mut self, group: usize, name: &str, path: PathBuf) {
        self.add_explained(group, name, path, "")
    }

    /// Same as `add`, but stores a human explanation of what the folder is.
    fn add_explained(&mut self, group: usize, name: &str, path: PathBuf, desc: &str) {
        self.add_inner(group, name, path, desc, false);
    }

    /// Adds an item that must stay unchecked by default even if its name looks
    /// harmless — used for folders matched only by a generic name (e.g. `Cache`
    /// at the root of a data disk, which may be a project folder).
    fn add_risky(&mut self, group: usize, name: &str, path: PathBuf, desc: &str) {
        self.add_inner(group, name, path, desc, true);
    }

    fn add_inner(&mut self, group: usize, name: &str, path: PathBuf, desc: &str, force_risky: bool) {
        if !path.exists() {
            return;
        }
        // Rule 1/5: never offer program folders or their parents.
        if crate::protected::is_protected(&path) {
            return;
        }
        if crate::protected::looks_like_program(&path) {
            return;
        }
        let size = path_size(&path);
        if size == 0 {
            return;
        }
        self.seq += 1;
        let kind = match std::fs::metadata(&path) {
            Ok(m) if m.is_dir() => "dir",
            _ => "file",
        };
        let locked = crate::protected::is_locked(&path);
        let risky = force_risky || Self::is_risky(name, &path, size);
        let drive = path
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .unwrap_or_default();
        let desc = if desc.is_empty() {
            Self::describe(name, &path, kind)
        } else {
            desc.to_string()
        };
        let item = JunkItem {
            id: format!("j{}", self.seq),
            name: name.to_string(),
            path: path.to_string_lossy().to_string(),
            size,
            kind: kind.to_string(),
            admin: is_admin_path(&path),
            risky,
            locked,
            drive,
            desc: desc.to_string(),
        };
        self.groups[group].total += size;
        if risky {
            self.groups[group].risky = true;
        }
        self.groups[group].items.push(item);
    }

    /// Plain-language answer to "what is this folder?" for the preview.
    /// Matched by name first, then by path, so every row explains itself
    /// even if the label came from a browser profile.
    fn describe(name: &str, path: &Path, _kind: &str) -> String {
        let n = name.to_lowercase();
        let p = path.to_string_lossy().to_lowercase();
        use crate::lang::t;

        // ---- named folders -------------------------------------------------
        if n.contains("recycle") || p.ends_with("$recycle.bin") {
            return t(
                "Корзина этого диска. Файлы удалены пользователем и ждут окончательной очистки — восстановить их уже нельзя, если вы не удаляли их только что.",
                "This drive's Recycle Bin. Files were deleted by the user and are waiting to be purged — they can no longer be restored unless you deleted them just now.",
            );
        }
        if n.contains("windows.old") {
            return t(
                "Копия прежней версии Windows после крупного обновления. Нужна только для отката; если откатываться не собираетесь — удаляйте, это освободит много места.",
                "A copy of the previous Windows version after a major update. Only needed for rolling back; if you will not roll back, delete it to free a lot of space.",
            );
        }
        if n.contains("$windows.~bt") || n.contains("$windows.~ws") {
            return t(
                "Временные файлы установщика Windows, оставшиеся после обновления. Для работы системы не нужны.",
                "Temporary Windows Setup files left over after an update. Not needed by the system.",
            );
        }
        if n.contains("softwaredistribution") || n.contains("кеш обновлений") {
            return t(
                "Скачанные пакеты обновлений Windows. После установки они больше не нужны; Windows скачает их заново при необходимости.",
                "Downloaded Windows update packages. No longer needed after installation; Windows will download them again when necessary.",
            );
        }
        if n.contains("cbs") {
            return t(
                "Журналы обслуживания Windows (Component Based Servicing). Это текстовые логи диагностики — на работу системы не влияют.",
                "Windows servicing logs (Component Based Servicing). Plain-text diagnostics logs that do not affect the system.",
            );
        }
        if n.contains("delivery optimization") {
            return t(
                "Кеш Delivery Optimization: Windows раздаёт через него обновления другим ПК в сети. Скопится снова сам.",
                "Delivery Optimization cache: Windows uses it to share updates with other PCs on the network. It will build up again on its own.",
            );
        }
        if n.contains("iconcache") {
            return t(
                "Кеш иконок Проводника. После удаления значки перерисуются за пару секунд; без перезапуска Проводника могут выглядеть пустыми.",
                "Explorer icon cache. Icons redraw within a second or two after deletion; without restarting Explorer they may look blank.",
            );
        }
        if n.contains("thumbcache") {
            return t(
                "Кеш миниатюр папок и картинок. Удаляется безопасно — Проводник создаст заново при первом открытии папки.",
                "Thumbnail cache for folders and images. Safe to delete — Explorer recreates it the first time you open a folder.",
            );
        }
        if n.contains("wer") || n.contains("отчёты об ошибках") {
            return t(
                "Отчёты о падениях программ, которые Windows складывает для отправки в Microsoft. На работу системы не влияют.",
                "Crash reports that Windows stores for sending to Microsoft. They do not affect the system.",
            );
        }
        if n.contains("dump") {
            return t(
                "Дампы памяти — снимки состояния программы в момент падения. Нужны только для разбора сбоев разработчиком.",
                "Memory dumps — snapshots of a program at the moment it crashed. Only needed by a developer to investigate the crash.",
            );
        }
        if n.contains("inetcache") {
            return t(
                "Старый кеш Internet Explorer / системных компонентов. Современные браузеры им не пользуются.",
                "Legacy Internet Explorer / system component cache. Modern browsers do not use it.",
            );
        }
        if n.contains("dxcache") {
            return t(
                "Кеш шейдеров драйвера видеокарты. Ускоряет запуск игр; при следующем запуске игра просто соберёт его заново.",
                "GPU driver shader cache. Speeds up game loading; the game simply rebuilds it on the next launch.",
            );
        }
        if n.contains("shadercache") {
            return t(
                "Скомпилированные шейдеры для ускорения графики. Восстанавливаются автоматически.",
                "Compiled shaders that speed up graphics. Rebuilt automatically.",
            );
        }
        if n.contains("steam") {
            return t(
                "Кеш клиента Steam: картинки, страницы магазина, логины. Игры и сохранения лежат в другом месте и не затрагиваются.",
                "Steam client cache: images, store pages, logins. Games and save files live elsewhere and are not touched.",
            );
        }
        if n.contains("telegram") {
            return t(
                "Медиакеш Telegram: скачанные фото и видео. Сообщения остаются в облаке, файлы докачаются при необходимости.",
                "Telegram media cache: downloaded photos and videos. Messages stay in the cloud and files re-download when needed.",
            );
        }
        if n.contains("discord") || n.contains("slack") || n.contains("teams") {
            return t(
                "Кеш мессенджера: аватары, картинки, шрифты интерфейса. Переписка не удаляется — она хранится на серверах.",
                "Messenger cache: avatars, images, interface fonts. Chats are not deleted — they are stored on the servers.",
            );
        }
        if n.contains("spotify") {
            return t(
                "Кеш Spotify: обложки, предзагруженные треки. Музыка восстановится из сети.",
                "Spotify cache: cover art and preloaded tracks. Music is restored from the network.",
            );
        }
        if n.contains("nvidia") || n.contains("amd") {
            return t(
                "Кеш драйвера видеокарты. Безопасно удалять, собирается заново во время игры.",
                "GPU driver cache. Safe to delete, it is rebuilt while you play.",
            );
        }
        if n.contains("кэш") || n.contains("кеш") || n.contains("cache") {
            return t(
                "Кеш браузера: картинки, скрипты и стили сайтов. После удаления страницы загрузятся чуть медленнее, входы в аккаунты сохранятся.",
                "Browser cache: images, scripts and site styles. Pages load slightly slower afterwards; signed-in accounts stay signed in.",
            );
        }

        // ---- generic by path ------------------------------------------------
        if p.contains("\\temp\\") || p.starts_with("\\temp") || n.starts_with("temp") {
            return t(
                "Временная папка программы: сюда складываются промежуточные файлы при установке и работе. Файлы старше двух дней программами уже не используются.",
                "A program's temporary folder: intermediate files from installing and running land here. Files older than two days are no longer used.",
            );
        }
        if p.contains("crashdump") {
            return t(
                "Файлы аварийных дампов. Нужны только для диагностики сбоев.",
                "Crash dump files. Only needed to diagnose failures.",
            );
        }
        if p.contains("\\logs") || n.contains("logs") {
            return t(
                "Журналы работы программ. Это текстовые записи событий — влияние на работу нулевое.",
                "Program logs. Plain-text event records with no impact on operation.",
            );
        }
        if p.contains("download") {
            return t(
                "Скачанные файлы. Проверьте содержимое: здесь могут быть нужные вам документы.",
                "Downloaded files. Check the contents: there may be documents you still need.",
            );
        }

        t(
            "Папка с временными или кеширующими файлами. Содержимое создаётся программами автоматически и восстанавливается при необходимости.",
            "A folder of temporary or cached files. Programs create it automatically and restore it when needed.",
        )
    }
}

/// Chromium-based browsers keep caches per profile.
fn browser_profiles(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let user_data = root.join("User Data");
    if let Ok(rd) = std::fs::read_dir(&user_data) {
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_dir() {
                out.push(p);
            }
        }
    }
    out
}

const CHROMIUM_SUBDIRS: [&str; 6] = [
    "Cache",
    "Code Cache",
    "GPUCache",
    "Service Worker/CacheStorage",
    "DawnGraphiteCache",
    "GrShaderCache",
];

/// Temp files younger than this are left alone: installers and running
/// programs keep live files there, so deleting fresh ones breaks them.
const TEMP_MIN_AGE_SECS: u64 = 2 * 24 * 60 * 60;

pub fn scan() -> Vec<JunkGroup> {
    let mut c = Collector::new();

    // ---- Temp files -------------------------------------------------------
    let temp_group = c.group(
        "temp",
        "Временные файлы",
        "Только то, что не менялось больше 2 дней — свежие файлы нужны программам",
    );
    if let Some(temp) = env("TEMP") {
        let p = PathBuf::from(&temp);
        if let Ok(rd) = std::fs::read_dir(&p) {
            let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
            entries.sort();
            for e in entries {
                let name = e
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                // never delete the cleaner's own scratch space
                if name.eq_ignore_ascii_case("opencode") {
                    continue;
                }
                if crate::protected::age_seconds(&e) < TEMP_MIN_AGE_SECS {
                    continue;
                }
                c.add_explained(
                    temp_group,
                    &name,
                    e,
                    "",
                );
            }
        }
    }
    if let Some(windir) = env("SystemRoot") {
        let p = PathBuf::from(windir).join("Temp");
        if let Ok(rd) = std::fs::read_dir(&p) {
            for e in rd.filter_map(|e| e.ok()) {
                let path = e.path();
                if crate::protected::age_seconds(&path) < TEMP_MIN_AGE_SECS {
                    continue;
                }
                let name = e.file_name().to_string_lossy().to_string();
                c.add(temp_group, &name, path);
            }
        }
    }

    // ---- Browser caches ---------------------------------------------------
    let browsers = c.group(
        "browsers",
        "Кеши браузеров",
        "Chrome, Edge, Firefox, Opera, Brave, Vivaldi",
    );
    if let Some(local) = env("LOCALAPPDATA") {
        let root = PathBuf::from(&local);
        let chromium: [(&str, &str); 5] = [
            ("Google/Chrome", "Chrome"),
            ("Microsoft/Edge", "Edge"),
            ("BraveSoftware/Brave-Browser", "Brave"),
            ("Vivaldi", "Vivaldi"),
            ("Yandex/YandexBrowser", "Yandex"),
        ];
        for (path, label) in chromium {
            let base = root.join(path);
            if !base.exists() {
                continue;
            }
            for profile in browser_profiles(&base) {
                let pname = profile
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                for sub in CHROMIUM_SUBDIRS {
                    let target = profile.join(sub);
                    if target.exists() {
                        let name = format!("{} · {} · {}", label, pname, sub);
                        c.add(browsers, &name, target);
                    }
                }
            }
            let shader = base.join("ShaderCache");
            if shader.exists() {
                c.add(browsers, &format!("{} · ShaderCache", label), shader);
            }
        }

        // Firefox
        let ff = root.join("Mozilla/Firefox/Profiles");
        if let Ok(rd) = std::fs::read_dir(&ff) {
            for e in rd.filter_map(|e| e.ok()) {
                let cache = e.path().join("cache2");
                if cache.exists() {
                    let name = format!(
                        "Firefox · {} · cache2",
                        e.file_name().to_string_lossy()
                    );
                    c.add(browsers, &name, cache);
                }
            }
        }

        // Opera lives under Roaming
        if let Some(roaming) = env("APPDATA") {
            let opera = PathBuf::from(&roaming).join("Opera Software");
            if let Ok(rd) = std::fs::read_dir(&opera) {
                for e in rd.filter_map(|e| e.ok()) {
                    let cache = e.path().join("Cache");
                    if cache.exists() {
                        c.add(browsers, "Opera · Cache", cache);
                    }
                }
            }
        }

        // Legacy WinINet cache
        let inet = root.join("Microsoft/Windows/INetCache");
        if inet.exists() {
            c.add(browsers, "Windows · INetCache", inet);
        }
    }

    // ---- Messengers & launchers ------------------------------------------
    let apps = c.group(
        "apps",
        "Кеши приложений",
        "Discord, Telegram, Steam, Spotify, Teams",
    );
    if let Some(appdata) = env("APPDATA") {
        let r = PathBuf::from(&appdata);
        let app_caches: [(&str, &str, [&str; 3]); 4] = [
            (
                "discord",
                "Discord",
                ["Cache", "Code Cache", "GPUCache"],
            ),
            (
                "Slack",
                "Slack",
                ["Cache", "Code Cache", "GPUCache"],
            ),
            (
                "Spotify",
                "Spotify",
                ["Cache", "Code Cache", "GPUCache"],
            ),
            (
                "Microsoft/Teams",
                "Teams",
                ["Cache", "Code Cache", "GPUCache"],
            ),
        ];
        for (path, label, subs) in app_caches {
            let base = r.join(path);
            for sub in subs {
                let target = base.join(sub);
                if target.exists() {
                    c.add(apps, &format!("{} · {}", label, sub), target);
                }
            }
        }

        // Telegram native
        let tg = r.join("Telegram Desktop/tdata/user_data/cache");
        if tg.exists() {
            c.add(apps, "Telegram · media cache", tg);
        }
    }
    if let Some(local) = env("LOCALAPPDATA") {
        let l = PathBuf::from(&local);
        let tmp_dirs = ["Discord", "Slack", "Spotify", "Microsoft/Teams"];
        for d in tmp_dirs {
            let base = l.join(d);
            for sub in ["Cache", "Code Cache", "GPUCache"] {
                let target = base.join(sub);
                if target.exists() {
                    c.add(apps, &format!("{} · {}", d, sub), target);
                }
            }
        }
    }

    // Steam — location is taken from the registry, then confirmed on disk,
    // so the app works on any machine regardless of drive layout.
    for root in steam_roots() {
        for sub in ["appcache", "htmlcache", "depotcache"] {
            let target = root.join(sub);
            if target.exists() {
                c.add(apps, &format!("Steam · {}", sub), target);
            }
        }
    }

    // ---- System clutter ---------------------------------------------------
    let sys = c.group(
        "system",
        "Системный мусор",
        "Отчёты об ошибках, эскизы, кеш обновлений",
    );
    if let Some(local) = env("LOCALAPPDATA") {
        let l = PathBuf::from(&local);
        let wer = l.join("Microsoft/Windows/WER");
        if wer.exists() {
            c.add(sys, "Отчёты об ошибках Windows", wer);
        }
        let dumps = l.join("CrashDumps");
        if dumps.exists() {
            c.add(sys, "Аварийные дампы", dumps);
        }
        let explorer = l.join("Microsoft/Windows/Explorer");
        if let Ok(rd) = std::fs::read_dir(&explorer) {
            for e in rd.filter_map(|e| e.ok()) {
                let p = e.path();
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with("thumbcache_") || n.starts_with("iconcache_") {
                    c.add(sys, &format!("Эскизы · {}", n), p);
                }
            }
        }
        let nv = l.join("NVIDIA/DXCache");
        if nv.exists() {
            c.add(sys, "NVIDIA · DXCache", nv);
        }
        let amd = l.join("AMD/DxCache");
        if amd.exists() {
            c.add(sys, "AMD · DXCache", amd);
        }
    }
    if let Some(system_root) = env("SystemRoot") {
        let sd = PathBuf::from(&system_root).join("SoftwareDistribution/Download");
        if sd.exists() {
            c.add(sys, "Кеш обновлений Windows", sd);
        }
        let logs = PathBuf::from(&system_root).join("Logs/CBS");
        if logs.exists() {
            c.add(sys, "Логи CBS", logs);
        }
    }
    if let Some(pd) = env("ProgramData") {
        let do_dir = PathBuf::from(&pd).join("Microsoft/Network/Downloader");
        if do_dir.exists() {
            c.add(sys, "Delivery Optimization", do_dir);
        }
    }

    // ---- Other drives -----------------------------------------------------
    // Everything above lives on the system drive. Users keep Windows.old,
    // leftover install folders and per-drive recycle bins elsewhere, so every
    // local disk is walked for the well-known clutter names only.
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let other_group = c.group(
        "other-drives",
        "Мусор на других дисках",
        "Корзины, Windows.old и обновления на всех локальных дисках, кроме системного",
    );
    for drive in fixed_drives() {
        if drive.eq_ignore_ascii_case(&sys_drive) {
            continue;
        }
        let root = PathBuf::from(format!("{}\\", drive));

        // per-drive recycle bin
        // Deleting a per-SID bin folder bypasses the shell's own bookkeeping, so
        // it is always offered unchecked and clearly labelled as user data.
        let bin = root.join("$Recycle.Bin");
        if bin.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&bin) {
                for e in rd.filter_map(|x| x.ok()) {
                    if e.path().is_dir() {
                        c.add_risky(
                            other_group,
                            &format!("{} · Корзина", drive),
                            e.path(),
                            "",
                        );
                    }
                }
            }
        }

        // previous Windows installation / upgrade leftovers
        for sub in ["Windows.old", "$Windows.~BT", "$Windows.~WS"] {
            let p = root.join(sub);
            if p.is_dir() {
                c.add_explained(
                    other_group,
                    &format!("{} · {}", drive, sub),
                    p,
                    "",
                );
            }
        }

        // a Windows install or temp folder on a second drive
        let win_temp = root.join("Windows").join("Temp");
        if win_temp.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&win_temp) {
                for e in rd.filter_map(|x| x.ok()) {
                    let p = e.path();
                    if crate::protected::age_seconds(&p) < TEMP_MIN_AGE_SECS {
                        continue;
                    }
                    c.add_explained(
                        other_group,
                        &format!(
                            "{} · Windows\\Temp · {}",
                            drive,
                            e.file_name().to_string_lossy()
                        ),
                        p,
                        "",
                    );
                }
            }
        }

        // Steam libraries on other drives keep the same cache folder names
        let steamapps = root.join("SteamLibrary").join("steamapps");
        if steamapps.is_dir() {
            let cache = root.join("SteamLibrary").join("appcache");
            if cache.is_dir() {
                c.add_explained(
                    other_group,
                    &format!("{} · Steam cache", drive),
                    cache,
                    "",
                );
            }
        }

        // generic cache-like folders sitting in the root of the disk
        if let Ok(rd) = std::fs::read_dir(&root) {
            for e in rd.filter_map(|x| x.ok()) {
                let name = e.file_name().to_string_lossy().to_string();
                let low = name.to_lowercase();
                let looks_like_cache = low.ends_with(".tmp")
                    || low.ends_with(".dmp")
                    || matches!(
                        low.as_str(),
                        "temp" | "tmp" | "cache" | "caches" | "logs" | "crashdumps" | "dumps"
                    );
                if looks_like_cache && e.path().is_dir() {
                    // A folder named `Cache` at the root of a data disk may be
                    // a project or a portable app's data. It is offered, but
                    // always unchecked, and the UI explains why.
                    c.add_risky(
                        other_group,
                        &format!("{} · {}", drive, name),
                        e.path(),
                        "",
                    );
                }
            }
        }
    }

    // Group titles and hints depend on the language, so they are resolved
    // here — once per scan — instead of being baked in at creation time.
    {
        use crate::lang::t;
        for g in &mut c.groups {
            let (name, hint) = match g.id.as_str() {
                "temp" => (
                    t("Временные файлы", "Temporary files"),
                    t(
                        "Только то, что не менялось больше 2 дней — свежие файлы нужны программам",
                        "Only files untouched for 2 days — programs need the fresh ones",
                    ),
                ),
                "browsers" => (
                    t("Кеши браузеров", "Browser caches"),
                    t(
                        "Chrome, Edge, Firefox, Opera, Brave, Vivaldi",
                        "Chrome, Edge, Firefox, Opera, Brave, Vivaldi",
                    ),
                ),
                "apps" => (
                    t("Кеши приложений", "Application caches"),
                    t(
                        "Discord, Telegram, Steam, Spotify, Teams",
                        "Discord, Telegram, Steam, Spotify, Teams",
                    ),
                ),
                "system" => (
                    t("Системный мусор", "System clutter"),
                    t(
                        "Отчёты об ошибках, эскизы, кеш обновлений",
                        "Crash reports, thumbnails, update cache",
                    ),
                ),
                "other-drives" => (
                    t("Мусор на других дисках", "Junk on other drives"),
                    t(
                        "Корзины, Windows.old и обновления на всех локальных дисках, кроме системного",
                        "Recycle bins, Windows.old and updates on every local disk except the system one",
                    ),
                ),
                _ => (g.name.clone(), g.hint.clone()),
            };
            g.name = name;
            g.hint = hint;
        }
    }

    // Drop empty groups, sort items by size (largest first)
    c.groups.retain(|g| !g.items.is_empty());
    for g in &mut c.groups {
        g.items.sort_by(|a, b| b.size.cmp(&a.size));
        g.total = g.items.iter().map(|i| i.size).sum();
    }
    c.groups.sort_by(|a, b| b.total.cmp(&a.total));
    c.groups
}

#[repr(C)]
struct ShFileOpStructW {
    hwnd: *mut std::ffi::c_void,
    w_func: u32,
    p_from: *const u16,
    p_to: *const u16,
    f_flags: u16,
    f_any_operations_aborted: i32,
    h_name_mappings: *mut std::ffi::c_void,
    lpsz_progress_title: *const u16,
}

const FO_DELETE: u32 = 0x0003;
const FOF_SILENT: u16 = 0x0004;
const FOF_NOCONFIRMATION: u16 = 0x0010;
const FOF_ALLOWUNDO: u16 = 0x0040;
const FOF_NOERRORUI: u16 = 0x0400;
const FOF_NOCONFIRMMKDIR: u16 = 0x0200;

#[link(name = "shell32")]
extern "system" {
    fn SHFileOperationW(op: *mut ShFileOpStructW) -> i32;
}

/// Moves a path to the Recycle Bin. Returns true when Windows accepted it.
/// Falls back to nothing — the caller decides what to do on failure.
pub fn to_recycle_bin(path: &Path) -> bool {
    // p_from must be a double-null-terminated list
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.push(0);
    from.push(0);

    let mut op = ShFileOpStructW {
        hwnd: std::ptr::null_mut(),
        w_func: FO_DELETE,
        p_from: from.as_ptr(),
        p_to: std::ptr::null(),
        f_flags: FOF_ALLOWUNDO
            | FOF_NOCONFIRMATION
            | FOF_SILENT
            | FOF_NOERRORUI
            | FOF_NOCONFIRMMKDIR,
        f_any_operations_aborted: 0,
        h_name_mappings: std::ptr::null_mut(),
        lpsz_progress_title: std::ptr::null(),
    };

    unsafe { SHFileOperationW(&mut op) == 0 && op.f_any_operations_aborted == 0 }
}

/// Appends one line to the deletion log, so every action stays auditable.
fn log_action(path: &str, size: u64, method: &str, ok: bool) {
    let base = match std::env::var("LOCALAPPDATA") {
        Ok(v) => v,
        Err(_) => return,
    };
    let dir = PathBuf::from(base).join("WinCleaner");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let file = dir.join("deleted.log");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!(
        "{}\t{}\t{}\t{}\t{}\n",
        stamp,
        if ok { "OK" } else { "FAIL" },
        method,
        size,
        path
    );
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// Deletes the given paths, preferring the Recycle Bin.
/// `permanent` skips the bin for caches that Windows would never restore anyway.
pub fn delete(paths: Vec<String>, permanent: bool) -> CleanResult {
    let mut freed = 0u64;
    let mut removed = 0usize;
    let mut requeued = 0usize;
    let mut refused = 0usize;
    let mut no_bin = 0usize;
    let mut partial = 0usize;
    let mut failed = Vec::new();

    for p in paths {
        let path = PathBuf::from(&p);

        // The list arrives over IPC, so it is untrusted input by definition:
        // re-run every guard the scan applied instead of assuming the UI is
        // honest or bug-free.
        // A NUL byte makes the OS truncate the string at that point, so
        // `C:\Windows\System32\0junk` would act on `C:\Windows\System32`.
        let has_parent_dir = path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir));
        if p.contains('\0') || has_parent_dir {
            refused += 1;
            failed.push(p.clone());
            log_action(&p, 0, "refused", false);
            continue;
        }
        if !path.exists() {
            continue;
        }
        // Safety: never delete a drive root
        if path.parent().is_none() {
            refused += 1;
            failed.push(p.clone());
            log_action(&p, 0, "refused", false);
            continue;
        }
        if crate::protected::is_protected(&path) || crate::protected::looks_like_program(&path) {
            refused += 1;
            failed.push(p.clone());
            log_action(&p, 0, "refused", false);
            continue;
        }

        let size = path_size(&path);
        let mut ok = false;

        if !permanent {
            // The user asked for a reversible delete, so a volume without a
            // Recycle Bin (FAT32, exFAT, some removable media) must be refused
            // rather than silently emptied for good.
            if !has_recycle_bin(&path) {
                no_bin += 1;
                failed.push(p.clone());
                log_action(&p, size, "no-bin", false);
                continue;
            }
            // Recycle Bin keeps the deletion reversible
            ok = to_recycle_bin(&path) && !path.exists();
            if !ok {
                // Never silently degrade a "reversible" delete into a permanent
                // one: the shell can refuse (quota, permissions, long path).
                requeued += 1;
                log_action(&p, size, "bin-refused", false);
                failed.push(p);
                continue;
            }
        }

        if !ok {
            let before = path_size(&path);
            let freed_now = crate::sizes::remove_path(&path);
            let after = if path.exists() { path_size(&path) } else { 0 };

            if !path.exists() || after == 0 {
                ok = true;
            } else if after < before || freed_now > 0 {
                // Partly deleted: locked files are still inside. Reporting this
                // as "removed" was why the list looked unchanged after a clean —
                // the folder reappeared after the rescan with nearly the same
                // size. Count what was actually freed, keep the rest visible.
                freed += size.saturating_sub(after);
                partial += 1;
                log_action(&p, size.saturating_sub(after), "partial", false);
                failed.push(p);
                continue;
            }
        }

        if ok {
            freed += size.saturating_sub(if path.exists() {
                path_size(&path)
            } else {
                0
            });
            removed += 1;
            log_action(&p, size, if permanent { "delete" } else { "bin" }, true);
        } else if path.exists() {
            // Locked by a running program: ask the UI to retry after restart
            requeued += 1;
            log_action(&p, size, "locked", false);
            failed.push(p);
        }
    }

    CleanResult {
        freed,
        removed,
        failed,
        requeued,
        refused,
        no_bin,
        partial,
    }
}

/// Whether this volume has a Recycle Bin at all. Onto FAT32/exFAT and network
/// shares the shell reports success while deleting permanently, which would
/// silently break the "reversible" promise the UI makes.
fn has_recycle_bin(path: &Path) -> bool {
    let Some(std::path::Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let root = match prefix.kind() {
        std::path::Prefix::Disk(letter) | std::path::Prefix::VerbatimDisk(letter) => {
            format!("{}:\\", letter as char)
        }
        // UNC shares have no per-user bin we could rely on
        _ => return false,
    };
    Path::new(&root).join("$Recycle.Bin").is_dir()
}
