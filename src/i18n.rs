//! Sprache der Oberfläche: Deutsch oder Englisch.
//!
//! Standard ist die Sprache von Windows (deutsches Windows → Deutsch, sonst Englisch); im
//! Tray-Menü unter „Sprache / Language“ lässt sie sich fest einstellen (`language` in der
//! config.json: "" = automatisch, "de", "en"). Das Protokoll bleibt immer Deutsch.
//!
//! Texte stehen im Code paarweise: `t("Deutsch", "English")` für feste Texte,
//! `tr!("Deutsch {x}", "English {x}")` für Texte mit Platzhaltern.


const AUTO: u8 = 0;
const DE: u8 = 1;
const EN: u8 = 2;

// Gewählte Sprache. In Tests je Thread, damit parallel laufende Tests sich nicht stören.
#[cfg(not(test))]
static LANG: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(AUTO);
#[cfg(test)]
thread_local! {
    static LANG: std::cell::Cell<u8> = const { std::cell::Cell::new(AUTO) };
}

fn load() -> u8 {
    #[cfg(not(test))]
    return LANG.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    return LANG.with(|l| l.get());
}

fn store(v: u8) {
    #[cfg(not(test))]
    LANG.store(v, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    LANG.with(|l| l.set(v));
}

/// Mögliche Einstellungen: (Wert in der config.json, Anzeige).
pub const CHOICES: [(&str, &str); 3] = [("", "Automatisch / Automatic (Windows)"), ("de", "Deutsch"), ("en", "English")];

/// Sprache aus der Einstellung übernehmen ("" = wie Windows).
pub fn set(setting: &str) {
    let v = match setting.trim().to_ascii_lowercase().as_str() {
        "de" => DE,
        "en" => EN,
        _ => AUTO,
    };
    store(v);
}

/// Wird gerade Deutsch angezeigt?
pub fn german() -> bool {
    match load() {
        DE => true,
        EN => false,
        _ => windows_is_german(),
    }
}

/// Fester Text in der aktuellen Sprache.
pub fn t(de: &'static str, en: &'static str) -> &'static str {
    if german() {
        de
    } else {
        en
    }
}

/// Ist die Anzeigesprache von Windows Deutsch? In Tests immer Deutsch, damit sie überall
/// gleich laufen.
fn windows_is_german() -> bool {
    if cfg!(test) {
        return true;
    }
    #[cfg(windows)]
    {
        // Primäre Sprach-ID 0x07 = Deutsch (Deutschland, Österreich, Schweiz, …)
        let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        id & 0x3FF == 0x07
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Text mit Platzhaltern in der aktuellen Sprache: `tr!("Datei {name}", "File {name}")`.
#[macro_export]
macro_rules! tr {
    ($de:literal, $en:literal $(,)?) => {
        if $crate::i18n::german() { format!($de) } else { format!($en) }
    };
    ($de:literal, $en:literal, $($arg:tt)*) => {
        if $crate::i18n::german() { format!($de, $($arg)*) } else { format!($en, $($arg)*) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprache_umschalten() {
        set("en");
        assert!(!german());
        assert_eq!(t("Ja", "Yes"), "Yes");
        let n = 3;
        assert_eq!(tr!("{n} Seiten", "{n} pages"), "3 pages");
        set("DE");
        assert!(german());
        assert_eq!(tr!("{} Seiten", "{} pages", n), "3 Seiten");
        set("");
        assert!(german()); // automatisch: in Tests Deutsch
    }
}
