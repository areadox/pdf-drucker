//! Fenster „Zugangsdaten & Absender“: App-Schlüssel aus dem DHL-Entwicklerportal, Portokasse,
//! DHL-Geschäftskundenkonto und Absenderadresse. Mit „Verbindung testen“.

use crate::adressen::Adresse;
use crate::form::{self, *};
use crate::i18n::t;
use crate::zugang::{verschluesseln, Zugang, DHL_PRODUKTE};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, DestroyWindow, WM_CLOSE, WM_COMMAND, WM_DESTROY};

const ID_KEY: i32 = 601;
const ID_SECRET: i32 = 602;
const ID_PK_USER: i32 = 603;
const ID_PK_PW: i32 = 604;
const ID_DHL_USER: i32 = 605;
const ID_DHL_PW: i32 = 606;
const ID_EKP: i32 = 607;
/// Teilnahme je Produkt: ID_TEILNAHME + Index in DHL_PRODUKTE
const ID_TEILNAHME: i32 = 610;
const ID_SANDBOX: i32 = 620;
const ID_A_NAME: i32 = 630;
const ID_A_FIRMA: i32 = 631;
const ID_A_STRASSE: i32 = 632;
const ID_A_HAUSNR: i32 = 633;
const ID_A_PLZ: i32 = 634;
const ID_A_ORT: i32 = 635;
const ID_A_EMAIL: i32 = 636;
const ID_A_TEL: i32 = 637;
const ID_TESTEN: i32 = 640;
const ID_INFO: i32 = 641;

const CLIENT_W: i32 = 780;
const CLIENT_H: i32 = 500;

struct Fenster {
    form: Form,
    z: Zugang,
}

thread_local! {
    static FENSTER: RefCell<Option<Fenster>> = const { RefCell::new(None) };
    static FERTIG: Cell<bool> = const { Cell::new(false) };
    static GESPEICHERT: Cell<bool> = const { Cell::new(false) };
}

