//! Startfenster, wenn Etikettendruck ohne PDF gestartet wird: PDF öffnen, Internetmarke oder
//! DHL-Paketmarke kaufen, gekaufte Marken erneut drucken, Zugangsdaten.

use crate::config::{Settings, APP_NAME, APP_VERSION};
use crate::form::{self, *};
use crate::i18n::t;
use crate::kauf::{self, Art};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DROPFILES,
};

pub enum Aktion {
    /// Diese PDF im Etikettenfenster öffnen
    Pdf(PathBuf),
    Ende,
}

const ID_PDF: i32 = 701;
const ID_MARKE: i32 = 702;
const ID_PAKET: i32 = 703;
const ID_ERNEUT: i32 = 704;
const ID_ORDNER: i32 = 705;
const ID_ZUGANG: i32 = 706;

thread_local! {
    static FERTIG: Cell<bool> = const { Cell::new(false) };
    static AKTION: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static EINSTELLUNGEN: RefCell<Settings> = RefCell::new(Settings::default());
    static FONT: Cell<usize> = const { Cell::new(0) };
}

fn beenden_mit(hwnd: HWND, pdf: Option<PathBuf>) {
    AKTION.with(|a| *a.borrow_mut() = pdf);
    unsafe { DestroyWindow(hwnd) };
}

fn on_command(hwnd: HWND, id: i32) {
    match id {
        ID_PDF => {
            let s = EINSTELLUNGEN.with(|e| e.borrow().clone());
            if let Some(p) = crate::window::pick_pdf(&s) {
                beenden_mit(hwnd, Some(p));
            }
        }
        ID_MARKE => {
            if let Some(pdf) = kauf::run(hwnd, Art::Internetmarke) {
                beenden_mit(hwnd, Some(pdf));
            }
        }
        ID_PAKET => {
            // Ohne Geschäftskundenzugang die Online-Frankierung vorschlagen
            let z = crate::zugang::Zugang::laden();
            let art = if z.dhl_bereit() && !z.dhl_sandbox { Art::DhlPaket } else { Art::DhlOnline };
            if let Some(pdf) = kauf::run(hwnd, art) {
                beenden_mit(hwnd, Some(pdf));
            }
        }
        ID_ERNEUT => crate::kaeufe::erneut_drucken(hwnd),
        ID_ORDNER => form::ordner_oeffnen(&crate::kaeufe::ordner()),
        ID_ZUGANG => {
            crate::zugang_fenster::run(hwnd);
        }
        form::IDCANCEL => unsafe {
            DestroyWindow(hwnd);
        },
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            if ((wp >> 16) & 0xFFFF) as u32 == BN_CLICKED {
                on_command(hwnd, (wp & 0xFFFF) as i32);
            }
            0
        }
        WM_DROPFILES => {
            let drop = wp as HDROP;
            let len = DragQueryFileW(drop, 0, std::ptr::null_mut(), 0);
            let pfad = (len > 0).then(|| {
                let mut buf = vec![0u16; len as usize + 1];
                DragQueryFileW(drop, 0, buf.as_mut_ptr(), buf.len() as u32);
                PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]))
            });
            DragFinish(drop);
            if let Some(p) = pfad {
                beenden_mit(hwnd, Some(p));
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let font = FONT.with(|f| f.replace(0));
            if font != 0 {
                windows_sys::Win32::Graphics::Gdi::DeleteObject(font as _);
            }
            FERTIG.with(|f| f.set(true));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub fn run(settings: &Settings) -> Aktion {
    FERTIG.with(|f| f.set(false));
    AKTION.with(|a| *a.borrow_mut() = None);
    EINSTELLUNGEN.with(|e| *e.borrow_mut() = settings.clone());
    let f = match Form::neu("EtikettendruckStartWnd", &format!("{APP_NAME} {APP_VERSION}"), std::ptr::null_mut(), 420, 368, Some(wndproc), false) {
        Ok(f) => f,
        Err(e) => {
            crate::ui::message(&format!("{e:#}"), true);
            return Aktion::Ende;
        }
    };
    FONT.with(|c| c.set(f.font as usize));
    let knopf = |id: i32, text: &str, y: i32, standard: bool| f.button(id, text, (16, y, 388, 36), standard);
    knopf(ID_PDF, t("PDF öffnen …", "Open PDF …"), 16, true);
    f.ctl("STATIC", t("oder eine PDF hierher ziehen", "or drag a PDF here"), 0, (16, 56, 388, 20), ID_LABEL);
    knopf(ID_MARKE, t("Internetmarke kaufen …", "Buy Internetmarke …"), 86, false);
    knopf(ID_PAKET, t("DHL-Paketmarke erstellen …", "Create DHL parcel label …"), 128, false);
    knopf(ID_ERNEUT, t("Gekaufte Marken erneut drucken …", "Reprint purchased stamps …"), 182, false);
    knopf(ID_ORDNER, t("Kauf-Ordner öffnen", "Open purchase folder"), 224, false);
    knopf(ID_ZUGANG, t("Zugangsdaten & Absender …", "Access data & sender …"), 278, false);
    f.button(form::IDCANCEL, t("Beenden", "Exit"), (284, 326, 120, 30), false);
    unsafe { DragAcceptFiles(f.hwnd, 1) };
    f.zeigen();
    let h = f.hwnd;
    form::modal(std::ptr::null_mut(), h, || FERTIG.with(|f| f.get()));
    match AKTION.with(|a| a.borrow_mut().take()) {
        Some(p) => Aktion::Pdf(p),
        None => Aktion::Ende,
    }
}
