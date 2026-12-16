//! Zugangsdaten für die Schnittstellen und der Absender.
//!
//! Liegt in `zugang.json`. Passwörter und das API-Secret sind mit der Windows-Datenschutz-API
//! (DPAPI) verschlüsselt: Nur derselbe Windows-Benutzer auf demselben Rechner kann sie lesen.

use crate::adressen::Adresse;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// DHL-Paketprodukte (Geschäftskunden): (Code, Verfahren für die Abrechnungsnummer, Name de, Name en)
pub const DHL_PRODUKTE: &[(&str, &str, &str, &str)] = &[
    ("V01PAK", "01", "DHL Paket (national)", "DHL Paket (domestic)"),
    ("V62KP", "62", "DHL Kleinpaket (national)", "DHL Kleinpaket (domestic)"),
    ("V53WPAK", "53", "DHL Paket International", "DHL Paket International"),
    ("V54EPAK", "54", "DHL Europaket (nur an Firmen)", "DHL Europaket (business recipients)"),
    ("V66WPI", "66", "Warenpost International", "Warenpost International"),
];

/// Labelformate der DHL-Schnittstelle: (Wert, Beschreibung de, en)
pub const DHL_DRUCKFORMATE: &[(&str, &str, &str)] = &[
    ("910-300-600", "Thermo-Etikett 103 × 199 mm (z. B. DYMO 102 × 210)", "Thermal label 103 × 199 mm (e.g. DYMO 102 × 210)"),
    ("910-300-610", "Thermo-Etikett 103 × 202 mm", "Thermal label 103 × 202 mm"),
    ("910-300-700", "Laser-Etikett 105 × 205 mm", "Laser label 105 × 205 mm"),
    ("910-300-710", "Laser-Etikett 105 × 208 mm", "Laser label 105 × 208 mm"),
    ("910-300-400", "Thermo-Etikett 103 × 150 mm", "Thermal label 103 × 150 mm"),
    ("910-300-410", "Laser-Etikett 103 × 150 mm", "Laser label 103 × 150 mm"),
    ("910-300-300", "Laser-Etikett 105 × 148 mm (A6)", "Laser label 105 × 148 mm (A6)"),
    ("100x70mm", "Etikett 100 × 70 mm (nur Warenpost/Kleinpaket)", "Label 100 × 70 mm (Warenpost/Kleinpaket only)"),
    ("A4", "A4-Blatt", "A4 sheet"),
];

/// Öffentliche Testzugänge der DHL-Sandbox (aus der DHL-Dokumentation)
pub const SANDBOX_BENUTZER: &str = "user-valid";
pub const SANDBOX_PASSWORT: &str = "SandboxPasswort2023!";
pub const SANDBOX_EKP: &str = "3333333333";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zugang {
    /// App aus dem DHL-Entwicklerportal (developer.dhl.com): API-Key (= client_id) und Secret
    pub api_key: String,
    /// verschlüsselt
    pub api_secret: String,
    /// Portokasse der Deutschen Post (Internetmarke): E-Mail und Passwort (verschlüsselt)
    pub portokasse_benutzer: String,
    pub portokasse_passwort: String,
    /// DHL-Geschäftskundenportal: Benutzer, Passwort (verschlüsselt), EKP-Nummer (10 Stellen)
    pub dhl_benutzer: String,
    pub dhl_passwort: String,
    pub dhl_ekp: String,
    /// Teilnahme (2 Zeichen) je Produkt, z. B. {"V01PAK": "01"}
    pub dhl_teilnahme: BTreeMap<String, String>,
    /// DHL-Testumgebung (Sandbox) mit den öffentlichen Testzugängen
    pub dhl_sandbox: bool,
    /// Zuletzt gewählte Einstellungen beim Kauf
    pub dhl_produkt: String,
    pub dhl_druckformat: String,
    pub im_produkt: u32,
    pub im_mit_adresse: bool,
    /// AGB INTERNETMARKE der Deutschen Post akzeptiert (Pflicht vor dem ersten Kauf)
    pub im_agb_akzeptiert: bool,
    /// DHL Online-Frankierung (ohne Vertrag): zuletzt gewähltes Produkt, z. B. „PAK05“
    pub dhl_online_produkt: String,
    pub absender: Adresse,
}

