pub mod backup;
pub mod catalog;
pub mod clean;
pub mod diskmap;
pub mod elevate;
pub mod icons;
pub mod lang;
pub mod optimize;
pub mod programs;
pub mod report;
pub mod setup;
mod protected;
mod sizes;
pub mod startup;
pub mod update;

/// Dev-only hooks so the test binary can exercise the guard rails.
pub fn probe_protected(p: &std::path::Path) -> bool {
    protected::is_protected(p)
}
pub fn probe_is_program(p: &std::path::Path) -> bool {
    protected::looks_like_program(p)
}
pub fn probe_locked(p: &std::path::Path) -> bool {
    protected::is_locked(p)
}
pub fn probe_user_exceptions() -> Vec<std::path::PathBuf> {
    protected::user_exceptions()
}
pub fn probe_ensure_template() {
    protected::ensure_exceptions_template()
}

/// Dev-only hooks for the exceptions file, used by the test binary.
pub mod probe_exceptions {
    use super::protected;

    pub use protected::ExceptionEntry;

    pub fn ensure_template() {
        protected::ensure_exceptions_template()
    }
    pub fn list() -> Vec<ExceptionEntry> {
        protected::exceptions()
    }
    pub fn add(p: &str) -> Result<(), String> {
        protected::add_exception(p)
    }
    pub fn remove(p: &str) -> Result<(), String> {
        protected::remove_exception(p)
    }
}

use serde::Serialize;

#[derive(Serialize)]
struct Summary {
    free: u64,
    total: u64,
    used: u64,
    percent_used: f64,
}

#[tauri::command]
fn disk_summary() -> Summary {
    let drives = diskmap::drives();
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let d = drives
        .iter()
        .find(|x| x.letter.starts_with(&system))
        .or_else(|| drives.first());

    match d {
        Some(x) => Summary {
            free: x.free,
            total: x.total,
            used: x.total.saturating_sub(x.free),
            percent_used: if x.total > 0 {
                (x.total.saturating_sub(x.free)) as f64 / x.total as f64 * 100.0
            } else {
                0.0
            },
        },
        None => Summary {
            free: 0,
            total: 0,
            used: 0,
            percent_used: 0.0,
        },
    }
}

