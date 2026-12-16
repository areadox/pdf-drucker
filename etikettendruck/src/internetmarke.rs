//! Internetmarken über die Schnittstelle der Deutschen Post kaufen (INTERNETMARKE API v1).
//!
//! Ablauf: Anmelden (App-Schlüssel + Portokasse) → Produkte und Preise aus der Products API
//! (einmal am Tag zwischengespeichert) → Warenkorb als PNG kaufen (`directCheckout`, der
//! Betrag wird von der Portokasse abgebucht) → Marken herunterladen (ZIP mit PNG-Dateien).
//!
//! Die Antwort jedes Kaufs wird sofort gespeichert, bevor die Marken geladen werden: Schlägt
//! das Herunterladen fehl, lassen sich die bezahlten Marken über die Bestellnummer
//! (`shopOrderId`) erneut abrufen, ohne noch einmal zu bezahlen.

use crate::adressen::Adresse;
use crate::logic::Image;
use crate::netz;
use crate::zugang::Zugang;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const API: &str = "https://api-eu.dhl.com/post/de/shipping/im/v1";
pub const PRODUKTE_API: &str = "https://api-eu.dhl.com/post/de/information/products/v1/products/versions?profile=IM-PARTNER";

/// Allgemeine Geschäftsbedingungen INTERNETMARKE – müssen vor dem Kauf einbezogen werden
/// (Nutzungsbedingungen der API, Ziffer 4.3)
pub const AGB_URL: &str = "https://www.internetmarke.de/agb.html";

/// Auflösung der gekauften Marken
pub const DPI: f64 = 300.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Produkt {
    /// Produktnummer für den Kauf (PPL-Nummer, z. B. 1 = Standardbrief)
    pub code: u32,
    pub name: String,
    pub preis_cent: u32,
    pub international: bool,
}

impl Produkt {
    pub fn anzeige(&self) -> String {
        format!("{} – {}", self.name, euro(self.preis_cent as i64))
    }
}

pub fn euro(cent: i64) -> String {
    let s = format!("{},{:02} €", cent.abs() / 100, cent.abs() % 100);
    if cent < 0 {
        format!("-{s}")
    } else {
        s
    }
}

/// Produkte aus der Antwort der Products API, die am Tag `heute` (Format JJJJ-MM-TT) gelten,
/// sortiert: national vor international, dann nach Preis und Name.
pub fn produkte_aus_json(text: &str, heute: &str) -> Result<Vec<Produkt>> {
    let v: Value = serde_json::from_str(text).context("Produktliste")?;
    let liste = v.get("salesProducts").and_then(|s| s.as_array()).ok_or_else(|| anyhow!("Produktliste ohne salesProducts"))?;
    let tag = |s: &Value| s.as_str().map(|d| d.chars().take(10).collect::<String>());
    let mut out: Vec<Produkt> = Vec::new();
    for p in liste {
        let start = p.get("startDate").and_then(tag).unwrap_or_default();
        let ende = p.get("endDate").and_then(tag);
        if start.as_str() > heute || ende.as_deref().is_some_and(|e| e < heute) {
            continue;
        }
        let code = p
            .get("identifier")
            .and_then(|i| i.as_array())
            .and_then(|i| i.iter().find(|x| x.get("extIdSource").and_then(|s| s.as_str()) == Some("PPL")))
            .and_then(|x| x.get("extProductid"))
            .and_then(|x| x.as_str().and_then(|s| s.trim().parse::<u32>().ok()).or_else(|| x.as_u64().map(|n| n as u32)));
        let Some(code) = code else { continue };
        // Preis: der zuletzt gültig gewordene bis heute
        let preis = p
            .get("prices")
            .and_then(|x| x.as_array())
            .and_then(|ps| {
                ps.iter()
                    .filter(|x| x.get("startdatePrice").and_then(tag).is_none_or(|d| d.as_str() <= heute))
                    .max_by_key(|x| x.get("startdatePrice").and_then(tag).unwrap_or_default())
            })
            .and_then(|x| x.get("grosspriceCommercial").or_else(|| x.get("grosspriceCalculated")))
            .and_then(|x| x.as_f64());
        let Some(preis) = preis else { continue };
        let name = p.get("name").and_then(|x| x.as_str()).unwrap_or("?").trim().to_string();
        let international = p.get("transport").and_then(|x| x.as_str()) == Some("international");
        let produkt = Produkt { code, name, preis_cent: (preis * 100.0).round() as u32, international };
        if !out.iter().any(|o| o.code == produkt.code) {
            out.push(produkt);
        }
    }
    out.sort_by(|a, b| a.international.cmp(&b.international).then(a.preis_cent.cmp(&b.preis_cent)).then(a.name.cmp(&b.name)));
    Ok(out)
}

