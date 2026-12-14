//! Pfade und Einstellungen. Bis zu fünf PDF-Drucker mit jeweils eigenen Einstellungen.
//!
//! Ältere Versionen hatten nur einen Drucker mit Einstellungen auf oberster Ebene der
//! config.json – diese werden beim Laden automatisch in den ersten Drucker übernommen.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const APP_NAME: &str = "PDF-Ablage";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "areadox/pdf-drucker";
pub const SETUP_ASSET: &str = "PDF-Ablage-Setup.exe";
pub const MAX_PRINTERS: usize = 5;
/// Speicherorte je Drucker (Hauptordner + bis zu 4 weitere)
pub const MAX_DIRS: usize = 5;
/// Höchstens so viele Papierausdrucke je PDF-Drucker (z. B. Briefpapier, Durchschlag, Ablage)
pub const MAX_PRINTS: usize = 4;
pub const DEFAULT_PATTERN: &str = "{datum}_{uhrzeit}_{titel}.pdf";

/// Entwicklungs-Builds (ohne Versionsnummer) suchen nicht nach Updates.
pub fn is_dev_build() -> bool {
    APP_VERSION == "0.0.0"
}

pub fn app_dir() -> PathBuf {
    let base = std::env::var_os("PROGRAMDATA").unwrap_or_else(|| r"C:\ProgramData".into());
    PathBuf::from(base).join("PDFDrucker")
}

/// Gemeinsamer Anschluss aller PDF-Ablage-Drucker: Windows schreibt jeden Druckauftrag einzeln
/// in diese Pipe. Weil sich alle Drucker den Anschluss teilen, arbeitet Windows die Aufträge
/// nacheinander ab – der PDF-Treiber verträgt keine gleichzeitigen Aufträge mehrerer Drucker.
pub const PIPE_NAME: &str = r"\\.\pipe\PDFAblage";

/// Anschluss älterer Versionen (feste Datei), wird bei der Einrichtung entfernt.
pub fn old_spool_file() -> PathBuf {
    app_dir().join("spool").join("eingang.pdf")
}

/// Gehört ein Drucker-Anschluss zu PDF-Ablage?
pub fn is_our_port(port: &str) -> bool {
    let p = port.to_ascii_lowercase();
    p.starts_with(&PIPE_NAME.to_ascii_lowercase())
        || p == old_spool_file().to_string_lossy().to_ascii_lowercase()
}

pub fn config_file() -> PathBuf {
    app_dir().join("config.json")
}
/// Zuletzt gewählte Etikettbereiche je Drucker
pub fn label_file() -> PathBuf {
    app_dir().join("etikett.json")
}
/// Einstellungen für den Druck von Internetmarken auf Briefumschläge
pub fn envelope_file() -> PathBuf {
    app_dir().join("umschlag.json")
}
pub fn log_file() -> PathBuf {
    app_dir().join("pdf_drucker.log")
}

fn documents_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    home.join("Documents")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrinterConfig {
    /// 1–5, bleibt beim Umbenennen gleich
    pub id: u8,
    /// Name des Druckers in Windows
    pub name: String,
    /// Name beim letzten Einrichten in Windows (zum Erkennen von Umbenennungen)
    pub installed_name: String,
    /// Hauptordner (für „Zielordner öffnen“, „Nach dem Speichern öffnen“ und den Ausdruck)
    pub target_dir: String,
    /// Weitere Speicherorte – die PDF wird zusätzlich in jedem davon gespeichert (bis zu 4)
    pub extra_dirs: Vec<String>,
    /// Dateinamen-Vorlage, Platzhalter: {titel} {datum} {uhrzeit} {programm} ({zeit} = {uhrzeit})
    pub filename_pattern: String,
    pub open_after_save: bool,
    /// Gespeicherte PDF zusätzlich auf Papier ausdrucken, und zwar jeden Eintrag in `prints`
    pub print_after_save: bool,
    /// Drucker des ersten Ausdrucks (für ältere Versionen; maßgeblich ist `prints`)
    pub print_printer: String,
    /// Ausdrucke: je Eintrag Drucker, Papierfach und Anzahl (z. B. Briefpapier aus Fach 1,
    /// Durchschlag aus Fach 2, Ablage aus Fach 3)
    pub prints: Vec<PrintOut>,
    /// Versandetikett (z. B. DHL): nach dem Speichern den Etikettbereich wählen lassen und nur
    /// diesen auf einen Etikettendrucker drucken
    pub label: bool,
    pub label_printer: String,
    /// Papierformat des Etikettendruckers, Name wie im Treiber ("" = dessen Standardformat,
    /// also die eingelegte Rolle, wie in Windows eingestellt). Gilt auch für Internetmarken.
    pub label_paper: String,
}

