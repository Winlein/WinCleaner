use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegKey;

/// One change made to the system, so it can be undone later.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind")]
pub enum JournalEntry {
    /// A registry value was written or removed
    Reg {
        tweak: String,
        hive: String,
        path: String,
        name: String,
        /// None = the value did not exist before
        old: Option<RegValue>,
        time: String,
    },
    /// The active power scheme was switched
    Scheme {
        tweak: String,
        old: String,
        time: String,
    },
    /// A power setting (AC value) was changed. These live outside the normal
    /// registry tree and are written through `powercfg`, so they need their own
    /// entry — without it USB/PCIe/HDD power tweaks were impossible to undo.
    Power {
        tweak: String,
        /// Power setting subgroup GUID
        sub: String,
        /// Individual setting GUID
        setting: String,
        /// None = the setting had no value before (Windows default applies)
        old: Option<u32>,
        time: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RegValue {
    pub kind: String,
    pub data: String,
}

#[derive(Serialize, Clone)]
pub struct TweakState {
    pub id: String,
    pub title: String,
    pub category: String,
    pub why: String,
    pub gain: String,
    /// low | medium
    pub risk: String,
    pub reboot: bool,
    /// ok | todo | info
    pub state: String,
    pub detail: String,
}

pub fn journal_path() -> Option<PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    let dir = PathBuf::from(base).join("WinCleaner");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("journal.json"))
}

