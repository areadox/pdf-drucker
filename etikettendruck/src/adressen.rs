//! Adressen: Absender, gespeicherte Empfänger und Import aus CSV-Dateien.
//!
//! Gespeicherte Empfänger liegen in `empfaenger.json` (zuletzt benutzte zuerst). Eine CSV-Datei
//! (z. B. Export aus Shop oder Rechnungsprogramm) wird über die Spaltenüberschriften zugeordnet;
//! Trennzeichen Semikolon, Komma oder Tabulator werden erkannt.

use serde::{Deserialize, Serialize};

/// Höchstzahl gespeicherter Empfänger
const MAX_EMPFAENGER: usize = 500;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Adresse {
    /// Vor- und Nachname (oder Firma, wenn keine Person)
    pub name: String,
    /// Firma bzw. zweite Namenszeile
    pub firma: String,
    pub strasse: String,
    pub hausnr: String,
    /// Adresszusatz (z. B. „Hinterhaus“, „c/o …“)
    pub zusatz: String,
    pub plz: String,
    pub ort: String,
    /// Land als ISO-3166-Code mit drei Buchstaben (DEU, AUT …)
    pub land: String,
    pub email: String,
    pub telefon: String,
}

impl Adresse {
    pub fn land_iso3(&self) -> &str {
        if self.land.trim().is_empty() {
            "DEU"
        } else {
            self.land.trim()
        }
    }

    /// Straße und Hausnummer in einer Zeile.
    pub fn strasse_hausnr(&self) -> String {
        format!("{} {}", self.strasse.trim(), self.hausnr.trim()).trim().to_string()
    }

    /// Kurzform für Auswahllisten: „Name, Firma, PLZ Ort“.
    pub fn kurz(&self) -> String {
        let mut teile = vec![self.name.trim().to_string()];
        if !self.firma.trim().is_empty() {
            teile.push(self.firma.trim().to_string());
        }
        let ort = format!("{} {}", self.plz.trim(), self.ort.trim()).trim().to_string();
        if !ort.is_empty() {
            teile.push(ort);
        }
        teile.retain(|t| !t.is_empty());
        teile.join(", ")
    }

    pub fn ist_leer(&self) -> bool {
        self.name.trim().is_empty() && self.firma.trim().is_empty() && self.strasse.trim().is_empty() && self.ort.trim().is_empty()
    }

    /// Fehlende Pflichtangaben (Name, Straße, PLZ, Ort) als Liste der Feldnamen.
    pub fn fehlende_pflichtfelder(&self) -> Vec<&'static str> {
        let mut f = Vec::new();
        if self.name.trim().is_empty() && self.firma.trim().is_empty() {
            f.push(crate::i18n::t("Name", "Name"));
        }
        if self.strasse.trim().is_empty() {
            f.push(crate::i18n::t("Straße", "Street"));
        }
        if self.plz.trim().is_empty() && self.land_iso3() == "DEU" {
            f.push(crate::i18n::t("PLZ", "Postcode"));
        }
        if self.ort.trim().is_empty() {
            f.push(crate::i18n::t("Ort", "City"));
        }
        f
    }

    /// Gleiche Anschrift (für das Adressbuch: keine Dubletten), unabhängig von Groß-/Kleinschreibung.
    fn gleiche_anschrift(&self, o: &Adresse) -> bool {
        let n = |s: &str| s.trim().to_lowercase();
        n(&self.name) == n(&o.name)
            && n(&self.firma) == n(&o.firma)
            && n(&self.strasse_hausnr()) == n(&o.strasse_hausnr())
            && n(&self.plz) == n(&o.plz)
            && n(&self.ort) == n(&o.ort)
    }
}

/// Trennt „Musterstraße 12a“ in Straße und Hausnummer. Ohne erkennbare Nummer bleibt alles Straße.
pub fn strasse_trennen(zeile: &str) -> (String, String) {
    let z = zeile.trim();
    // Hausnummer am Ende: beginnt mit einer Ziffer, z. B. „12“, „12a“, „12-14“, „12 b“
    let woerter: Vec<&str> = z.split_whitespace().collect();
    if woerter.len() >= 2 {
        // „12 b“: letztes Wort ein einzelner Buchstabe, davor eine Zahl
        let n = woerter.len();
        if n >= 3
            && woerter[n - 1].len() == 1
            && woerter[n - 1].chars().all(|c| c.is_alphabetic())
            && woerter[n - 2].starts_with(|c: char| c.is_ascii_digit())
        {
            return (woerter[..n - 2].join(" "), format!("{} {}", woerter[n - 2], woerter[n - 1]));
        }
        if woerter[n - 1].starts_with(|c: char| c.is_ascii_digit()) {
            return (woerter[..n - 1].join(" "), woerter[n - 1].to_string());
        }
    }
    (z.to_string(), String::new())
}

