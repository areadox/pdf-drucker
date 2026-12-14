//! PDF-Ablage – virtueller PDF-Drucker für Windows.
//!
//! Bis zu fünf PDF-Drucker: Was auf einen davon gedruckt wird, landet ohne Nachfrage als PDF in
//! dessen Zielordner – benannt nach Datum, Uhrzeit und Dokumentname. Optional wird die PDF
//! zusätzlich auf einem echten Drucker ausgegeben.
//!
//! Copyright (C) 2026 areadox
//!
//! Dieses Programm ist freie Software: Sie können es unter den Bedingungen der GNU General
//! Public License, Version 3 oder (nach Ihrer Wahl) jeder späteren Version, wie von der Free
//! Software Foundation veröffentlicht, weitergeben und/oder verändern. Es wird OHNE JEDE
//! GEWÄHRLEISTUNG bereitgestellt. Siehe die Datei LICENSE oder <https://www.gnu.org/licenses/>.

#![windows_subsystem = "windows"]

#[macro_use]
mod logging;
#[macro_use]
mod i18n;
mod config;
mod dymo;
mod envelope;
mod install;
mod label;
mod logic;
mod pdf;
mod settings;
mod spooler;
mod tray;
mod ui;
mod update;
mod util;
mod watch;

use anyhow::{bail, Context, Result};
use std::path::Path;

const HILFE: &str = "PDF-Ablage – virtueller PDF-Drucker

Befehle:
  PDF-Ablage.exe                          Tray-App starten (läuft sie schon: Einstellungen öffnen)
  PDF-Ablage.exe einstellungen            Einstellungen öffnen
  PDF-Ablage.exe sync                     alle Drucker gemäß Einstellungen einrichten (Administrator)
  PDF-Ablage.exe install [--name NAME] [--ordner PFAD]   ersten Drucker einrichten (Administrator)
  PDF-Ablage.exe uninstall                alle PDF-Ablage-Drucker entfernen (Administrator)
  PDF-Ablage.exe pruefen                  Drucker, Anschluss und Treiber prüfen (Exit 1 bei Problemen)
  PDF-Ablage.exe reparieren               fehlende/veränderte Drucker reparieren (Administrator, ohne Fenster)
  PDF-Ablage.exe run                      Überwachung ohne Tray
  PDF-Ablage.exe autostart [--aus]        beim Anmelden starten / nicht mehr starten
  PDF-Ablage.exe config                   Einstellungen anzeigen
  PDF-Ablage.exe print DATEI [DRUCKER]    PDF ausdrucken
  PDF-Ablage.exe etikett DATEI [--drucker-id N]   Versandetikett aus der PDF wählen und drucken
  PDF-Ablage.exe selftest [DRUCKER] [--ergebnis DATEI]   Darstellung/Testdruck prüfen
  PDF-Ablage.exe make-test-pdf DATEI      Test-PDF erzeugen
  PDF-Ablage.exe version                  Version anzeigen";

const HELP: &str = "PDF-Ablage – virtual PDF printer

Commands:
  PDF-Ablage.exe                          start the tray app (if already running: open settings)
  PDF-Ablage.exe settings                 open settings
  PDF-Ablage.exe sync                     set up all printers as configured (administrator)
  PDF-Ablage.exe install [--name NAME] [--folder PATH]   set up the first printer (administrator)
  PDF-Ablage.exe uninstall                remove all PDF-Ablage printers (administrator)
  PDF-Ablage.exe check                    check printers, port and driver (exit code 1 on problems)
  PDF-Ablage.exe repair                   repair missing/changed printers (administrator, no window)
  PDF-Ablage.exe run                      receive print jobs without tray
  PDF-Ablage.exe autostart [--off]        start at sign-in / stop starting at sign-in
  PDF-Ablage.exe config                   show settings
  PDF-Ablage.exe print FILE [PRINTER]     print a PDF
  PDF-Ablage.exe label FILE [--printer-id N]   pick the shipping label from the PDF and print it
  PDF-Ablage.exe selftest [PRINTER] [--result FILE]   check rendering/test print
  PDF-Ablage.exe make-test-pdf FILE       create a test PDF
  PDF-Ablage.exe version                  show version";

/// Hilfetext in der aktuellen Sprache.
fn help() -> &'static str {
    i18n::t(HILFE, HELP)
}

const VALUE_OPTIONS: [&str; 7] = ["--name", "--ordner", "--folder", "--ergebnis", "--result", "--drucker-id", "--printer-id"];