/// Ein Papierausdruck.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrintOut {
    /// Drucker ("" = Windows-Standarddrucker)
    pub printer: String,
    /// Papierfach, Name wie im Treiber ("" = automatisch)
    pub tray: String,
    /// Anzahl (1–9)
    pub copies: u8,
}

impl Default for PrintOut {
    fn default() -> Self {
        Self { printer: String::new(), tray: String::new(), copies: 1 }
    }
}

impl PrintOut {
    /// Kurzbeschreibung für Meldungen, z. B. „HP Color Laser, Fach 2, 2×“.
    pub fn describe(&self, printer: &str) -> String {
        let mut s = printer.to_string();
        if !self.tray.trim().is_empty() {
            s.push_str(&format!(", {}", self.tray.trim()));
        }
        if self.copies > 1 {
            s.push_str(&format!(", {}×", self.copies));
        }
        s
    }
}

impl PrinterConfig {
    pub fn new(id: u8) -> Self {
        let name = if id <= 1 { APP_NAME.to_string() } else { format!("{APP_NAME} {id}") };
        Self {
            id,
            target_dir: documents_dir().join(&name).to_string_lossy().into_owned(),
            name,
            installed_name: String::new(),
            extra_dirs: Vec::new(),
            filename_pattern: DEFAULT_PATTERN.into(),
            open_after_save: false,
            print_after_save: false,
            print_printer: String::new(),
            prints: Vec::new(),
            label: false,
            label_printer: String::new(),
            label_paper: String::new(),
        }
    }

    /// Alle Speicherorte: Hauptordner zuerst, ohne leere und doppelte, höchstens 5.
    pub fn all_dirs(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for d in std::iter::once(&self.target_dir).chain(self.extra_dirs.iter()) {
            let d = d.trim();
            if !d.is_empty() && !out.iter().any(|o| same_dir(o, d)) {
                out.push(d.to_string());
            }
        }
        out.truncate(MAX_DIRS);
        out
    }

    /// Setzt die Speicherorte (erster = Hauptordner).
    pub fn set_dirs(&mut self, dirs: &[String]) {
        self.target_dir = dirs.first().cloned().unwrap_or_default();
        self.extra_dirs = dirs.iter().skip(1).take(MAX_DIRS - 1).cloned().collect();
    }
}

/// Gleicher Ordner? (Groß-/Kleinschreibung und abschließender Backslash egal)
pub fn same_dir(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim().trim_end_matches(['\\', '/']).to_lowercase();
    norm(a) == norm(b)
}

impl Default for PrinterConfig {
    fn default() -> Self {
        Self::new(1)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(default)]
    pub printers: Vec<PrinterConfig>,
    pub notify: bool,
    /// Sprache der Oberfläche: "" = wie Windows, "de", "en"
    pub language: String,
    pub auto_update_check: bool,
    /// Autostart wurde einmalig als Standard eingeschaltet (danach gilt die Menü-Einstellung)
    pub autostart_default_applied: bool,
    /// Nur nötig, solange das GitHub-Repo privat ist (Fine-grained Token, nur "Contents: Read")
    pub github_token: String,

    // Einstellungen älterer Versionen (nur lesen, werden in printers[0] übernommen)
    #[serde(skip_serializing)]
    printer_name: Option<String>,
    #[serde(skip_serializing)]
    target_dir: Option<String>,
    #[serde(skip_serializing)]
    filename_pattern: Option<String>,
    #[serde(skip_serializing)]
    open_after_save: Option<bool>,
    #[serde(skip_serializing)]
    print_after_save: Option<bool>,
    #[serde(skip_serializing)]
    print_printer: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            printers: Vec::new(),
            notify: true,
            language: String::new(),
            auto_update_check: true,
            autostart_default_applied: false,
            github_token: String::new(),
            printer_name: None,
            target_dir: None,
            filename_pattern: None,
            open_after_save: None,
            print_after_save: None,
            print_printer: None,
        }
    }
}

