//! Curated catalogue of good programs plus hardware driver detection.
//!
//! Installation goes through winget. winget is not always on PATH (the
//! WindowsApps alias can be missing), so the real executable is located
//! through the App Installer package directory.

use serde::Serialize;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Finds winget.exe on this machine (cached for the process lifetime).
pub fn winget_exe() -> Option<PathBuf> {
    static CACHE: OnceLock<Option<PathBuf>> = OnceLock::new();
    CACHE.get_or_init(find_winget).clone()
}

fn find_winget() -> Option<PathBuf> {
    // 1. the usual alias
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(local)
            .join("Microsoft")
            .join("WindowsApps")
            .join("winget.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    // 2. the App Installer package itself
    let base = PathBuf::from(r"C:\Program Files\WindowsApps");
    if let Ok(rd) = std::fs::read_dir(&base) {
        let mut best: Option<(u64, PathBuf)> = None;
        for e in rd.filter_map(|x| x.ok()) {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("Microsoft.DesktopAppInstaller_") || !name.ends_with("_x64__8wekyb3d8bbwe")
            {
                continue;
            }
            let exe = e.path().join("winget.exe");
            if !exe.is_file() {
                continue;
            }
            let ver = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if best.as_ref().map(|(v, _)| ver > *v).unwrap_or(true) {
                best = Some((ver, exe));
            }
        }
        if let Some((_, p)) = best {
            return Some(p);
        }
    }
    // 3. whatever PATH resolves
    let out = Command::new("where.exe")
        .arg("winget")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    let first = txt.lines().next()?.trim();
    if first.is_empty() {
        None
    } else {
        let p = PathBuf::from(first);
        p.is_file().then_some(p)
    }
}

/// Runs winget with a hard deadline. winget can hang for minutes while trying
/// to refresh its sources on a machine without internet, and without a timeout
/// the window would sit on a spinner forever.
#[allow(dead_code)]
fn run_with_timeout(args: &[&str], timeout_secs: u64) -> Option<String> {
    use std::io::Read;
    let exe = winget_exe()?;
    let mut child = Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ok()?;

    let start = std::time::Instant::now();
    let limit = std::time::Duration::from_secs(timeout_secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if start.elapsed() > limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
            Err(_) => return None,
        }
    }

    let mut out = String::new();
    if let Some(mut so) = child.stdout.take() {
        let _ = so.read_to_string(&mut out);
    }
    if let Some(mut se) = child.stderr.take() {
        let mut err = String::new();
        if se.read_to_string(&mut err).is_ok() {
            out.push_str(&err);
        }
    }
    Some(out)
}

#[derive(Serialize, Clone)]
pub struct CatalogApp {
    pub id: String,
    pub name: String,
    pub group: String,
    pub note: String,
    pub installed: bool,
}

#[derive(Serialize, Clone)]
pub struct CatalogBundle {
    pub apps: Vec<CatalogApp>,
    /// true once winget has answered (or failed) — before that the
    /// "installed" flags are unknown and should not be trusted
    pub ready: bool,
    /// non-empty when winget is missing or timed out
    pub error: String,
}

/// Result of the one-time installed-program probe.
struct InstalledState {
    started: bool,
    ready: bool,
    names: Vec<String>,
    error: String,
}

static INSTALLED: OnceLock<std::sync::Mutex<InstalledState>> = OnceLock::new();

fn installed_state() -> &'static std::sync::Mutex<InstalledState> {
    INSTALLED.get_or_init(|| {
        std::sync::Mutex::new(InstalledState {
            started: false,
            ready: false,
            names: Vec::new(),
            error: String::new(),
        })
    })
}

/// Normalises a product name for comparison: lowercase, letters and digits only.
fn norm_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Distinctive words of a name, dropping versions and tiny particles.
fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            cur.extend(ch.to_lowercase());
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.retain(|w| w.len() >= 3);
    out
}

/// Does an installed program match a catalogue entry?
fn name_matches(catalog_name: &str, installed_name: &str) -> bool {
    let a = norm_name(catalog_name);
    let b = norm_name(installed_name);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if b.contains(&a) || a.contains(&b) {
        return true;
    }
    // fall back to word overlap, e.g. "Visual C++ 2015-2022 (x64)" vs
    // "Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.38"
    let cw = words(catalog_name);
    if cw.is_empty() {
        return false;
    }
    let iw = words(installed_name);
    let hits = cw
        .iter()
        .filter(|w| iw.iter().any(|i| i.contains(w.as_str()) || w.contains(i.as_str())))
        .count();
    hits * 100 / cw.len() >= 60
}

