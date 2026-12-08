//! Updates über GitHub Releases: neues Setup laden und still installieren.

use crate::config::{Config, APP_NAME, APP_VERSION, GITHUB_REPO, SETUP_ASSET};
use crate::i18n::t;
use crate::logic::parse_version;
use anyhow::{anyhow, bail, Context, Result};
use std::os::windows::process::CommandExt;
use std::time::Duration;

pub struct UpdateInfo {
    pub version: String,
    pub url: String,
    pub size: Option<u64>,
    pub notes: String,
}

/// Versuche für den Download, falls die Verbindung abbricht oder hängt
const DOWNLOAD_ATTEMPTS: u32 = 3;

fn agent() -> ureq::Agent {
    // Keine Gesamtzeit für die Anfrage: Bei langsamer Verbindung dauert der Download des Setups
    // länger als eine Minute. Abgebrochen wird nur, wenn der Aufbau oder die Übertragung hängt.
    ureq::AgentBuilder::new()
        .redirects(0) // Weiterleitungen selbst folgen, damit der Token nicht an fremde Server geht
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .timeout_write(Duration::from_secs(60))
        .user_agent(&format!("{APP_NAME}/{APP_VERSION}"))
        .build()
}

fn get(agent: &ureq::Agent, url: &str, token: &str, accept: &str) -> Result<ureq::Response> {
    let mut req = agent.get(url).set("Accept", accept).set("X-GitHub-Api-Version", "2022-11-28");
    if !token.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", token.trim()));
    }
    match req.call() {
        Ok(r) => Ok(r),
        Err(ureq::Error::Status(404, _)) => Err(Permanent(tr!(
            "Keine Version auf GitHub gefunden.\n\nFalls das Repo privat ist, tragen Sie in {} unter \
             \"github_token\" einen Lese-Token ein.",
            "No version found on GitHub.\n\nIf the repository is private, enter a read token in {} \
             under \"github_token\".",
            crate::config::config_file().display()
        ))
        .into()),
        Err(ureq::Error::Status(401 | 403, _)) => {
            Err(Permanent(t("GitHub hat den Zugriff abgelehnt (Token ungültig oder abgelaufen?).", "GitHub denied access (token invalid or expired?).").into()).into())
        }
        Err(ureq::Error::Status(code @ 400..=499, _)) => {
            Err(Permanent(tr!("GitHub hat die Anfrage abgelehnt (Fehler {code}).", "GitHub rejected the request (error {code}).")).into())
        }
        Err(e) => Err(anyhow!("{e}")),
    }
}

/// Fehler, bei dem ein neuer Versuch nichts ändert (Datei fehlt, Token falsch …).
#[derive(Debug)]
struct Permanent(String);

impl std::fmt::Display for Permanent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Permanent {}

pub fn check_update(cfg: &Config) -> Result<Option<UpdateInfo>> {
    let agent = agent();
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let data: serde_json::Value = get(&agent, &url, &cfg.github_token, "application/vnd.github+json")?.into_json()?;

    let tag = data["tag_name"].as_str().unwrap_or_default();
    if parse_version(tag) <= parse_version(APP_VERSION) {
        return Ok(None);
    }
    let asset = data["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"].as_str() == Some(SETUP_ASSET)))
        .with_context(|| tr!("Version {tag} enthält kein {SETUP_ASSET}.", "Version {tag} contains no {SETUP_ASSET}."))?;
    Ok(Some(UpdateInfo {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        url: asset["url"].as_str().unwrap_or_default().to_string(),
        size: asset["size"].as_u64(),
        notes: data["body"].as_str().unwrap_or_default().trim().to_string(),
    }))
}

/// Lädt das Setup nach `setup` und prüft es (Größe, EXE-Kennung).
fn download(agent: &ureq::Agent, info: &UpdateInfo, cfg: &Config, setup: &std::path::Path) -> Result<()> {
    let mut resp = get(agent, &info.url, &cfg.github_token, "application/octet-stream")?;
    if (300..400).contains(&resp.status()) {
        // Die Weiterleitung ist nur kurz gültig, daher bei jedem Versuch neu anfragen
        let location = resp.header("location").context(t("Download-Weiterleitung ohne Ziel", "Download redirect without target"))?.to_string();
        resp = get(agent, &location, "", "application/octet-stream")?;
    }
    {
        let mut file = std::fs::File::create(setup)?;
        std::io::copy(&mut resp.into_reader(), &mut file).context(t("Download abgebrochen", "Download interrupted"))?;
    }
    let data_ok = (|| -> std::io::Result<bool> {
        let size = std::fs::metadata(setup)?.len();
        let mut head = [0u8; 2];
        std::io::Read::read_exact(&mut std::fs::File::open(setup)?, &mut head)?;
        Ok(size > 0 && info.size.map_or(true, |s| s == size) && &head == b"MZ")
    })()
    .unwrap_or(false);
    if !data_ok {
        bail!("{}", t("Der Download ist unvollständig oder beschädigt.", "The download is incomplete or damaged."));
    }
    Ok(())
}

/// Lädt das Setup (bei Abbruch bis zu dreimal) und startet es still. Das Setup wartet, bis
/// PDF-Ablage beendet ist, installiert die neue Version und startet sie wieder.
pub fn download_and_run(info: &UpdateInfo, cfg: &Config) -> Result<()> {
    let agent = agent();
    let setup = std::env::temp_dir().join(format!("PDF-Ablage-Setup-{}.exe", info.version));
    let mut attempt = 1;
    loop {
        match download(&agent, info, cfg, &setup) {
            Ok(()) => break,
            Err(e) => {
                let _ = std::fs::remove_file(&setup);
                if e.downcast_ref::<Permanent>().is_some() {
                    return Err(e); // Wiederholen bringt nichts
                }
                if attempt >= DOWNLOAD_ATTEMPTS {
                    return Err(e.context(tr!("Download nach {DOWNLOAD_ATTEMPTS} Versuchen fehlgeschlagen", "Download failed after {DOWNLOAD_ATTEMPTS} attempts")));
                }
                log_warn!("Update-Download, Versuch {attempt} fehlgeschlagen: {e:#} – neuer Versuch …");
                std::thread::sleep(Duration::from_secs(3 * attempt as u64));
                attempt += 1;
            }
        }
    }

    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    std::process::Command::new(&setup)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/UPDATE=1"])
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .context(t("Setup konnte nicht gestartet werden", "Setup could not be started"))?;
    log_info!("Setup für Version {} gestartet.", info.version);
    Ok(())
}
