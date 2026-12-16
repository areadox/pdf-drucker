//! DHL-Paketmarken für Geschäftskunden über die Schnittstelle „DHL Parcel DE Shipping“ (v2).
//!
//! Anmeldung per OAuth (Benutzer des DHL-Geschäftskundenportals + App-Schlüssel), dann eine
//! Sendung anlegen. Abgerechnet wird über den Geschäftskundenvertrag (Abrechnungsnummer aus
//! EKP, Verfahren und Teilnahme). Das Label kommt als PDF im gewählten Labelformat.
//!
//! In der Testumgebung (Sandbox) gelten die öffentlichen Testzugänge von DHL; es entstehen
//! keine Kosten, die Labels sind nicht gültig.

use crate::adressen::Adresse;
use crate::netz;
use crate::zugang::Zugang;
use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use serde_json::{json, Value};

pub fn basis(sandbox: bool) -> &'static str {
    if sandbox {
        "https://api-sandbox.dhl.com"
    } else {
        "https://api-eu.dhl.com"
    }
}

/// Zugriffstoken (gilt 30 Minuten).
pub fn anmelden(z: &Zugang) -> Result<String> {
    if !z.dhl_bereit() {
        bail!(
            "{}",
            crate::i18n::t(
                "Für DHL-Paketmarken fehlen Zugangsdaten (API-Key, Secret, Geschäftskundenportal, EKP). Bitte unter „Zugangsdaten & Absender“ eintragen – oder dort die DHL-Testumgebung einschalten.",
                "Access data for DHL parcel labels is missing (API key, secret, business customer portal, EKP). Please enter it under “Access data & sender” – or switch on the DHL test environment there."
            )
        );
    }
    let (benutzer, passwort) = z.dhl_anmeldung();
    let agent = netz::agent()?;
    let r = agent
        .post(&format!("{}/parcel/de/account/auth/ropc/v1/token", basis(z.dhl_sandbox)))
        .set("Accept", "application/json")
        .send_form(&[
            ("grant_type", "password"),
            ("username", &benutzer),
            ("password", &passwort),
            ("client_id", z.api_key.trim()),
            ("client_secret", &z.secret()),
        ]);
    let (_, body) = netz::text(r, crate::i18n::t("Anmeldung bei DHL", "DHL sign-in"))?;
    let v: Value = serde_json::from_str(&body).context("DHL-Anmeldung")?;
    v.get("access_token")
        .and_then(|t| t.as_str())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .ok_or_else(|| anyhow!("DHL-Anmeldung ohne access_token"))
}

pub struct Paket<'a> {
    pub produkt: &'a str,
    pub gewicht_kg: f64,
    pub druckformat: &'a str,
    /// Referenz (z. B. Rechnungsnummer), erscheint auf dem Label; optional
    pub referenz: &'a str,
    pub absender: &'a Adresse,
    pub empfaenger: &'a Adresse,
}

fn setze(m: &mut serde_json::Map<String, Value>, k: &str, v: &str, max: usize) {
    let v: String = v.trim().chars().take(max).collect();
    if !v.is_empty() {
        m.insert(k.into(), Value::String(v));
    }
}

fn dhl_adresse(a: &Adresse, empfaenger: bool) -> Value {
    let (name1, name2) = if a.name.trim().is_empty() { (a.firma.trim(), "") } else { (a.name.trim(), a.firma.trim()) };
    let mut m = serde_json::Map::new();
    setze(&mut m, "name1", name1, 50);
    setze(&mut m, "name2", name2, 50);
    setze(&mut m, "addressStreet", &a.strasse, 50);
    setze(&mut m, "addressHouse", &a.hausnr, 10);
    if empfaenger {
        setze(&mut m, "additionalAddressInformation1", &a.zusatz, 60);
        setze(&mut m, "phone", &a.telefon, 20);
    }
    setze(&mut m, "postalCode", &a.plz, 10);
    setze(&mut m, "city", &a.ort, 40);
    setze(&mut m, "country", a.land_iso3(), 3);
    setze(&mut m, "email", &a.email, 80);
    Value::Object(m)
}

