//! Eingelegte Rolle eines DYMO LabelWriter 550/5XL abfragen.
//!
//! Die Drucker der 550er-Reihe erkennen ihre Rolle selbst. Über die Windows-Druckschnittstelle
//! kommt diese Information aber nicht an – nur über den Webdienst von DYMO Connect
//! (`DYMO.WebApi.Win.Host.exe`, https://127.0.0.1:41951–41960). Läuft er nicht, startet
//! Etikettendruck ihn einmal. Ohne DYMO Connect gibt es keine Erkennung; dann gilt wie bisher das
//! Standardformat des Druckers.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Eingelegte Rolle, wie DYMO Connect sie meldet.
#[derive(Debug, Clone)]
pub struct Roll {
    /// Artikelnummer, z. B. "S0722400"
    pub sku: String,
    /// Bezeichnung, z. B. "LargeAddressS0722400"
    pub name: String,
    /// Verbleibende Etiketten
    pub remaining: Option<u64>,
}

const PORTS: std::ops::RangeInclusive<u16> = 41951..=41960;
const PATH: &str = "DYMO/DLS/Printing";

/// Ist das ein Drucker der 550er-Reihe (550, 550 Turbo, 5XL), der seine Rolle erkennt?
pub fn detects_roll(printer: &str) -> bool {
    let n = printer.to_lowercase();
    n.contains("dymo") && (n.contains("5xl") || n.contains("550"))
}

/// Eingelegte Rolle von `printer` oder `None` (kein 550/5XL, DYMO Connect fehlt, keine Rolle).
pub fn loaded_roll(printer: &str) -> Option<Roll> {
    if !detects_roll(printer) {
        return None;
    }
    let agent = agent()?;
    let port = match find_port(&agent) {
        Some(p) => p,
        None => {
            start_web_service()?;
            (0..12).find_map(|_| {
                std::thread::sleep(Duration::from_millis(500));
                find_port(&agent)
            })?
        }
    };
    let url = format!("https://127.0.0.1:{port}/{PATH}/GetConsumableInfoIn550Printer");
    let body = match agent.get(&url).query("printerName", printer).call() {
        Ok(r) => r.into_string().ok()?,
        Err(e) => {
            log_warn!("DYMO Connect: Rolle von {printer} nicht abfragbar: {e}");
            return None;
        }
    };
    let v: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(_) => {
            log_warn!("DYMO Connect: unerwartete Antwort zur Rolle von {printer}: {}", body.chars().take(200).collect::<String>());
            return None;
        }
    };
    let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let roll = Roll { sku: text("sku"), name: text("name"), remaining: v.get("labelsRemaining").and_then(|x| x.as_u64()) };
    if roll.sku.is_empty() && roll.name.is_empty() {
        log_warn!("DYMO Connect meldet für {printer} keine Rolle: {}", body.chars().take(200).collect::<String>());
        return None;
    }
    Some(roll)
}

/// HTTP-Zugang nur für den lokalen DYMO-Dienst. Dessen Zertifikat ist selbst ausgestellt;
/// geprüft wird deshalb nicht – die Verbindung verlässt den Rechner ohnehin nicht.
fn agent() -> Option<ureq::Agent> {
    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
        .ok()?;
    Some(
        ureq::AgentBuilder::new()
            .tls_connector(Arc::new(tls))
            .timeout_connect(Duration::from_millis(700))
            .timeout(Duration::from_secs(4))
            .build(),
    )
}

/// Port, auf dem der Webdienst antwortet.
fn find_port(agent: &ureq::Agent) -> Option<u16> {
    PORTS.into_iter().find(|p| {
        agent
            .get(&format!("https://127.0.0.1:{p}/{PATH}/StatusConnected"))
            .call()
            .ok()
            .and_then(|r| r.into_string().ok())
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("true"))
    })
}

/// Startet den Webdienst von DYMO Connect, falls installiert.
fn start_web_service() -> Option<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(|v| std::env::var_os(v))
        .map(|d| PathBuf::from(d).join(r"DYMO\DYMO Connect\DYMO.WebApi.Win.Host.exe"))
        .find(|p| p.is_file())?;
    log_info!("Starte den Webdienst von DYMO Connect: {}", exe.display());
    std::process::Command::new(&exe).creation_flags(CREATE_NO_WINDOW).spawn().ok()?;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drucker_mit_rollenerkennung() {
        assert!(detects_roll("DYMO Label Writer 5XL on DYMOLW5XL319ac7E"));
        assert!(detects_roll("DYMO LabelWriter 550 Turbo"));
        assert!(!detects_roll("DYMO LabelWriter 450 Turbo"));
        assert!(!detects_roll("Brother HL-L6210DW series Printer"));
    }
}
