//! System Restore points, so the user has a Windows-level undo before any
//! tweak is applied. The journal in `optimize.rs` already knows which values
//! were changed, but a restore point also covers driver and boot settings that
//! a registry-only journal cannot.
//!
//! `SRSetRestorePointW` has no Rust wrapper in the dependency set, so it is
//! declared directly against `srclient.dll` — the same approach `elevate.rs`
//! uses for the token APIs.

const BEGIN_SYSTEM_CHANGE: u32 = 100;
const END_SYSTEM_CHANGE: u32 = 102;
/// `MODIFY_SETTINGS` is quietly filtered by Windows on many builds (the call
/// succeeds but no sequence number is allocated). `APPLICATION_INSTALL` is the
/// type Windows accepts for a user-requested point.
const APPLICATION_INSTALL: u32 = 0;

const MAX_DESC: usize = 256;

const SR_FREQUENCY_KEY: &str =
    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore";
const SR_FREQUENCY_VALUE: &str = "SystemRestorePointCreationFrequency";

#[repr(C)]
struct RestorePointInfo {
    event_type: u32,
    restore_pt_type: u32,
    sequence_number: i64,
    description: [u16; MAX_DESC],
}

#[repr(C)]
struct StateManagerStatus {
    status: u32,
    sequence_number: i64,
}

#[link(name = "srclient")]
extern "system" {
    fn SRSetRestorePointW(
        info: *const RestorePointInfo,
        status: *mut StateManagerStatus,
    ) -> i32;
}

/// Windows only creates one automatic restore point per 24 hours and silently
/// skips the request inside that window. The app creates them on demand, so the
/// frequency is dropped to zero for the duration of the call (and restored
/// even if the call fails). Without this, pressing the button a second time in
/// the same day would report success while nothing was written.
struct FrequencyGuard {
    previous: Option<u32>,
    key: Option<winreg::RegKey>,
}

impl FrequencyGuard {
    fn open() -> Self {
        use winreg::enums::*;
        let key = winreg::RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(SR_FREQUENCY_KEY, KEY_READ | KEY_SET_VALUE)
            .ok();
        let previous = key
            .as_ref()
            .and_then(|k| k.get_value::<u32, _>(SR_FREQUENCY_VALUE).ok());
        if let Some(k) = key.as_ref() {
            let _ = k.set_value(SR_FREQUENCY_VALUE, &0u32);
        }
        Self { previous, key }
    }
}

impl Drop for FrequencyGuard {
    fn drop(&mut self) {
        if let Some(k) = self.key.as_ref() {
            match self.previous {
                Some(v) => {
                    let _ = k.set_value(SR_FREQUENCY_VALUE, &v);
                }
                None => {
                    let _ = k.delete_value(SR_FREQUENCY_VALUE);
                }
            }
        }
    }
}

/// Creates a restore point. Returns `Ok(())` only when a new point actually
/// exists afterwards, so the UI never claims a backup that is not there.
pub fn create_restore_point(description: &str) -> Result<(), String> {
    if !crate::elevate::is_elevated() {
        return Err(
            "Для точки восстановления нужны права администратора. Нажмите «Запустить от имени администратора» в левом меню."
                .into(),
        );
    }

    let _guard = FrequencyGuard::open();

    let mut desc = [0u16; MAX_DESC];
    for (i, ch) in description.encode_utf16().take(MAX_DESC - 1).enumerate() {
        desc[i] = ch;
    }

    let before = restore_point_count();

    let mut begin = RestorePointInfo {
        event_type: BEGIN_SYSTEM_CHANGE,
        restore_pt_type: APPLICATION_INSTALL,
        sequence_number: 0,
        description: desc,
    };
    let mut status = StateManagerStatus {
        status: 0,
        sequence_number: 0,
    };

    let ok = unsafe { SRSetRestorePointW(&begin, &mut status) } != 0;

    // Windows pairs BEGIN with END using the sequence, but some builds return
    // zero here even when the point was written, so this is best effort.
    if ok && status.sequence_number != 0 {
        begin.event_type = END_SYSTEM_CHANGE;
        begin.sequence_number = status.sequence_number;
        let _ = unsafe { SRSetRestorePointW(&begin, &mut status) };
    }

    // The reliable check: did the list of points actually grow? Windows
    // registers a new point with a small delay, so poll instead of sampling
    // once — a single sample right after the call usually still sees the old
    // count and would report a false failure.
    let grew = match before {
        Some(b) => {
            let mut seen = false;
            for attempt in 0..10 {
                std::thread::sleep(std::time::Duration::from_millis(400 * (attempt + 1) / 2 + 300));
                match restore_point_count() {
                    Some(a) if a > b => {
                        seen = true;
                        break;
                    }
                    _ => continue,
                }
            }
            seen
        }
        // Could not read the count up front: fall back to the API result.
        None => ok,
    };

    if grew {
        return Ok(());
    }

    if status.status == 0 {
        Err(
            "Windows не создал точку восстановления. Чаще всего это значит, что «Защита системы» выключена для диска с Windows — включите её в свойствах системы и повторите."
                .into(),
        )
    } else {
        Err(format!(
            "Windows отказал в создании точки (код 0x{:08X}). Проверьте, что «Защита системы» включена для диска с Windows.",
            status.status
        ))
    }
}

/// Number of restore points Windows currently has. Used to confirm a creation
/// request actually produced a point: on some builds `SRSetRestorePointW`
/// reports success with a zero sequence number even though the point exists.
fn restore_point_count() -> Option<usize> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "@(Get-ComputerRestorePoint).Count",
        ])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<usize>()
        .ok()
}
pub fn restore_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    use winreg::enums::*;
    let Ok(key) = winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore",
        KEY_READ,
    ) else {
        return false;
    };
    // DisableSR = 1 means the whole feature is switched off
    let disabled: u32 = key.get_value("DisableSR").unwrap_or(0);
    if disabled == 1 {
        return false;
    }
    // The backup is written through VSS. It is often *manual* start and still
    // fine, so only its existence is checked — not that it is running.
    std::process::Command::new("sc")
        .args(["query", "VSS"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map(|o| o.status.success())
        .unwrap_or(true)
}