impl Config {
    /// Alte Einzel-Einstellungen übernehmen, IDs prüfen, auf 5 Drucker begrenzen.
    fn normalize(&mut self) {
        if self.printers.is_empty() {
            let mut p = PrinterConfig::new(1);
            if let Some(v) = self.printer_name.take() {
                p.name = v;
            }
            if let Some(v) = self.target_dir.take() {
                p.target_dir = v;
            }
            if let Some(v) = self.filename_pattern.take() {
                p.filename_pattern = v;
            }
            if let Some(v) = self.open_after_save.take() {
                p.open_after_save = v;
            }
            if let Some(v) = self.print_after_save.take() {
                p.print_after_save = v;
            }
            if let Some(v) = self.print_printer.take() {
                p.print_printer = v;
            }
            self.printers.push(p);
        }
        self.printers.truncate(MAX_PRINTERS);
        let mut used = Vec::new();
        for p in &mut self.printers {
            if p.id == 0 || p.id as usize > MAX_PRINTERS || used.contains(&p.id) {
                p.id = (1..=MAX_PRINTERS as u8).find(|i| !used.contains(i)).unwrap_or(1);
            }
            used.push(p.id);
            if p.filename_pattern.trim().is_empty() {
                p.filename_pattern = DEFAULT_PATTERN.into();
            }
            // Ältere Einstellung: ein Ausdruck auf `print_printer`
            if p.prints.is_empty() && p.print_after_save {
                p.prints.push(PrintOut { printer: p.print_printer.clone(), ..PrintOut::default() });
            }
            p.prints.truncate(MAX_PRINTS);
            for o in &mut p.prints {
                o.copies = o.copies.clamp(1, 9);
            }
            p.print_printer = p.prints.first().map(|o| o.printer.clone()).unwrap_or_default();
            let dirs = p.all_dirs();
            if !dirs.is_empty() {
                p.set_dirs(&dirs);
            }
        }
    }

    /// Kleinste freie Nummer für einen neuen Drucker.
    pub fn free_id(printers: &[PrinterConfig]) -> Option<u8> {
        (1..=MAX_PRINTERS as u8).find(|i| !printers.iter().any(|p| p.id == *i))
    }

    pub fn printer(&self, id: u8) -> Option<&PrinterConfig> {
        self.printers.iter().find(|p| p.id == id)
    }

    pub fn first(&self) -> PrinterConfig {
        self.printers.first().cloned().unwrap_or_default()
    }

    pub fn is_own_printer(&self, name: &str) -> bool {
        self.printers.iter().any(|p| p.name.eq_ignore_ascii_case(name))
    }
}

pub fn load() -> Config {
    let path = config_file();
    let mut cfg = match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
            Ok(cfg) => cfg,
            Err(e) => {
                log_warn!("config.json nicht lesbar ({e}), nutze Standardwerte.");
                Config::default()
            }
        },
        Err(_) => Config::default(),
    };
    cfg.normalize();
    crate::i18n::set(&cfg.language);
    cfg
}

pub fn save(cfg: &Config) -> Result<()> {
    std::fs::create_dir_all(app_dir())?;
    std::fs::write(config_file(), serde_json::to_string_pretty(cfg)?)?;
    Ok(())
}

