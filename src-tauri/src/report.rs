//! Generates a plain-text report for the current PC.
//!
//! Written for the case where someone else looks at the machine: a repair shop
//! shows the file to the client, or the owner keeps it next to a backup. It is
//! deliberately a `.txt` — opens anywhere, cannot carry a macro, easy to attach
//! to a ticket.

use std::io::Write;
use std::path::PathBuf;

/// Picks a string for the active language. The shared `lang::t` only accepts
/// `&'static str`, but a report interpolates numbers, so a local helper that
/// takes any `&str` is needed here.
fn t(ru: &str, en: &str) -> String {
    if crate::lang::is_en() {
        en.to_string()
    } else {
        ru.to_string()
    }
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return format!("0 {}", UNITS[0]);
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

/// Where reports are written: the user's Downloads folder when it exists,
/// otherwise the desktop, otherwise the temp directory as a last resort.
fn report_dir() -> PathBuf {
    if let Ok(home) = std::env::var("USERPROFILE") {
        let downloads = PathBuf::from(&home).join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
        let desktop = PathBuf::from(&home).join("Desktop");
        if desktop.is_dir() {
            return desktop;
        }
    }
    std::env::temp_dir()
}

fn computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "unknown".to_string())
}

fn now_local() -> (String, String) {
    // Windows local time without pulling in a date crate: the shell-free way is
    // GetLocalTime, but a stable timestamp is enough for a filename, so the
    // report uses the machine's own formatting from `Get-Date`-free sources.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // File-safe stamp from UTC; the header shows a readable date as well.
    let days = secs / 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    let rem = secs % 86_400;
    let stamp = format!("{:04}-{:02}-{:02}_{:02}-{:02}", y, m, d, rem / 3600, (rem % 3600) / 60);
    let readable = format!("{:04}-{:02}-{:02}", y, m, d);
    (stamp, readable)
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Builds the report text from a fresh scan, so the numbers match the disk
/// right now rather than whatever the UI happened to show earlier.
pub fn build() -> Result<(PathBuf, String), String> {
    let groups = crate::clean::scan();
    let drives = crate::diskmap::drives();
    let journal = crate::optimize::journal_len();
    let (stamp, date) = now_local();

    let mut out = String::new();
    let line = |s: &str| format!("{}\n", s);
    let rule = |c: char| format!("{}\n", c.to_string().repeat(64));

    out.push_str(&rule('='));
    out.push_str(&format!("WinCleaner {}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&rule('='));
    out.push('\n');
    out.push_str(&line(&t(
        &format!("Компьютер: {}", computer_name()),
        &format!("Computer:  {}", computer_name()),
    )));
    out.push_str(&line(&t(
        &format!("Дата отчёта: {}", date),
        &format!("Report date: {}", date),
    )));
    out.push_str(&rule('-'));

    // ---- disks ------------------------------------------------------------
    out.push_str(&format!("{}\n\n", t("ДИСКИ", "DISKS")));
    let mut total_all: u64 = 0;
    let mut free_all: u64 = 0;
    for d in &drives {
        total_all += d.total;
        free_all += d.free;
        let used = d.total.saturating_sub(d.free);
        let pct = if d.total > 0 {
            (used as f64 / d.total as f64) * 100.0
        } else {
            0.0
        };
        let label = if d.label.is_empty() {
            t("без метки", "no label")
        } else {
            d.label.clone()
        };
        out.push_str(&format!(
            "  {:<4} {:<24} {:>10}  {} {:>10}   {:.0}%\n",
            d.letter,
            label,
            human(used),
            t("занято из", "used of"),
            human(d.total),
            pct
        ));
    }
    if !drives.is_empty() {
        out.push_str(&format!(
            "\n  {} {}\n",
            t("Всего занято:", "Total used:"),
            human(total_all.saturating_sub(free_all))
        ));
    }
    out.push('\n');

    // ---- junk -------------------------------------------------------------
    out.push_str(&rule('-'));
    out.push_str(&format!("{}\n\n", t("НАЙДЕННЫЙ МУСОР", "JUNK FOUND")));

    let mut grand_total: u64 = 0;
    let mut grand_count: usize = 0;
    let mut risky_total: u64 = 0;

    for g in &groups {
        if g.items.is_empty() {
            continue;
        }
        out.push_str(&format!("{}  ({})\n", g.name, human(g.total)));
        let mut shown = 0usize;
        for item in &g.items {
            // Long lists bury the point; the biggest entries matter most.
            if shown >= 12 {
                out.push_str(&format!(
                    "    … {}\n",
                    t(
                        &format!("ещё {} элементов", g.items.len() - shown),
                        &format!("{} more items", g.items.len() - shown)
                    )
                ));
                break;
            }
            let mark = if item.risky { " !" } else { "" };
            out.push_str(&format!(
                "    {:<44} {:>10}{}\n",
                truncate(&item.name, 44),
                human(item.size),
                mark
            ));
            shown += 1;
        }
        grand_total += g.total;
        grand_count += g.items.len();
        risky_total += g.items.iter().filter(|i| i.risky).map(|i| i.size).sum::<u64>();
        out.push('\n');
    }

    out.push_str(&format!(
        "{} {} {} {}\n",
        t("Итого найдено:", "Found in total:"),
        human(grand_total),
        t("в", "in"),
        t(
            &format!("{} местах", grand_count),
            &format!("{} locations", grand_count)
        )
    ));
    if risky_total > 0 {
        out.push_str(&format!(
            "{} {}  {}\n",
            t("Из них требуют проверки:", "Of which need review:"),
            human(risky_total),
            t("(помечены !)", "(marked !)")
        ));
    }
    out.push('\n');

    // ---- tweaks -----------------------------------------------------------
    out.push_str(&rule('-'));
    out.push_str(&format!("{}\n\n", t("ИЗМЕНЕНИЯ НАСТРОЕК", "SETTING CHANGES")));
    if journal == 0 {
        out.push_str(&format!(
            "{}\n\n",
            t(
                "Твики не применялись — система в исходном состоянии.",
                "No tweaks applied — settings are at their defaults."
            )
        ));
    } else {
        out.push_str(&format!(
            "{} {}\n",
            t("Активных изменений в журнале:", "Changes recorded in the journal:"),
            journal
        ));
        out.push_str(&format!(
            "{}\n\n",
            t(
                "Их можно откатить на вкладке «Оптимизация».",
                "They can be reverted on the Optimization tab."
            )
        ));
    }

    // ---- footer -----------------------------------------------------------
    out.push_str(&rule('='));
    out.push_str(&line(&t(
        "Отчёт создан программой WinCleaner. Он описывает состояние компьютера",
        "Generated by WinCleaner. It describes the state of this computer",
    )));
    out.push_str(&line(&t(
        "на момент проверки и ничего не удаляет.",
        "at the time of the check and deletes nothing.",
    )));
    out.push_str(&line("Author: Winlein — https://t.me/Winlein"));

    let dir = report_dir();
    let path = dir.join(format!("WinCleaner-report-{}.txt", stamp));
    let mut file = std::fs::File::create(&path)
        .map_err(|e| format!("Не удалось создать файл отчёта: {}", e))?;
    file.write_all(out.as_bytes())
        .map_err(|e| format!("Не удалось записать отчёт: {}", e))?;

    Ok((path, date))
}

fn truncate(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        return s.to_string();
    }
    let mut out: String = chars.into_iter().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human(0), "0 B");
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1024), "1.0 KB");
        assert_eq!(human(1024 * 1024), "1.0 MB");
        assert_eq!(human(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn dates_match_known_values() {
        // 1970-01-01 is day 0
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        // 2026-12-16 is day 20803
        assert_eq!(civil_from_days(20_803), (2026, 12, 16));
        // a leap day must not shift later dates
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
    }

    #[test]
    fn truncate_keeps_short_strings() {
        assert_eq!(truncate("abc", 10), "abc");
        assert_eq!(truncate("abcdefghij", 5).chars().count(), 5);
    }
}