/// Gängige Länder: (ISO3, ISO2, deutscher Name, englischer Name). Deutschland zuerst.
pub const LAENDER: &[(&str, &str, &str, &str)] = &[
    ("DEU", "DE", "Deutschland", "Germany"),
    ("AUT", "AT", "Österreich", "Austria"),
    ("CHE", "CH", "Schweiz", "Switzerland"),
    ("LIE", "LI", "Liechtenstein", "Liechtenstein"),
    ("BEL", "BE", "Belgien", "Belgium"),
    ("BGR", "BG", "Bulgarien", "Bulgaria"),
    ("CZE", "CZ", "Tschechien", "Czechia"),
    ("DNK", "DK", "Dänemark", "Denmark"),
    ("ESP", "ES", "Spanien", "Spain"),
    ("EST", "EE", "Estland", "Estonia"),
    ("FIN", "FI", "Finnland", "Finland"),
    ("FRA", "FR", "Frankreich", "France"),
    ("GBR", "GB", "Vereinigtes Königreich", "United Kingdom"),
    ("GRC", "GR", "Griechenland", "Greece"),
    ("HRV", "HR", "Kroatien", "Croatia"),
    ("HUN", "HU", "Ungarn", "Hungary"),
    ("IRL", "IE", "Irland", "Ireland"),
    ("ITA", "IT", "Italien", "Italy"),
    ("LTU", "LT", "Litauen", "Lithuania"),
    ("LUX", "LU", "Luxemburg", "Luxembourg"),
    ("LVA", "LV", "Lettland", "Latvia"),
    ("NLD", "NL", "Niederlande", "Netherlands"),
    ("NOR", "NO", "Norwegen", "Norway"),
    ("POL", "PL", "Polen", "Poland"),
    ("PRT", "PT", "Portugal", "Portugal"),
    ("ROU", "RO", "Rumänien", "Romania"),
    ("SWE", "SE", "Schweden", "Sweden"),
    ("SVK", "SK", "Slowakei", "Slovakia"),
    ("SVN", "SI", "Slowenien", "Slovenia"),
    ("USA", "US", "Vereinigte Staaten", "United States"),
];

/// Land aus ISO2, ISO3 oder Namen (deutsch/englisch) → ISO3. Unbekannt → Eingabe in Großbuchstaben,
/// wenn sie drei Buchstaben hat, sonst None.
pub fn land_zu_iso3(eingabe: &str) -> Option<String> {
    let e = eingabe.trim();
    if e.is_empty() {
        return Some("DEU".into());
    }
    let low = e.to_lowercase();
    for (iso3, iso2, de, en) in LAENDER {
        if low == iso3.to_lowercase() || low == iso2.to_lowercase() || low == de.to_lowercase() || low == en.to_lowercase() {
            return Some(iso3.to_string());
        }
    }
    match low.as_str() {
        "d" | "ger" | "brd" => return Some("DEU".into()),
        "a" | "österreich" | "oesterreich" => return Some("AUT".into()),
        "uk" | "england" | "großbritannien" => return Some("GBR".into()),
        _ => {}
    }
    (e.len() == 3 && e.chars().all(|c| c.is_ascii_alphabetic())).then(|| e.to_uppercase())
}

/// Anzeigename eines Landes (ISO3).
pub fn land_name(iso3: &str) -> String {
    LAENDER
        .iter()
        .find(|(i, ..)| *i == iso3)
        .map(|(_, _, de, en)| crate::i18n::t(de, en).to_string())
        .unwrap_or_else(|| iso3.to_string())
}

// ---------------------------------------------------------------------------------------------
// Adressbuch

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Adressbuch {
    pub empfaenger: Vec<Adresse>,
}

impl Adressbuch {
    fn pfad() -> std::path::PathBuf {
        crate::config::app_dir().join("empfaenger.json")
    }

    pub fn laden() -> Self {
        std::fs::read_to_string(Self::pfad())
            .ok()
            .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }

