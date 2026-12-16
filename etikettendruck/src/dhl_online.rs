//! DHL-Paketmarken ohne Geschäftskundenvertrag über die Schnittstelle „DHL Parcel DE Private
//! Shipping“ (DHL Online-Frankierung).
//!
//! Ablauf für ein Programm auf dem eigenen PC (ohne eigenen Server):
//! 1. Warenkorb mit Absender, Empfänger und Produkt anlegen → DHL liefert die Bezahlseite.
//! 2. Die Bezahlseite öffnet sich im Browser, dort wird bezahlt.
//! 3. DHL nennt danach die Warenkorb-Nummer (Bestätigungsseite und Betreff der Bestätigungs-Mail).
//! 4. Mit dieser Nummer lädt Etikettendruck den bezahlten Warenkorb und die Labels (PDF).
//!
//! Die Rückmeldung an einen eigenen Server (notifyUrl) wird nicht benutzt. Angemeldet wird nur
//! mit dem API-Key der App. Produkte und Preise kommen aus dem Produktkatalog (einmal am Tag).

use crate::adressen::Adresse;
use crate::netz;
use crate::zugang::Zugang;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub fn basis(sandbox: bool) -> String {
    format!(
        "https://{}/parcel/de/shipping/of/v1/public",
        if sandbox { "api-sandbox.dhl.com" } else { "api-eu.dhl.com" }
    )
}

/// Zugang zur Bezahlseite der Testumgebung (aus der DHL-Dokumentation)
pub const SANDBOX_FRONTEND: (&str, &str) = ("sbx_dev", "Lop6-tends0-4Avail-Abrade-2Weeks-4immovablf");

/// EU-Länder (ohne Deutschland): dorthin ohne Zollangaben
pub const EU: &[&str] = &[
    "AUT", "BEL", "BGR", "HRV", "CYP", "CZE", "DNK", "EST", "FIN", "FRA", "GRC", "HUN", "IRL", "ITA", "LVA", "LTU", "LUX",
    "MLT", "NLD", "POL", "PRT", "ROU", "SVK", "SVN", "ESP", "SWE",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Produkt {
    /// z. B. „PAK05“
    pub id: String,
    pub name: String,
    /// Preise je Region: (Länder, Preis in Cent); „EU“ steht für alle EU-Länder
    pub regionen: Vec<(Vec<String>, u32)>,
}

impl Produkt {
    /// Preis in Cent für ein Empfängerland (ISO3), None = dorthin nicht angeboten.
    pub fn preis(&self, land: &str) -> Option<u32> {
        self.regionen
            .iter()
            .find(|(l, _)| l.iter().any(|x| x == land))
            .or_else(|| EU.contains(&land).then(|| self.regionen.iter().find(|(l, _)| l.iter().any(|x| x == "EU"))).flatten())
            .map(|(_, p)| *p)
    }
}

fn zahl(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().replace(',', ".").parse().ok()))
}

pub fn katalog_aus_json(text: &str) -> Result<Vec<Produkt>> {
    let v: Value = serde_json::from_str(text).context("DHL-Produktkatalog")?;
    let produkte = v.get("products").and_then(|p| p.as_object()).ok_or_else(|| anyhow!("Produktkatalog ohne products"))?;
    let mut out = Vec::new();
    for (id, p) in produkte {
        let name = p
            .pointer("/attributes/displayName/text")
            .and_then(|t| t.as_str())
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .unwrap_or(id)
            .to_string();
        let mut regionen = Vec::new();
        for r in p.get("regions").and_then(|r| r.as_array()).into_iter().flatten() {
            if r.get("unavailable").and_then(|u| u.as_bool()) == Some(true) {
                continue;
            }
            let Some(preis) = r.pointer("/price/amount").and_then(zahl).filter(|p| *p > 0.0) else { continue };
            let laender: Vec<String> = r
                .get("countries")
                .and_then(|c| c.as_array())
                .into_iter()
                .flatten()
                .filter_map(|c| c.as_str().map(|s| s.trim().to_uppercase()))
                .collect();
            if !laender.is_empty() {
                regionen.push((laender, (preis * 100.0).round() as u32));
            }
        }
        if !regionen.is_empty() {
            out.push(Produkt { id: id.clone(), name, regionen });
        }
    }
    // Päckchen vor Paketen, dann nach Preis in Deutschland
    out.sort_by_key(|p| (!p.id.starts_with("PAECK"), p.preis("DEU").unwrap_or(u32::MAX), p.id.clone()));
    Ok(out)
}