/// Reads installed program names from the Uninstall registry keys. This is
/// instant and works offline, unlike `winget list`, which can spend minutes
/// trying to refresh its sources on a machine without internet.
fn probe_installed() -> Vec<String> {
    crate::programs::list()
        .into_iter()
        .map(|p| p.name)
        .collect()
}

/// Kicks off the probe once and returns immediately.
fn ensure_probe() {
    let state = installed_state();
    {
        let mut guard = match state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if guard.started {
            return;
        }
        guard.started = true;
    }

    std::thread::spawn(|| {
        let names = probe_installed();
        let mut guard = match installed_state().lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.names = names;
        guard.ready = true;
    });
}

/// Catalog with everything known so far. Never blocks on the network.
pub fn catalog() -> CatalogBundle {
    ensure_probe();
    let (ready, names, error) = {
        let guard = match installed_state().lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        (guard.ready, guard.names.clone(), guard.error.clone())
    };

    let apps = APPS
        .iter()
        .map(|(id, name, group, note)| CatalogApp {
            id: id.to_string(),
            name: name.to_string(),
            group: group.to_string(),
            note: note.to_string(),
            installed: ready && names.iter().any(|n| name_matches(name, n)),
        })
        .collect();

    CatalogBundle {
        apps,
        ready,
        error,
    }
}

/// (winget id, display name, group, one-line note)
const APPS: &[(&str, &str, &str, &str)] = &[
    // ---------- Браузеры ----------
    ("Google.Chrome", "Google Chrome", "Браузеры", "Самый популярный браузер"),
    ("Mozilla.Firefox", "Mozilla Firefox", "Браузеры", "Независимый браузер"),
    ("Brave.Brave", "Brave", "Браузеры", "Встроенный блокировщик рекламы"),
    ("Opera.Opera", "Opera", "Браузеры", "Быстрый браузер с VPN"),
    ("Yandex.Browser", "Яндекс Браузер", "Браузеры", "Популярен в СНГ"),
    // ---------- Общение ----------
    ("Discord.Discord", "Discord", "Общение", "Голосовой чат для игр"),
    ("Telegram.TelegramDesktop", "Telegram Desktop", "Общение", "Мессенджер"),
    ("Zoom.Zoom", "Zoom", "Общение", "Видеоконференции"),
    // ---------- Медиа ----------
    ("VideoLAN.VLC", "VLC media player", "Медиа", "Открывает любое видео"),
    ("Spotify.Spotify", "Spotify", "Медиа", "Музыка"),
    ("AIMP.AIMP", "AIMP", "Медиа", "Лёгкий аудиоплеер"),
    ("OBSProject.OBSStudio", "OBS Studio", "Медиа", "Запись и стримы"),
    ("HandBrake.HandBrake", "HandBrake", "Медиа", "Конвертер видео"),
    // ---------- Утилиты ----------
    ("7zip.7zip", "7-Zip", "Утилиты", "Архиватор, открывает всё"),
    ("RARLab.WinRAR", "WinRAR", "Утилиты", "Народный архиватор"),
    ("Notepad++.Notepad++", "Notepad++", "Утилиты", "Текстовый редактор"),
    ("ShareX.ShareX", "ShareX", "Утилиты", "Скриншоты и запись экрана"),
    ("qBittorrent.qBittorrent", "qBittorrent", "Утилиты", "Без рекламы"),
    (
        "CrystalDewWorld.CrystalDiskInfo",
        "CrystalDiskInfo",
        "Утилиты",
        "Здоровье диска SMART",
    ),
    ("Microsoft.PowerToys", "PowerToys", "Утилиты", "Набор мелких удобств от Microsoft"),
    ("Rufus.Rufus", "Rufus", "Утилиты", "Загрузочные флешки"),
    ("Ventoy.Ventoy", "Ventoy", "Утилиты", "Мультизагрузочная флешка"),
    ("voidtools.Everything", "Everything", "Утилиты", "Мгновенный поиск файлов"),
    (
        "JAMSoftware.TreeSize.Free",
        "TreeSize Free",
        "Утилиты",
        "Показывает, что занимает диск",
    ),
    // ---------- Игры ----------
    ("Valve.Steam", "Steam", "Игры", "Библиотека игр"),
    (
        "EpicGames.EpicGamesLauncher",
        "Epic Games Launcher",
        "Игры",
        "Раздача бесплатных игр",
    ),
    ("GOG.Galaxy", "GOG Galaxy", "Игры", "DRM-free игры"),
    ("Ubisoft.Connect", "Ubisoft Connect", "Игры", "Лаунчер Ubisoft"),
    ("ElectronicArts.EADesktop", "EA app", "Игры", "Лаунчер EA"),
    ("Blizzard.BattleNet", "Battle.net", "Игры", "Blizzard"),
    // ---------- Разработка ----------
    (
        "Microsoft.VisualStudioCode",
        "Visual Studio Code",
        "Разработка",
        "Редактор кода",
    ),
    ("Git.Git", "Git", "Разработка", "Система контроля версий"),
    ("OpenJS.NodeJS.LTS", "Node.js LTS", "Разработка", "Среда для JS"),
    ("Python.Python.3.12", "Python 3.12", "Разработка", "Язык программирования"),
    ("Docker.DockerDesktop", "Docker Desktop", "Разработка", "Контейнеры"),
    ("JetBrains.Toolbox", "JetBrains Toolbox", "Разработка", "IDE от JetBrains"),
    // ---------- Графика ----------
    ("GIMP.GIMP", "GIMP", "Графика", "Бесплатный фоторедактор"),
    ("KDE.Krita", "Krita", "Графика", "Рисование"),
    ("BlenderFoundation.Blender", "Blender", "Графика", "3D-моделирование"),
    ("Inkscape.Inkscape", "Inkscape", "Графика", "Векторная графика"),
    // ---------- Библиотеки ----------
    (
        "Microsoft.VCRedist.2015+.x64",
        "Visual C++ 2015-2022 (x64)",
        "Библиотеки",
        "Нужен почти всем играм",
    ),
    (
        "Microsoft.VCRedist.2015+.x86",
        "Visual C++ 2015-2022 (x86)",
        "Библиотеки",
        "Для 32-битных игр",
    ),
    (
        "Microsoft.DotNet.DesktopRuntime.8",
        ".NET Desktop Runtime 8",
        "Библиотеки",
        "Для приложений на .NET",
    ),
    (
        "Microsoft.DotNet.DesktopRuntime.6",
        ".NET Desktop Runtime 6",
        "Библиотеки",
        "Для старых приложений",
    ),
    (
        "Microsoft.EdgeWebView2Runtime",
        "Edge WebView2 Runtime",
        "Библиотеки",
        "Встроенный браузер для приложений",
    ),
];