fn heute() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

#[derive(Serialize, Deserialize)]
struct ProduktCache {
    tag: String,
    produkte: Vec<Produkt>,
}

fn cache_pfad() -> std::path::PathBuf {
    crate::config::app_dir().join("internetmarke-produkte.json")
}

/// Produkte mit Preisen: vom heutigen Tag aus dem Zwischenspeicher, sonst von der Products API.
/// Ist die Schnittstelle nicht erreichbar, wird ein älterer Zwischenspeicher benutzt.
pub fn produkte(z: &Zugang, neu_laden: bool) -> Result<Vec<Produkt>> {
    let alt: Option<ProduktCache> =
        std::fs::read_to_string(cache_pfad()).ok().and_then(|t| serde_json::from_str(&t).ok());
    if !neu_laden {
        if let Some(c) = alt.as_ref().filter(|c| c.tag == heute() && !c.produkte.is_empty()) {
            return Ok(c.produkte.clone());
        }
    }
    let geladen = (|| -> Result<Vec<Produkt>> {
        if z.api_key.trim().is_empty() {
            bail!("{}", crate::i18n::t("Kein API-Key eingetragen.", "No API key entered."));
        }
        let agent = netz::agent()?;
        let r = agent.get(PRODUKTE_API).set("dhl-api-key", z.api_key.trim()).set("Accept", "application/json").call();
        let (_, body) = netz::text(r, crate::i18n::t("Produktliste der Post", "Deutsche Post product list"))?;
        produkte_aus_json(&body, &heute())
    })();
    match geladen {
        Ok(p) if !p.is_empty() => {
            let c = ProduktCache { tag: heute(), produkte: p.clone() };
            if let Ok(t) = serde_json::to_string(&c) {
                let _ = std::fs::create_dir_all(crate::config::app_dir()).and_then(|_| std::fs::write(cache_pfad(), t));
            }
            Ok(p)
        }
        Ok(_) => Err(anyhow!("{}", crate::i18n::t("Die Produktliste der Post ist leer.", "The Deutsche Post product list is empty."))),
        Err(e) => match alt {
            Some(c) if !c.produkte.is_empty() => {
                log_warn!("Produktliste nicht geladen, nutze Stand vom {}: {e:#}", c.tag);
                Ok(c.produkte)
            }
            _ => Err(e),
        },
    }
}

pub struct Sitzung {
    token: String,
    /// Guthaben der Portokasse in Cent
    pub guthaben_cent: Option<i64>,
}

pub fn anmelden(z: &Zugang) -> Result<Sitzung> {
    if !z.internetmarke_bereit() {
        bail!(
            "{}",
            crate::i18n::t(
                "Für Internetmarken fehlen Zugangsdaten (API-Key, Secret, Portokasse). Bitte unter „Zugangsdaten & Absender“ eintragen.",
                "Access data for Internetmarke is missing (API key, secret, Portokasse). Please enter it under “Access data & sender”."
            )
        );
    }
    let agent = netz::agent()?;
    let r = agent.post(&format!("{API}/user")).set("Accept", "application/json").send_form(&[
        ("grant_type", "client_credentials"),
        ("username", z.portokasse_benutzer.trim()),
        ("password", &z.portokasse_pw()),
        ("client_id", z.api_key.trim()),
        ("client_secret", &z.secret()),
    ]);
    let (_, body) = netz::text(r, crate::i18n::t("Anmeldung an der Portokasse", "Portokasse sign-in"))?;
    let v: Value = serde_json::from_str(&body).context("Anmeldung")?;
    let token = v
        .get("access_token")
        .and_then(|t| t.as_str())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| anyhow!("Anmeldung ohne access_token"))?
        .to_string();
    Ok(Sitzung { token, guthaben_cent: v.get("walletBalance").and_then(|b| b.as_i64()) })
}