#[derive(Serialize, Deserialize)]
struct Cache {
    tag: String,
    sandbox: bool,
    produkte: Vec<Produkt>,
}

fn cache_pfad() -> std::path::PathBuf {
    crate::config::app_dir().join("dhl-online-produkte.json")
}

/// Produktkatalog (am selben Tag aus dem Zwischenspeicher).
pub fn katalog(z: &Zugang, neu_laden: bool) -> Result<Vec<Produkt>> {
    let heute = chrono::Local::now().format("%Y-%m-%d").to_string();
    let alt: Option<Cache> = std::fs::read_to_string(cache_pfad()).ok().and_then(|t| serde_json::from_str(&t).ok());
    if !neu_laden {
        if let Some(c) = alt.as_ref().filter(|c| c.tag == heute && c.sandbox == z.dhl_sandbox && !c.produkte.is_empty()) {
            return Ok(c.produkte.clone());
        }
    }
    let r = (|| -> Result<Vec<Produkt>> {
        let agent = netz::agent()?;
        let r = agent
            .get(&format!("{}/catalog/current/products", basis(z.dhl_sandbox)))
            .set("dhl-api-key", api_key(z)?)
            .set("Accept", "application/json")
            .call();
        let (_, body) = netz::text(r, crate::i18n::t("DHL-Produktkatalog", "DHL product catalogue"))?;
        katalog_aus_json(&body)
    })();
    match r {
        Ok(p) if !p.is_empty() => {
            let c = Cache { tag: heute, sandbox: z.dhl_sandbox, produkte: p.clone() };
            if let Ok(t) = serde_json::to_string(&c) {
                let _ = std::fs::create_dir_all(crate::config::app_dir()).and_then(|_| std::fs::write(cache_pfad(), t));
            }
            Ok(p)
        }
        Ok(_) => Err(anyhow!("{}", crate::i18n::t("Der DHL-Produktkatalog ist leer.", "The DHL product catalogue is empty."))),
        Err(e) => match alt.filter(|c| c.sandbox == z.dhl_sandbox && !c.produkte.is_empty()) {
            Some(c) => {
                log_warn!("DHL-Katalog nicht geladen, nutze Stand vom {}: {e:#}", c.tag);
                Ok(c.produkte)
            }
            None => Err(e),
        },
    }
}

fn api_key(z: &Zugang) -> Result<&str> {
    let k = z.api_key.trim();
    if k.is_empty() {
        bail!(
            "{}",
            crate::i18n::t(
                "Kein API-Key eingetragen (siehe „Zugangsdaten & Absender“).",
                "No API key entered (see “Access data & sender”)."
            )
        );
    }
    Ok(k)
}

