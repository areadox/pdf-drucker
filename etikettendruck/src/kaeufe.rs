//! Gekaufte Marken und Labels: Ablage, Kaufprotokoll und Drucken.
//!
//! Alles Gekaufte wird sofort in `Dokumente\Etikettendruck\Käufe` gespeichert (Antwort der
//! Schnittstelle, Marken als ZIP/PNG, DHL-Labels als PDF) und in `kaeufe.csv` protokolliert.
//! So geht nichts Bezahltes verloren, auch wenn der Druck fehlschlägt.

use crate::form;
use crate::i18n::t;
use crate::internetmarke::{self as im, Dateiart};
use crate::logic::{self, Image};
use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::HWND;

/// Wohin gekaufte Internetmarken gedruckt werden
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ziel {
    Etikett,
    Umschlag,
    Keins,
}

pub fn ordner() -> PathBuf {
    let docs = std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Documents")).filter(|d| d.is_dir());
    match docs {
        Some(d) => d.join("Etikettendruck").join("Käufe"),
        None => crate::config::app_dir().join("Käufe"),
    }
}

pub fn zeitstempel() -> String {
    chrono::Local::now().format("%Y-%m-%d_%H%M%S").to_string()
}

/// Dateiname ohne Zeichen, die Windows nicht erlaubt.
fn sauber(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect()
}

pub fn speichern(name: &str, inhalt: &[u8]) -> Result<PathBuf> {
    let dir = ordner();
    std::fs::create_dir_all(&dir).with_context(|| format!("{} nicht anlegbar", dir.display()))?;
    let pfad = dir.join(sauber(name));
    std::fs::write(&pfad, inhalt).with_context(|| format!("{} nicht schreibbar", pfad.display()))?;
    Ok(pfad)
}

/// Zeile ins Kaufprotokoll `kaeufe.csv` (Semikolon, für Excel).
pub fn protokoll(art: &str, produkt: &str, betrag_cent: Option<i64>, nummer: &str, empfaenger: &str, datei: &Path) {
    let pfad = ordner().join("kaeufe.csv");
    let neu = !pfad.exists();
    let r = (|| -> Result<()> {
        std::fs::create_dir_all(ordner())?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&pfad)?;
        if neu {
            f.write_all("\u{feff}Datum;Art;Produkt;Betrag;Nummer;Empfänger;Datei\r\n".as_bytes())?;
        }
        let feld = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let zeile = [
            chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
            art.to_string(),
            produkt.to_string(),
            betrag_cent.map(im::euro).unwrap_or_default(),
            nummer.to_string(),
            empfaenger.to_string(),
            datei.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        ]
        .iter()
        .map(|s| feld(s))
        .collect::<Vec<_>>()
        .join(";");
        f.write_all(format!("{zeile}\r\n").as_bytes())?;
        Ok(())
    })();
    if let Err(e) = r {
        log_warn!("Kaufprotokoll nicht geschrieben ({}): {e:#}", pfad.display());
    }
}

/// Marken aus einer heruntergeladenen Datei (ZIP mit PNGs oder einzelnes PNG).
pub fn marken_aus_datei(bytes: &[u8]) -> Result<Vec<Image>> {
    match im::dateiart(bytes) {
        Dateiart::Zip => im::pngs_aus_zip(bytes)?.iter().map(|(_, p)| im::png_zu_bild(p)).collect(),
        Dateiart::Png => Ok(vec![im::png_zu_bild(bytes)?]),
        Dateiart::Pdf => bail!(
            "{}",
            t(
                "Die Post hat eine PDF statt Bildern geliefert. Sie ist gespeichert und lässt sich in Etikettendruck öffnen.",
                "Deutsche Post delivered a PDF instead of images. It is saved and can be opened in Etikettendruck."
            )
        ),
        Dateiart::Unbekannt => bail!("{}", t("Unbekanntes Dateiformat der Marken.", "Unknown stamp file format.")),
    }
}