pub fn anfrage_json(p: &Paket, abrechnungsnummer: &str) -> Value {
    let mut sendung = json!({
        "product": p.produkt,
        "billingNumber": abrechnungsnummer,
        "shipper": dhl_adresse(p.absender, false),
        "consignee": dhl_adresse(p.empfaenger, true),
        "details": { "weight": { "uom": "kg", "value": (p.gewicht_kg * 1000.0).round() / 1000.0 } },
        "creationSoftware": "Etikettendruck",
    });
    if !p.referenz.trim().is_empty() {
        // 8 bis 35 Zeichen; kürzere werden aufgefüllt
        let mut r: String = p.referenz.trim().chars().take(35).collect();
        while r.chars().count() < 8 {
            r.push('-');
        }
        sendung["refNo"] = Value::String(r);
    }
    json!({ "profile": "STANDARD_GRUPPENPROFIL", "shipments": [sendung] })
}

#[derive(Debug, Default, PartialEq)]
pub struct Label {
    pub sendungsnummer: String,
    pub pdf: Vec<u8>,
    /// Hinweise von DHL (z. B. „Hausnummer nicht gefunden“), Label wurde trotzdem erstellt
    pub hinweise: Vec<String>,
}

fn meldungen(item: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(list) = item.get("validationMessages").and_then(|l| l.as_array()) {
        for m in list {
            let s = |k: &str| m.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let text = if s("property").is_empty() { s("validationMessage") } else { format!("{}: {}", s("property"), s("validationMessage")) };
            out.push((s("validationState"), text));
        }
    }
    // Schemafehler: {"propertyPath": …, "message": …}
    if let Some(m) = item.get("message").and_then(|v| v.as_str()) {
        let pfad = item.get("propertyPath").and_then(|v| v.as_str()).unwrap_or_default();
        out.push(("Error".into(), if pfad.is_empty() { m.to_string() } else { format!("{pfad}: {m}") }));
    }
    out
}

/// Wertet die Antwort aus (auch Fehlerantworten mit Status 400/207).
pub fn antwort_lesen(text: &str) -> Result<Label> {
    let v: Value = serde_json::from_str(text).context("DHL-Antwort")?;
    let items = v.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default();
    let ok = items.iter().find(|i| i.get("label").and_then(|l| l.get("b64")).is_some());
    if let Some(item) = ok {
        let b64 = item["label"]["b64"].as_str().unwrap_or_default();
        let pdf = base64::engine::general_purpose::STANDARD.decode(b64.trim()).context("Label (Base64)")?;
        return Ok(Label {
            sendungsnummer: item.get("shipmentNo").and_then(|s| s.as_str()).unwrap_or_default().to_string(),
            pdf,
            hinweise: meldungen(item).into_iter().map(|(_, t)| t).collect(),
        });
    }
    let mut fehler: Vec<String> = items.iter().flat_map(meldungen).map(|(_, t)| t).collect();
    if fehler.is_empty() {
        let status = &v["status"];
        let s = |k: &str| status.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
        fehler.push(format!("{} {}", s("title"), s("detail")).trim().to_string());
    }
    bail!("{}", fehler.join("\n"))
}