/// Text für die Schnittstelle: nur Latin-1, ohne die verbotenen Zeichen ?*^!#%$:{}[]
pub fn latin1(s: &str, max: usize) -> String {
    s.trim()
        .chars()
        .map(|c| match c {
            '–' | '—' | '‐' => '-',
            '‘' | '’' | '‚' | '´' | '`' => '\'',
            '“' | '”' | '„' => '"',
            c => c,
        })
        .filter(|c| (*c as u32) <= 0xFF && !c.is_control() && !"?*^!#%$:{}[]".contains(*c))
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

fn setze(m: &mut serde_json::Map<String, Value>, k: &str, v: &str, max: usize) {
    let v = latin1(v, max);
    if !v.is_empty() {
        m.insert(k.into(), Value::String(v));
    }
}

/// Packstation oder Postfiliale? Dann steht die Postnummer im Adresszusatz.
fn ist_abholstelle(a: &Adresse) -> bool {
    let s = a.strasse.trim().to_lowercase();
    s.starts_with("packstation") || s.starts_with("postfiliale") || s.starts_with("paketshop")
}

fn adresse(a: &Adresse, mit_email: bool) -> Value {
    let mut m = serde_json::Map::new();
    if ist_abholstelle(a) {
        // name1 = Name, name2 = Postnummer, street = Packstation/Postfiliale, streetNumber = deren Nummer
        let name = if a.name.trim().is_empty() { &a.firma } else { &a.name };
        setze(&mut m, "name1", name, 50);
        setze(&mut m, "name2", &a.zusatz, 50);
        let typ = if a.strasse.trim().to_lowercase().starts_with("packstation") { "Packstation" } else { "Postfiliale" };
        m.insert("street".into(), Value::String(typ.into()));
    } else {
        let (name, firma) = if a.name.trim().is_empty() { (a.firma.trim(), "") } else { (a.name.trim(), a.firma.trim()) };
        setze(&mut m, "name2", name, 50);
        setze(&mut m, "name3", firma, 50);
        setze(&mut m, "street", &a.strasse, 50);
        setze(&mut m, "addressAddition1", &a.zusatz, 50);
    }
    setze(&mut m, "streetNumber", &a.hausnr, 10);
    setze(&mut m, "plz", &a.plz, 10);
    setze(&mut m, "city", &a.ort, 40);
    setze(&mut m, "country", a.land_iso3(), 3);
    if mit_email {
        setze(&mut m, "email", &a.email, 80);
    }
    setze(&mut m, "phone", &a.telefon, 20);
    Value::Object(m)
}

/// Anfrage für einen Warenkorb mit einer Sendung.
pub fn warenkorb_json(produkt: &str, absender: &Adresse, empfaenger: &Adresse) -> Value {
    let mut item = json!({
        "type": "ShipmentItem",
        "product": { "id": produkt },
        "address": { "sender": adresse(absender, true), "receiver": adresse(empfaenger, !empfaenger.email.trim().is_empty()) },
    });
    if empfaenger.land_iso3() != "DEU" {
        // Bei Unzustellbarkeit zurück an den Absender
        item["preAdvice"] = Value::String("PA_RETURN".into());
    }
    json!({ "shoppingcart": { "confirmation": { "email": latin1(&absender.email, 80) }, "items": [item] } })
}

/// Bezahlseite und (falls geliefert) Warenkorb-Nummer aus der Antwort; nur Adressen von DHL
/// werden als Bezahlseite akzeptiert.
pub fn bezahlseite_aus_json(text: &str) -> Result<(String, Option<String>)> {
    let v: Value = serde_json::from_str(text).context("DHL-Antwort")?;
    let url = v
        .pointer("/shoppingcart/download/entryUrl")
        .and_then(|u| u.as_str())
        .ok_or_else(|| anyhow!("DHL hat keine Bezahlseite geliefert"))?
        .trim()
        .to_string();
    let host = url
        .strip_prefix("https://")
        .and_then(|r| r.split(['/', '?', '#']).next())
        .unwrap_or_default()
        .to_lowercase();
    let von_dhl = !host.contains('@')
        && !host.contains(':')
        && (host == "dhl.de" || host.ends_with(".dhl.de") || host == "dhl.com" || host.ends_with(".dhl.com"));
    if !von_dhl {
        bail!("Unerwartete Bezahlseite: {url}");
    }
    let nummer = v
        .pointer("/shoppingcart/shoppingCartId")
        .and_then(|n| n.as_str())
        .map(|n| n.trim().to_string())
        .filter(|n| kennung(n).is_ok());
    Ok((url, nummer))
}

/// Legt den Warenkorb an. Gibt die Antwort (zum Ablegen), die Bezahlseite und – falls DHL sie
/// schon nennt – die Warenkorb-Nummer zurück.
pub fn warenkorb_anlegen(z: &Zugang, produkt: &str, absender: &Adresse, empfaenger: &Adresse) -> Result<(String, String, Option<String>)> {
    let agent = netz::agent()?;
    let r = agent
        .post(&format!("{}/shopping-carts/pre-paid", basis(z.dhl_sandbox)))
        .set("dhl-api-key", api_key(z)?)
        .set("Accept", "application/json")
        .send_json(warenkorb_json(produkt, absender, empfaenger));
    let (_, body) = netz::text(r, crate::i18n::t("DHL-Warenkorb anlegen", "Creating DHL shopping cart"))?;
    let (url, nummer) = bezahlseite_aus_json(&body)?;
    Ok((body, url, nummer))
}

#[derive(Debug, PartialEq)]
pub struct Warenkorb {
    pub nummer: String,
    pub zustand: String,
    /// (PAKID, Sendungsnummer)
    pub sendungen: Vec<(String, String)>,
}

pub fn warenkorb_aus_json(text: &str) -> Result<Warenkorb> {
    let v: Value = serde_json::from_str(text).context("DHL-Warenkorb")?;
    let w = v.get("shoppingcart").ok_or_else(|| anyhow!("Antwort ohne Warenkorb"))?;
    let s = |x: &Value, k: &str| x.get(k).and_then(|v| v.as_str()).unwrap_or_default().trim().to_string();
    let sendungen = w
        .get("items")
        .and_then(|i| i.as_array())
        .into_iter()
        .flatten()
        .map(|i| (s(i, "pakId"), s(i, "shipmentNumber")))
        .filter(|(p, n)| !p.is_empty() || !n.is_empty())
        .collect();
    Ok(Warenkorb { nummer: s(w, "shoppingCartId"), zustand: s(w, "state"), sendungen })
}

/// Nur Buchstaben, Ziffern, - und _ (für Pfade in der Adresse).
fn kennung(s: &str) -> Result<String> {
    let s = s.trim();
    if s.is_empty() || s.len() > 128 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        bail!("{}", tr!("Ungültige Nummer: {s}", "Invalid number: {s}"));
    }
    Ok(s.to_string())
}