/// Druckt Marken (300 dpi) auf den Etikettendrucker in Originalgröße oder öffnet das
/// Umschlag-Fenster. Gibt zurück, ob gedruckt wurde.
pub fn marken_drucken(parent: HWND, marken: Vec<Image>, ziel: Ziel, doc: &str) -> Result<bool> {
    let px_per_mm = im::DPI / 25.4;
    match ziel {
        Ziel::Keins => Ok(false),
        Ziel::Umschlag => Ok(crate::envelope::run(parent, marken, px_per_mm, doc)),
        Ziel::Etikett => {
            let settings = crate::config::load();
            let drucker = if settings.printer.is_empty() { crate::window::guess_printer() } else { settings.printer.clone() };
            if drucker.is_empty() {
                bail!(
                    "{}",
                    t(
                        "Es ist kein Etikettendrucker eingestellt. Bitte einmal eine PDF öffnen und im Etikettenfenster den Drucker wählen.",
                        "No label printer is set. Please open a PDF once and choose the printer in the label window."
                    )
                );
            }
            let papier = crate::window::paper_for(&drucker, &settings.paper);
            let p = crate::pdf::LabelPrinter::open(&drucker, &papier)?;
            let marken: Vec<Image> = marken
                .into_iter()
                .map(|m| {
                    let rot = logic::auto_rotation(m.w as f64, m.h as f64, p.width as f64, p.height as f64);
                    m.rotate(rot)
                })
                .collect();
            p.print_mm(&marken, px_per_mm, doc)?;
            log_info!("{} gekaufte Internetmarke(n) auf {drucker} gedruckt", marken.len());
            Ok(true)
        }
    }
}

/// „Gekaufte Marken erneut drucken“: Datei aus dem Kauf-Ordner wählen (ZIP/PNG, oder die
/// gespeicherte Kaufantwort .json – dann werden die Marken neu von der Post geladen).
pub fn erneut_drucken(parent: HWND) {
    let Some(pfad) = rfd::FileDialog::new()
        .set_title(t("Gekaufte Marken wählen", "Choose purchased stamps"))
        .add_filter(t("Marken", "Stamps"), &["zip", "png", "json"])
        .set_directory(ordner())
        .pick_file()
    else {
        return;
    };
    let ergebnis = (|| -> Result<bool> {
        let bytes = std::fs::read(&pfad).with_context(|| pfad.display().to_string())?;
        let marken = if pfad.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
            let kauf = im::kauf_aus_json(&String::from_utf8_lossy(&bytes))?;
            form::bitte_warten(parent);
            let daten = match im::herunterladen(&kauf.link) {
                Ok(d) => d,
                Err(_) => {
                    // Link abgelaufen: über die Bestellnummer neu abrufen (ohne neue Zahlung)
                    let z = crate::zugang::Zugang::laden();
                    let s = im::anmelden(&z)?;
                    let (_, neu) = im::erneut_abrufen(&s, &kauf.bestellnummer)?;
                    im::herunterladen(&neu.link)?
                }
            };
            let name = format!("{}_Internetmarke_{}.zip", zeitstempel(), kauf.bestellnummer);
            speichern(&name, &daten)?;
            marken_aus_datei(&daten)?
        } else {
            marken_aus_datei(&bytes)?
        };
        let frage = tr!(
            "{} Marke(n) gefunden.\n\nJa: auf den Etikettendrucker drucken\nNein: auf Briefumschläge drucken",
            "{} stamp(s) found.\n\nYes: print on the label printer\nNo: print on envelopes",
            marken.len()
        );
        let ziel = match form::ja_nein_abbrechen(parent, &frage) {
            Some(true) => Ziel::Etikett,
            Some(false) => Ziel::Umschlag,
            None => return Ok(false),
        };
        let doc = pfad.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        marken_drucken(parent, marken, ziel, &doc)
    })();
    if let Err(e) = ergebnis {
        form::fehler(parent, &format!("{e:#}"));
    }
}
