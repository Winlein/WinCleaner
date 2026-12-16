//! One-click setup links.
//!
//! Every entry opens the vendor's own download page. Nothing is bundled and
//! nothing is executed from inside the app: the release contains only the code
//! in this repository.
//!
//! This is a deliberate change from earlier versions, which shipped third-party
//! installers (7-Zip, DDU, Afterburner, Autoruns, NVIDIA Inspector). Two of
//! those files had no digital signature and came from an unverifiable source,
//! so an antivirus had every right to flag the package. Downloading from the
//! vendor removes that doubt entirely — and shrinks the installer from 45 MB to
//! about 6 MB.

use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct GuideStep {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub category: String,
    /// Kept for the frontend contract; every step now opens a web page.
    pub kind: String,
    /// The address of the vendor's official download page.
    pub target: String,
    /// Unused now that nothing is launched directly, kept for the contract.
    pub args: String,
    /// true for steps that need administrator rights
    pub admin: bool,
}

fn step(
    id: &str,
    title: &str,
    desc: &str,
    category: &str,
    target: &str,
    admin: bool,
) -> GuideStep {
    GuideStep {
        id: id.into(),
        title: title.into(),
        desc: desc.into(),
        category: category.into(),
        kind: "url".into(),
        target: target.into(),
        args: String::new(),
        admin,
    }
}

/// The full guide, ordered the way a fresh Windows install should be prepared.
/// Every link points at the vendor's own page — no mirrors, no repacks.
pub fn steps() -> Vec<GuideStep> {
    vec![
        // ---------- Браузер и связь ----------
        step(
            "chrome",
            "Google Chrome",
            "Официальный установщик Chrome. После установки удалите Edge из автозагрузки — держать два браузера сразу незачем.",
            "Начните с этого",
            "https://www.google.com/chrome/",
            false,
        ),
        step(
            "discord",
            "Discord",
            "Мессенджер для голосового чата в играх. Официальная страница загрузки.",
            "Начните с этого",
            "https://discord.com/download",
            false,
        ),
        step(
            "teamspeak",
            "TeamSpeak 3",
            "Голосовой чат с низкой задержкой и собственными серверами. Страница загрузки клиента.",
            "Начните с этого",
            "https://www.teamspeak.com/en/downloads/",
            false,
        ),
        // ---------- Архивы и утилиты ----------
        step(
            "7zip",
            "7-Zip",
            "Архиватор, который открывает почти любой формат. Скачивайте с официального сайта: у него есть цифровая подпись, по ней видно, что файл не подменён.",
            "Утилиты",
            "https://www.7-zip.org/download.html",
            false,
        ),
        step(
            "autoruns",
            "Sysinternals Autoruns",
            "Показывает абсолютно всё, что запускается с системой: службы, задачи, расширения Проводника, драйверы. Мощнее любой вкладки автозагрузки — используйте, когда нужно найти скрытый автозапуск.",
            "Диагностика",
            "https://learn.microsoft.com/en-us/sysinternals/downloads/autoruns",
            true,
        ),
        step(
            "process-explorer",
            "Process Explorer",
            "Заменяет диспетчер задач: показывает, какой процесс держит файл или папку. Полезно, когда чистка сообщает, что папка занята.",
            "Диагностика",
            "https://learn.microsoft.com/en-us/sysinternals/downloads/process-explorer",
            true,
        ),
        // ---------- Видеокарта ----------
        step(
            "nvidia-driver",
            "Драйвер NVIDIA",
            "Официальный поиск драйверов. Выберите модель, скачайте и поставьте с галочкой «Выполнить чистую установку». Панель управления NVIDIA ставится вместе с драйвером.",
            "Видеокарта",
            "https://www.nvidia.com/Download/index.aspx",
            false,
        ),
        step(
            "amd-driver",
            "Драйвер AMD",
            "Официальная страница поддержки AMD. Автоопределение найдёт вашу видеокарту и предложит подходящий пакет.",
            "Видеокарта",
            "https://www.amd.com/en/support",
            false,
        ),
        step(
            "intel-driver",
            "Драйвер Intel",
            "Центр загрузок Intel: видеодрайверы, чипсет, Wi-Fi и Bluetooth для карт Intel.",
            "Видеокарта",
            "https://www.intel.com/content/www/us/en/download-center/home.html",
            false,
        ),
        step(
            "ddu",
            "DDU — чистое удаление драйвера",
            "Display Driver Uninstaller полностью вычищает остатки драйвера видеокарты, если после обновления появились артефакты или чёрный экран. Запускайте в безопасном режиме, заранее скачав новый драйвер.",
            "Видеокарта",
            "https://www.wagnardsoft.com/display-driver-uninstaller-DDU-",
            true,
        ),
        step(
            "nvidia-inspector",
            "NVIDIA Profile Inspector",
            "Тонкая настройка профилей драйвера: сглаживание, vsync, ограничение кадров для отдельных игр. Проверяйте цифровую подпись файла перед запуском — версии с файлопомоек попадаются с дополнениями.",
            "Видеокарта",
            "https://github.com/Orbmu2k/nvidiaProfileInspector/releases",
            true,
        ),
        step(
            "afterburner",
            "MSI Afterburner",
            "Разгон и мониторинг видеокарты, оверлей с FPS и температурами. Работает с картами любых производителей, не только MSI.",
            "Видеокарта",
            "https://www.msi.com/Landing/afterburner",
            true,
        ),
    ]
}

/// Opens a step in the default browser.
pub fn run(id: &str) -> Result<(), String> {
    let all = steps();
    let s = all
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| "Неизвестный шаг".to_string())?;
    open_url(&s.target)
}

fn open_url(url: &str) -> Result<(), String> {
    // rundll32 hands the address to the default browser without shell quoting
    std::process::Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Не удалось открыть ссылку: {}", e))
}