    pub fn speichern(&self) {
        let pfad = Self::pfad();
        let r = std::fs::create_dir_all(crate::config::app_dir())
            .map_err(anyhow::Error::from)
            .and_then(|_| serde_json::to_string_pretty(self).map_err(Into::into))
            .and_then(|t| std::fs::write(&pfad, t).map_err(Into::into));
        if let Err(e) = r {
            log_warn!("Empfänger nicht gespeichert ({}): {e:#}", pfad.display());
        }
    }

    /// Empfänger nach vorn holen bzw. neu aufnehmen (gleiche Anschrift wird ersetzt).
    pub fn benutzt(&mut self, a: &Adresse) {
        if a.ist_leer() {
            return;
        }
        self.empfaenger.retain(|e| !e.gleiche_anschrift(a));
        self.empfaenger.insert(0, a.clone());
        self.empfaenger.truncate(MAX_EMPFAENGER);
    }

    /// Fügt Adressen hinten an (ohne Dubletten). Gibt die Zahl neuer Einträge zurück.
    pub fn aufnehmen(&mut self, neue: Vec<Adresse>) -> usize {
        let mut n = 0;
        for a in neue {
            if a.ist_leer() || self.empfaenger.iter().any(|e| e.gleiche_anschrift(&a)) {
                continue;
            }
            self.empfaenger.push(a);
            n += 1;
        }
        self.empfaenger.truncate(MAX_EMPFAENGER);
        n
    }
}

// ---------------------------------------------------------------------------------------------
// CSV-Import

#[derive(Clone, Copy, Debug, PartialEq)]
enum Spalte {
    Name,
    Vorname,
    Nachname,
    Firma,
    Strasse,
    Hausnr,
    StrasseHausnr,
    Zusatz,
    Plz,
    Ort,
    Land,
    Email,
    Telefon,
}

/// Spalte anhand der Überschrift erkennen (deutsch/englisch, gängige Shop-Exporte).
fn spalte_erkennen(kopf: &str) -> Option<Spalte> {
    let k: String = kopf
        .trim()
        .trim_matches('"')
        .to_lowercase()
        .replace(['ä'], "ae")
        .replace(['ö'], "oe")
        .replace(['ü'], "ue")
        .replace('ß', "ss")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    // Präfixe aus Shop-Exporten wie „Lieferadresse Straße“ oder „shipping_city“ entfernen
    let k = ["lieferadresse", "lieferung", "empfaenger", "shipping", "delivery", "recipient", "receiver", "billing", "rechnung"]
        .iter()
        .find_map(|p| k.strip_prefix(p).filter(|r| !r.is_empty()).map(str::to_string))
        .unwrap_or(k);
    Some(match k.as_str() {
        "name" | "vollername" | "fullname" | "empfaenger" | "empfaengername" | "name1" | "kunde" => Spalte::Name,
        "vorname" | "firstname" | "givenname" => Spalte::Vorname,
        "nachname" | "lastname" | "surname" | "familienname" | "familyname" => Spalte::Nachname,
        "firma" | "company" | "firmenname" | "unternehmen" | "name2" | "companyname" | "organisation" | "organization" => Spalte::Firma,
        "strasse" | "str" | "street" | "streetname" | "addressstreet" => Spalte::Strasse,
        "hausnummer" | "hausnr" | "nr" | "housenumber" | "houseno" | "streetnumber" | "addresshouse" => Spalte::Hausnr,
        "strasseundhausnummer" | "strassehausnummer" | "strassehausnr" | "anschrift" | "adresse" | "address" | "address1"
        | "addressline1" | "adresszeile1" => Spalte::StrasseHausnr,
        "zusatz" | "adresszusatz" | "address2" | "addressline2" | "adresszeile2" | "additionaladdressinformation1" => Spalte::Zusatz,
        "plz" | "postleitzahl" | "zip" | "zipcode" | "postcode" | "postalcode" => Spalte::Plz,
        "ort" | "stadt" | "city" | "town" | "wohnort" => Spalte::Ort,
        "land" | "country" | "countrycode" | "laenderkennung" | "laendercode" => Spalte::Land,
        "email" | "emailadresse" | "mail" => Spalte::Email,
        "telefon" | "tel" | "phone" | "telefonnummer" | "phonenumber" => Spalte::Telefon,
        _ => return None,
    })
}