#[tauri::command]
async fn scan_junk(lang: Option<String>) -> Vec<clean::JunkGroup> {
    // the language decides the group titles and the per-folder explanations,
    // both of which are generated during the scan
    if let Some(l) = lang {
        lang::set(&l);
    }
    tauri::async_runtime::spawn_blocking(clean::scan)
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn delete_junk(paths: Vec<String>, permanent: bool) -> clean::CleanResult {
    tauri::async_runtime::spawn_blocking(move || clean::delete(paths, permanent))
        .await
        .unwrap_or(clean::CleanResult {
            freed: 0,
            removed: 0,
            failed: Vec::new(),
            requeued: 0,
            refused: 0,
            no_bin: 0,
            partial: 0,
        })
}

#[tauri::command]
async fn list_programs() -> Vec<programs::Program> {
    tauri::async_runtime::spawn_blocking(programs::list)
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn scan_leftovers(id: String) -> Result<programs::LeftoverScan, String> {
    tauri::async_runtime::spawn_blocking(move || programs::scan_leftovers(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn remove_leftovers_cmd(
    paths: Vec<String>,
    keys: Vec<String>,
) -> programs::CleanupResult {
    tauri::async_runtime::spawn_blocking(move || programs::remove_leftovers(paths, keys))
        .await
        .unwrap_or(programs::CleanupResult {
            freed: 0,
            removed: 0,
            failed: Vec::new(),
        })
}

#[tauri::command]
fn run_uninstaller(program_id: String, quiet: bool) -> Result<(), String> {
    programs::run_uninstaller(&program_id, quiet)
}

#[tauri::command]
fn open_registry_backups() -> Result<(), String> {
    let dir = programs::dirs_export_dir().ok_or("Не удалось открыть папку")?;
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn list_startup() -> Vec<startup::StartupEntry> {
    tauri::async_runtime::spawn_blocking(startup::list)
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn disable_startup(id: String) -> Result<(), String> {
    startup::disable(&id)
}

#[tauri::command]
fn restore_startup(id: String) -> Result<(), String> {
    startup::restore(&id)
}

#[tauri::command]
fn open_startup_location(id: String) {
    startup::open_location(&id)
}

#[derive(Serialize)]
struct ElevationStatus {
    elevated: bool,
}

#[tauri::command]
fn is_elevated() -> ElevationStatus {
    ElevationStatus {
        elevated: elevate::is_elevated(),
    }
}

#[tauri::command]
fn request_elevation() -> Result<(), String> {
    elevate::relaunch_elevated()
}

#[tauri::command]
async fn list_tweaks() -> Vec<optimize::TweakState> {
    tauri::async_runtime::spawn_blocking(optimize::list_tweaks)
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn apply_tweak(id: String) -> Result<(), String> {
    optimize::apply(&id)
}

#[tauri::command]
async fn revert_tweaks() -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(optimize::revert_all)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn journal_size() -> usize {
    optimize::journal_len()
}

/// Windows-level backup the user can reach before touching any tweak.
#[tauri::command]
async fn create_restore_point(description: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || backup::create_restore_point(&description))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn restore_point_available() -> bool {
    backup::restore_enabled()
}

/// The journal broken down by tweak, so the user can pick what to undo.
#[tauri::command]
fn journal_groups() -> Vec<optimize::JournalGroup> {
    optimize::journal_groups()
}

#[tauri::command]
async fn revert_tweaks_selected(ids: Vec<String>) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || optimize::revert_selected(&ids))
        .await
        .map_err(|e| e.to_string())?
}

/// Paths the cleaner must never touch, as shown on the settings screen.
#[tauri::command]
fn list_exceptions() -> Vec<protected::ExceptionEntry> {
    protected::exceptions()
}

#[tauri::command]
fn add_exception(path: String) -> Result<(), String> {
    protected::add_exception(&path)
}

#[tauri::command]
fn remove_exception(path: String) -> Result<(), String> {
    protected::remove_exception(&path)
}

#[tauri::command]
fn edit_exceptions_file() -> Result<(), String> {
    protected::edit_exceptions_file()
}

/// Address of the JSON update manifest, shown on the settings screen.
#[tauri::command]
fn update_manifest() -> String {
    update::manifest_url()
}

#[tauri::command]
fn set_update_manifest(url: String) -> Result<(), String> {
    update::set_manifest_url(&url)
}

#[tauri::command]
async fn check_update() -> Result<update::UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(update::check)
        .await
        .map_err(|e| e.to_string())?
}

/// Writes a plain-text report of the current state and returns its path.
#[tauri::command]
async fn save_report() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        crate::report::build().map(|(path, _)| path.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Icons for a batch of programs, as PNG data URIs keyed by program id.
#[tauri::command]
async fn program_icons() -> Vec<(String, String)> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut out = Vec::new();
        for p in programs::list() {
            let src = icons::program_icon_path(
                &p.icon_hint,
                &p.install_location,
                &p.uninstall_string,
            );
            if let Some(path) = src {
                if let Some(bytes) = icons::icon_png(&path) {
                    out.push((p.id, icons::to_data_uri(&bytes)));
                }
            }
        }
        out
    })
    .await
    .unwrap_or_default()
}

/// Icons for startup entries, keyed by entry id.
#[tauri::command]
async fn startup_icons() -> Vec<(String, String)> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut out = Vec::new();
        for e in startup::list() {
            if e.icon_hint.is_empty() {
                continue;
            }
            let path = std::path::PathBuf::from(&e.icon_hint);
            if let Some(bytes) = icons::icon_png(&path) {
                out.push((e.id, icons::to_data_uri(&bytes)));
            }
        }
        out
    })
    .await
    .unwrap_or_default()
}

/// Icon for any single file path (used by the disk map and the catalog).
#[tauri::command]
async fn icon_for(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        icons::icon_png(std::path::Path::new(&path)).map(|b| icons::to_data_uri(&b))
    })
    .await
    .unwrap_or(None)
}

#[tauri::command]
async fn catalog_apps() -> catalog::CatalogBundle {
    tauri::async_runtime::spawn_blocking(catalog::catalog)
        .await
        .unwrap_or(catalog::CatalogBundle {
            apps: Vec::new(),
            ready: false,
            error: String::new(),
        })
}

