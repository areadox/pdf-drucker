//! Fenster „Marke kaufen“: Internetmarke (Deutsche Post) oder DHL-Paketmarke (Geschäftskunden).
//!
//! Empfänger eintippen, aus den gespeicherten wählen oder per CSV importieren; Produkt wählen;
//! nach einer Rückfrage kaufen. Internetmarken werden danach gleich auf Etikett oder Umschlag
//! gedruckt, DHL-Labels im Etikettenfenster geöffnet.

use crate::adressen::{self, Adressbuch, Adresse};
use crate::dhl_paket;
use crate::form::{self, *};
use crate::i18n::t;
use crate::internetmarke::{self as im, Produkt};
use crate::kaeufe::{self, Ziel};
use crate::zugang::{Zugang, DHL_DRUCKFORMATE, DHL_PRODUKTE};
use anyhow::{bail, Result};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, DestroyWindow, WM_CLOSE, WM_COMMAND, WM_DESTROY};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Art {
    Internetmarke,
    DhlPaket,
}

const ID_ART: i32 = 401;
const ID_ZUGANG: i32 = 402;
const ID_BUCH: i32 = 403;
const ID_CSV: i32 = 404;
const ID_NAME: i32 = 410;
const ID_FIRMA: i32 = 411;
const ID_STRASSE: i32 = 412;
const ID_HAUSNR: i32 = 413;
const ID_ZUSATZ: i32 = 414;
const ID_LAND: i32 = 415;
const ID_PLZ: i32 = 416;
const ID_ORT: i32 = 417;
const ID_EMAIL: i32 = 418;
const ID_TEL: i32 = 419;
const ID_PRODUKT: i32 = 430;
const ID_ANZAHL: i32 = 431;
const ID_MITADR: i32 = 432;
const ID_GEWICHT: i32 = 433;
const ID_REF: i32 = 434;
const ID_FORMAT: i32 = 435;
const ID_ZIEL: i32 = 436;
const ID_NEULADEN: i32 = 437;
const ID_INFO: i32 = 440;
const ID_ORDNER: i32 = 441;
const L_ANZAHL: i32 = 450;
const L_GEWICHT: i32 = 451;
const L_REF: i32 = 452;
const L_FORMAT: i32 = 453;
const L_ZIEL: i32 = 454;

const CLIENT_W: i32 = 700;
const CLIENT_H: i32 = 540;
// Spalten: links Beschriftung 16..126, Feld ab 130; rechts Beschriftung 400, Feld ab 484
const LX: i32 = 16;
const FX: i32 = 130;
const RX: i32 = 400;
const RFX: i32 = 484;

struct Kauf {
    form: Form,
    art: Art,
    z: Zugang,
    buch: Adressbuch,
    produkte: Vec<Produkt>,
    /// DHL-Label, das nach dem Schließen im Etikettenfenster geöffnet werden soll
    ergebnis: Option<PathBuf>,
}