/// Catalog with an `installed` flag taken from one `winget list` call.

#[derive(Serialize, Clone)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: String,
    pub driver_version: String,
    pub driver_date: String,
    pub driver_url: String,
    pub download_name: String,
}

fn ps(script: &str) -> Option<String> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Installed GPUs with their driver info and the vendor's download page.
pub fn gpus() -> Vec<GpuInfo> {
    let script = "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; \
Get-CimInstance Win32_VideoController | ForEach-Object { \
  ($_.Name -replace '\\|','/') + '|' + $_.DriverVersion + '|' + \
  (if ($_.DriverDate) { '{0:yyyy-MM-dd}' -f $_.DriverDate } else { '' }) }";
    let raw = match ps(script) {
        Some(s) => s,
        None => return Vec::new(),
    };

    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() < 3 {
            continue;
        }
        let name = parts[0].trim().to_string();
        let lower = name.to_lowercase();
        // virtual adapters are noise (RDP, virtual machines, Parsec…)
        if lower.contains("microsoft basic")
            || lower.contains("remote")
            || lower.contains("virtual")
            || lower.contains("parsec")
        {
            continue;
        }
        let (vendor, url, dl) = if lower.contains("nvidia") {
            (
                "NVIDIA",
                "https://www.nvidia.com/Download/index.aspx",
                "Драйвер NVIDIA",
            )
        } else if lower.contains("amd") || lower.contains("radeon") {
            (
                "AMD",
                "https://www.amd.com/en/support",
                "Драйвер AMD",
            )
        } else if lower.contains("intel") {
            (
                "Intel",
                "https://www.intel.com/content/www/us/en/download-center/home.html",
                "Драйвер Intel",
            )
        } else {
            continue; // driver for an unknown vendor: not worth guessing
        };
        out.push(GpuInfo {
            name,
            vendor: vendor.to_string(),
            driver_version: parts[1].trim().to_string(),
            driver_date: parts[2].trim().to_string(),
            driver_url: url.to_string(),
            download_name: dl.to_string(),
        });
    }
    out
}

/// Icons for catalogue entries that are already installed, keyed by app id.
/// Reuses the same extraction and disk cache as the Programs tab.
pub fn installed_icons() -> Vec<(String, String)> {
    let progs = crate::programs::list();
    let mut out = Vec::new();
    for (id, name, _, _) in APPS {
        let Some(p) = progs.iter().find(|p| name_matches(name, &p.name)) else {
            continue;
        };
        let Some(path) = crate::icons::program_icon_path(
            &p.icon_hint,
            &p.install_location,
            &p.uninstall_string,
        ) else {
            continue;
        };
        if let Some(bytes) = crate::icons::icon_png(&path) {
            out.push((id.to_string(), crate::icons::to_data_uri(&bytes)));
        }
    }
    out
}