/// Zerlegt eine CSV-Zeile (Anführungszeichen mit verdoppelten "" werden beachtet).
fn csv_zeile(zeile: &str, trenner: char) -> Vec<String> {
    let mut felder = Vec::new();
    let mut feld = String::new();
    let mut in_quotes = false;
    let mut chars = zeile.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                feld.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            c if c == trenner && !in_quotes => felder.push(std::mem::take(&mut feld)),
            c => feld.push(c),
        }
    }
    felder.push(feld);
    felder.into_iter().map(|f| f.trim().to_string()).collect()
}

/// Liest Adressen aus CSV-Text. Fehler, wenn keine Spalte erkannt wird.
pub fn csv_lesen(text: &str) -> anyhow::Result<Vec<Adresse>> {
    let text = text.trim_start_matches('\u{feff}');
    let mut zeilen = text.lines().filter(|z| !z.trim().is_empty());
    let kopf = zeilen.next().ok_or_else(|| anyhow::anyhow!("{}", crate::i18n::t("Die Datei ist leer.", "The file is empty.")))?;
    let trenner = [';', '\t', ',']
        .into_iter()
        .max_by_key(|t| kopf.matches(*t).count())
        .filter(|t| kopf.contains(*t))
        .unwrap_or(';');
    let spalten: Vec<Option<Spalte>> = csv_zeile(kopf, trenner).iter().map(|k| spalte_erkennen(k)).collect();
    let hat = |s: Spalte| spalten.contains(&Some(s));
    if !(hat(Spalte::Name) || hat(Spalte::Nachname) || hat(Spalte::Firma))
        || !(hat(Spalte::Ort) || hat(Spalte::Plz))
    {
        anyhow::bail!(
            "{}",
            crate::i18n::t(
                "In der ersten Zeile wurden keine passenden Spaltenüberschriften gefunden. Erwartet werden z. B. Name, Firma, Straße, Hausnummer, PLZ, Ort, Land.",
                "No matching column headers were found in the first line. Expected e.g. Name, Company, Street, House number, Postcode, City, Country."
            )
        );
    }
    let mut out = Vec::new();
    for zeile in zeilen {
        let werte = csv_zeile(zeile, trenner);
        let mut a = Adresse::default();
        let (mut vorname, mut nachname) = (String::new(), String::new());
        for (s, w) in spalten.iter().zip(werte.iter()) {
            let Some(s) = s else { continue };
            let w = w.trim().to_string();
            if w.is_empty() {
                continue;
            }
            match s {
                Spalte::Name => a.name = w,
                Spalte::Vorname => vorname = w,
                Spalte::Nachname => nachname = w,
                Spalte::Firma => a.firma = w,
                Spalte::Strasse => a.strasse = w,
                Spalte::Hausnr => a.hausnr = w,
                Spalte::StrasseHausnr => {
                    let (st, nr) = strasse_trennen(&w);
                    a.strasse = st;
                    a.hausnr = nr;
                }
                Spalte::Zusatz => a.zusatz = w,
                Spalte::Plz => a.plz = w,
                Spalte::Ort => a.ort = w,
                Spalte::Land => a.land = land_zu_iso3(&w).unwrap_or(w),
                Spalte::Email => a.email = w,
                Spalte::Telefon => a.telefon = w,
            }
        }
        if a.name.is_empty() {
            a.name = format!("{vorname} {nachname}").trim().to_string();
        }
        // Nur eine Firma: Firma wird zum Namen
        if a.name.is_empty() && !a.firma.is_empty() {
            a.name = std::mem::take(&mut a.firma);
        }
        // Hausnummer noch in der Straße?
        if a.hausnr.is_empty() && !a.strasse.is_empty() {
            let (st, nr) = strasse_trennen(&a.strasse);
            a.strasse = st;
            a.hausnr = nr;
        }
        if a.land.is_empty() {
            a.land = "DEU".into();
        }
        if !a.ist_leer() {
            out.push(a);
        }
    }
    Ok(out)
}