fn pfad() -> std::path::PathBuf {
    crate::config::app_dir().join("zugang.json")
}

impl Zugang {
    pub fn laden() -> Self {
        let mut z: Zugang = std::fs::read_to_string(pfad())
            .ok()
            .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        if z.dhl_druckformat.is_empty() {
            z.dhl_druckformat = DHL_DRUCKFORMATE[0].0.into();
        }
        if z.dhl_produkt.is_empty() {
            z.dhl_produkt = DHL_PRODUKTE[0].0.into();
        }
        if z.absender.land.is_empty() {
            z.absender.land = "DEU".into();
        }
        z
    }

    pub fn speichern(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(crate::config::app_dir())?;
        std::fs::write(pfad(), serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn secret(&self) -> String {
        entschluesseln(&self.api_secret)
    }
    pub fn portokasse_pw(&self) -> String {
        entschluesseln(&self.portokasse_passwort)
    }
    pub fn dhl_pw(&self) -> String {
        entschluesseln(&self.dhl_passwort)
    }

    pub fn internetmarke_bereit(&self) -> bool {
        !self.api_key.trim().is_empty()
            && !self.api_secret.is_empty()
            && !self.portokasse_benutzer.trim().is_empty()
            && !self.portokasse_passwort.is_empty()
    }

    /// DHL Online-Frankierung braucht nur den API-Key.
    pub fn dhl_online_bereit(&self) -> bool {
        !self.api_key.trim().is_empty()
    }

    pub fn dhl_bereit(&self) -> bool {
        !self.api_key.trim().is_empty()
            && !self.api_secret.is_empty()
            && (self.dhl_sandbox
                || (!self.dhl_benutzer.trim().is_empty() && !self.dhl_passwort.is_empty() && self.dhl_ekp.trim().len() == 10))
    }

    /// Benutzer und Passwort für DHL (in der Sandbox die öffentlichen Testzugänge).
    pub fn dhl_anmeldung(&self) -> (String, String) {
        if self.dhl_sandbox {
            (SANDBOX_BENUTZER.into(), SANDBOX_PASSWORT.into())
        } else {
            (self.dhl_benutzer.trim().into(), self.dhl_pw())
        }
    }

    /// Abrechnungsnummer (14 Stellen): EKP + Verfahren des Produkts + Teilnahme.
    pub fn abrechnungsnummer(&self, produkt: &str) -> anyhow::Result<String> {
        let verfahren = DHL_PRODUKTE
            .iter()
            .find(|(c, ..)| *c == produkt)
            .map(|(_, v, ..)| *v)
            .ok_or_else(|| anyhow::anyhow!("Unbekanntes DHL-Produkt {produkt}"))?;
        if self.dhl_sandbox {
            return Ok(format!("{SANDBOX_EKP}{verfahren}01"));
        }
        let ekp = self.dhl_ekp.trim();
        if ekp.len() != 10 || !ekp.chars().all(|c| c.is_ascii_digit()) {
            anyhow::bail!(
                "{}",
                crate::i18n::t(
                    "Die EKP-Nummer muss 10 Ziffern haben (siehe Zugangsdaten).",
                    "The EKP number must have 10 digits (see access data)."
                )
            );
        }
        let teilnahme = self.dhl_teilnahme.get(produkt).map(|t| t.trim()).filter(|t| !t.is_empty()).unwrap_or("01");
        if teilnahme.len() != 2 {
            anyhow::bail!("{}", tr!("Die Teilnahme für {produkt} muss 2 Zeichen haben.", "The participation for {produkt} must have 2 characters."));
        }
        Ok(format!("{ekp}{verfahren}{teilnahme}"))
    }
}

/// Verschlüsselt `klartext` für den aktuellen Windows-Benutzer (Base64). Leer bleibt leer.
pub fn verschluesseln(klartext: &str) -> String {
    if klartext.is_empty() {
        return String::new();
    }
    match dpapi::schuetzen(klartext.as_bytes()) {
        Some(b) => base64::engine::general_purpose::STANDARD.encode(b),
        None => {
            log_warn!("Verschlüsseln fehlgeschlagen – Wert wird nicht gespeichert.");
            String::new()
        }
    }
}

pub fn entschluesseln(geheim: &str) -> String {
    if geheim.is_empty() {
        return String::new();
    }
    base64::engine::general_purpose::STANDARD
        .decode(geheim)
        .ok()
        .and_then(|b| dpapi::oeffnen(&b))
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default()
}

#[cfg(windows)]
mod dpapi {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn rufen(daten: &[u8], schuetzen: bool) -> Option<Vec<u8>> {
        let mut ein = CRYPT_INTEGER_BLOB { cbData: daten.len() as u32, pbData: daten.as_ptr() as *mut u8 };
        let mut aus = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = unsafe {
            if schuetzen {
                CryptProtectData(
                    &mut ein,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut aus,
                )
            } else {
                CryptUnprotectData(
                    &mut ein,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut aus,
                )
            }
        };
        if ok == 0 || aus.pbData.is_null() {
            return None;
        }
        let v = unsafe { std::slice::from_raw_parts(aus.pbData, aus.cbData as usize).to_vec() };
        unsafe { LocalFree(aus.pbData as _) };
        Some(v)
    }

    pub fn schuetzen(d: &[u8]) -> Option<Vec<u8>> {
        rufen(d, true)
    }
    pub fn oeffnen(d: &[u8]) -> Option<Vec<u8>> {
        rufen(d, false)
    }
}

/// Nur für Tests außerhalb von Windows: keine echte Verschlüsselung.
#[cfg(not(windows))]
mod dpapi {
    pub fn schuetzen(d: &[u8]) -> Option<Vec<u8>> {
        Some(d.iter().map(|b| b ^ 0x5A).collect())
    }
    pub fn oeffnen(d: &[u8]) -> Option<Vec<u8>> {
        schuetzen(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verschluesseln_und_zurueck() {
        let g = verschluesseln("geheim#123");
        assert!(!g.is_empty() && g != "geheim#123");
        assert_eq!(entschluesseln(&g), "geheim#123");
        assert_eq!(verschluesseln(""), "");
        assert_eq!(entschluesseln("kaputt!"), "");
    }

    #[test]
    fn abrechnungsnummer() {
        let mut z = Zugang { dhl_ekp: "1234567890".into(), ..Default::default() };
        assert_eq!(z.abrechnungsnummer("V01PAK").unwrap(), "12345678900101");
        z.dhl_teilnahme.insert("V62KP".into(), "03".into());
        assert_eq!(z.abrechnungsnummer("V62KP").unwrap(), "12345678906203");
        z.dhl_ekp = "123".into();
        assert!(z.abrechnungsnummer("V01PAK").is_err());
        z.dhl_sandbox = true;
        assert_eq!(z.abrechnungsnummer("V53WPAK").unwrap(), "33333333335301");
        assert!(z.abrechnungsnummer("XYZ").is_err());
    }

    #[test]
    fn bereit() {
        let mut z = Zugang { api_key: "k".into(), api_secret: verschluesseln("s"), ..Default::default() };
        assert!(!z.internetmarke_bereit());
        assert!(!z.dhl_bereit());
        z.dhl_sandbox = true;
        assert!(z.dhl_bereit());
        assert_eq!(z.dhl_anmeldung().0, SANDBOX_BENUTZER);
        z.portokasse_benutzer = "a@b.de".into();
        z.portokasse_passwort = verschluesseln("pw");
        assert!(z.internetmarke_bereit());
        assert_eq!(z.portokasse_pw(), "pw");
    }
}