#[tauri::command]
async fn install_app(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || catalog::install(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_gpus() -> Vec<catalog::GpuInfo> {
    tauri::async_runtime::spawn_blocking(catalog::gpus)
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn catalog_icons() -> Vec<(String, String)> {
    tauri::async_runtime::spawn_blocking(catalog::installed_icons)
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn set_language(lang: String) {
    lang::set(&lang);
}

#[tauri::command]
fn setup_steps() -> Vec<setup::GuideStep> {
    setup::steps()
}

#[tauri::command]
fn run_setup_step(id: String) -> Result<(), String> {
    setup::run(&id)
}

/// Whether installing from the catalogue can work on this machine at all.
#[tauri::command]
async fn catalog_env() -> catalog::CatalogEnv {
    tauri::async_runtime::spawn_blocking(catalog::environment)
        .await
        .unwrap_or(catalog::CatalogEnv {
            winget: false,
            winget_path: String::new(),
            app_installer: false,
            msstore: false,
        })
}

#[tauri::command]
fn list_drives() -> Vec<diskmap::DriveInfo> {
    diskmap::drives()
}

#[derive(Serialize)]
struct LiveStats {
    cpu_percent: f32,
    ram_used: u64,
    ram_total: u64,
    ram_percent: f32,
    uptime_secs: u64,
    process_count: usize,
}

/// Live CPU/RAM sample for the real-time panel. Called every second by the UI.
#[tauri::command]
fn live_stats() -> LiveStats {
    static SYS: std::sync::OnceLock<std::sync::Mutex<sysinfo::System>> =
        std::sync::OnceLock::new();
    let lock = SYS.get_or_init(|| {
        let mut sys = sysinfo::System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        // "0 processes" happened because sysinfo only fills the list when the
        // process table is refreshed explicitly. Asking for nothing but the
        // process list keeps a one-second poll cheap.
        sys.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing(),
        );
        std::sync::Mutex::new(sys)
    });
    let mut sys = match lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );

    let ram_total = sys.total_memory();
    let ram_used = sys.used_memory();
    LiveStats {
        cpu_percent: sys.global_cpu_usage(),
        ram_used,
        ram_total,
        ram_percent: if ram_total > 0 {
            (ram_used as f32 / ram_total as f32) * 100.0
        } else {
            0.0
        },
        uptime_secs: sysinfo::System::uptime(),
        process_count: sys.processes().len(),
    }
}

/// Which of the given paths exist right now, so the UI can show cache growth
/// without running a full recursive scan.
#[tauri::command]
fn path_sizes(paths: Vec<String>) -> Vec<u64> {
    paths
        .iter()
        .map(|p| {
            let path = std::path::Path::new(p);
            if path.exists() {
                sizes::path_size(path)
            } else {
                0
            }
        })
        .collect()
}
#[tauri::command]
async fn scan_disk_tree(root: String, max_children: usize) -> Option<diskmap::DiskNode> {
    tauri::async_runtime::spawn_blocking(move || diskmap::tree(&root, max_children))
        .await
        .unwrap_or(None)
}

#[tauri::command]
fn open_folder(path: String) {
    diskmap::open_in_explorer(&path);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            disk_summary,
            scan_junk,
            delete_junk,
            list_programs,
            scan_leftovers,
            remove_leftovers_cmd,
            run_uninstaller,
            open_registry_backups,
            list_startup,
            disable_startup,
            restore_startup,
            open_startup_location,
            is_elevated,
            request_elevation,
            list_tweaks,
            apply_tweak,
            revert_tweaks,
            journal_size,
            create_restore_point,
            restore_point_available,
            journal_groups,
            revert_tweaks_selected,
            list_exceptions,
            add_exception,
            remove_exception,
            edit_exceptions_file,
            update_manifest,
            set_update_manifest,
            check_update,
            save_report,
            program_icons,
            startup_icons,
            icon_for,
            catalog_apps,
            catalog_icons,
            install_app,
            list_gpus,
            set_language,
            setup_steps,
            run_setup_step,
            catalog_env,
            live_stats,
            path_sizes,
            list_drives,
            scan_disk_tree,
            open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