/// Text einer CSV-Datei: UTF-8, sonst Windows-1252 (typisch für Excel-Exporte).
pub fn csv_text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| cp1252(b)).collect(),
    }
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“',
        '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => HIGH[(b - 0x80) as usize],
        _ => b as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strasse_und_hausnummer() {
        assert_eq!(strasse_trennen("Musterstraße 12a"), ("Musterstraße".into(), "12a".into()));
        assert_eq!(strasse_trennen("Am Alten Markt 3-5"), ("Am Alten Markt".into(), "3-5".into()));
        assert_eq!(strasse_trennen("Hauptstr. 7 b"), ("Hauptstr.".into(), "7 b".into()));
        assert_eq!(strasse_trennen("Marktplatz"), ("Marktplatz".into(), "".into()));
        assert_eq!(strasse_trennen("Straße des 17. Juni 100"), ("Straße des 17. Juni".into(), "100".into()));
    }

    #[test]
    fn laender() {
        assert_eq!(land_zu_iso3("DE").as_deref(), Some("DEU"));
        assert_eq!(land_zu_iso3("Österreich").as_deref(), Some("AUT"));
        assert_eq!(land_zu_iso3("france").as_deref(), Some("FRA"));
        assert_eq!(land_zu_iso3("").as_deref(), Some("DEU"));
        assert_eq!(land_zu_iso3("isl").as_deref(), Some("ISL"));
        assert_eq!(land_zu_iso3("Atlantis"), None);
    }

    #[test]
    fn csv_deutsch_semikolon() {
        let csv = "Vorname;Nachname;Firma;Straße;PLZ;Ort;Land\n\
                   Max;Mustermann;;Musterweg 5;12345;Berlin;Deutschland\n\
                   ;;Beispiel GmbH;\"Industriestr. 1\";54321;Köln;DE\n";
        let a = csv_lesen(csv).unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].name, "Max Mustermann");
        assert_eq!((a[0].strasse.as_str(), a[0].hausnr.as_str()), ("Musterweg", "5"));
        assert_eq!(a[0].land, "DEU");
        assert_eq!(a[1].name, "Beispiel GmbH");
        assert!(a[1].firma.is_empty());
        assert_eq!(a[1].ort, "Köln");
    }

    #[test]
    fn csv_englisch_komma_mit_anfuehrungszeichen() {
        let csv = "shipping_name,shipping_company,shipping_address1,shipping_zip,shipping_city,shipping_country,email\n\
                   \"Doe, Jane\",\"ACME \"\"Best\"\" Ltd\",Main Street 10,1010,Wien,AT,jane@example.com\n";
        let a = csv_lesen(csv).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].name, "Doe, Jane");
        assert_eq!(a[0].firma, "ACME \"Best\" Ltd");
        assert_eq!((a[0].strasse.as_str(), a[0].hausnr.as_str()), ("Main Street", "10"));
        assert_eq!(a[0].land, "AUT");
        assert_eq!(a[0].email, "jane@example.com");
    }

    #[test]
    fn csv_ohne_passende_spalten() {
        assert!(csv_lesen("a;b;c\n1;2;3\n").is_err());
        assert!(csv_lesen("").is_err());
    }

    #[test]
    fn csv_windows_1252() {
        let bytes = b"Name;Ort\nJ\xfcrgen;M\xfcnchen\n";
        let a = csv_lesen(&csv_text(bytes)).unwrap();
        assert_eq!(a[0].name, "Jürgen");
        assert_eq!(a[0].ort, "München");
    }

    #[test]
    fn adressbuch_ohne_dubletten() {
        let mut b = Adressbuch::default();
        let a = Adresse { name: "Max".into(), strasse: "Weg".into(), hausnr: "1".into(), plz: "1".into(), ort: "X".into(), ..Default::default() };
        let c = Adresse { name: "Eva".into(), ort: "Y".into(), ..Default::default() };
        b.benutzt(&a);
        b.benutzt(&c);
        b.benutzt(&Adresse { name: "MAX".into(), ..a.clone() });
        assert_eq!(b.empfaenger.len(), 2);
        assert_eq!(b.empfaenger[0].name, "MAX");
        assert_eq!(b.aufnehmen(vec![a.clone(), Adresse { name: "Neu".into(), ort: "Z".into(), ..Default::default() }]), 1);
        assert_eq!(b.empfaenger.len(), 3);
    }

    #[test]
    fn pflichtfelder() {
        let a = Adresse { name: "Max".into(), strasse: "Weg".into(), plz: "12345".into(), ort: "Berlin".into(), ..Default::default() };
        assert!(a.fehlende_pflichtfelder().is_empty());
        assert_eq!(Adresse::default().fehlende_pflichtfelder().len(), 4);
        assert_eq!(a.kurz(), "Max, 12345 Berlin");
    }
}
