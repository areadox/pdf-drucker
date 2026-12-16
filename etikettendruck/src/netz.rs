//! HTTPS-Verbindungen zu den Schnittstellen von Deutscher Post und DHL.
//!
//! Nutzt die Zertifikate von Windows (native-tls) und, falls gesetzt, den Proxy aus
//! `HTTPS_PROXY`. Fehlerantworten werden in lesbare Meldungen übersetzt.

use anyhow::{anyhow, Result};
use std::sync::Arc;
use std::time::Duration;

pub fn agent() -> Result<ureq::Agent> {
    let tls = native_tls::TlsConnector::new().map_err(|e| anyhow!("TLS: {e}"))?;
    let mut b = ureq::AgentBuilder::new()
        .tls_connector(Arc::new(tls))
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .user_agent(concat!("Etikettendruck/", env!("CARGO_PKG_VERSION")));
    for var in ["HTTPS_PROXY", "https_proxy", "ALL_PROXY"] {
        if let Some(p) = std::env::var(var).ok().filter(|p| !p.trim().is_empty()) {
            match ureq::Proxy::new(p.trim()) {
                Ok(proxy) => b = b.proxy(proxy),
                Err(e) => log_warn!("Proxy {var} ignoriert: {e}"),
            }
            break;
        }
    }
    Ok(b.build())
}

/// Liest eine Antwort als Text; Fehlerstatus wird als Fehler mit Meldung aus dem JSON-Text
/// zurückgegeben. `was`: Beschreibung für die Meldung (z. B. „Anmeldung Portokasse“).
pub fn text(r: std::result::Result<ureq::Response, ureq::Error>, was: &str) -> Result<(u16, String)> {
    match r {
        Ok(resp) => {
            let status = resp.status();
            let body = resp.into_string().map_err(|e| anyhow!("{was}: {e}"))?;
            Ok((status, body))
        }
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Err(anyhow!("{was}: {}", fehlermeldung(code, &body)))
        }
        Err(ureq::Error::Transport(t)) => Err(anyhow!(
            "{was}: {}",
            tr!("keine Verbindung ({t}). Internetverbindung prüfen.", "no connection ({t}). Check the internet connection.")
        )),
    }
}

/// Meldung aus einer Fehlerantwort (JSON mit detail/title/description/message), sonst HTTP-Code.
pub fn fehlermeldung(code: u16, body: &str) -> String {
    let json: Option<serde_json::Value> = serde_json::from_str(body).ok();
    let feld = |k: &str| {
        json.as_ref().and_then(|j| j.get(k)).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
    };
    let mut teile = Vec::new();
    for k in ["title", "detail", "description", "message", "error_description", "error"] {
        if let Some(v) = feld(k) {
            if !teile.contains(&v) {
                teile.push(v);
            }
        }
    }
    let text = if teile.is_empty() { body.chars().take(300).collect::<String>() } else { teile.join(" – ") };
    let hinweis = match code {
        401 => tr!(
            " (Zugangsdaten prüfen; bei der Portokasse die Anwendung unter „Meine Daten → Geschäftsanwendungen“ freigeben.)",
            " (check access data; for the Portokasse approve the application under “Meine Daten → Geschäftsanwendungen”.)"
        ),
        403 => tr!(" (Die App hat keinen Zugriff auf diese Schnittstelle.)", " (The app has no access to this API.)"),
        429 => tr!(" (Zu viele Anfragen – bitte kurz warten.)", " (Too many requests – please wait a moment.)"),
        _ => String::new(),
    };
    format!("HTTP {code}: {}{hinweis}", text.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fehler_lesen() {
        let m = fehlermeldung(400, r#"{"statusCode":"400","title":"Bad Request","detail":"Header fehlt"}"#);
        assert!(m.contains("HTTP 400") && m.contains("Bad Request") && m.contains("Header fehlt"));
        let m = fehlermeldung(401, r#"{"title":"Unauthorized"}"#);
        assert!(m.contains("Geschäftsanwendungen") || m.contains("application"));
        assert!(fehlermeldung(500, "kaputt").contains("kaputt"));
    }
}
