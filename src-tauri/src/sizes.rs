use std::path::Path;
use walkdir::WalkDir;

/// Total bytes occupied by a path (recursive for directories).
pub fn path_size(path: &Path) -> u64 {
    let md = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if md.is_file() {
        return md.len();
    }
    let mut total: u64 = 0;
    for entry in WalkDir::new(path)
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

/// Deletes a file or directory, returning the number of bytes freed.
/// Locked / permission-denied entries are skipped instead of aborting.
pub fn remove_path(path: &Path) -> u64 {
    let md = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return 0,
    };

    if md.is_file() {
        let size = md.len();
        return match std::fs::remove_file(path) {
            Ok(_) => size,
            Err(_) => 0,
        };
    }

    if md.file_type().is_symlink() {
        // A directory junction/symlink must be unlinked with `remove_dir`;
        // `remove_file` fails on it and would leave the reparse point behind.
        let is_dir = std::fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false);
        let _ = if is_dir {
            std::fs::remove_dir(path)
        } else {
            std::fs::remove_file(path)
        };
        return 0;
    }

    // `remove_dir_all` unlinks nested symlinks/junctions instead of following
    // them (Rust >= 1.63), so a cache folder that links to user data stays safe.
    let size = path_size(path);
    match std::fs::remove_dir_all(path) {
        Ok(_) => size,
        Err(_) => {
            // read-only attributes are a common cause; retry once after clearing
            clear_readonly(path);
            if std::fs::remove_dir_all(path).is_ok() {
                return size;
            }
            // partial removal still frees something; recompute what is left
            let left = path_size(path);
            size.saturating_sub(left)
        }
    }
}

/// Read-only attributes block `remove_dir_all` on Windows, so clear them first.
fn clear_readonly(path: &Path) {
    if let Ok(md) = std::fs::metadata(path) {
        let mut perms = md.permissions();
        if perms.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
}
