import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export interface JunkItem {
  id: string;
  name: string;
  path: string;
  size: number;
  kind: string;
  admin: boolean;
  risky: boolean;
  locked: boolean;
  drive: string;
  desc: string;
}

export interface JunkGroup {
  id: string;
  name: string;
  hint: string;
  items: JunkItem[];
  total: number;
  risky: boolean;
}

export interface CleanResult {
  freed: number;
  removed: number;
  failed: string[];
  requeued: number;
  refused: number;
  no_bin: number;
  partial: number;
}

/** What the install machinery can do on this machine. */
export interface CatalogEnv {
  winget: boolean;
  winget_path: string;
  app_installer: boolean;
  msstore: boolean;
}

/** Result of checking the update manifest. */
export interface UpdateInfo {
  current: string;
  latest: string;
  available: boolean;
  url: string;
  notes: string;
}

/** One path the cleaner must never touch. */export interface ExceptionEntry {
  /** Raw line from the file, variables intact. */
  raw: string;
  /** Same line with `%VARS%` expanded. */
  resolved: string;
  exists: boolean;
  is_dir: boolean;
}

/** One tweak's entries in the undo journal. */
export interface JournalGroup {
  id: string;
  count: number;
  /** Unix seconds as a string, as written by the backend. */
  time: string;
}

export interface Program {
  id: string;
  name: string;
  version: string;
  publisher: string;
  install_location: string;
  uninstall_string: string;
  quiet_uninstall: string;
  size_kb: number;
  hive: string;
  key_path: string;
  icon_hint: string;
  install_date: string;
}

export interface Leftover {
  kind: string;
  path: string;
  size: number;
}

export interface LeftoverScan {
  files: Leftover[];
  keys: Leftover[];
  registry_backup: string;
}

export interface CleanupResult {
  freed: number;
  removed: number;
  failed: string[];
}

export interface StartupEntry {
  id: string;
  name: string;
  command: string;
  location: string;
  source: string;
  enabled: boolean;
  file_exists: boolean;
  restorable: boolean;
  icon_hint: string;
  risk: string;
  advice: string;
}

export interface CatalogApp {
  id: string;
  name: string;
  group: string;
  note: string;
  installed: boolean;
}

export interface CatalogBundle {
  apps: CatalogApp[];
  ready: boolean;
  error: string;
}

export interface GpuInfo {
  name: string;
  vendor: string;
  driver_version: string;
  driver_date: string;
  driver_url: string;
  download_name: string;
}

export interface GuideStep {
  id: string;
  title: string;
  desc: string;
  category: string;
  kind: string;
  target: string;
  args: string;
  admin: boolean;
}

export interface LiveStats {  cpu_percent: number;
  ram_used: number;
  ram_total: number;
  ram_percent: number;
  uptime_secs: number;
  process_count: number;
}

export interface ElevationStatus {
  elevated: boolean;
}

export interface TweakState {
  id: string;
  title: string;
  category: string;
  why: string;
  gain: string;
  risk: string;
  reboot: boolean;
  state: string;
  detail: string;
}

export interface DriveInfo {
  letter: string;
  label: string;
  total: number;
  free: number;
  fs: string;
}

export interface DiskNode {
  name: string;
  path: string;
  size: number;
  is_dir: boolean;
  children: DiskNode[];
  /** Entries actually present, before the display limit was applied. */
  child_total: number;
}

export interface Summary {
  free: number;
  total: number;
  used: number;
  percent_used: number;
}

export const api = {
  summary: () => invoke<Summary>("disk_summary"),
  scanJunk: (lang?: string) => invoke<JunkGroup[]>("scan_junk", { lang }),
  deleteJunk: (paths: string[], permanent: boolean) =>
    invoke<CleanResult>("delete_junk", { paths, permanent }),
  programs: () => invoke<Program[]>("list_programs"),
  scanLeftovers: (id: string) =>
    invoke<LeftoverScan>("scan_leftovers", { id }),
  removeLeftovers: (paths: string[], keys: string[]) =>
    invoke<CleanupResult>("remove_leftovers_cmd", { paths, keys }),
  runUninstaller: (programId: string, quiet: boolean) =>
    invoke<void>("run_uninstaller", { programId, quiet }),
  openRegistryBackups: () => invoke<void>("open_registry_backups"),
  startup: () => invoke<StartupEntry[]>("list_startup"),
  disableStartup: (id: string) => invoke<void>("disable_startup", { id }),
  restoreStartup: (id: string) => invoke<void>("restore_startup", { id }),
  openStartupLocation: (id: string) =>
    invoke<void>("open_startup_location", { id }),
  isElevated: () => invoke<ElevationStatus>("is_elevated"),
  requestElevation: () => invoke<void>("request_elevation"),
  tweaks: () => invoke<TweakState[]>("list_tweaks"),
  applyTweak: (id: string) => invoke<void>("apply_tweak", { id }),
  revertTweaks: () => invoke<number>("revert_tweaks"),
  journalSize: () => invoke<number>("journal_size"),
  journalGroups: () => invoke<JournalGroup[]>("journal_groups"),
  revertTweaksSelected: (ids: string[]) =>
    invoke<number>("revert_tweaks_selected", { ids }),
  listExceptions: () => invoke<ExceptionEntry[]>("list_exceptions"),
  addException: (path: string) => invoke<void>("add_exception", { path }),
  removeException: (path: string) => invoke<void>("remove_exception", { path }),
  editExceptionsFile: () => invoke<void>("edit_exceptions_file"),
  updateManifest: () => invoke<string>("update_manifest"),
  setUpdateManifest: (url: string) =>
    invoke<void>("set_update_manifest", { url }),
  checkUpdate: () => invoke<UpdateInfo>("check_update"),
  saveReport: () => invoke<string>("save_report"),
  createRestorePoint: (description: string) =>
    invoke<void>("create_restore_point", { description }),
  restorePointAvailable: () => invoke<boolean>("restore_point_available"),
  programIcons: () => invoke<[string, string][]>("program_icons"),
  startupIcons: () => invoke<[string, string][]>("startup_icons"),
  iconFor: (path: string) => invoke<string | null>("icon_for", { path }),
  catalogApps: () => invoke<CatalogBundle>("catalog_apps"),
  catalogIcons: () => invoke<[string, string][]>("catalog_icons"),
  installApp: (id: string) => invoke<void>("install_app", { id }),
  listGpus: () => invoke<GpuInfo[]>("list_gpus"),
  liveStats: () => invoke<LiveStats>("live_stats"),
  pathSizes: (paths: string[]) => invoke<number[]>("path_sizes", { paths }),
  setupSteps: () => invoke<GuideStep[]>("setup_steps"),
  runSetupStep: (id: string) => invoke<void>("run_setup_step", { id }),
  catalogEnv: () => invoke<CatalogEnv>("catalog_env"),
  drives: () => invoke<DriveInfo[]>("list_drives"),
  diskTree: (root: string, maxChildren = 40) =>
    invoke<DiskNode | null>("scan_disk_tree", { root, maxChildren }),
  openFolder: (path: string) => invoke<void>("open_folder", { path }),
};

const win = getCurrentWindow();

export const windowCtl = {
  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  close: () => win.close(),
};