pub fn warenkorb_laden(z: &Zugang, nummer: &str) -> Result<Warenkorb> {
    let nummer = kennung(nummer)?;
    let agent = netz::agent()?;
    let r = agent
        .get(&format!("{}/shopping-carts/{nummer}", basis(z.dhl_sandbox)))
        .set("dhl-api-key", api_key(z)?)
        .set("Accept", "application/json")
        .call();
    let (_, body) = netz::text(r, crate::i18n::t("DHL-Warenkorb laden", "Loading DHL shopping cart"))?;
    warenkorb_aus_json(&body)
}

/// Label (PDF) zu einer PAKID oder Sendungsnummer.
pub fn label(z: &Zugang, pakid: &str) -> Result<Vec<u8>> {
    use std::io::Read;
    let pakid = kennung(pakid)?;
    let agent = netz::agent()?;
    let r = agent
        .get(&format!("{}/labels/{pakid}", basis(z.dhl_sandbox)))
        .set("dhl-api-key", api_key(z)?)
        .set("Accept", "application/pdf")
        .call();
    match r {
        Ok(resp) => {
            let mut buf = Vec::new();
            resp.into_reader().take(30 * 1024 * 1024).read_to_end(&mut buf).context("DHL-Label")?;
            if !buf.starts_with(b"%PDF") {
                bail!("{}", crate::i18n::t("DHL hat kein PDF geliefert.", "DHL did not deliver a PDF."));
            }
            Ok(buf)
        }
        Err(e) => netz::text(Err(e), crate::i18n::t("DHL-Label laden", "Loading DHL label")).map(|_| Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KATALOG: &str = r#"{"products":{
      "PAK05":{"attributes":{"displayName":{"text":"DHL Paket 5 kg"}},"regions":[{"countries":["DEU"],"price":{"amount":"7.69"},"productnumber":"1"},{"countries":["EU"],"price":{"amount":17.49}},{"countries":["CHE"],"unavailable":true,"price":{"amount":30}}]},
      "PAECKS":{"attributes":{"displayName":{"text":"DHL Päckchen S"}},"regions":[{"countries":["DEU"],"price":{"amount":4.19}}]},
      "PAK02":{"attributes":{"displayName":{"text":"DHL Paket 2 kg"}},"regions":[{"countries":["DEU"],"price":{"amount":6.19}},{"countries":["AUT","CHE"],"price":{"amount":16.99}}]},
      "LEER":{"regions":[]}
    }}"#;

    #[test]
    fn katalog_lesen() {
        let k = katalog_aus_json(KATALOG).unwrap();
        assert_eq!(k.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["PAECKS", "PAK02", "PAK05"]);
        let pak05 = &k[2];
        assert_eq!(pak05.name, "DHL Paket 5 kg");
        assert_eq!(pak05.preis("DEU"), Some(769));
        assert_eq!(pak05.preis("FRA"), Some(1749));
        assert_eq!(pak05.preis("CHE"), None);
        assert_eq!(k[1].preis("AUT"), Some(1699));
        assert_eq!(k[1].preis("FRA"), None);
        assert_eq!(k[0].preis("AUT"), None);
    }

    #[test]
    fn zeichen() {
        assert_eq!(latin1("Müller – „Hof“ #3 [EG]?", 50), "Müller - \"Hof\" 3 EG");
        assert_eq!(latin1("Łódź", 50), "ódź".replace('ź', "")); // nur Latin-1
        assert_eq!(latin1("abcdef", 3), "abc");
    }

    #[test]
    fn warenkorb_anfrage() {
        let abs = Adresse { name: "Areadox".into(), strasse: "Weg".into(), hausnr: "1".into(), plz: "12345".into(), ort: "Berlin".into(), email: "a@b.de".into(), ..Default::default() };
        let emp = Adresse { name: "Max Muster".into(), firma: "Muster GmbH".into(), strasse: "Hauptstr.".into(), hausnr: "5".into(), plz: "54321".into(), ort: "Köln".into(), ..Default::default() };
        let j = warenkorb_json("PAK05", &abs, &emp);
        let item = &j["shoppingcart"]["items"][0];
        assert_eq!(j["shoppingcart"]["confirmation"]["email"], "a@b.de");
        assert_eq!(item["type"], "ShipmentItem");
        assert_eq!(item["product"]["id"], "PAK05");
        assert_eq!(item["address"]["sender"]["email"], "a@b.de");
        assert_eq!(item["address"]["receiver"]["name2"], "Max Muster");
        assert_eq!(item["address"]["receiver"]["name3"], "Muster GmbH");
        assert_eq!(item["address"]["receiver"]["country"], "DEU");
        assert!(item["address"]["receiver"].get("email").is_none());
        assert!(item.get("preAdvice").is_none());

        let ps = Adresse { name: "Max".into(), strasse: "Packstation".into(), hausnr: "150".into(), zusatz: "12341887".into(), plz: "53113".into(), ort: "Bonn".into(), ..Default::default() };
        let r = &warenkorb_json("PAK02", &abs, &ps)["shoppingcart"]["items"][0]["address"]["receiver"];
        assert_eq!((r["name1"].as_str(), r["name2"].as_str(), r["street"].as_str(), r["streetNumber"].as_str()), (Some("Max"), Some("12341887"), Some("Packstation"), Some("150")));

        let at = Adresse { land: "AUT".into(), ..emp };
        assert_eq!(warenkorb_json("PAK05", &abs, &at)["shoppingcart"]["items"][0]["preAdvice"], "PA_RETURN");
    }

    #[test]
    fn antworten() {
        let ok = r#"{"shoppingcart":{"state":"PREPAID","download":{"entryUrl":"https://www.dhl.de/de/privatkunden/pakete-versenden/online-frankieren.html?scid=abc"}}}"#;
        let (url, nr) = bezahlseite_aus_json(ok).unwrap();
        assert!(url.starts_with("https://www.dhl.de/"));
        assert_eq!(nr, None);
        let mit = r#"{"shoppingcart":{"shoppingCartId":"AB12","download":{"entryUrl":"https://dhl.de/x"}}}"#;
        assert_eq!(bezahlseite_aus_json(mit).unwrap().1.as_deref(), Some("AB12"));
        for falsch in ["http://www.dhl.de/x", "https://dhl.de.evil.com/x", "https://user@dhl.de/x", "https://evil.com/?dhl.de"] {
            let t = format!(r#"{{"shoppingcart":{{"download":{{"entryUrl":"{falsch}"}}}}}}"#);
            assert!(bezahlseite_aus_json(&t).is_err(), "{falsch}");
        }
        let wk = r#"{"shoppingcart":{"shoppingCartId":"CART00000001","state":"PAYED","items":[{"state":"PAYED","pakId":"PAK1","shipmentNumber":"0034…","product":{"id":"PAK05"}},{"state":"x"}]}}"#;
        let w = warenkorb_aus_json(wk).unwrap();
        assert_eq!(w.nummer, "CART00000001");
        assert_eq!(w.zustand, "PAYED");
        assert_eq!(w.sendungen, vec![("PAK1".to_string(), "0034…".to_string())]);
        assert!(kennung("CART-1_a").is_ok());
        assert!(kennung("../x").is_err());
        assert!(kennung("").is_err());
    }
}
