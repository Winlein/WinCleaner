use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;

const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_ELEVATION: i32 = 20;

#[repr(C)]
struct TokenElevation {
    token_is_elevated: u32,
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
    fn GetTokenInformation(
        token: *mut c_void,
        class: i32,
        info: *mut c_void,
        len: u32,
        ret: *mut u32,
    ) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: *mut c_void,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> *mut c_void;
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// True when the process runs with an elevated (administrator) token.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token: *mut c_void = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut info = TokenElevation {
            token_is_elevated: 0,
        };
        let mut ret: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION,
            &mut info as *mut _ as *mut c_void,
            std::mem::size_of::<TokenElevation>() as u32,
            &mut ret,
        );
        CloseHandle(token);
        ok != 0 && info.token_is_elevated != 0
    }
}

/// Re-launches the app through the UAC prompt and exits the current process.
/// Returns an error only when the prompt itself failed or was declined.
pub fn relaunch_elevated() -> Result<(), String> {
    if is_elevated() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| format!("Не удалось найти файл: {}", e))?;
    let exe_w: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let op = wide("runas");
    let dir = exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir_w = wide(&dir);

    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            exe_w.as_ptr(),
            std::ptr::null(),
            dir_w.as_ptr(),
            1,
        )
    } as isize;

    // ShellExecuteW returns a value > 32 on success.
    if rc > 32 {
        std::process::exit(0);
    }
    Err(match rc {
        5 => "Запрос прав отклонён".to_string(),
        2 => "Файл программы не найден".to_string(),
        _ => format!("Не удалось запросить права (код {})", rc),
    })
}