/// Prüft einen Druckernamen auf Zeichen, die Windows nicht erlaubt.
pub fn validate_printer_name(name: &str) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(crate::i18n::t("Der Druckername darf nicht leer sein.", "The printer name must not be empty.").into());
    }
    if n.chars().count() > 200 {
        return Err(crate::i18n::t(
            "Der Druckername ist zu lang (höchstens 200 Zeichen).",
            "The printer name is too long (at most 200 characters).",
        )
        .into());
    }
    if n.contains(['\\', ',', '!']) {
        return Err(tr!("„{n}“: Druckernamen dürfen kein \\ , oder ! enthalten.", "“{n}”: printer names must not contain \\ , or !."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Config {
        let mut c: Config = serde_json::from_str(json).unwrap();
        c.normalize();
        c
    }

    #[test]
    fn alte_einstellungen_werden_uebernommen() {
        let c = parse(
            r#"{"printer_name":"Büro","target_dir":"C:\\Nextcloud\\PDFS","filename_pattern":"{titel}",
                "open_after_save":true,"print_after_save":true,"print_printer":"Brother","notify":false,
                "poll_interval":0.5}"#,
        );
        assert_eq!(c.printers.len(), 1);
        let p = &c.printers[0];
        assert_eq!((p.id, p.name.as_str(), p.target_dir.as_str()), (1, "Büro", r"C:\Nextcloud\PDFS"));
        assert_eq!(p.filename_pattern, "{titel}");
        assert!(p.open_after_save && p.print_after_save);
        assert_eq!(p.print_printer, "Brother");
        assert_eq!(p.prints, vec![PrintOut { printer: "Brother".into(), tray: String::new(), copies: 1 }]);
        assert!(!c.notify);
        // Alte Felder werden nicht mehr geschrieben
        let out = serde_json::to_string(&c).unwrap();
        assert!(!out.contains("printer_name") && out.contains("printers"));
    }

    #[test]
    fn mehrere_ausdrucke() {
        // Drei Ausdrucke aus verschiedenen Fächern; Anzahl wird begrenzt, erster Drucker gespiegelt
        let c = parse(
            r#"{"printers":[{"id":1,"name":"Rechnung","print_after_save":true,"prints":[
                {"printer":"HP","tray":"Fach 1"},
                {"printer":"HP","tray":"Fach 2","copies":0},
                {"printer":"HP","tray":"Fach 3","copies":42}]}]}"#,
        );
        let p = &c.printers[0];
        assert_eq!(p.prints.len(), 3);
        assert_eq!(p.prints.iter().map(|o| o.copies).collect::<Vec<_>>(), vec![1, 1, 9]);
        assert_eq!(p.print_printer, "HP");
        assert_eq!(p.prints[2].describe("HP"), "HP, Fach 3, 9×");
        assert_eq!(PrintOut::default().describe("Brother"), "Brother");
        // Ohne Ausdruck bleibt die Liste leer
        let c = parse(r#"{"printers":[{"id":1,"name":"A"}]}"#);
        assert!(c.printers[0].prints.is_empty());
    }

    #[test]
    fn neue_installation() {
        let c = parse("{}");
        assert_eq!(c.printers.len(), 1);
        assert_eq!(c.printers[0].name, "PDF-Ablage");
        assert_eq!(c.printers[0].filename_pattern, "{datum}_{uhrzeit}_{titel}.pdf");
    }

    #[test]
    fn ids_und_grenzen() {
        let c = parse(r#"{"printers":[{"id":2,"name":"A"},{"id":2,"name":"B"},{"name":"C"},{"id":9,"name":"D"},
            {"id":1,"name":"E"},{"id":3,"name":"F"}]}"#);
        assert_eq!(c.printers.len(), MAX_PRINTERS);
        let mut ids: Vec<u8> = c.printers.iter().map(|p| p.id).collect();
        ids.sort();
        assert_eq!(ids, vec![1, 2, 3, 4, 5]);
        assert_eq!(Config::free_id(&c.printers), None);
    }

    #[test]
    fn speicherorte() {
        let c = parse(r#"{"printers":[{"id":1,"name":"A","target_dir":"C:\\Ablage",
            "extra_dirs":["D:\\Kopie","","c:\\ablage\\","E:\\B","F:\\C","G:\\D","H:\\E"]}]}"#);
        let p = &c.printers[0];
        assert_eq!(p.all_dirs(), vec![r"C:\Ablage", r"D:\Kopie", r"E:\B", r"F:\C", r"G:\D"]);
        assert_eq!(p.extra_dirs.len(), 4);
        // Ältere Konfiguration ohne extra_dirs
        let alt = parse(r#"{"printers":[{"id":1,"name":"A","target_dir":"C:\\Ablage"}]}"#);
        assert_eq!(alt.printers[0].all_dirs(), vec![r"C:\Ablage"]);
        assert!(!alt.printers[0].label && alt.printers[0].label_printer.is_empty());
        assert!(same_dir(r"C:\X\", r"c:\x"));
    }

    #[test]
    fn namen_pruefen() {
        assert!(validate_printer_name("PDF-Ablage Rechnungen").is_ok());
        assert!(validate_printer_name("  ").is_err());
        assert!(validate_printer_name(r"a\b").is_err());
        assert!(validate_printer_name("a,b").is_err());
    }
}
