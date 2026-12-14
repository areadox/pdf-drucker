//! Pfade und Einstellungen von Etikettendruck.
//!
//! Alles liegt je Benutzer unter `%APPDATA%\Etikettendruck`:
//! - `einstellungen.json` – zuletzt gewählter Etikettendrucker, Format, Ordner und Sprache
//! - `bereiche.json` – gemerkter Etikettbereich, Drehung und Schärfen je Etikettendrucker
//! - `umschlag.json` – Drucker, Format, Papierfach, Lage und Abstände für Briefumschläge
//! - `etikettendruck.log` – Protokoll

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const APP_NAME: &str = "Etikettendruck";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn app_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir());
    base.join(APP_NAME)
}

pub fn settings_file() -> PathBuf {
    app_dir().join("einstellungen.json")
}

/// Gemerkte Etikettbereiche je Etikettendrucker
pub fn areas_file() -> PathBuf {
    app_dir().join("bereiche.json")
}

/// Einstellungen für den Druck von Internetmarken auf Briefumschläge
pub fn envelope_file() -> PathBuf {
    app_dir().join("umschlag.json")
}

pub fn log_file() -> PathBuf {
    app_dir().join("etikettendruck.log")
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Zuletzt benutzter Etikettendrucker ("" = beim Start einen passenden suchen)
    pub printer: String,
    /// Papierformat, Name wie im Treiber ("" = automatisch: eingelegte Rolle bei DYMO 550/5XL,
    /// sonst Standardformat des Druckers)
    pub paper: String,
    /// Ordner der zuletzt geöffneten PDF (für den Öffnen-Dialog)
    pub folder: String,
    /// Sprache: "" = wie Windows, "de", "en"
    pub language: String,
}

pub fn load() -> Settings {
    let s: Settings = std::fs::read_to_string(settings_file())
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    crate::i18n::set(&s.language);
    s
}

pub fn save(s: &Settings) {
    let result = std::fs::create_dir_all(app_dir())
        .map_err(anyhow::Error::from)
        .and_then(|_| serde_json::to_string_pretty(s).map_err(Into::into))
        .and_then(|t| std::fs::write(settings_file(), t).map_err(Into::into));
    if let Err(e) = result {
        log_warn!("Einstellungen nicht gespeichert ({}): {e:#}", settings_file().display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn einstellungen_lesen() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
        let s: Settings = serde_json::from_str(r#"{"printer":"DYMO LabelWriter 5XL","paper":"2166659 DHL Labels"}"#).unwrap();
        assert_eq!(s.printer, "DYMO LabelWriter 5XL");
        assert_eq!(s.paper, "2166659 DHL Labels");
        assert!(s.language.is_empty());
    }
}