/// Legt die Sendung an und gibt das Label zurück.
pub fn erstellen(z: &Zugang, p: &Paket) -> Result<Label> {
    let abrechnung = z.abrechnungsnummer(p.produkt)?;
    let token = anmelden(z)?;
    let agent = netz::agent()?;
    let url = format!(
        "{}/parcel/de/shipping/v2/orders?docFormat=PDF&printFormat={}&mustEncode=false&combine=true",
        basis(z.dhl_sandbox),
        p.druckformat
    );
    let r = agent
        .post(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("dhl-api-key", z.api_key.trim())
        .set("Accept", "application/json")
        .set("Accept-Language", if crate::i18n::german() { "de-DE" } else { "en-US" })
        .send_json(anfrage_json(p, &abrechnung));
    let body = match r {
        Ok(resp) => resp.into_string().context("DHL-Antwort")?,
        // Fehler mit Begründung je Feld stehen im JSON-Text
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            if body.contains("\"items\"") {
                body
            } else {
                bail!("DHL: {}", netz::fehlermeldung(code, &body));
            }
        }
        Err(e) => return netz::text(Err(e), "DHL").map(|_| Label::default()),
    };
    antwort_lesen(&body).map_err(|e| anyhow!("{}\n{e:#}", crate::i18n::t("DHL hat kein Label erstellt:", "DHL did not create a label:")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adressen() -> (Adresse, Adresse) {
        let abs = Adresse { name: "Areadox".into(), firma: "".into(), strasse: "Weg".into(), hausnr: "1".into(), plz: "12345".into(), ort: "Berlin".into(), land: "DEU".into(), email: "a@b.de".into(), ..Default::default() };
        let emp = Adresse { name: "".into(), firma: "Muster GmbH".into(), strasse: "Hauptstr.".into(), hausnr: "5a".into(), zusatz: "Lager".into(), plz: "1010".into(), ort: "Wien".into(), land: "AUT".into(), telefon: "0123".into(), ..Default::default() };
        (abs, emp)
    }

    #[test]
    fn anfrage() {
        let (abs, emp) = adressen();
        let p = Paket { produkt: "V53WPAK", gewicht_kg: 1.2345, druckformat: "910-300-600", referenz: "R-12", absender: &abs, empfaenger: &emp };
        let j = anfrage_json(&p, "33333333335301");
        let s = &j["shipments"][0];
        assert_eq!(j["profile"], "STANDARD_GRUPPENPROFIL");
        assert_eq!(s["product"], "V53WPAK");
        assert_eq!(s["billingNumber"], "33333333335301");
        assert_eq!(s["details"]["weight"]["value"], 1.235);
        assert_eq!(s["details"]["weight"]["uom"], "kg");
        assert_eq!(s["refNo"], "R-12----");
        assert_eq!(s["consignee"]["name1"], "Muster GmbH");
        assert!(s["consignee"].get("name2").is_none());
        assert_eq!(s["consignee"]["country"], "AUT");
        assert_eq!(s["consignee"]["additionalAddressInformation1"], "Lager");
        assert_eq!(s["shipper"]["name1"], "Areadox");
        assert!(s["shipper"].get("phone").is_none());
        let p = Paket { referenz: "", ..p };
        assert!(anfrage_json(&p, "x")["shipments"][0].get("refNo").is_none());
    }

    #[test]
    fn antworten() {
        // Aus den Testdateien des DHL-SDK (lufox-digital/dhl-sdk-api-parcel-de)
        let ok = r#"{"status":{"title":"OK","statusCode":200,"detail":"1 of 1 shipment successfully created."},"items":[{"shipmentNo":"0034043333301010000010005","sstatus":{"title":"OK","statusCode":200},"label":{"b64":"JVBERi0xLjQK","fileFormat":"PDF","printFormat":"910-300-710"},"validationMessages":[{"property":"shipper","validationMessage":"The house number entered could not be found.","validationState":"Warning"}]}]}"#;
        let l = antwort_lesen(ok).unwrap();
        assert_eq!(l.sendungsnummer, "0034043333301010000010005");
        assert!(l.pdf.starts_with(b"%PDF-1.4"));
        assert_eq!(l.hinweise, vec!["shipper: The house number entered could not be found."]);

        let fehler = r#"{"status":{"title":"Bad Request","statusCode":400,"detail":"0 of 1 shipment successfully created."},"items":[{"sstatus":{"title":"Bad Request","statusCode":400},"validationMessages":[{"property":"details.weight","validationMessage":"Maximum weight is 1 kg for a Kleinpaket","validationState":"Error"}]}]}"#;
        let e = antwort_lesen(fehler).unwrap_err().to_string();
        assert!(e.contains("Maximum weight is 1 kg"), "{e}");

        let schema = r#"{"status":{"title":"Bad Request","statusCode":400,"detail":"Your request contained technical errors as listed below."},"items":[{"propertyPath":"shipments[0].consignee.country","message":"Parameter country must be a valid country code"}]}"#;
        assert!(antwort_lesen(schema).unwrap_err().to_string().contains("consignee.country"));

        let leer = r#"{"status":{"title":"Unauthorized","statusCode":401,"detail":"Invalid credentials"}}"#;
        assert!(antwort_lesen(leer).unwrap_err().to_string().contains("Invalid credentials"));
    }
}
