use serde::Serialize;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use walkdir::WalkDir;

#[link(name = "kernel32")]
extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetDiskFreeSpaceExW(
        dir: *const u16,
        free_to_caller: *mut u64,
        total: *mut u64,
        total_free: *mut u64,
    ) -> i32;
    fn GetVolumeInformationW(
        root: *const u16,
        label: *mut u16,
        label_len: u32,
        serial: *mut u32,
        max_len: *mut u32,
        flags: *mut u32,
        fs: *mut u16,
        fs_len: u32,
    ) -> i32;
}

const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_REMOTE: u32 = 4;

#[derive(Serialize, Clone)]
pub struct DriveInfo {
    pub letter: String,
    pub label: String,
    pub total: u64,
    pub free: u64,
    pub fs: String,
}

#[derive(Serialize, Clone)]
pub struct DiskNode {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub children: Vec<DiskNode>,
    /// How many entries actually exist in this folder, before the display
    /// limit. Lets the UI say "largest 60 of 116" instead of silently hiding
    /// half the disk.
    pub child_total: usize,
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Turns a bare drive letter into a root path.
///
/// `Path::new("D:")` is *not* the root of D: — Windows reads it as "the current
/// directory on drive D", which for a GUI app is wherever the process started.
/// That made the disk map show its own installation folder and made
/// `explorer.exe D:` open Documents instead of the drive.
pub(crate) fn normalize_root(root: &str) -> String {
    let r = root.trim();
    let b = r.as_bytes();
    if b.len() == 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        format!("{}\\", r)
    } else {
        r.to_string()
    }
}

/// Every local volume, found through Win32 rather than a hard-coded list, so
/// the drive picker works on any machine layout (one disk or eight).
pub fn drives() -> Vec<DriveInfo> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();

    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root_str = format!("{}:\\", letter);
        let root = wide(&root_str);

        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        // network shares report no reliable free space and are not junk targets
        if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE && kind != DRIVE_REMOTE {
            continue;
        }

        let mut free_to_caller: u64 = 0;
        let mut total: u64 = 0;
        let mut total_free: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                root.as_ptr(),
                &mut free_to_caller,
                &mut total,
                &mut total_free,
            )
        };
        // a card reader with no card inserted answers false and reports 0
        if ok == 0 || total == 0 {
            continue;
        }

        let mut label = [0u16; 128];
        let mut fs = [0u16; 32];
        let mut serial: u32 = 0;
        let mut max_len: u32 = 0;
        let mut flags: u32 = 0;
        let has_info = unsafe {
            GetVolumeInformationW(
                root.as_ptr(),
                label.as_mut_ptr(),
                label.len() as u32,
                &mut serial,
                &mut max_len,
                &mut flags,
                fs.as_mut_ptr(),
                fs.len() as u32,
            )
        };
        let read = |buf: &[u16]| -> String {
            let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..end])
        };
        let label_str = if has_info != 0 { read(&label) } else { String::new() };
        let fs_str = if has_info != 0 { read(&fs) } else { String::new() };

        out.push(DriveInfo {
            letter: format!("{}:", letter),
            label: label_str,
            total,
            free: total_free,
            fs: fs_str,
        });
    }

    out.sort_by(|a, b| a.letter.cmp(&b.letter));
    out
}

/// Builds a size tree one level deep. Deeper levels are fetched on demand, so
/// drilling into a folder always shows its real contents instead of the empty
/// placeholder the old fixed-depth scan produced.
pub fn tree(root: &str, max_children: usize) -> Option<DiskNode> {
    // `D:` alone means "current directory on D:", not the drive root.
    let root = normalize_root(root);
    let root_path = Path::new(&root);
    if !root_path.exists() {
        return None;
    }
    let root_name = root.clone();
    let (children, child_total) = scan_dir(root_path, max_children);
    let total: u64 = children.iter().map(|c| c.size).sum();
    Some(DiskNode {
        name: root_name.clone(),
        path: root_name,
        size: total,
        is_dir: true,
        children,
        child_total,
    })
}

/// Lists one level of a folder. Returns the visible children plus the real
/// number of entries, before the display limit.
fn scan_dir(dir: &Path, max_children: usize) -> (Vec<DiskNode>, usize) {
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return (Vec::new(), 0),
    };
    let mut nodes: Vec<DiskNode> = Vec::new();
    let mut seen = 0usize;

    for entry in rd.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let md = match std::fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        // skip reparse points (junctions, symlinks) to avoid infinite loops
        if md.file_type().is_symlink() {
            continue;
        }
        seen += 1;
        if md.is_file() {
            if md.len() > 1024 * 1024 {
                nodes.push(DiskNode {
                    name,
                    path: path.to_string_lossy().to_string(),
                    size: md.len(),
                    is_dir: false,
                    children: Vec::new(),
                    child_total: 0,
                });
            }
            continue;
        }
        let size = dir_size(&path);
        nodes.push(DiskNode {
            name,
            path: path.to_string_lossy().to_string(),
            size,
            is_dir: true,
            children: Vec::new(),
            child_total: 0,
        });
    }

    nodes.sort_by(|a, b| b.size.cmp(&a.size));
    nodes.truncate(max_children);
    (nodes, seen)
}

/// Total bytes in a folder, walking to any depth.
///
/// The previous cap of 12 levels silently undercounted deep trees — a profile
/// folder with `AppData\Local\Packages\...\LocalState\...` easily exceeds that,
/// which is why the numbers did not match what Explorer shows.
fn dir_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    for entry in WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if let Ok(m) = entry.metadata() {
            if m.is_file() {
                total += m.len();
            }
        }
    }
    total
}

pub fn open_in_explorer(path: &str) {
    // `explorer.exe D:` opens the Documents folder, because a bare drive letter
    // means "current directory on D:" — which resolution differs from Explorer's
    // own idea of the current directory. A trailing backslash is unambiguous.
    let target = normalize_root(path);
    let _ = std::process::Command::new("explorer.exe")
        .arg(target)
        .spawn();
}