/// Wert einer Option; `names`: deutscher und englischer Name.
fn option(args: &[String], names: &[&str]) -> Option<String> {
    args.iter().position(|a| names.contains(&a.as_str())).and_then(|i| args.get(i + 1).cloned())
}

fn positional(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
        } else if VALUE_OPTIONS.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with("--") {
            out.push(a.clone());
        }
    }
    out
}

fn run(cmd: &str, args: &[String]) -> Result<i32> {
    match cmd {
        "tray" => tray::run(args.iter().any(|a| a == "--nach-update")),
        "run" => watch::run_console(),
        "install" => install::cmd_install(option(args, &["--name"]), option(args, &["--ordner", "--folder"])),
        "uninstall" => install::cmd_uninstall(),
        "sync" => install::cmd_sync(),
        "pruefen" | "check" => install::cmd_check(),
        "reparieren" | "repair" => install::cmd_repair(),
        "einstellungen" | "settings" => {
            if !tray::signal_running_instance() {
                settings::run_standalone();
            }
            Ok(0)
        }
        "autostart" => {
            let off = args.iter().any(|a| a == "--aus" || a == "--off");
            install::set_autostart(!off)?;
            let msg = if off {
                i18n::t("Autostart deaktiviert.", "Autostart turned off.")
            } else {
                i18n::t("Autostart eingerichtet.", "Autostart turned on.")
            };
            ui::message(msg, false);
            Ok(0)
        }
        "config" => {
            ui::message(
                &tr!(
                    "Konfigurationsdatei: {}\n{}\nProtokoll: {}",
                    "Settings file: {}\n{}\nLog: {}",
                    config::config_file().display(),
                    serde_json::to_string_pretty(&config::load())?,
                    config::log_file().display()
                ),
                false,
            );
            Ok(0)
        }
        "version" | "--version" => {
            ui::message(&format!("{} {}", config::APP_NAME, config::APP_VERSION), false);
            Ok(0)
        }
        "print" => {
            let pos = positional(args);
            let file = pos.first().context(i18n::t("Bitte die PDF-Datei angeben.", "Please specify the PDF file."))?;
            let printer = match pos.get(1) {
                Some(p) => p.clone(),
                None => {
                    let cfg = config::load();
                    let first = cfg.first();
                    let wanted = first.prints.first().map(|o| o.printer.clone()).unwrap_or_default();
                    watch::resolve_printer(&cfg, &first.name, &wanted)?
                }
            };
            let path = Path::new(file);
            let doc_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let pages = pdf::PdfPrinter::new()?.print(&pdf::read_pdf(path)?, &printer, "", 1, &doc_name)?;
            ui::message(&tr!("{pages} Seite(n) an '{printer}' gedruckt.", "{pages} page(s) printed to '{printer}'."), false);
            Ok(0)
        }
        "etikett" | "label" => {
            let pos = positional(args);
            let file = pos.first().context(i18n::t("Bitte die PDF-Datei angeben.", "Please specify the PDF file."))?;
            let id = match option(args, &["--drucker-id", "--printer-id"]) {
                Some(v) => Some(v.parse::<u8>().context(i18n::t("--drucker-id: Nummer 1–5 erwartet", "--printer-id: number 1–5 expected"))?),
                None => None,
            };
            label::run(file, id)
        }
        "selftest" => pdf::cmd_selftest(positional(args).first().cloned(), option(args, &["--ergebnis", "--result"])),
        "make-test-pdf" => {
            let pos = positional(args);
            pdf::write_test_pdf(Path::new(pos.first().context(i18n::t("Bitte den Dateinamen angeben.", "Please specify the file name."))?))?;
            Ok(0)
        }
        "help" | "--help" | "-h" | "/?" => {
            ui::message(help(), false);
            Ok(0)
        }
        other => bail!("{}", tr!("Unbekannter Befehl: {other}\n\n{}", "Unknown command: {other}\n\n{}", help())),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().cloned().unwrap_or_else(|| "tray".into());
    if cmd != "tray" {
        ui::attach_console();
    }
    logging::init();
    config::load(); // stellt die Sprache ein
    let rest = args.get(1..).unwrap_or(&[]);
    let code = match run(&cmd, rest) {
        Ok(code) => code,
        Err(e) => {
            log_error!("{e:#}");
            ui::message(&format!("{e:#}"), true);
            1
        }
    };
    std::process::exit(code);
}
