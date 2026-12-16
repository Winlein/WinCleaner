//! One-click setup steps: links to official driver pages plus the small
//! portable utilities shipped next to the app.
//!
//! Bundled tools live in `resources/tools` and are extracted by Tauri to the
//! app's resource directory. Nothing is installed silently — every action is an
//! explicit click that opens a page or starts the utility's own installer.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone)]
pub struct GuideStep {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub category: String,
    /// "tool" = bundled exe, "url" = opens the browser
    pub kind: String,
    /// file name inside resources/tools for tools, the address for links
    pub target: String,
    /// arguments passed to a bundled tool
    pub args: String,
    /// true for steps that need administrator rights
    pub admin: bool,
}

fn step(
    id: &str,
    title: &str,
    desc: &str,
    category: &str,
    kind: &str,
    target: &str,
    args: &str,
    admin: bool,
) -> GuideStep {
    GuideStep {
        id: id.into(),
        title: title.into(),
        desc: desc.into(),
        category: category.into(),
        kind: kind.into(),
        target: target.into(),
        args: args.into(),
        admin,
    }
}

/// The full guide, ordered the way a fresh Windows install should be prepared.
pub fn steps() -> Vec<GuideStep> {
    vec![
        // ---------- Браузер и связь ----------
        step(
            "chrome",
            "Google Chrome",
            "Открывается официальный установщик Chrome. После установки удалите Edge из автозагрузки — держать два браузера сразу незачем.",
            "Начните с этого",
            "url",
            "https://www.google.com/chrome/",
            "",
            false,
        ),
        step(
            "discord",
            "Discord",
            "Мессенджер для голосового чата в играх. Официальная страница загрузки.",
            "Начните с этого",
            "url",
            "https://discord.com/download",
            "",
            false,
        ),
        step(
            "teamspeak",
            "TeamSpeak 3",
            "Голосовой чат с низкой задержкой и собственными серверами. Открывается страница загрузки клиента.",
            "Начните с этого",
            "url",
            "https://www.teamspeak.com/en/downloads/",
            "",
            false,
        ),
        // ---------- Архивы и утилиты ----------
        step(
            "7zip",
            "7-Zip 25.01",
            "Архиватор, который открывает почти любой формат. Закрепите его в меню «Открыть с помощью» для .7z, .rar, .zip.",
            "Утилиты",
            "url",
            "https://www.7-zip.org/download.html",
            "",
            false,
        ),
        step(
            "autoruns",
            "Sysinternals Autoruns",
            "Показывает абсолютно всё, что запускается с системой: службы, задачи, расширения Проводника, драйверы. Мощнее любой вкладки автозагрузки — используйте, когда нужно найти скрытый автозапуск.",
            "Диагностика",
            "tool",
            "Autoruns.exe",
            "",
            true,
        ),
        // ---------- Видеокарта ----------
        step(
            "nvidia-panel",
            "Панель управления NVIDIA",
            "Открывает панель драйвера. Если панель не запускается, драйвер установлен неправильно — сначала поставьте драйвер ниже.",
            "Видеокарта",
            "tool",
            "Панель NVIDIA.exe",
            "",
            false,
        ),
        step(
            "nvidia-driver",
            "Драйвер NVIDIA",
            "Официальный поиск драйверов. Выберите свою модель, скачайте и поставьте с галочкой «Выполнить чистую установку».",
            "Видеокарта",
            "url",
            "https://www.nvidia.com/Download/index.aspx",
            "",
            false,
        ),
        step(
            "amd-driver",
            "Драйвер AMD",
            "Официальная страница поддержки AMD. Автоопределение найдёт вашу видеокарту и предложит подходящий пакет.",
            "Видеокарта",
            "url",
            "https://www.amd.com/en/support",
            "",
            false,
        ),
        step(
            "intel-driver",
            "Драйвер Intel",
            "Центр загрузок Intel: видеодрайверы, чипсет, Wi-Fi и Bluetooth для карт Intel.",
            "Видеокарта",
            "url",
            "https://www.intel.com/content/www/us/en/download-center/home.html",
            "",
            false,
        ),
        step(
            "ddu",
            "DDU — чистое удаление драйвера",
            "Display Driver Uninstaller полностью вычищает остатки драйвера видеокарты, если после обновления появились артефакты или чёрный экран. Запускайте в безопасном режиме, заранее скачав новый драйвер.",
            "Видеокарта",
            "tool",
            "DDU/Display Driver Uninstaller.exe",
            "",
            true,
        ),
        step(
            "nvidia-inspector",
            "NVIDIA Profile Inspector",
            "Тонкая настройка профилей драйвера NVIDIA: сглаживание, vsync, ограничение кадров для отдельных игр. Портативная утилита, установка не требуется.",
            "Видеокарта",
            "tool",
            "nvidiaProfileInspector/nvidiaProfileInspector.exe",
            "",
            true,
        ),
        step(
            "afterburner",
            "MSI Afterburner 4.6.7 beta",
            "Разгон и мониторинг видеокарты, оверлей с FPS и температурами. Работает с картами любых производителей, не только MSI.",
            "Видеокарта",
            "tool",
            "MSIAfterburnerSetup467Beta2.exe",
            "",
            true,
        ),
    ]
}

/// Directory where Tauri unpacks the bundled tools.
fn tools_dir(app: &tauri::AppHandle) -> Option<PathBuf> {
    use tauri::Manager;
    app.path()
        .resource_dir()
        .ok()
        .map(|p| p.join("resources").join("tools"))
}

/// Locates a bundled tool. Tauri flattens `resources/tools/**` on some builds,
/// so a nested path is retried by its file name before giving up.
fn resolve_tool(dir: &Path, target: &str) -> Option<PathBuf> {
    let direct = dir.join(target);
    if direct.exists() {
        return Some(direct);
    }
    let name = Path::new(target).file_name()?.to_string_lossy().to_string();
    // try one level down, then flat next to everything else
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.filter_map(|x| x.ok()) {
            let p = e.path();
            if p.is_dir() {
                let nested = p.join(&name);
                if nested.exists() {
                    return Some(nested);
                }
            }
        }
    }
    let flat = dir.join(&name);
    flat.exists().then_some(flat)
}

/// Opens a guide step: either a web page or a bundled utility.
pub fn run(app: &tauri::AppHandle, id: &str) -> Result<(), String> {
    let all = steps();
    let s = all
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| "Неизвестный шаг".to_string())?;

    if s.kind == "url" {
        return open_url(&s.target);
    }

    let dir = tools_dir(app).ok_or("Не удалось найти папку с утилитами")?;
    let exe = resolve_tool(&dir, &s.target).ok_or_else(|| {
        format!(
            "Файл утилиты не найден: {}",
            dir.join(&s.target).to_string_lossy()
        )
    })?;

    // utilities like NVIDIA Inspector load their data relative to the exe
    let mut cmd = std::process::Command::new(&exe);
    cmd.current_dir(exe.parent().unwrap_or(&dir));
    if !s.args.is_empty() {
        cmd.arg(&s.args);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Не удалось запустить: {}", e))
}

fn open_url(url: &str) -> Result<(), String> {
    // explorer.exe opens the default browser without shell-escaping problems
    std::process::Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Не удалось открыть ссылку: {}", e))
}

/// Reveals the folder with the bundled tools.
pub fn open_tools_folder(app: &tauri::AppHandle) -> Result<(), String> {
    let dir = tools_dir(app).ok_or("Не удалось найти папку с утилитами")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