thread_local! {
    static KAUF: RefCell<Option<Kauf>> = const { RefCell::new(None) };
    static FERTIG: Cell<bool> = const { Cell::new(false) };
    static ERGEBNIS: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Kauf) -> R) -> Option<R> {
    KAUF.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn zahl(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

impl Kauf {
    fn h(&self) -> HWND {
        self.form.hwnd
    }

    fn adresse_lesen(&self) -> Adresse {
        let h = self.h();
        let land = combo_index(h, ID_LAND).and_then(|i| adressen::LAENDER.get(i)).map_or("DEU", |l| l.0);
        Adresse {
            name: get_text(h, ID_NAME),
            firma: get_text(h, ID_FIRMA),
            strasse: get_text(h, ID_STRASSE),
            hausnr: get_text(h, ID_HAUSNR),
            zusatz: get_text(h, ID_ZUSATZ),
            plz: get_text(h, ID_PLZ),
            ort: get_text(h, ID_ORT),
            land: land.into(),
            email: get_text(h, ID_EMAIL),
            telefon: get_text(h, ID_TEL),
        }
    }

    fn adresse_setzen(&self, a: &Adresse) {
        let h = self.h();
        for (id, v) in [
            (ID_NAME, &a.name),
            (ID_FIRMA, &a.firma),
            (ID_STRASSE, &a.strasse),
            (ID_HAUSNR, &a.hausnr),
            (ID_ZUSATZ, &a.zusatz),
            (ID_PLZ, &a.plz),
            (ID_ORT, &a.ort),
            (ID_EMAIL, &a.email),
            (ID_TEL, &a.telefon),
        ] {
            set_text(h, id, v);
        }
        let i = adressen::LAENDER.iter().position(|l| l.0 == a.land_iso3()).unwrap_or(0);
        set_combo(h, ID_LAND, Some(i));
    }

    fn buch_fuellen(&self) {
        let mut items = vec![t("(neuer Empfänger)", "(new recipient)").to_string()];
        items.extend(self.buch.empfaenger.iter().map(|a| a.kurz()));
        fill_combo(self.h(), ID_BUCH, &items, Some(0));
    }

    fn art_setzen(&mut self, art: Art) {
        self.art = art;
        let h = self.h();
        let im_ = art == Art::Internetmarke;
        set_combo(h, ID_ART, Some(if im_ { 0 } else { 1 }));
        for id in [ID_ANZAHL, L_ANZAHL, ID_MITADR, ID_ZIEL, L_ZIEL, ID_NEULADEN] {
            sichtbar(h, id, im_);
        }
        for id in [ID_GEWICHT, L_GEWICHT, ID_REF, L_REF, ID_FORMAT, L_FORMAT] {
            sichtbar(h, id, !im_);
        }
        set_label(h, form::IDOK, if im_ { t("Kaufen …", "Buy …") } else { t("Label erstellen …", "Create label …") });
        self.produkte_fuellen(false);
    }

    fn produkte_fuellen(&mut self, neu_laden: bool) {
        let h = self.h();
        match self.art {
            Art::Internetmarke => {
                if (self.produkte.is_empty() || neu_laden) && !self.z.api_key.trim().is_empty() {
                    set_label(h, ID_INFO, t("Produkte und Preise werden geladen …", "Loading products and prices …"));
                    bitte_warten(h);
                    match im::produkte(&self.z, neu_laden) {
                        Ok(p) => self.produkte = p,
                        Err(e) => {
                            set_label(h, ID_INFO, &format!("{e:#}"));
                            fill_combo::<&str>(h, ID_PRODUKT, &[], None);
                            return;
                        }
                    }
                }
                let items: Vec<String> = self.produkte.iter().map(|p| p.anzeige()).collect();
                let sel = self
                    .produkte
                    .iter()
                    .position(|p| p.code == self.z.im_produkt)
                    .or_else(|| self.produkte.iter().position(|p| p.code == 1))
                    .or((!items.is_empty()).then_some(0));
                fill_combo(h, ID_PRODUKT, &items, sel);
            }
            Art::DhlPaket => {
                let items: Vec<String> = DHL_PRODUKTE.iter().map(|(c, _, de, en)| format!("{} ({c})", t(de, en))).collect();
                let sel = DHL_PRODUKTE.iter().position(|(c, ..)| *c == self.z.dhl_produkt).unwrap_or(0);
                fill_combo(h, ID_PRODUKT, &items, Some(sel));
            }
        }
        self.info();
    }

    fn info(&self) {
        let h = self.h();
        let text = match self.art {
            Art::Internetmarke => {
                if !self.z.internetmarke_bereit() {
                    t(
                        "Für den Kauf fehlen noch Zugangsdaten: API-Key und Secret aus dem DHL-Entwicklerportal sowie E-Mail und Passwort Ihrer Portokasse. → „Zugangsdaten & Absender …“",
                        "Access data is still missing: API key and secret from the DHL developer portal plus e-mail and password of your Portokasse. → “Access data & sender …”",
                    )
                    .to_string()
                } else {
                    let anzahl = get_text(h, ID_ANZAHL).parse::<u32>().unwrap_or(1).max(1);
                    match combo_index(h, ID_PRODUKT).and_then(|i| self.produkte.get(i)) {
                        Some(p) => {
                            let mut s = tr!(
                                "{anzahl} × {} = {}. Der Betrag wird beim Kauf von der Portokasse abgebucht.",
                                "{anzahl} × {} = {}. The amount is debited from the Portokasse when buying.",
                                p.name,
                                im::euro(p.preis_cent as i64 * anzahl as i64)
                            );
                            if !get_check(h, ID_MITADR) {
                                s.push_str(t(
                                    " Ohne Adresse auf der Marke – für Fensterumschläge; der Empfänger ist dann nicht nötig.",
                                    " Without address on the stamp – for window envelopes; no recipient needed.",
                                ));
                            }
                            s
                        }
                        None => t("Bitte ein Produkt wählen.", "Please choose a product.").into(),
                    }
                }
            }
            Art::DhlPaket => {
                if !self.z.dhl_bereit() {
                    t(
                        "Für DHL-Labels fehlen noch Zugangsdaten: API-Key und Secret aus dem DHL-Entwicklerportal sowie Benutzer, Passwort und EKP-Nummer Ihres DHL-Geschäftskundenkontos (oder die Testumgebung). → „Zugangsdaten & Absender …“",
                        "Access data is still missing: API key and secret from the DHL developer portal plus user, password and EKP number of your DHL business account (or the test environment). → “Access data & sender …”",
                    )
                    .to_string()
                } else if self.z.dhl_sandbox {
                    t(
                        "DHL-TESTUMGEBUNG: Es entstehen keine Kosten, das Label ist nicht gültig. Zum echten Versand in den Zugangsdaten ausschalten.",
                        "DHL TEST ENVIRONMENT: no costs, the label is not valid. Switch it off in the access data for real shipping.",
                    )
                    .to_string()
                } else {
                    t(
                        "Abgerechnet wird über Ihren DHL-Geschäftskundenvertrag. Das Label öffnet sich danach im Etikettenfenster.",
                        "Billed via your DHL business customer contract. The label then opens in the label window.",
                    )
                    .to_string()
                }
            }
        };
        set_label(h, ID_INFO, &text);
    }

    fn csv_import(&mut self) {
        let Some(pfad) = rfd::FileDialog::new()
            .set_title(t("Empfänger aus CSV-Datei importieren", "Import recipients from CSV file"))
            .add_filter("CSV", &["csv", "txt"])
            .pick_file()
        else {
            return;
        };
        let r = std::fs::read(&pfad)
            .map_err(anyhow::Error::from)
            .and_then(|b| adressen::csv_lesen(&adressen::csv_text(&b)));
        match r {
            Ok(liste) => {
                let gesamt = liste.len();
                let neu = self.buch.aufnehmen(liste);
                self.buch.speichern();
                self.buch_fuellen();
                info(
                    self.h(),
                    &tr!(
                        "{gesamt} Adresse(n) gelesen, {neu} neu gespeichert. Sie stehen unter „Gespeichert“.",
                        "{gesamt} address(es) read, {neu} newly saved. They are listed under “Saved”."
                    ),
                );
            }
            Err(e) => fehler(self.h(), &format!("{e:#}")),
        }
    }

    fn absender_pruefen(&self) -> Result<()> {
        let fehlt = self.z.absender.fehlende_pflichtfelder();
        if !fehlt.is_empty() {
            bail!(
                "{}",
                tr!(
                    "Beim Absender fehlt: {}. Bitte unter „Zugangsdaten & Absender …“ ergänzen.",
                    "Sender is missing: {}. Please complete it under “Access data & sender …”.",
                    fehlt.join(", ")
                )
            );
        }
        Ok(())
    }

    fn empfaenger_pruefen(a: &Adresse) -> Result<()> {
        let fehlt = a.fehlende_pflichtfelder();
        if !fehlt.is_empty() {
            bail!("{}", tr!("Beim Empfänger fehlt: {}.", "Recipient is missing: {}.", fehlt.join(", ")));
        }
        Ok(())
    }

    /// Vor dem ersten Kauf: AGB INTERNETMARKE anzeigen lassen und akzeptieren (wird gemerkt).
    fn agb_bestaetigen(&mut self) -> bool {
        if self.z.im_agb_akzeptiert {
            return true;
        }
        let frage = tr!(
            "Für den Kauf von Internetmarken gelten die Allgemeinen Geschäftsbedingungen INTERNETMARKE der Deutschen Post AG:\n{}\n\nJa: AGB akzeptieren und fortfahren\nNein: AGB zuerst im Browser lesen\nAbbrechen: nichts kaufen",
            "Buying Internetmarke stamps is subject to the Deutsche Post AG INTERNETMARKE terms and conditions:\n{}\n\nYes: accept the terms and continue\nNo: read the terms in the browser first\nCancel: buy nothing",
            im::AGB_URL
        );
        loop {
            match ja_nein_abbrechen(self.h(), &frage) {
                Some(true) => {
                    self.z.im_agb_akzeptiert = true;
                    let _ = self.z.speichern();
                    log_info!("AGB INTERNETMARKE akzeptiert");
                    return true;
                }
                Some(false) => form::link_oeffnen(im::AGB_URL),
                None => return false,
            }
        }
    }

    /// Internetmarke kaufen. Gibt (Marken, Ziel, Dokumentname) zum Drucken zurück.
    fn marke_kaufen(&mut self) -> Result<Option<(Vec<crate::logic::Image>, Ziel, String)>> {
        let h = self.h();
        let produkt = combo_index(h, ID_PRODUKT)
            .and_then(|i| self.produkte.get(i))
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("{}", t("Bitte ein Produkt wählen.", "Please choose a product.")))?;
        let anzahl = get_text(h, ID_ANZAHL).parse::<u32>().ok().filter(|n| (1..=50).contains(n)).ok_or_else(|| {
            anyhow::anyhow!("{}", t("Die Anzahl muss zwischen 1 und 50 liegen.", "The quantity must be between 1 and 50."))
        })?;
        let mit_adresse = get_check(h, ID_MITADR);
        let empf = self.adresse_lesen();
        if mit_adresse {
            self.absender_pruefen()?;
            Self::empfaenger_pruefen(&empf)?;
        }
        let ziel = match combo_index(h, ID_ZIEL) {
            Some(1) => Ziel::Umschlag,
            Some(2) => Ziel::Keins,
            _ => Ziel::Etikett,
        };
        let summe = produkt.preis_cent as i64 * anzahl as i64;
        if !self.agb_bestaetigen() {
            return Ok(None);
        }
        let frage = tr!(
            "{anzahl} × {} für insgesamt {} kaufen?\n\nDer Betrag wird sofort von Ihrer Portokasse abgebucht. Es gelten die AGB INTERNETMARKE der Deutschen Post ({}).",
            "Buy {anzahl} × {} for {} in total?\n\nThe amount is debited from your Portokasse immediately. The Deutsche Post INTERNETMARKE terms and conditions apply ({}).",
            produkt.name,
            im::euro(summe),
            im::AGB_URL
        );
        if !ja_nein(h, &frage) {
            return Ok(None);
        }
        set_label(h, ID_INFO, t("Anmeldung an der Portokasse …", "Signing in to the Portokasse …"));
        bitte_warten(h);
        let sitzung = im::anmelden(&self.z)?;
        if let Some(g) = sitzung.guthaben_cent.filter(|g| *g < summe) {
            bail!(
                "{}",
                tr!(
                    "Das Guthaben der Portokasse ({}) reicht nicht für {}. Bitte die Portokasse aufladen.",
                    "The Portokasse balance ({}) is not enough for {}. Please top up the Portokasse.",
                    im::euro(g),
                    im::euro(summe)
                )
            );
        }
        set_label(h, ID_INFO, t("Marken werden gekauft …", "Buying stamps …"));
        bitte_warten(h);
        let bestellung = im::Bestellung { produkt: &produkt, anzahl, mit_adresse, absender: &self.z.absender, empfaenger: &empf };
        let (antwort, kauf) = im::kaufen(&sitzung, &bestellung)?;
        // Sofort sichern: damit lassen sich bezahlte Marken jederzeit erneut abrufen
        let ts = kaeufe::zeitstempel();
        let json_pfad = kaeufe::speichern(&format!("{ts}_Internetmarke_{}.json", kauf.bestellnummer), antwort.as_bytes())?;
        kaeufe::protokoll("Internetmarke", &format!("{anzahl} × {}", produkt.name), Some(summe), &kauf.bestellnummer, &empf.kurz(), &json_pfad);
        log_info!("Internetmarke gekauft: {anzahl} × {} ({}), Bestellung {}", produkt.name, produkt.code, kauf.bestellnummer);

        // Herunterladen, bei Fehler erneut versuchen (ohne neue Zahlung)
        let mut link = kauf.link.clone();
        let daten = loop {
            set_label(h, ID_INFO, t("Marken werden geladen …", "Downloading stamps …"));
            bitte_warten(h);
            match im::herunterladen(&link) {
                Ok(d) => break d,
                Err(e) => {
                    let frage = tr!(
                        "Die Marken sind bezahlt (Bestellnummer {}), konnten aber nicht geladen werden:\n{e:#}\n\nErneut versuchen? Sonst lassen sie sich später über „Gekaufte Marken erneut drucken“ mit der Datei {} abrufen.",
                        "The stamps are paid (order number {}) but could not be downloaded:\n{e:#}\n\nTry again? Otherwise they can be retrieved later via “Reprint purchased stamps” with the file {}.",
                        kauf.bestellnummer,
                        json_pfad.display()
                    );
                    if !ja_nein(h, &frage) {
                        return Ok(None);
                    }
                    if let Ok((_, neu)) = im::erneut_abrufen(&sitzung, &kauf.bestellnummer) {
                        link = neu.link;
                    }
                }
            }
        };
        let endung = match im::dateiart(&daten) {
            im::Dateiart::Png => "png",
            im::Dateiart::Pdf => "pdf",
            _ => "zip",
        };
        let datei = kaeufe::speichern(&format!("{ts}_Internetmarke_{}.{endung}", kauf.bestellnummer), &daten)?;
        let marken = kaeufe::marken_aus_datei(&daten).map_err(|e| anyhow::anyhow!("{e:#}\n{}", datei.display()))?;

        if mit_adresse || !empf.ist_leer() {
            self.buch.benutzt(&empf);
            self.buch.speichern();
            self.buch_fuellen();
        }
        self.z.im_produkt = produkt.code;
        self.z.im_mit_adresse = mit_adresse;
        let _ = self.z.speichern();
        let guthaben = kauf.guthaben_cent.map(|g| tr!(" Guthaben jetzt {}.", " Balance now {}.", im::euro(g))).unwrap_or_default();
        set_text(
            h,
            ID_INFO,
            &tr!(
                "Gekauft: {} Marke(n), Bestellnummer {}.{guthaben} Gespeichert in {}.",
                "Bought: {} stamp(s), order number {}.{guthaben} Saved in {}.",
                marken.len(),
                kauf.bestellnummer,
                datei.display()
            ),
        );
        Ok(Some((marken, ziel, format!("Internetmarke {}", kauf.bestellnummer))))
    }

    /// DHL-Label erstellen. Gibt den Pfad der gespeicherten PDF zurück.
    fn paket_kaufen(&mut self) -> Result<Option<PathBuf>> {
        let h = self.h();
        let produkt = combo_index(h, ID_PRODUKT).and_then(|i| DHL_PRODUKTE.get(i)).map(|p| p.0).unwrap_or("V01PAK");
        let gewicht = zahl(&get_text(h, ID_GEWICHT)).filter(|g| *g > 0.0 && *g <= 31.5).ok_or_else(|| {
            anyhow::anyhow!("{}", t("Bitte das Gewicht in kg angeben (bis 31,5 kg).", "Please enter the weight in kg (up to 31.5 kg)."))
        })?;
        let format = combo_index(h, ID_FORMAT).and_then(|i| DHL_DRUCKFORMATE.get(i)).map(|f| f.0).unwrap_or("910-300-600");
        let referenz = get_text(h, ID_REF);
        let empf = self.adresse_lesen();
        self.absender_pruefen()?;
        Self::empfaenger_pruefen(&empf)?;
        if produkt == "V01PAK" || produkt == "V62KP" {
            if empf.land_iso3() != "DEU" {
                bail!("{}", t("Dieses Produkt gilt nur innerhalb Deutschlands – für das Ausland „Paket International“ wählen.", "This product is for Germany only – choose “Paket International” for abroad."));
            }
        } else if empf.land_iso3() == "DEU" {
            bail!("{}", t("Für Empfänger in Deutschland bitte „DHL Paket“ oder „Kleinpaket“ wählen.", "For recipients in Germany please choose “DHL Paket” or “Kleinpaket”."));
        }
        let name = DHL_PRODUKTE.iter().find(|p| p.0 == produkt).map(|p| t(p.2, p.3)).unwrap_or(produkt);
        let mut frage = tr!(
            "{name} ({gewicht} kg) an\n{}\nerstellen?\n\nAbgerechnet wird über Ihren DHL-Geschäftskundenvertrag.",
            "Create {name} ({gewicht} kg) to\n{}?\n\nBilled via your DHL business customer contract.",
            empf.kurz()
        );
        if self.z.dhl_sandbox {
            frage.push_str(t("\n\n(Testumgebung: keine Kosten, Label ungültig.)", "\n\n(Test environment: no costs, label invalid.)"));
        }
        if !ja_nein(h, &frage) {
            return Ok(None);
        }
        set_label(h, ID_INFO, t("Label wird bei DHL erstellt …", "Creating label at DHL …"));
        bitte_warten(h);
        let paket = dhl_paket::Paket {
            produkt,
            gewicht_kg: gewicht,
            druckformat: format,
            referenz: &referenz,
            absender: &self.z.absender,
            empfaenger: &empf,
        };
        let label = dhl_paket::erstellen(&self.z, &paket)?;
        let test = if self.z.dhl_sandbox { "_TEST" } else { "" };
        let pfad = kaeufe::speichern(&format!("{}_DHL{test}_{}.pdf", kaeufe::zeitstempel(), label.sendungsnummer), &label.pdf)?;
        kaeufe::protokoll(
            if self.z.dhl_sandbox { "DHL (Test)" } else { "DHL" },
            &format!("{name}, {gewicht} kg"),
            None,
            &label.sendungsnummer,
            &empf.kurz(),
            &pfad,
        );
        log_info!("DHL-Label erstellt: {produkt}, Sendung {}, {}", label.sendungsnummer, pfad.display());
        self.buch.benutzt(&empf);
        self.buch.speichern();
        self.z.dhl_produkt = produkt.into();
        self.z.dhl_druckformat = format.into();
        let _ = self.z.speichern();
        if !label.hinweise.is_empty() {
            warnung(
                h,
                &tr!(
                    "Das Label wurde erstellt. DHL meldet dazu:\n{}",
                    "The label was created. DHL notes:\n{}",
                    label.hinweise.join("\n")
                ),
            );
        }
        Ok(Some(pfad))
    }
}

fn on_command(hwnd: HWND, id: i32, code: u32) {
    match (id, code) {
        (ID_ART, CBN_SELCHANGE) => {
            with(|st| {
                let art = if combo_index(hwnd, ID_ART) == Some(1) { Art::DhlPaket } else { Art::Internetmarke };
                st.art_setzen(art);
            });
        }
        (ID_PRODUKT, CBN_SELCHANGE) | (ID_MITADR, BN_CLICKED) => {
            with(|st| st.info());
        }
        (ID_ANZAHL, 0x0300) => {
            // EN_CHANGE
            with(|st| st.info());
        }
        (ID_NEULADEN, BN_CLICKED) => {
            with(|st| st.produkte_fuellen(true));
        }
        (ID_BUCH, CBN_SELCHANGE) => {
            with(|st| {
                let a = match combo_index(hwnd, ID_BUCH) {
                    Some(i) if i > 0 => st.buch.empfaenger.get(i - 1).cloned().unwrap_or_default(),
                    _ => Adresse { land: "DEU".into(), ..Default::default() },
                };
                st.adresse_setzen(&a);
            });
        }
        (ID_CSV, BN_CLICKED) => {
            with(|st| st.csv_import());
        }
        (ID_ORDNER, BN_CLICKED) => form::ordner_oeffnen(&kaeufe::ordner()),
        (ID_ZUGANG, BN_CLICKED) => {
            // Eigenes modales Fenster: außerhalb von `with`
            if crate::zugang_fenster::run(hwnd) {
                with(|st| {
                    st.z = Zugang::laden();
                    st.produkte.clear();
                    let art = st.art;
                    st.art_setzen(art);
                });
            }
        }
        (form::IDOK, _) => {
            let art = with(|st| st.art);
            match art {
                Some(Art::Internetmarke) => {
                    let r = with(|st| st.marke_kaufen());
                    match r {
                        Some(Ok(Some((marken, ziel, doc)))) => {
                            if let Err(e) = kaeufe::marken_drucken(hwnd, marken, ziel, &doc) {
                                fehler(
                                    hwnd,
                                    &tr!(
                                        "Die Marken sind gekauft und gespeichert, aber der Druck ging nicht:\n{e:#}\n\nSie lassen sich über „Gekaufte Marken erneut drucken“ drucken.",
                                        "The stamps are bought and saved, but printing failed:\n{e:#}\n\nThey can be printed via “Reprint purchased stamps”."
                                    ),
                                );
                            }
                        }
                        Some(Ok(None)) | None => {}
                        Some(Err(e)) => {
                            with(|st| st.info());
                            fehler(hwnd, &format!("{e:#}"));
                        }
                    }
                }
                Some(Art::DhlPaket) => {
                    let r = with(|st| st.paket_kaufen());
                    match r {
                        Some(Ok(Some(pfad))) => {
                            with(|st| st.ergebnis = Some(pfad));
                            unsafe { DestroyWindow(hwnd) };
                        }
                        Some(Ok(None)) | None => {}
                        Some(Err(e)) => {
                            with(|st| st.info());
                            fehler(hwnd, &format!("{e:#}"));
                        }
                    }
                }
                None => {}
            }
        }
        (form::IDCANCEL, _) => unsafe {
            DestroyWindow(hwnd);
        },
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            on_command(hwnd, (wp & 0xFFFF) as i32, ((wp >> 16) & 0xFFFF) as u32);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let st = KAUF.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.take()));
            if let Some(st) = st {
                ERGEBNIS.with(|e| *e.borrow_mut() = st.ergebnis.clone());
                st.form.font_freigeben();
            }
            FERTIG.with(|f| f.set(true));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Zeigt das Kauf-Fenster (modal über `parent`). Gibt bei DHL den Pfad des Labels zurück, das
/// im Etikettenfenster geöffnet werden soll.
pub fn run(parent: HWND, art: Art) -> Option<PathBuf> {
    FERTIG.with(|f| f.set(false));
    ERGEBNIS.with(|e| *e.borrow_mut() = None);
    let titel = t("Marke kaufen", "Buy postage");
    let f = match Form::neu("EtikettendruckKaufWnd", titel, parent, CLIENT_W, CLIENT_H, Some(wndproc), true) {
        Ok(f) => f,
        Err(e) => {
            fehler(parent, &format!("{e:#}"));
            return None;
        }
    };
    let h = f.hwnd;
    // Kopf
    f.label(t("Art:", "Type:"), LX, 16, 110);
    f.combo(ID_ART, FX, 16, 340);
    f.button(ID_ZUGANG, t("Zugangsdaten & Absender …", "Access data & sender …"), (RFX - 10, 14, 210, 28), false);
    // Empfänger
    f.header(t("Empfänger", "Recipient"), LX, 58, 300);
    f.label(t("Gespeichert:", "Saved:"), LX, 80, 110);
    f.combo(ID_BUCH, FX, 80, 400);
    f.button(ID_CSV, t("CSV importieren …", "Import CSV …"), (544, 79, 140, 26), false);
    f.label(t("Name:", "Name:"), LX, 112, 110);
    f.edit(ID_NAME, FX, 112, 260, false);
    f.label(t("Firma:", "Company:"), RX, 112, 80);
    f.edit(ID_FIRMA, RFX, 112, 200, false);
    f.label(t("Straße:", "Street:"), LX, 144, 110);
    f.edit(ID_STRASSE, FX, 144, 260, false);
    f.label(t("Hausnr.:", "House no.:"), RX, 144, 80);
    f.edit(ID_HAUSNR, RFX, 144, 80, false);
    f.label(t("Adresszusatz:", "Address line 2:"), LX, 176, 110);
    f.edit(ID_ZUSATZ, FX, 176, 260, false);
    f.label(t("Land:", "Country:"), RX, 176, 80);
    f.combo(ID_LAND, RFX, 176, 200);
    f.label(t("PLZ / Ort:", "Postcode / City:"), LX, 208, 110);
    f.edit(ID_PLZ, FX, 208, 70, false);
    f.edit(ID_ORT, FX + 78, 208, 182, false);
    f.label(t("E-Mail:", "E-mail:"), RX, 208, 80);
    f.edit(ID_EMAIL, RFX, 208, 200, false);
    f.label(t("Telefon:", "Phone:"), LX, 240, 110);
    f.edit(ID_TEL, FX, 240, 260, false);
    // Sendung
    f.header(t("Sendung", "Shipment"), LX, 282, 300);
    f.label(t("Produkt:", "Product:"), LX, 306, 110);
    f.combo(ID_PRODUKT, FX, 306, 450);
    f.button(ID_NEULADEN, t("Preise neu laden", "Reload prices"), (FX + 458, 305, 96, 26), false);
    f.ctl("STATIC", t("Anzahl:", "Quantity:"), 0, (LX, 342, 110, 20), L_ANZAHL);
    f.edit(ID_ANZAHL, FX, 338, 60, false);
    f.check(ID_MITADR, t("Absender und Empfänger mit auf die Marke drucken (Umschlag ohne Fenster)", "Print sender and recipient on the stamp (envelope without window)"), FX + 76, 338, 480);
    f.ctl("STATIC", t("Drucken auf:", "Print on:"), 0, (LX, 374, 110, 20), L_ZIEL);
    f.combo(ID_ZIEL, FX, 370, 300);
    f.ctl("STATIC", t("Gewicht (kg):", "Weight (kg):"), 0, (LX, 342, 110, 20), L_GEWICHT);
    f.edit(ID_GEWICHT, FX, 338, 60, false);
    f.ctl("STATIC", t("Referenz:", "Reference:"), 0, (FX + 80, 342, 70, 20), L_REF);
    f.edit(ID_REF, FX + 154, 338, 200, false);
    f.ctl("STATIC", t("Labelformat:", "Label format:"), 0, (LX, 374, 110, 20), L_FORMAT);
    f.combo(ID_FORMAT, FX, 370, 450);
    f.ctl("STATIC", "", 0, (LX, 412, 668, 70), ID_INFO);
    // Knöpfe
    f.button(ID_ORDNER, t("Kauf-Ordner öffnen", "Open purchase folder"), (LX, 494, 170, 32), false);
    f.button(form::IDOK, "", (400, 494, 150, 32), true);
    f.button(form::IDCANCEL, t("Schließen", "Close"), (558, 494, 126, 32), false);

    fill_combo(h, ID_ART, &[t("Internetmarke (Deutsche Post)", "Internetmarke (Deutsche Post)"), t("DHL-Paketmarke (Geschäftskunden)", "DHL parcel label (business customers)")], Some(0));
    let laender: Vec<String> = adressen::LAENDER.iter().map(|l| t(l.2, l.3).to_string()).collect();
    fill_combo(h, ID_LAND, &laender, Some(0));
    fill_combo(
        h,
        ID_ZIEL,
        &[t("Etikettendrucker", "Label printer"), t("Briefumschlag", "Envelope"), t("nicht drucken (nur speichern)", "don't print (save only)")],
        Some(0),
    );
    let z = Zugang::laden();
    let formate: Vec<&str> = DHL_DRUCKFORMATE.iter().map(|f| t(f.1, f.2)).collect();
    fill_combo(h, ID_FORMAT, &formate, Some(DHL_DRUCKFORMATE.iter().position(|f| f.0 == z.dhl_druckformat).unwrap_or(0)));
    set_text(h, ID_ANZAHL, "1");
    set_text(h, ID_GEWICHT, "1");
    set_check(h, ID_MITADR, z.im_mit_adresse);
    cue(h, ID_REF, t("optional, z. B. Rechnungsnr.", "optional, e.g. invoice no."));

    let st = Kauf { form: f, art, z, buch: Adressbuch::laden(), produkte: Vec::new(), ergebnis: None };
    st.buch_fuellen();
    st.form.zeigen();
    KAUF.with(|s| *s.borrow_mut() = Some(st));
    with(|st| st.art_setzen(art));
    form::modal(parent, h, || FERTIG.with(|f| f.get()));
    ERGEBNIS.with(|e| e.borrow_mut().take())
}