/// What the install machinery can actually do on this machine.
///
/// winget is not a Windows component you can count on: some images ship without
/// the App Installer package at all, and a stripped-down system has no Store, so
/// the `msstore` source is unusable. Both conditions produce "nothing installs"
/// and the user cannot tell them apart, so the UI needs to name the situation.
#[derive(Serialize, Clone)]
pub struct CatalogEnv {
    pub winget: bool,
    pub winget_path: String,
    /// The App Installer package is present (winget comes from it).
    pub app_installer: bool,
    /// The `msstore` source is registered and reachable enough to list.
    pub msstore: bool,
}

/// True when the package that provides winget exists, even if the alias is gone.
fn app_installer_present() -> bool {
    let Ok(rd) = std::fs::read_dir(r"C:\Program Files\WindowsApps") else {
        return false;
    };
    rd.filter_map(|e| e.ok()).any(|e| {
        e.file_name()
            .to_string_lossy()
            .starts_with("Microsoft.DesktopAppInstaller_")
    })
}

pub fn environment() -> CatalogEnv {
    let exe = winget_exe();
    let msstore = match exe.as_ref() {
        Some(p) => Command::new(p)
            .args(["source", "list"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| {
                o.status.success()
                    && String::from_utf8_lossy(&o.stdout)
                        .to_lowercase()
                        .contains("msstore")
            })
            .unwrap_or(false),
        None => false,
    };
    CatalogEnv {
        winget: exe.is_some(),
        winget_path: exe
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        app_installer: app_installer_present(),
        msstore,
    }
}

/// Turns winget's output into something a person can act on.///
/// Raw winget messages are one line of machine-speak, often in a language that
/// does not match the UI. Each known failure has a specific cure, so they are
/// separated instead of being shown as "unknown error".
fn explain_failure(text: &str, id: &str) -> String {
    let lower = text.to_lowercase();

    if lower.contains("0x8a150014")
        || lower.contains("no package found")
        || lower.contains("не найдено")
        || lower.contains("не удалось найти")
    {
        return format!(
            "Программа «{}» не найдена в источнике winget. \
             Она могла сменить идентификатор. Обновите список вручную командой \
             `winget source update` или скачайте программу с сайта производителя.",
            id
        );
    }

    if lower.contains("0x8a15000f") || lower.contains("0x8a150042") {
        return "Нет связи с источником winget. Проверьте интернет или блокировку \
                доменов cdn.winget.microsoft.com, затем повторите."
            .to_string();
    }

    if lower.contains("msstore") && lower.contains("failed") {
        return "Пакет доступен только через Microsoft Store, а Store в этой \
                системе удалён или отключён. Поставьте программу с сайта \
                производителя."
            .to_string();
    }

    if lower.contains("0x80073d02") || lower.contains("0x80073cf9") {
        return "Установка прервана системой: возможно, не хватает места или \
                занят файл. Освободите место на диске C: и повторите."
            .to_string();
    }

    let last = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("неизвестная ошибка")
        .trim()
        .to_string();
    format!("winget сообщил: {}", last)
}

/// Installs one package. Gives up after 20 minutes instead of blocking the
/// window forever when winget cannot reach its source.
pub fn install(id: &str) -> Result<(), String> {
    let exe = winget_exe().ok_or_else(|| {
        if app_installer_present() {
            "winget есть в системе, но не запускается. Откройте «Параметры → \
             Приложения → Дополнительные компоненты» и восстановите \
             «Установщик приложений» (App Installer), затем повторите."
                .to_string()
        } else {
            "В этой системе нет «Установщика приложений» (App Installer) — без \
             него установка из каталога невозможна. Поставьте App Installer из \
             Microsoft Store, а если Store удалён — скачайте программу с сайта \
             производителя."
                .to_string()
        }
    })?;
    let mut child = Command::new(exe)
        .args([
            "install",
            "--id",
            id,
            "-e",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("winget: {}", e))?;

    let start = std::time::Instant::now();
    let limit = std::time::Duration::from_secs(20 * 60);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() > limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Установка прервана: winget не ответил за 20 минут. Проверьте интернет и повторите.".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            Err(e) => return Err(format!("winget: {}", e)),
        }
    };

    let mut text = String::new();
    if let Some(mut so) = child.stdout.take() {
        use std::io::Read;
        let _ = so.read_to_string(&mut text);
    }
    if status.success() {
        return Ok(());
    }
    let lower = text.to_lowercase();
    if lower.contains("already installed") || lower.contains("уже установлен") {
        return Ok(());
    }
    Err(explain_failure(&text, id))
}
