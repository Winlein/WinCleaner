//! Minimal localisation for text the Rust side generates (risk labels, folder
//! descriptions, advice lines). The UI sends the chosen language right after
//! the window loads, so both halves of the app speak the same language.

use std::sync::atomic::{AtomicU8, Ordering};

const RU: u8 = 0;
const EN: u8 = 1;

static LANG: AtomicU8 = AtomicU8::new(RU);

/// Sets the active language: "en" switches to English, anything else to Russian.
pub fn set(lang: &str) {
    let code = if lang.eq_ignore_ascii_case("en") { EN } else { RU };
    LANG.store(code, Ordering::Relaxed);
}

pub fn is_en() -> bool {
    LANG.load(Ordering::Relaxed) == EN
}

/// Picks the English string when the app is in English.
pub fn t(ru: &'static str, en: &'static str) -> String {
    if is_en() {
        en.to_string()
    } else {
        ru.to_string()
    }
}
