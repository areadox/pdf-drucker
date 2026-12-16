//! Etikettendruck – Versandetiketten und Internetmarken aus einer PDF auf einen
//! Etikettendrucker drucken.
//!
//! Eine PDF öffnen (Doppelklick über „Öffnen mit“, auf das Programm ziehen oder über den
//! Öffnen-Dialog), den Etikettbereich mit der Maus wählen und nur diesen auf den
//! Etikettendrucker (z. B. DYMO LabelWriter) drucken. Internetmarken der Deutschen Post werden
//! erkannt und einzeln in Originalgröße auf Etiketten oder Briefumschläge gedruckt.
//!
//! Außerdem lassen sich Internetmarken (Portokasse der Post) und DHL-Paketmarken
//! (Geschäftskunden) direkt über die Schnittstellen von Post und DHL kaufen und drucken.
//!
//! Hervorgegangen aus dem Versandetikett-Fenster von PDF-Ablage, läuft aber ganz eigenständig.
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
mod adressen;
mod config;
mod dhl_online;
mod dhl_paket;
mod dymo;
mod envelope;
mod form;
mod internetmarke;
mod kaeufe;
mod kauf;
mod logic;
mod netz;
mod pdf;
mod spooler;
mod start;
mod ui;
mod util;
mod window;
mod zugang;
mod zugang_fenster;

use anyhow::{bail, Context, Result};
use std::path::Path;

const HILFE: &str = "Etikettendruck – Versandetiketten und Internetmarken drucken

Aufruf:
  Etikettendruck.exe                      Startfenster (PDF öffnen, Marken kaufen)
  Etikettendruck.exe DATEI.pdf            diese PDF öffnen
  Etikettendruck.exe selftest [--ergebnis DATEI]   PDF-Darstellung prüfen
  Etikettendruck.exe make-test-pdf DATEI  Test-PDF erzeugen
  Etikettendruck.exe version              Version anzeigen";

const HELP: &str = "Etikettendruck – print shipping labels and stamps

Usage:
  Etikettendruck.exe                      start window (open PDF, buy postage)
  Etikettendruck.exe FILE.pdf             open this PDF
  Etikettendruck.exe selftest [--result FILE]   check PDF rendering
  Etikettendruck.exe make-test-pdf FILE   create a test PDF
  Etikettendruck.exe version              show version";

fn help() -> &'static str {
    i18n::t(HILFE, HELP)
}

/// Wert einer Option; `names`: deutscher und englischer Name.
fn option(args: &[String], names: &[&str]) -> Option<String> {
    args.iter().position(|a| names.contains(&a.as_str())).and_then(|i| args.get(i + 1).cloned())
}

/// Befehle für Build-Test und Fehlersuche (Ausgabe in die Konsole).
fn command(cmd: &str, args: &[String]) -> Option<Result<i32>> {
    Some(match cmd {
        "selftest" => pdf::cmd_selftest(option(args, &["--ergebnis", "--result"])),
        "make-test-pdf" => args
            .first()
            .context(i18n::t("Bitte den Dateinamen angeben.", "Please specify the file name."))
            .and_then(|f| pdf::write_test_pdf(Path::new(f)))
            .map(|_| 0),
        "version" | "--version" => {
            ui::message(&format!("{} {}", config::APP_NAME, config::APP_VERSION), false);
            Ok(0)
        }
        // Für den Build-Test: Fenster ohne Klick öffnen
        "fenstertest" => {
            match args.first().map(String::as_str) {
                Some("zugang") => {
                    zugang_fenster::run(std::ptr::null_mut());
                }
                Some("paket") => {
                    kauf::run(std::ptr::null_mut(), kauf::Art::DhlPaket);
                }
                Some("online") => {
                    kauf::run(std::ptr::null_mut(), kauf::Art::DhlOnline);
                }
                _ => {
                    kauf::run(std::ptr::null_mut(), kauf::Art::Internetmarke);
                }
            }
            Ok(0)
        }
        "help" | "--help" | "-h" | "/?" => {
            ui::message(help(), false);
            Ok(0)
        }
        _ => return None,
    })
}

fn run(args: &[String]) -> Result<i32> {
    let settings = config::load();
    let path = match args.first() {
        Some(file) if !file.starts_with("--") => Path::new(file).to_path_buf(),
        Some(other) => bail!("{}", tr!("Unbekannte Option: {other}\n\n{}", "Unknown option: {other}\n\n{}", help())),
        // Ohne PDF: Startfenster (PDF öffnen, Marken kaufen …)
        None => match start::run(&settings) {
            start::Aktion::Pdf(p) => p,
            start::Aktion::Ende => return Ok(0),
        },
    };
    window::run(&path, settings)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().cloned().unwrap_or_default();
    let is_command = command_name(&cmd);
    if is_command {
        ui::attach_console();
    }
    logging::init();
    config::load(); // stellt die Sprache ein
    let result = if is_command {
        command(&cmd, args.get(1..).unwrap_or(&[])).unwrap_or(Ok(0))
    } else {
        run(&args)
    };
    let code = match result {
        Ok(code) => code,
        Err(e) => {
            log_error!("{e:#}");
            ui::message(&format!("{e:#}"), true);
            1
        }
    };
    std::process::exit(code);
}

/// Ist `cmd` ein Befehl (und keine PDF-Datei)? Eine vorhandene Datei gleichen Namens geht vor.
fn command_name(cmd: &str) -> bool {
    matches!(cmd, "selftest" | "make-test-pdf" | "version" | "--version" | "help" | "--help" | "-h" | "/?" | "fenstertest")
        && !Path::new(cmd).is_file()
}