/// Eine Bestellung: `anzahl` gleiche Marken eines Produkts.
pub struct Bestellung<'a> {
    pub produkt: &'a Produkt,
    pub anzahl: u32,
    /// Absender und Empfänger mit auf die Marke drucken (für Umschläge ohne Fenster)
    pub mit_adresse: bool,
    pub absender: &'a Adresse,
    pub empfaenger: &'a Adresse,
}

fn im_adresse(a: &Adresse) -> Value {
    let (name, zusatz) = if a.name.trim().is_empty() { (a.firma.trim(), "") } else { (a.name.trim(), a.firma.trim()) };
    let mut m = serde_json::Map::new();
    let mut set = |k: &str, v: &str, max: usize| {
        let v: String = v.trim().chars().take(max).collect();
        if !v.is_empty() {
            m.insert(k.into(), Value::String(v));
        }
    };
    set("name", name, 50);
    set("additionalName", zusatz, 40);
    set("addressLine1", &a.strasse_hausnr(), 50);
    set("addressLine2", &a.zusatz, 60);
    set("postalCode", &a.plz, 5);
    set("city", &a.ort, 40);
    set("country", a.land_iso3(), 3);
    Value::Object(m)
}

/// Anfrage für den Kauf als PNG mit sofortigem Bezahlen.
pub fn anfrage_json(b: &Bestellung) -> Value {
    let position = |_: u32| {
        let mut p = json!({
            "positionType": "AppShoppingCartPosition",
            "productCode": b.produkt.code,
            "voucherLayout": if b.mit_adresse { "ADDRESS_ZONE" } else { "FRANKING_ZONE" },
        });
        if b.mit_adresse {
            p["address"] = json!({ "sender": im_adresse(b.absender), "receiver": im_adresse(b.empfaenger) });
        }
        p
    };
    json!({
        "type": "AppShoppingCartPNGRequest",
        "total": b.produkt.preis_cent as u64 * b.anzahl as u64,
        "createManifest": false,
        "createShippingList": "0",
        "dpi": "DPI300",
        "optimizePNG": true,
        "positions": (0..b.anzahl).map(position).collect::<Vec<_>>(),
    })
}

/// Ergebnis eines Kaufs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kauf {
    pub bestellnummer: String,
    pub link: String,
    /// (Marken-ID, Sendungsnummer) – die Sendungsnummer gibt es nur bei Einschreiben
    pub marken: Vec<(String, String)>,
    pub guthaben_cent: Option<i64>,
}