fn read_journal() -> Vec<JournalEntry> {
    let Some(p) = journal_path() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn write_journal(entries: &[JournalEntry]) -> Result<(), String> {
    let p = journal_path().ok_or("Не удалось открыть папку настроек")?;
    let text = serde_json::to_string_pretty(entries).map_err(|e| e.to_string())?;
    std::fs::write(p, text).map_err(|e| format!("Не удалось записать журнал: {}", e))
}

fn append_journal(entry: JournalEntry) -> Result<(), String> {
    let mut all = read_journal();
    all.push(entry);
    write_journal(&all)
}

pub fn journal_len() -> usize {
    read_journal().len()
}

// ---------- registry helpers ------------------------------------------------

fn hive_of(name: &str) -> Option<RegKey> {
    match name {
        "HKCU" => Some(RegKey::predef(HKEY_CURRENT_USER)),
        "HKLM" => Some(RegKey::predef(HKEY_LOCAL_MACHINE)),
        _ => None,
    }
}

fn read_reg(hive: &str, path: &str, name: &str) -> Option<RegValue> {
    let hk = hive_of(hive)?;
    let key = hk.open_subkey_with_flags(path, KEY_READ).ok()?;
    // try each type in turn
    if let Ok(v) = key.get_value::<u32, _>(name) {
        return Some(RegValue {
            kind: "dword".into(),
            data: v.to_string(),
        });
    }
    if let Ok(v) = key.get_value::<String, _>(name) {
        return Some(RegValue {
            kind: "string".into(),
            data: v,
        });
    }
    None
}

fn write_reg(hive: &str, path: &str, name: &str, value: &RegValue) -> Result<(), String> {
    let hk = hive_of(hive).ok_or("Неизвестная ветка реестра")?;
    let (key, _) = hk
        .create_subkey(path)
        .map_err(|e| format!("Нет доступа к реестру: {}", e))?;
    match value.kind.as_str() {
        "dword" => {
            let n: u32 = value
                .data
                .parse()
                .map_err(|_| "Некорректное число".to_string())?;
            key.set_value(name, &n)
                .map_err(|e| format!("Не удалось записать значение: {}", e))
        }
        _ => key
            .set_value(name, &value.data)
            .map_err(|e| format!("Не удалось записать значение: {}", e)),
    }
}

fn delete_reg(hive: &str, path: &str, name: &str) -> Result<(), String> {
    let hk = hive_of(hive).ok_or("Неизвестная ветка реестра")?;
    let key = hk
        .open_subkey_with_flags(path, KEY_SET_VALUE)
        .map_err(|e| format!("Нет доступа: {}", e))?;
    key.delete_value(name)
        .map_err(|e| format!("Не удалось удалить значение: {}", e))
}

/// Writes a value and records the old one in the journal.
fn set_checked(hive: &str, path: &str, name: &str, value: &RegValue, tweak: &str) -> Result<(), String> {
    let old = read_reg(hive, path, name);
    write_reg(hive, path, name, value)?;
    append_journal(JournalEntry::Reg {
        tweak: tweak.to_string(),
        hive: hive.to_string(),
        path: path.to_string(),
        name: name.to_string(),
        old,
        time: now_string(),
    })?;
    Ok(())
}

fn set_dword(hive: &str, path: &str, name: &str, value: u32, tweak: &str) -> Result<(), String> {
    set_checked(
        hive,
        path,
        name,
        &RegValue {
            kind: "dword".into(),
            data: value.to_string(),
        },
        tweak,
    )
}

fn set_string(hive: &str, path: &str, name: &str, value: &str, tweak: &str) -> Result<(), String> {
    set_checked(
        hive,
        path,
        name,
        &RegValue {
            kind: "string".into(),
            data: value.to_string(),
        },
        tweak,
    )
}

fn now_string() -> String {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    s.to_string()
}

// ---------- powercfg --------------------------------------------------------

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new(cmd)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

fn active_scheme() -> Option<String> {
    let out = run("powercfg", &["/getactivescheme"])?;
    out.split_whitespace()
        .map(|t| t.trim_matches(|c| c == '(' || c == ')' || c == '{' || c == '}'))
        .find(|t| re_is_guid(t))
        .map(|s| s.to_string())
}

fn re_is_guid(s: &str) -> bool {
    if s.len() != 36 {
        return false;
    }
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 5
        && [8, 4, 4, 4, 12]
            .iter()
            .zip(&parts)
            .all(|(len, p)| p.len() == *len && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Power scheme GUIDs known to every Windows build.
const SCHEME_HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
/// Template hidden in the OS; `powercfg -duplicatescheme` materialises it.
const SCHEME_ULTIMATE_TEMPLATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

/// Finds "Ultimate Performance" among existing schemes. Read-only: it must not
/// create anything, because the tweak list calls this on every refresh.
fn ultimate_scheme_existing() -> Option<String> {
    let list = run("powercfg", &["/list"])?;
    for line in list.lines() {
        let low = line.to_lowercase();
        if low.contains("максимальная производительность") || low.contains("ultimate performance") {
            return line
                .split(|c: char| c == '(' || c == ')' || c == '{' || c == '}' || c.is_whitespace())
                .find(|t| re_is_guid(t))
                .map(|s| s.to_string());
        }
    }
    None
}

/// Same as above, but materialises the scheme from the hidden template when it
/// does not exist yet. Only call this from an explicit user action.
fn ultimate_scheme() -> Option<String> {
    if let Some(g) = ultimate_scheme_existing() {
        return Some(g);
    }
    let out = run("powercfg", &["-duplicatescheme", SCHEME_ULTIMATE_TEMPLATE])?;
    out.split_whitespace()
        .map(|t| t.trim_matches(|c| c == '(' || c == ')' || c == '{' || c == '}'))
        .find(|t| re_is_guid(t) && !t.eq_ignore_ascii_case(SCHEME_ULTIMATE_TEMPLATE))
        .map(|s| s.to_string())
}

// ---------- tweak checks ----------------------------------------------------

/// Small helper to build a TweakState with less noise.
macro_rules! tw {
    ($id:expr, $title:expr, $cat:expr, $why:expr, $gain:expr, $risk:expr, $reboot:expr, $state:expr, $detail:expr) => {
        TweakState {
            id: $id.into(),
            title: $title.into(),
            category: $cat.into(),
            why: $why.into(),
            gain: $gain.into(),
            risk: $risk.into(),
            reboot: $reboot,
            state: $state.into(),
            detail: $detail.into(),
        }
    };
}

/// Hidden power settings that the "Power plan unlock" file reveals.
/// Attributes=2 makes a setting visible in the classic Power Options panel.
const POWER_UNLOCK: [&str; 27] = [
    r"19cbb8fa-5279-450e-9fac-8a3d5fedd0c1\12bbebe6-58d6-4636-95bb-3217ef867c1a",
    r"245d8541-3943-4422-b025-13a784f679b7",
    r"2a737441-1930-4402-8d77-b2bebba308a3\0853a681-27c8-4100-a2fd-82013e970683",
    r"2a737441-1930-4402-8d77-b2bebba308a3\48e6b7a6-50f5-4782-a5d4-53bb8f07e226",
    r"2a737441-1930-4402-8d77-b2bebba308a3\d4e98f31-5ffe-4ce1-be31-1b38b384c009",
    r"44f3beca-a7c0-460e-9df2-bb8b99e0cba6\3619c3f2-afb2-4afc-b0e9-e7fef372de36",
    r"4faab71a-92e5-4726-b531-224559672d19",
    r"501a4d13-42af-4429-9fd1-a8218c268e20\ee12f906-d277-404b-b6da-e5fa1a576df5",
    r"5FB4938D-1EE8-4b0f-9A3C-5036B0AB995C\DD848B2A-8A5D-4451-9AE2-39CD41658F6C",
    r"68AFB2D9-EE95-47A8-8F50-4115088073B1",
    r"F15576E8-98B7-4186-B944-EAFA664402D9",
    r"8619B916-E004-4dd8-9B66-DAE86F806698\468FE7E5-1158-46EC-88BC-5B96C9E44FD0",
    r"8619B916-E004-4dd8-9B66-DAE86F806698\49CB11A5-56E2-4AFB-9D38-3DF47872E21B",
    r"8619B916-E004-4dd8-9B66-DAE86F806698\60C07FE1-0556-45CF-9903-D56E32210242",
    r"8619B916-E004-4dd8-9B66-DAE86F806698\82011705-FB95-4D46-8D35-4042B1D20DEF",
    r"8619B916-E004-4dd8-9B66-DAE86F806698\9FE527BE-1B70-48DA-930D-7BCF17B44990",
    r"8619B916-E004-4dd8-9B66-DAE86F806698\C763EE92-71E8-4127-84EB-F6ED043A3E3D",
    r"9596FB26-9850-41fd-AC3E-F7C3C00AFD4B\03680956-93BC-4294-BBA6-4E0F09BB717F",
    r"9596FB26-9850-41fd-AC3E-F7C3C00AFD4B\10778347-1370-4ee0-8bbd-33bdacaade49",
    r"9596FB26-9850-41fd-AC3E-F7C3C00AFD4B\34C7B99F-9A6D-4b3c-8DC7-B6693B78CEF4",
    r"DE830923-A562-41AF-A086-E3A2C6BAD2DA\13D09884-F74E-474A-A852-B6BDE8AD03A8",
    r"DE830923-A562-41AF-A086-E3A2C6BAD2DA\5C5BB349-AD29-4ee2-9D0B-2B25270F7A81",
    r"DE830923-A562-41AF-A086-E3A2C6BAD2DA\E69653CA-CF7F-4F05-AA73-CB833FA90AD4",
    r"54533251-82be-4824-96c1-47b60b740d00\75b0ae3f-bce0-45a7-8c89-c9611c25e100",
    r"54533251-82be-4824-96c1-47b60b740d00\893dee8e-2bef-41e0-89c6-b55d0929964c",
    r"54533251-82be-4824-96c1-47b60b740d00\94D3A615-A899-4AC5-AE2B-E4D8F634367F",
    r"54533251-82be-4824-96c1-47b60b740d00\bc5038f7-23e0-4960-96da-33abaf5935ec",
];

const POWER_SETTINGS_ROOT: &str = r"SYSTEM\CurrentControlSet\Control\Power\PowerSettings";

/// Counts how many of the listed power settings exist on this machine.
/// Different hardware exposes different subgroups, so totals differ per PC.
pub fn existing_power_settings() -> usize {
    let hk = RegKey::predef(HKEY_LOCAL_MACHINE);
    POWER_UNLOCK
        .iter()
        .filter(|sub| {
            let path = format!(r"{}\{}", POWER_SETTINGS_ROOT, sub);
            hk.open_subkey_with_flags(&path, KEY_READ).is_ok()
        })
        .count()
}

/// Counts how many of the listed power settings are still hidden.
pub fn hidden_power_settings() -> usize {
    let hk = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut hidden = 0usize;
    for sub in POWER_UNLOCK {
        let path = format!(r"{}\{}", POWER_SETTINGS_ROOT, sub);
        match hk.open_subkey_with_flags(&path, KEY_READ) {
            Ok(k) => {
                let attrs: u32 = k.get_value("Attributes").unwrap_or(0);
                if attrs != 2 {
                    hidden += 1;
                }
            }
            Err(_) => {
                // setting does not exist on this hardware — not our concern
            }
        }
    }
    hidden
}

/// Reveals the hidden settings by writing Attributes=2, with journal entries.
fn unlock_power_settings() -> Result<usize, String> {
    let hk = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut changed = 0usize;
    for sub in POWER_UNLOCK {
        let path = format!(r"{}\{}", POWER_SETTINGS_ROOT, sub);
        // only touch settings that exist on this machine
        if hk.open_subkey_with_flags(&path, KEY_READ).is_err() {
            continue;
        }
        let already = read_reg("HKLM", &path, "Attributes")
            .map(|v| v.data == "2")
            .unwrap_or(false);
        if already {
            continue;
        }
        set_dword("HKLM", &path, "Attributes", 2, "power-unlock")?;
        changed += 1;
    }
    Ok(changed)
}

pub fn list_tweaks() -> Vec<TweakState> {
    let mut out = Vec::new();

    // ---------- Питание ----------
    let scheme = active_scheme().unwrap_or_default();
    let ultimate = ultimate_scheme_existing().unwrap_or_default();
    let high_perf = SCHEME_HIGH_PERF;
    let (st, det) = if !ultimate.is_empty() && scheme.eq_ignore_ascii_case(&ultimate) {
        ("ok", "Максимальная производительность".to_string())
    } else if scheme.eq_ignore_ascii_case(high_perf) {
        ("todo", "Высокая производительность — можно выше".to_string())
    } else if scheme.is_empty() {
        ("info", "Не удалось определить схему".to_string())
    } else {
        ("todo", format!("Активна схема {}", &scheme[..8.min(scheme.len())]))
    };
    out.push(tw!(
        "power-scheme",
        "Схема питания: максимальная производительность",
        "Питание",
        "Сбалансированная схема снижает частоты CPU/PCIe в простое и не всегда успевает поднять их в игре.",
        "Стабильный буст CPU, меньше просадок 1% low",
        "low",
        false,
        st,
        det
    ));

    // PCIe ASPM
    let aspm = read_power_value(
        "501a4d13-42af-4429-9fd1-a8218c268e20",
        "ee12f906-d277-404b-b6da-e5fa1a576df5",
    );
    let (st, det) = match aspm {
        Some(0) => ("ok", "Выключено (Off)".to_string()),
        Some(v) => ("todo", format!("Включено (значение {})", v)),
        None => ("info", "Настройка недоступна в схеме".to_string()),
    };
    out.push(tw!(
        "power-pcie-aspm",
        "PCIe: отключить энергосбережение линии (ASPM Off)",
        "Питание",
        "Экономия энергии на линии PCIe добавляет микро-задержки GPU и NVMe.",
        "Ровнее frametime, отзывчивее видеокарта и SSD",
        "low",
        false,
        st,
        det
    ));

    // USB selective suspend
    let usb = read_power_value(
        "2a737441-1930-4402-8d77-b2bebba308a3",
        "48e6b7a6-50f5-4782-a5d4-53bb8f07e226",
    );
    let (st, det) = match usb {
        Some(0) => ("ok", "Выключено".to_string()),
        Some(_) => ("todo", "Включено — порты могут уходить в сон".to_string()),
        None => ("info", "Настройка недоступна".to_string()),
    };
    out.push(tw!(
        "power-usb-suspend",
        "USB: отключить выборочное приостановление",
        "Питание",
        "Windows может «усыплять» USB-порты, из-за чего мышь/клава/наушники дают микро-фризы.",
        "Без залипаний ввода, стабильный опрос устройств",
        "low",
        false,
        st,
        det
    ));

    // HDD sleep
    let hdd = read_power_value(
        "0012ee47-9041-4b5d-9b77-535fba8b1442",
        "6738e2c4-e8a5-4a42-b16a-e040e769756e",
    );
    let (st, det) = match hdd {
        Some(0) => ("ok", "Никогда не отключать".to_string()),
        Some(v) => ("todo", format!("Диск засыпает через {} сек", v)),
        None => ("info", "Настройка недоступна".to_string()),
    };
    out.push(tw!(
        "power-hdd-sleep",
        "Не отключать жёсткий диск по таймауту",
        "Питание",
        "Если игры лежат на HDD, парковка шпинделя даёт 1–3 секунды ступора.",
        "Нет «зависаний» при загрузке ассетов",
        "low",
        false,
        st,
        det
    ));

    // Hidden power settings: only settings that exist on this hardware count,
    // so the numbers stay meaningful on any PC.
    let hidden = hidden_power_settings();
    let existing = existing_power_settings();
    let (st, det) = if existing == 0 {
        ("info", "Настройки питания недоступны".to_string())
    } else if hidden == 0 {
        ("ok", "Все настройки уже видны".to_string())
    } else {
        (
            "todo",
            format!("{} из {} скрыты", hidden, existing),
        )
    };
    out.push(tw!(
        "power-unlock-settings",
        "Показать скрытые настройки питания",
        "Питание",
        "Windows прячет большую часть настроек питания в панели управления. Attributes=2 делает их видимыми.",
        "Доступ к PCIe ASPM, USB-питанию, политике охлаждения и другим скрытым параметрам",
        "low",
        false,
        st,
        det
    ));

    // Mouse polling: RawMouseThrottleDuration caps raw input packets per second.
    let throttle = read_reg("HKCU", r"Control Panel\Mouse", "RawMouseThrottleDuration");
    let (st, det) = match throttle {
        Some(ref v) => {
            let n = v.data.parse::<u32>().unwrap_or(0);
            if n == 0 {
                ("ok", "Троттлинг выключен (ограничения нет)".to_string())
            } else {
                (
                    "todo",
                    format!("Ограничение {} мс между пакетами (~{} Гц)", n, 1000 / n.max(1)),
                )
            }
        }
        None => ("ok", "Значение по умолчанию — ограничения нет".to_string()),
    };
    out.push(tw!(
        "mouse-throttle",
        "Снять ограничение частоты опроса мыши",
        "Периферия",
        "RawMouseThrottleDuration ограничивает, сколько раз в секунду Windows принимает пакеты от мыши.",
        "Полная частота опроса 125/500/1000 Гц доходит до игры",
        "low",
        false,
        st,
        det
    ));

    // ---------- Графика ----------
    let hags = read_reg("HKLM", r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode");
    let (st, det) = match hags {
        Some(ref v) if v.data == "2" => ("ok", "Включено".to_string()),
        Some(v) => ("todo", format!("Выключено (HwSchMode={})", v.data)),
        None => ("todo", "Не настроено (по умолчанию выкл.)".to_string()),
    };
    out.push(tw!(
        "gpu-hags",
        "Аппаратное планирование GPU (HAGS)",
        "Графика",
        "Планировщик GPU в железе снижает нагрузку на CPU-поток рендера. Нужен для Reflex/Frame Generation.",
        "Чуть выше FPS и меньше нагрузка на CPU",
        "low",
        true,
        st,
        det
    ));

    // Fullscreen optimization
    let fse = read_reg("HKCU", r"System\GameConfigStore", "GameDVR_FSEBehaviorMode");
    let honor = read_reg("HKCU", r"System\GameConfigStore", "GameDVR_HonorUserFSEBehaviorMode");
    let (st, det) = match (fse, honor) {
        (Some(a), Some(b)) if a.data == "2" && b.data == "1" => {
            ("ok", "Эксклюзивный fullscreen включён".to_string())
        }
        _ => ("todo", "Используются оконные оптимизации (FSO)".to_string()),
    };
    out.push(tw!(
        "gpu-fullscreen-opt",
        "Полноэкранная оптимизация: эксклюзивный режим",
        "Графика",
        "Флаг FSE переводит игры в честный эксклюзивный fullscreen, минуя композитор DWM.",
        "Ниже input lag в полноэкранных играх",
        "low",
        false,
        st,
        det
    ));

    // ---------- Система ----------
    let mmcss_pri = read_reg(
        "HKLM",
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
        "Priority",
    );
    let mmcss_gpu = read_reg(
        "HKLM",
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
        "GPU Priority",
    );
    let (st, det) = match (mmcss_pri, mmcss_gpu) {
        (Some(a), Some(b)) if a.data == "6" && b.data == "8" => {
            ("ok", "Priority=6, GPU Priority=8".to_string())
        }
        _ => ("todo", "Профиль Games не настроен".to_string()),
    };
    out.push(tw!(
        "mmcss-games",
        "Профиль MMCSS «Games»",
        "Система",
        "Windows по умолчанию даёт играм средний приоритет GPU-потока.",
        "Ровнее кадры, меньше конкуренции с фоном",
        "low",
        false,
        st,
        det
    ));

    let resp = read_reg(
        "HKLM",
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        "SystemResponsiveness",
    );
    let (st, det) = match resp {
        Some(v) if v.data.parse::<u32>().unwrap_or(20) <= 10 => ("ok", format!("{}%", v.data)),
        Some(v) => ("todo", format!("{}% уходит фоновым службам", v.data)),
        None => ("todo", "20% (по умолчанию) уходит фоновым службам".to_string()),
    };
    out.push(tw!(
        "mmcss-responsiveness",
        "SystemResponsiveness = 10",
        "Система",
        "Резерв 20% CPU для фоновых служб мультимедиа — для игрового ПК это лишнее.",
        "Больше CPU игровому потоку",
        "low",
        false,
        st,
        det
    ));

    let throttling = read_reg(
        "HKLM",
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        "NetworkThrottlingIndex",
    );
    let (st, det) = match throttling {
        Some(v) if v.data == "4294967295" => ("ok", "Отключён".to_string()),
        Some(v) => ("todo", format!("Ограничение {} пакетов/с", v.data)),
        None => ("todo", "Ограничение 10 пакетов/с (по умолчанию)".to_string()),
    };
    out.push(tw!(
        "net-throttling",
        "Отключить сетевой троттлинг мультимедиа",
        "Сеть",
        "NetworkThrottlingIndex режет пакеты до ~10 000/сек при воспроизведении медиа.",
        "Стабильнее пинг и меньше packet loss",
        "low",
        true,
        st,
        det
    ));

    // ---------- Игры ----------
    let dvr = read_reg("HKCU", r"System\GameConfigStore", "GameDVR_Enabled");
    let cap = read_reg(
        "HKCU",
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "AppCaptureEnabled",
    );
    let (st, det) = match (dvr, cap) {
        (Some(a), Some(b)) if a.data == "0" && b.data == "0" => ("ok", "Выключено".to_string()),
        _ => ("todo", "Фоновая запись активна".to_string()),
    };
    out.push(tw!(
        "game-dvr",
        "Фоновая запись (Game DVR) выключена",
        "Игры",
        "Служба записи держит буфер в памяти и даёт лишние DPC при каждом кадре.",
        "Меньше памяти и микро-фризов; +1–3% FPS",
        "low",
        false,
        st,
        det
    ));

    // ---------- Windows 11 ----------
    let copilot = read_reg(
        "HKCU",
        r"Software\Policies\Microsoft\Windows\WindowsCopilot",
        "TurnOffWindowsCopilot",
    );
    let (st, det) = match copilot {
        Some(ref v) if v.data == "1" => ("ok", "Выключен".to_string()),
        _ => ("todo", "Активен".to_string()),
    };
    out.push(tw!(
        "copilot-off",
        "Copilot выключен",
        "Windows 11",
        "Встроенный ассистент держит фоновые процессы и сетевые подключения.",
        "Минус фоновый процесс и трафик",
        "low",
        false,
        st,
        det
    ));

    let bing = read_reg("HKCU", r"Software\Microsoft\Windows\CurrentVersion\Search", "BingSearchEnabled");
    let (st, det) = match bing {
        Some(ref v) if v.data == "0" => ("ok", "Только локальные результаты".to_string()),
        _ => ("todo", "Поиск ходит в интернет".to_string()),
    };
    out.push(tw!(
        "web-search-off",
        "Поиск без веб-результатов (Bing)",
        "Windows 11",
        "Каждый запрос в меню «Пуск» уходит в сеть — отсюда лаги поиска и лишний трафик.",
        "Мгновенный локальный поиск",
        "low",
        false,
        st,
        det
    ));

    let silent = read_reg(
        "HKCU",
        r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        "SilentInstalledAppsEnabled",
    );
    let (st, det) = match silent {
        Some(ref v) if v.data == "0" => ("ok", "Выключено".to_string()),
        _ => ("todo", "Windows подкидывает приложения и советы".to_string()),
    };
    out.push(tw!(
        "suggestions-off",
        "Отключить подсказки и «рекомендуемое»",
        "Windows 11",
        "ContentDeliveryManager тихо подгружает и ставит приложения-рекламу в фоне.",
        "Меньше фоновой активности и мусора",
        "low",
        false,
        st,
        det
    ));

    out
}

/// Reads an AC value from the active power scheme, falling back to powercfg.
fn read_power_value(sub: &str, setting: &str) -> Option<u32> {
    let scheme = active_scheme()?;
    let path = format!(
        r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\{}\{}\{}",
        scheme, sub, setting
    );
    if let Some(RegValue { data, .. }) = read_reg("HKLM", &path, "ACSettingIndex") {
        return data.parse().ok();
    }
    // hidden settings are not stored in the registry: ask powercfg
    let out = run("powercfg", &["/query", "SCHEME_CURRENT", sub, setting])?;
    let mut last_hex: Option<u32> = None;
    for line in out.lines() {
        let l = line.trim();
        if let Some(pos) = l.find("0x") {
            let hex: String = l[pos + 2..]
                .chars()
                .take_while(|c| c.is_ascii_hexdigit())
                .collect();
            if let Ok(v) = u32::from_str_radix(&hex, 16) {
                last_hex = Some(v);
            }
        }
    }
    last_hex
}

fn set_power_value(sub: &str, setting: &str, value: u32, tweak: &str) -> Result<(), String> {
    // Read first: the rollback path needs the value that was there before.
    let old = read_power_value(sub, setting);

    let out = std::process::Command::new("powercfg")
        .args([
            "/setacvalueindex",
            "SCHEME_CURRENT",
            sub,
            setting,
            &value.to_string(),
        ])
        .output()
        .map_err(|e| format!("powercfg недоступен: {}", e))?;
    if !out.status.success() {
        return Err("powercfg вернул ошибку".into());
    }
    let _ = std::process::Command::new("powercfg")
        .args(["/setactive", "SCHEME_CURRENT"])
        .output();

    // Without this entry the USB/PCIe/HDD power tweaks could not be undone.
    append_journal(JournalEntry::Power {
        tweak: tweak.to_string(),
        sub: sub.to_string(),
        setting: setting.to_string(),
        old,
        time: now_string(),
    })?;
    Ok(())
}

pub fn apply(id: &str) -> Result<(), String> {
    match id {
        "power-scheme" => {
            let target = ultimate_scheme().ok_or("Не удалось создать схему «Максимальная производительность»")?;
            let old = active_scheme().unwrap_or_default();
            if old.eq_ignore_ascii_case(&target) {
                return Ok(());
            }
            let out = std::process::Command::new("powercfg")
                .args(["/setactive", &target])
                .output()
                .map_err(|e| format!("powercfg: {}", e))?;
            if !out.status.success() {
                return Err("Не удалось переключить схему питания".into());
            }
            append_journal(JournalEntry::Scheme {
                tweak: id.to_string(),
                old,
                time: now_string(),
            })
        }
        "power-pcie-aspm" => set_power_value(
            "501a4d13-42af-4429-9fd1-a8218c268e20",
            "ee12f906-d277-404b-b6da-e5fa1a576df5",
            0,
            "power-pcie-aspm",
        ),
        "power-usb-suspend" => set_power_value(
            "2a737441-1930-4402-8d77-b2bebba308a3",
            "48e6b7a6-50f5-4782-a5d4-53bb8f07e226",
            0,
            "power-usb-suspend",
        ),
        "power-hdd-sleep" => set_power_value(
            "0012ee47-9041-4b5d-9b77-535fba8b1442",
            "6738e2c4-e8a5-4a42-b16a-e040e769756e",
            0,
            "power-hdd-sleep",
        ),
        "power-unlock-settings" => {
            let n = unlock_power_settings()?;
            if n == 0 {
                return Err("Все доступные настройки уже видны".into());
            }
            Ok(())
        }
        "mouse-throttle" => set_dword("HKCU", r"Control Panel\Mouse", "RawMouseThrottleDuration", 0, id),
        "gpu-hags" => set_dword(
            "HKLM",
            r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
            "HwSchMode",
            2,
            id,
        ),
        "gpu-fullscreen-opt" => {
            let p = r"System\GameConfigStore";
            set_dword("HKCU", p, "GameDVR_FSEBehaviorMode", 2, id)?;
            set_dword("HKCU", p, "GameDVR_FSEBehavior", 2, id)?;
            set_dword("HKCU", p, "GameDVR_HonorUserFSEBehaviorMode", 1, id)?;
            set_dword("HKCU", p, "GameDVR_DXGIHonorFSEWindowsCompatible", 1, id)?;
            set_dword("HKCU", p, "GameDVR_EFSEFeatureFlags", 0, id)
        }
        "mmcss-games" => {
            let p = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games";
            set_dword("HKLM", p, "Priority", 6, id)?;
            set_dword("HKLM", p, "GPU Priority", 8, id)?;
            set_string("HKLM", p, "Scheduling Category", "High", id)?;
            set_string("HKLM", p, "SFIO Priority", "High", id)?;
            set_dword("HKLM", p, "Clock Rate", 10000, id)?;
            set_dword("HKLM", p, "Affinity", 0, id)
        }
        "mmcss-responsiveness" => set_dword(
            "HKLM",
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
            "SystemResponsiveness",
            10,
            id,
        ),
        "net-throttling" => set_dword(
            "HKLM",
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
            "NetworkThrottlingIndex",
            4294967295,
            id,
        ),
        "game-dvr" => {
            set_dword("HKCU", r"System\GameConfigStore", "GameDVR_Enabled", 0, id)?;
            let p = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
            set_dword("HKCU", p, "AppCaptureEnabled", 0, id)?;
            set_dword("HKCU", p, "HistoricalCaptureEnabled", 0, id)
        }
        "copilot-off" => set_dword(
            "HKCU",
            r"Software\Policies\Microsoft\Windows\WindowsCopilot",
            "TurnOffWindowsCopilot",
            1,
            id,
        ),
        "web-search-off" => {
            let p = r"Software\Microsoft\Windows\CurrentVersion\Search";
            set_dword("HKCU", p, "BingSearchEnabled", 0, id)?;
            set_dword("HKCU", p, "CortanaConsent", 0, id)?;
            set_dword(
                "HKCU",
                r"Software\Policies\Microsoft\Windows\Explorer",
                "DisableSearchBoxSuggestions",
                1,
                id,
            )
        }
        "suggestions-off" => {
            let p = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
            for name in [
                "SilentInstalledAppsEnabled",
                "SystemPaneSuggestionsEnabled",
                "SubscribedContent-338389Enabled",
                "SubscribedContent-353698Enabled",
                "SoftLandingEnabled",
                "RotatingLockScreenOverlayEnabled",
            ] {
                set_dword("HKCU", p, name, 0, id)?;
            }
            Ok(())
        }
        _ => Err("Этот твик не поддерживает автоматическое применение".into()),
    }
}

/// One tweak's worth of journal entries, for the "revert what I choose" list.
#[derive(Serialize, Clone)]
pub struct JournalGroup {
    pub id: String,
    pub count: usize,
    pub time: String,
}

fn entry_tweak(e: &JournalEntry) -> &str {
    match e {
        JournalEntry::Reg { tweak, .. } => tweak,
        JournalEntry::Scheme { tweak, .. } => tweak,
        JournalEntry::Power { tweak, .. } => tweak,
    }
}

fn entry_time(e: &JournalEntry) -> &str {
    match e {
        JournalEntry::Reg { time, .. } => time,
        JournalEntry::Scheme { time, .. } => time,
        JournalEntry::Power { time, .. } => time,
    }
}

/// Journal entries grouped by the tweak that produced them, newest first.
/// A single tweak writes several registry values, so the list must be per
/// tweak — reverting half of `gpu-fullscreen-opt` would leave a mixed state.
pub fn journal_groups() -> Vec<JournalGroup> {
    let entries = read_journal();
    let mut out: Vec<JournalGroup> = Vec::new();
    for e in entries.iter().rev() {
        let id = entry_tweak(e);
        match out.iter_mut().find(|g| g.id == id) {
            Some(g) => g.count += 1,
            None => out.push(JournalGroup {
                id: id.to_string(),
                count: 1,
                time: entry_time(e).to_string(),
            }),
        }
    }
    out
}

/// Applies one journal entry in reverse. Returns false when the change could
/// not be undone.
fn apply_reverse(entry: &JournalEntry) -> bool {
    match entry {
        JournalEntry::Reg {
            hive,
            path,
            name,
            old,
            ..
        } => match old {
            Some(v) => write_reg(hive, path, name, v).is_ok(),
            None => match delete_reg(hive, path, name) {
                Ok(_) => true,
                // already gone counts as success
                Err(_) => read_reg(hive, path, name).is_none(),
            },
        },
        JournalEntry::Scheme { old, .. } => {
            if old.is_empty() {
                false
            } else {
                std::process::Command::new("powercfg")
                    .args(["/setactive", old])
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false)
            }
        }
        JournalEntry::Power {
            sub, setting, old, ..
        } => match old {
            Some(v) => set_power_value_quiet(sub, setting, *v),
            // No recorded value means the prior state could not be read, so
            // restoring it would be a guess. Report the failure instead of
            // writing an arbitrary number and calling it "reverted".
            None => false,
        },
    }
}

/// Writes a power value without adding a journal entry.
///
/// Reverting must not record new changes: otherwise a rollback would grow the
/// journal it is working through, and a second rollback would re-apply what the
/// first one undid.
fn set_power_value_quiet(sub: &str, setting: &str, value: u32) -> bool {
    let ok = std::process::Command::new("powercfg")
        .args([
            "/setacvalueindex",
            "SCHEME_CURRENT",
            sub,
            setting,
            &value.to_string(),
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if ok {
        let _ = std::process::Command::new("powercfg")
            .args(["/setactive", "SCHEME_CURRENT"])
            .output();
    }
    ok
}

fn archive_journal_entries(entries: &[JournalEntry], suffix: &str) {
    let Some(p) = journal_path() else {
        return;
    };
    if entries.is_empty() {
        return;
    }
    let archive = p.with_file_name(format!("journal-{}-{}.json", suffix, now_string()));
    if let Ok(text) = serde_json::to_string_pretty(entries) {
        let _ = std::fs::write(archive, text);
    }
}

/// Undoes only the tweaks the user ticked, newest first. Everything else stays
/// in the journal so it can still be reverted later.
pub fn revert_selected(ids: &[String]) -> Result<usize, String> {
    if ids.is_empty() {
        return Ok(0);
    }
    let entries = read_journal();
    let wanted = |e: &JournalEntry| ids.iter().any(|i| i == entry_tweak(e));

    let to_revert: Vec<JournalEntry> = entries.iter().filter(|e| wanted(e)).cloned().collect();
    if to_revert.is_empty() {
        return Ok(0);
    }

    let mut done = 0usize;
    let mut errors = 0usize;
    for entry in to_revert.iter().rev() {
        if apply_reverse(entry) {
            done += 1;
        } else {
            errors += 1;
        }
    }

    // Keep the untouched entries instead of archiving the whole journal.
    let remaining: Vec<JournalEntry> = entries.iter().filter(|e| !wanted(e)).cloned().collect();
    archive_journal_entries(&to_revert, "reverted-part");
    write_journal(&remaining)?;

    if errors == 0 {
        Ok(done)
    } else {
        Err(format!("Откатено {}, ошибок {}", done, errors))
    }
}

/// Undoes everything recorded in the journal, newest first.
pub fn revert_all() -> Result<usize, String> {
    let entries = read_journal();
    if entries.is_empty() {
        return Ok(0);
    }
    let mut done = 0usize;
    let mut errors = 0usize;

    for entry in entries.iter().rev() {
        if apply_reverse(entry) {
            done += 1;
        } else {
            errors += 1;
        }
    }

    if errors == 0 {
        // archive the journal instead of deleting it
        if let Some(p) = journal_path() {
            let stamp = now_string();
            let archive = p.with_file_name(format!("journal-reverted-{}.json", stamp));
            let _ = std::fs::rename(&p, archive);
        }
    }

    if errors == 0 {
        Ok(done)
    } else {
        Err(format!("Откатено {}, ошибок {}", done, errors))
    }
}
