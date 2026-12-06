//! Lightweight gettext-style localisation. The English text is the key, so any
//! string without a translation simply falls back to English.
//!
//! Catalogs live in `locales/<code>.txt` as `English|||Translation` lines and
//! are embedded at build time.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

pub struct Language {
    pub code: &'static str,
    /// Name in its own language.
    pub native: &'static str,
    catalog: &'static str,
}

macro_rules! lang {
    ($code:literal, $native:literal) => {
        Language { code: $code, native: $native, catalog: include_str!(concat!("../locales/", $code, ".txt")) }
    };
}

pub static LANGUAGES: &[Language] = &[
    Language { code: "en", native: "English", catalog: "" },
    lang!("es", "Español"),
    lang!("fr", "Français"),
    lang!("de", "Deutsch"),
    lang!("it", "Italiano"),
    lang!("pt", "Português"),
    lang!("nl", "Nederlands"),
    lang!("pl", "Polski"),
    lang!("sv", "Svenska"),
    lang!("da", "Dansk"),
    lang!("nb", "Norsk bokmål"),
    lang!("fi", "Suomi"),
    lang!("cs", "Čeština"),
    lang!("hu", "Magyar"),
    lang!("ro", "Română"),
    lang!("tr", "Türkçe"),
    lang!("ru", "Русский"),
    lang!("uk", "Українська"),
    lang!("el", "Ελληνικά"),
    lang!("ja", "日本語"),
    lang!("ko", "한국어"),
    lang!("zh-CN", "简体中文"),
    lang!("zh-TW", "繁體中文"),
    lang!("vi", "Tiếng Việt"),
    lang!("id", "Bahasa Indonesia"),
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static CATALOGS: OnceLock<Vec<HashMap<&'static str, &'static str>>> = OnceLock::new();

fn parse(catalog: &'static str) -> HashMap<&'static str, &'static str> {
    catalog
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once("|||"))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

fn catalogs() -> &'static Vec<HashMap<&'static str, &'static str>> {
    CATALOGS.get_or_init(|| LANGUAGES.iter().map(|l| parse(l.catalog)).collect())
}

/// Selects an embedded catalog process-wide; unsupported codes select English.
pub fn set_language(code: &str) {
    let idx = LANGUAGES.iter().position(|l| l.code == code).unwrap_or(0);
    CURRENT.store(idx, Ordering::Relaxed);
}

pub fn current_code() -> &'static str {
    LANGUAGES[CURRENT.load(Ordering::Relaxed)].code
}

/// Translates `english` into the active language, falling back to the input.
pub fn tr(english: &'static str) -> &'static str {
    catalogs()[CURRENT.load(Ordering::Relaxed)].get(english).copied().unwrap_or(english)
}

/// Picks a supported language code from the OS locale ("de-AT" → "de",
/// "zh-Hant-TW" → "zh-TW"); returns "en" when nothing matches.
pub fn detect_system() -> &'static str {
    let Some(loc) = sys_locale::get_locale() else { return "en" };
    let loc = loc.replace('_', "-");
    let lower = loc.to_lowercase();
    if lower.starts_with("zh") {
        return if lower.contains("hant") || lower.contains("tw") || lower.contains("hk") || lower.contains("mo") {
            "zh-TW"
        } else {
            "zh-CN"
        };
    }
    let primary = lower.split('-').next().unwrap_or("en");
    let primary = if primary == "no" || primary == "nn" { "nb" } else { primary };
    LANGUAGES.iter().find(|l| l.code.eq_ignore_ascii_case(primary)).map(|l| l.code).unwrap_or("en")
}

/// True when the language needs a CJK-capable fallback font.
pub fn needs_cjk(code: &str) -> Option<&'static str> {
    match code {
        "ja" => Some("ja"),
        "ko" => Some("ko"),
        "zh-CN" => Some("zh-CN"),
        "zh-TW" => Some("zh-TW"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_are_well_formed() {
        for (lang, cat) in LANGUAGES.iter().zip(catalogs()) {
            for line in lang.catalog.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
                let (k, v) = line.split_once("|||").unwrap_or_else(|| panic!("{}: bad line {line}", lang.code));
                assert!(!k.is_empty() && !v.is_empty() && !v.contains("|||"), "{}: {line}", lang.code);
            }
            if lang.code != "en" {
                assert!(cat.len() >= 20, "{} has too few translations", lang.code);
            }
        }
    }

    #[test]
    fn falls_back_to_english() {
        assert_eq!(tr("no such key anywhere"), "no such key anywhere");
    }

    #[test]
    fn every_catalog_key_exists_in_english_source() {
        let keys: Vec<&str> = include_str!("../locales/en.keys").lines().filter(|l| !l.is_empty()).collect();
        for (lang, cat) in LANGUAGES.iter().zip(catalogs()) {
            for k in cat.keys() {
                assert!(keys.contains(k), "{}: unknown key {k}", lang.code);
            }
        }
    }
}