pub fn kauf_aus_json(text: &str) -> Result<Kauf> {
    let v: Value = serde_json::from_str(text).context("Kaufantwort")?;
    let link = v.get("link").and_then(|l| l.as_str()).unwrap_or_default().to_string();
    if link.is_empty() {
        bail!("Kaufantwort ohne Link zu den Marken");
    }
    let wk = v.get("shoppingCart");
    let marken = wk
        .and_then(|w| w.get("voucherList"))
        .and_then(|l| l.as_array())
        .map(|l| {
            l.iter()
                .map(|x| {
                    let s = |k: &str| x.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
                    (s("voucherId"), s("trackId"))
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Kauf {
        bestellnummer: wk.and_then(|w| w.get("shopOrderId")).and_then(|s| s.as_str()).unwrap_or_default().to_string(),
        link,
        marken,
        // Die Schnittstelle schreibt das Feld „walletBallance“
        guthaben_cent: v.get("walletBallance").or_else(|| v.get("walletBalance")).and_then(|b| b.as_i64()),
    })
}

/// Kauft die Marken. Gibt die Antwort als Text (zum Speichern) und ausgewertet zurück.
pub fn kaufen(s: &Sitzung, b: &Bestellung) -> Result<(String, Kauf)> {
    let agent = netz::agent()?;
    let r = agent
        .post(&format!("{API}/app/shoppingcart/png?directCheckout=true"))
        .set("Authorization", &format!("Bearer {}", s.token))
        .set("Accept", "application/json")
        .send_json(anfrage_json(b));
    let (_, body) = netz::text(r, crate::i18n::t("Kauf der Internetmarke", "Internetmarke purchase")).map_err(|e| {
        let m = format!("{e:#}");
        if m.contains("walletBalanceNotEnough") {
            anyhow!(
                "{}",
                crate::i18n::t(
                    "Das Guthaben der Portokasse reicht nicht. Bitte die Portokasse aufladen.",
                    "The Portokasse balance is too low. Please top up the Portokasse."
                )
            )
        } else {
            e
        }
    })?;
    let kauf = kauf_aus_json(&body)?;
    Ok((body, kauf))
}

/// Bereits bezahlte Bestellung erneut abrufen (neuer Link, keine zweite Zahlung).
pub fn erneut_abrufen(s: &Sitzung, bestellnummer: &str) -> Result<(String, Kauf)> {
    let agent = netz::agent()?;
    let r = agent
        .get(&format!("{API}/app/shoppingcart/{}", bestellnummer.trim()))
        .set("Authorization", &format!("Bearer {}", s.token))
        .set("Accept", "application/json")
        .call();
    let (_, body) = netz::text(r, crate::i18n::t("Bestellung abrufen", "Retrieving order"))?;
    let kauf = kauf_aus_json(&body)?;
    Ok((body, kauf))
}

pub fn herunterladen(link: &str) -> Result<Vec<u8>> {
    let agent = netz::agent()?;
    let r = agent.get(link).call();
    match r {
        Ok(resp) => {
            use std::io::Read;
            let mut buf = Vec::new();
            // höchstens 50 MB
            resp.into_reader().take(50 * 1024 * 1024).read_to_end(&mut buf).context("Marken herunterladen")?;
            if buf.is_empty() {
                bail!("{}", crate::i18n::t("Die Marken-Datei ist leer.", "The stamp file is empty."));
            }
            Ok(buf)
        }
        Err(e) => netz::text(Err(e), crate::i18n::t("Marken herunterladen", "Downloading stamps")).map(|_| Vec::new()),
    }
}

/// Art einer heruntergeladenen Datei
#[derive(Debug, PartialEq)]
pub enum Dateiart {
    Png,
    Zip,
    Pdf,
    Unbekannt,
}

pub fn dateiart(b: &[u8]) -> Dateiart {
    if b.starts_with(b"\x89PNG") {
        Dateiart::Png
    } else if b.starts_with(b"PK") {
        Dateiart::Zip
    } else if b.starts_with(b"%PDF") {
        Dateiart::Pdf
    } else {
        Dateiart::Unbekannt
    }
}

/// PNG-Dateien aus einem ZIP-Archiv (nach Name sortiert).
pub fn pngs_aus_zip(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("ZIP mit Marken")?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        if !f.is_file() || !f.name().to_lowercase().ends_with(".png") {
            continue;
        }
        let name = f.name().rsplit(['/', '\\']).next().unwrap_or("marke.png").to_string();
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut buf)?;
        out.push((name, buf));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    if out.is_empty() {
        bail!("{}", crate::i18n::t("Im ZIP-Archiv sind keine Marken (PNG).", "The ZIP archive contains no stamps (PNG)."));
    }
    Ok(out)
}

/// PNG in ein Bild umwandeln (Transparenz auf Weiß).
pub fn png_zu_bild(bytes: &[u8]) -> Result<Image> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().context("PNG")?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).context("PNG")?;
    let (w, h) = (info.width as usize, info.height as usize);
    let data = &buf[..info.buffer_size()];
    let kanaele = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => bail!("PNG mit Farbpalette nicht unterstützt"),
    };
    let zeile = info.line_size;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let z = &data[y * zeile..y * zeile + w * kanaele];
        for c in z.chunks_exact(kanaele) {
            let (r, g, b, a) = match kanaele {
                1 => (c[0], c[0], c[0], 255),
                2 => (c[0], c[0], c[0], c[1]),
                3 => (c[0], c[1], c[2], 255),
                _ => (c[0], c[1], c[2], c[3]),
            };
            let mix = |v: u8| (v as u32 * a as u32 + 255 * (255 - a as u32)) / 255;
            px.push(0xFF00_0000 | mix(r) << 16 | mix(g) << 8 | mix(b));
        }
    }
    Ok(Image { w, h, px })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRODUKTE: &str = r#"{"type":"PwsProducts","salesProducts":[
      {"productid":1,"name":"Standardbrief","transport":"national","startDate":"2025-01-01T00:00:00","endDate":"2026-12-31T23:59:59",
       "identifier":[{"extIdSource":"PPL","extProductid":"1"}],
       "prices":[{"currency":"EUR","grosspriceCommercial":0.95,"startdatePrice":"2025-01-01T00:00:00"}]},
      {"productid":1,"name":"Standardbrief","transport":"national","startDate":"2027-01-01T00:00:00",
       "identifier":[{"extIdSource":"PPL","extProductid":"1"}],
       "prices":[{"currency":"EUR","grosspriceCommercial":1.00,"startdatePrice":"2027-01-01T00:00:00"}]},
      {"productid":2,"name":"Brief International","transport":"international","startDate":"2025-01-01T00:00:00",
       "identifier":[{"extIdSource":"ProMa","extProductid":"99"},{"extIdSource":"PPL","extProductid":"10001"}],
       "prices":[{"grosspriceCommercial":1.25,"startdatePrice":"2025-01-01T00:00:00"},{"grosspriceCommercial":1.30,"startdatePrice":"2026-07-01T00:00:00"}]},
      {"productid":3,"name":"Ohne PPL","startDate":"2025-01-01T00:00:00","identifier":[],"prices":[{"grosspriceCommercial":1.0}]},
      {"productid":4,"name":"Warensendung","transport":"national","startDate":"2025-07-01T00:00:00","endDate":"2026-12-31T23:59:59",
       "identifier":[{"extIdSource":"PPL","extProductid":"290"}],"prices":[{"grosspriceCommercial":2.7}]}
    ]}"#;

    #[test]
    fn produkte_nach_datum() {
        let p = produkte_aus_json(PRODUKTE, "2026-12-16").unwrap();
        assert_eq!(p.len(), 3);
        assert_eq!((p[0].code, p[0].preis_cent, p[0].international), (1, 95, false));
        assert_eq!(p[1].code, 290);
        assert_eq!((p[2].code, p[2].preis_cent, p[2].international), (10001, 130, true));
        let p = produkte_aus_json(PRODUKTE, "2027-01-05").unwrap();
        assert_eq!(p.iter().find(|x| x.code == 1).unwrap().preis_cent, 100);
        assert!(p.iter().all(|x| x.code != 290));
        assert_eq!(p[0].anzeige(), "Standardbrief – 1,00 €");
    }

    #[test]
    fn produkte_echte_antwort() {
        // Ausschnitt aus der Testdatei des Deutsche-Post-SDK (lufox-digital/deutschepost-sdk-api-internetmarke-products)
        let t = r#"{"type":"PwsProducts","date":"14.12.26, 21:24","salesProducts":[{"productid":14099,"name":"Warensendung","transport":"national","startDate":"2025-07-01T00:00:00","endDate":"2026-12-31T23:59:59","identifier":[{"extProductname":"Warensendung","extProductid":"290","extIdSource":"PPL"}],"prices":[{"currency":"EUR","grosspriceCalculated":2.7,"grosspriceCommercial":2.7,"chargebackCommercial":0.0,"startdatePrice":"2025-07-01T00:00:00"}]}]}"#;
        let p = produkte_aus_json(t, "2026-12-16").unwrap();
        assert_eq!(p, vec![Produkt { code: 290, name: "Warensendung".into(), preis_cent: 270, international: false }]);
    }

    #[test]
    fn anfrage_ohne_und_mit_adresse() {
        let pr = Produkt { code: 1, name: "Standardbrief".into(), preis_cent: 95, international: false };
        let abs = Adresse { name: "Areadox".into(), strasse: "Weg".into(), hausnr: "1".into(), plz: "12345".into(), ort: "Berlin".into(), ..Default::default() };
        let emp = Adresse { name: "Max Mustermann".into(), firma: "Muster GmbH".into(), strasse: "Hauptstr.".into(), hausnr: "5".into(), plz: "54321".into(), ort: "Köln".into(), ..Default::default() };
        let b = Bestellung { produkt: &pr, anzahl: 3, mit_adresse: false, absender: &abs, empfaenger: &emp };
        let j = anfrage_json(&b);
        assert_eq!(j["type"], "AppShoppingCartPNGRequest");
        assert_eq!(j["total"], 285);
        assert_eq!(j["dpi"], "DPI300");
        assert_eq!(j["positions"].as_array().unwrap().len(), 3);
        assert_eq!(j["positions"][0]["voucherLayout"], "FRANKING_ZONE");
        assert_eq!(j["positions"][0]["positionType"], "AppShoppingCartPosition");
        assert!(j["positions"][0].get("address").is_none());
        let b = Bestellung { mit_adresse: true, anzahl: 1, ..b };
        let j = anfrage_json(&b);
        let r = &j["positions"][0]["address"]["receiver"];
        assert_eq!(j["positions"][0]["voucherLayout"], "ADDRESS_ZONE");
        assert_eq!(r["name"], "Max Mustermann");
        assert_eq!(r["additionalName"], "Muster GmbH");
        assert_eq!(r["addressLine1"], "Hauptstr. 5");
        assert_eq!(r["country"], "DEU");
        assert!(r.get("addressLine2").is_none());
        assert_eq!(j["positions"][0]["address"]["sender"]["city"], "Berlin");
    }

    #[test]
    fn kaufantwort() {
        // Antwort aus der Testdatei des Deutsche-Post-SDK
        let t = r#"{"link":"https://pcf-next.tcb.deutschepost.de/PcfExtensionWeb/document?keyphase=3&data=Gpy","manifestLink":"https://x","shoppingCart":{"shopOrderId":"98276337","voucherList":[{"voucherId":"A00123C0390000000138","trackId":"00340434161094042557"},{"voucherId":"A00123C0390000000139","trackId":""}]},"walletBallance":9785,"type":"CheckoutShoppingCartAppResponse"}"#;
        let k = kauf_aus_json(t).unwrap();
        assert_eq!(k.bestellnummer, "98276337");
        assert_eq!(k.marken.len(), 2);
        assert_eq!(k.marken[0].1, "00340434161094042557");
        assert_eq!(k.guthaben_cent, Some(9785));
        assert!(kauf_aus_json(r#"{"shoppingCart":{}}"#).is_err());
        assert_eq!(euro(9785), "97,85 €");
        assert_eq!(euro(-5), "-0,05 €");
    }

    fn test_png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().unwrap();
            let data: Vec<u8> = (0..w * h).flat_map(|_| rgba).collect();
            wr.write_image_data(&data).unwrap();
        }
        out
    }

    #[test]
    fn png_und_zip() {
        let a = test_png(3, 2, [255, 0, 0, 255]);
        let b = test_png(1, 1, [0, 0, 0, 0]); // durchsichtig → weiß
        let img = png_zu_bild(&a).unwrap();
        assert_eq!((img.w, img.h), (3, 2));
        assert_eq!(img.px[0], 0xFFFF_0000);
        assert_eq!(png_zu_bild(&b).unwrap().px[0], 0xFFFF_FFFF);
        assert_eq!(dateiart(&a), Dateiart::Png);

        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            z.start_file("2.png", opt).unwrap();
            std::io::Write::write_all(&mut z, &b).unwrap();
            z.start_file("1.png", opt).unwrap();
            std::io::Write::write_all(&mut z, &a).unwrap();
            z.start_file("info.txt", opt).unwrap();
            std::io::Write::write_all(&mut z, b"x").unwrap();
            z.finish().unwrap();
        }
        let bytes = buf.into_inner();
        assert_eq!(dateiart(&bytes), Dateiart::Zip);
        let p = pngs_aus_zip(&bytes).unwrap();
        assert_eq!(p.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["1.png", "2.png"]);
        assert_eq!(p[0].1, a);
        assert_eq!(dateiart(b"%PDF-1.4"), Dateiart::Pdf);
    }
}