fn with<R>(f: impl FnOnce(&mut Fenster) -> R) -> Option<R> {
    FENSTER.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

impl Fenster {
    /// Zugang aus den Feldern; leere Passwortfelder behalten den gespeicherten Wert.
    fn lesen(&self) -> Zugang {
        let h = self.form.hwnd;
        let mut z = self.z.clone();
        let neu = |id: i32, alt: &str| {
            let v = get_text(h, id);
            if v.is_empty() {
                alt.to_string()
            } else {
                verschluesseln(&v)
            }
        };
        z.api_key = get_text(h, ID_KEY);
        z.api_secret = neu(ID_SECRET, &self.z.api_secret);
        z.portokasse_benutzer = get_text(h, ID_PK_USER);
        z.portokasse_passwort = neu(ID_PK_PW, &self.z.portokasse_passwort);
        z.dhl_benutzer = get_text(h, ID_DHL_USER);
        z.dhl_passwort = neu(ID_DHL_PW, &self.z.dhl_passwort);
        z.dhl_ekp = get_text(h, ID_EKP).replace(' ', "");
        for (i, (code, ..)) in DHL_PRODUKTE.iter().enumerate() {
            let v = get_text(h, ID_TEILNAHME + i as i32);
            if v.is_empty() {
                z.dhl_teilnahme.remove(*code);
            } else {
                z.dhl_teilnahme.insert(code.to_string(), v);
            }
        }
        z.dhl_sandbox = get_check(h, ID_SANDBOX);
        z.absender = Adresse {
            name: get_text(h, ID_A_NAME),
            firma: get_text(h, ID_A_FIRMA),
            strasse: get_text(h, ID_A_STRASSE),
            hausnr: get_text(h, ID_A_HAUSNR),
            plz: get_text(h, ID_A_PLZ),
            ort: get_text(h, ID_A_ORT),
            land: "DEU".into(),
            email: get_text(h, ID_A_EMAIL),
            telefon: get_text(h, ID_A_TEL),
            zusatz: String::new(),
        };
        z
    }

    fn testen(&self) {
        let h = self.form.hwnd;
        let z = self.lesen();
        set_label(h, ID_INFO, t("Verbindung wird geprüft …", "Checking connection …"));
        bitte_warten(h);
        let mut zeilen = Vec::new();
        if z.internetmarke_bereit() {
            zeilen.push(match crate::internetmarke::anmelden(&z) {
                Ok(s) => tr!(
                    "Portokasse: angemeldet{}.",
                    "Portokasse: signed in{}.",
                    s.guthaben_cent.map(|g| tr!(", Guthaben {}", ", balance {}", crate::internetmarke::euro(g))).unwrap_or_default()
                ),
                Err(e) => tr!("Portokasse: {e:#}", "Portokasse: {e:#}"),
            });
        } else {
            zeilen.push(t("Portokasse: nicht vollständig eingetragen.", "Portokasse: not completely entered.").into());
        }
        if z.dhl_online_bereit() {
            let wo = if z.dhl_sandbox { t(" (Testumgebung)", " (test environment)") } else { "" };
            zeilen.push(match crate::dhl_online::katalog(&z, true) {
                Ok(p) => tr!("DHL Online-Frankierung{wo}: {} Produkte.", "DHL online franking{wo}: {} products.", p.len()),
                Err(e) => tr!("DHL Online-Frankierung{wo}: {e:#}", "DHL online franking{wo}: {e:#}"),
            });
        }
        if z.dhl_bereit() {
            let wo = if z.dhl_sandbox { t(" (Testumgebung)", " (test environment)") } else { "" };
            zeilen.push(match crate::dhl_paket::anmelden(&z) {
                Ok(_) => tr!("DHL{wo}: angemeldet.", "DHL{wo}: signed in."),
                Err(e) => tr!("DHL{wo}: {e:#}", "DHL{wo}: {e:#}"),
            });
        } else {
            zeilen.push(t("DHL: nicht vollständig eingetragen.", "DHL: not completely entered.").into());
        }
        set_label(h, ID_INFO, &zeilen.join("\n"));
    }
}

fn on_command(hwnd: HWND, id: i32, code: u32) {
    match (id, code) {
        (ID_TESTEN, BN_CLICKED) => {
            with(|st| st.testen());
        }
        (form::IDOK, _) => {
            let r = with(|st| {
                let z = st.lesen();
                let ekp = z.dhl_ekp.trim();
                if !ekp.is_empty() && (ekp.len() != 10 || !ekp.chars().all(|c| c.is_ascii_digit())) {
                    return Err(anyhow::anyhow!("{}", t("Die EKP-Nummer hat 10 Ziffern.", "The EKP number has 10 digits.")));
                }
                if z.dhl_teilnahme.values().any(|v| v.chars().count() != 2) {
                    return Err(anyhow::anyhow!("{}", t("Eine Teilnahme hat genau 2 Zeichen (meist 01).", "A participation has exactly 2 characters (usually 01).")));
                }
                z.speichern()
            });
            match r {
                Some(Ok(())) => {
                    GESPEICHERT.with(|g| g.set(true));
                    unsafe { DestroyWindow(hwnd) };
                }
                Some(Err(e)) => fehler(hwnd, &format!("{e:#}")),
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
            if let Some(st) = FENSTER.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.take())) {
                st.form.font_freigeben();
            }
            FERTIG.with(|f| f.set(true));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Zeigt das Fenster modal über `parent`. Gibt zurück, ob gespeichert wurde.
pub fn run(parent: HWND) -> bool {
    FERTIG.with(|f| f.set(false));
    GESPEICHERT.with(|g| g.set(false));
    let f = match Form::neu("EtikettendruckZugangWnd", t("Zugangsdaten & Absender", "Access data & sender"), parent, CLIENT_W, CLIENT_H, Some(wndproc), true) {
        Ok(f) => f,
        Err(e) => {
            fehler(parent, &format!("{e:#}"));
            return false;
        }
    };
    let h = f.hwnd;
    let z = Zugang::laden();
    let gespeichert = t("gespeichert – leer lassen zum Behalten", "saved – leave empty to keep");
    // links: Zugänge
    let (lx, fx, fw) = (16, 150, 230);
    f.header(t("App im DHL-Entwicklerportal (developer.dhl.com)", "App in the DHL developer portal (developer.dhl.com)"), lx, 14, 370);
    f.label("API-Key:", lx, 38, 130);
    f.edit(ID_KEY, fx, 38, fw, false);
    f.label("API-Secret:", lx, 70, 130);
    f.edit(ID_SECRET, fx, 70, fw, true);
    f.header(t("Internetmarke – Portokasse der Post", "Internetmarke – Deutsche Post Portokasse"), lx, 110, 370);
    f.label(t("E-Mail:", "E-mail:"), lx, 134, 130);
    f.edit(ID_PK_USER, fx, 134, fw, false);
    f.label(t("Passwort:", "Password:"), lx, 166, 130);
    f.edit(ID_PK_PW, fx, 166, fw, true);
    f.header(t("DHL-Geschäftskundenkonto", "DHL business customer account"), lx, 206, 370);
    f.label(t("Benutzer:", "User:"), lx, 230, 130);
    f.edit(ID_DHL_USER, fx, 230, fw, false);
    f.label(t("Passwort:", "Password:"), lx, 262, 130);
    f.edit(ID_DHL_PW, fx, 262, fw, true);
    f.label(t("EKP-Nummer:", "EKP number:"), lx, 294, 130);
    f.edit(ID_EKP, fx, 294, 120, false);
    f.header(t("Teilnahme je Produkt (2 Zeichen, meist 01):", "Participation per product (2 characters, usually 01):"), lx, 330, 370);
    let kurz = ["Paket", "Klein", "Intl.", "Europa", "WPI"];
    for (i, k) in kurz.iter().enumerate() {
        let x = lx + i as i32 * 74;
        f.label(k, x, 352, 40);
        f.edit(ID_TEILNAHME + i as i32, x + 42, 352, 28, false);
    }
    f.check(ID_SANDBOX, t("DHL-Testumgebung (Sandbox): keine Kosten, Labels ungültig", "DHL test environment (sandbox): no costs, labels invalid"), lx, 388, 380);
    // rechts: Absender
    let (rx, rfx, rw) = (410, 500, 264);
    f.header(t("Absender", "Sender"), rx, 14, 300);
    for (i, (id, de, en)) in [
        (ID_A_NAME, "Name:", "Name:"),
        (ID_A_FIRMA, "Firma:", "Company:"),
        (ID_A_STRASSE, "Straße:", "Street:"),
        (ID_A_HAUSNR, "Hausnr.:", "House no.:"),
        (ID_A_PLZ, "PLZ:", "Postcode:"),
        (ID_A_ORT, "Ort:", "City:"),
        (ID_A_EMAIL, "E-Mail:", "E-mail:"),
        (ID_A_TEL, "Telefon:", "Phone:"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 38 + i as i32 * 32;
        f.label(t(de, en), rx, y, 86);
        f.edit(id, rfx, y, rw, false);
    }
    f.ctl("STATIC", "", 0, (rx, 310, 364, 100), ID_INFO);
    f.ctl(
        "STATIC",
        t(
            "Passwörter und Secret werden verschlüsselt gespeichert (nur für Ihr Windows-Konto lesbar). Eine Anleitung zum Einrichten steht im README.",
            "Passwords and secret are stored encrypted (readable only by your Windows account). Setup instructions are in the README.",
        ),
        0,
        (lx, 424, 748, 34),
        ID_LABEL,
    );
    f.button(ID_TESTEN, t("Verbindung testen", "Test connection"), (lx, 462, 170, 30), false);
    f.button(form::IDOK, t("Speichern", "Save"), (510, 462, 130, 30), true);
    f.button(form::IDCANCEL, t("Abbrechen", "Cancel"), (648, 462, 116, 30), false);

    set_text(h, ID_KEY, &z.api_key);
    set_text(h, ID_PK_USER, &z.portokasse_benutzer);
    set_text(h, ID_DHL_USER, &z.dhl_benutzer);
    set_text(h, ID_EKP, &z.dhl_ekp);
    for (id, wert) in [(ID_SECRET, &z.api_secret), (ID_PK_PW, &z.portokasse_passwort), (ID_DHL_PW, &z.dhl_passwort)] {
        if !wert.is_empty() {
            cue(h, id, gespeichert);
        }
    }
    for (i, (code, ..)) in DHL_PRODUKTE.iter().enumerate() {
        let id = ID_TEILNAHME + i as i32;
        set_text(h, id, z.dhl_teilnahme.get(*code).map(String::as_str).unwrap_or(""));
        cue(h, id, "01");
    }
    set_check(h, ID_SANDBOX, z.dhl_sandbox);
    let a = &z.absender;
    for (id, v) in [
        (ID_A_NAME, &a.name),
        (ID_A_FIRMA, &a.firma),
        (ID_A_STRASSE, &a.strasse),
        (ID_A_HAUSNR, &a.hausnr),
        (ID_A_PLZ, &a.plz),
        (ID_A_ORT, &a.ort),
        (ID_A_EMAIL, &a.email),
        (ID_A_TEL, &a.telefon),
    ] {
        set_text(h, id, v);
    }
    f.zeigen();
    FENSTER.with(|s| *s.borrow_mut() = Some(Fenster { form: f, z }));
    form::modal(parent, h, || FERTIG.with(|f| f.get()));
    GESPEICHERT.with(|g| g.get())
}
