//! Internetmarken auf Briefumschläge drucken.
//!
//! Ein kleines Fenster über dem Etikettenfenster: Drucker, Umschlagformat, Papierfach, Drehung
//! und Abstände wählen, Vorschau ansehen, drucken. Jede gewählte Marke kommt in Originalgröße
//! auf einen eigenen Umschlag, rechts oben in die Frankierzone der Deutschen Post (74 × 40 mm).
//! Ohne eigene Abstände sitzt die Marke mittig in der Frankierzone.
//!
//! Die Einstellungen werden in `umschlag.json` gemerkt (dieselbe Datei für alle PDF-Ablage-
//! Drucker).

use crate::config;
use crate::i18n::t;
use crate::logic::{self, Image};
use crate::pdf::{self, EnvelopePrinter};
use crate::ui;
use crate::util::wide;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::sync::Once;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontIndirectW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, EndPaint, FillRect, GetStockObject, GetSysColorBrush, InvalidateRect, Rectangle,
    SelectObject, COLOR_BTNFACE, HDC, HFONT, NULL_BRUSH, PAINTSTRUCT, PS_DOT, PS_SOLID, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SystemParametersInfoForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetDlgItem, GetMessageW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW, LoadCursorW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow,
    TranslateMessage, HMENU, IDC_ARROW, MSG, NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS, SW_SHOW, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_ERASEBKGND, WM_PAINT, WM_QUIT, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const CLASS: &str = "PDFAblageUmschlagWnd";

const IDOK: i32 = 1;
const IDCANCEL: i32 = 2;
const IDC_PRINTER: i32 = 301;
const IDC_PAPER: i32 = 302;
const IDC_TRAY: i32 = 303;
const IDC_ROTATION: i32 = 304;
const IDC_RIGHT: i32 = 305;
const IDC_TOP: i32 = 306;
const IDC_INFO: i32 = 307;
const IDC_LABEL: i32 = 0xFFFF;

const BS_DEFPUSHBUTTON: u32 = 0x0001;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const ES_AUTOHSCROLL: u32 = 0x0080;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const EM_SETCUEBANNER: u32 = 0x1501;
const CBN_SELCHANGE: u32 = 1;
const EN_CHANGE: u32 = 0x0300;

/// Umschlag für die Vorschau, solange kein Drucker bereit ist (DL)
const FALLBACK_ENVELOPE_MM: (f64, f64) = (220.0, 110.0);

// Fensteraufbau in logischen Pixeln (96 dpi)
const CLIENT_W: i32 = 620;
const CLIENT_H: i32 = 500;
const LABEL_W: i32 = 170;
const FIELD_X: i32 = 16 + LABEL_W + 8;
const FIELD_W: i32 = 410;
const PREVIEW: (i32, i32, i32, i32) = (16, 250, 588, 196);

/// Gemerkte Einstellungen für Umschläge.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    /// "" = Windows-Standarddrucker
    printer: String,
    /// Umschlagformat, Name wie im Treiber ("" = ein Umschlagformat des Druckers suchen)
    paper: String,
    /// Papierfach, Name wie im Treiber ("" = automatisch)
    tray: String,
    /// Drehung beim Druck (0/90/180/270), None = automatisch
    rotation: Option<u16>,
    /// Abstand der Marke vom rechten und oberen Rand (mm), None = mittig in der Frankierzone
    right_mm: Option<f64>,
    top_mm: Option<f64>,
}

fn load_settings() -> Settings {
    std::fs::read_to_string(config::envelope_file())
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

fn save_settings(s: &Settings) {
    let path = config::envelope_file();
    let result = std::fs::create_dir_all(config::app_dir())
        .map_err(anyhow::Error::from)
        .and_then(|_| serde_json::to_string_pretty(s).map_err(Into::into))
        .and_then(|t| std::fs::write(&path, t).map_err(Into::into));
    if let Err(e) = result {
        log_warn!("Umschlag-Einstellungen nicht gespeichert ({}): {e:#}", path.display());
    }
}

/// Alle installierten Drucker.
fn all_printers() -> Vec<String> {
    crate::spooler::list_printers(None)
}

struct Envelope {
    hwnd: HWND,
    font: HFONT,
    dpi: f64,
    settings: Settings,
    printers: Vec<String>,
    papers: Vec<String>,
    trays: Vec<String>,
    printer: Option<EnvelopePrinter>,
    info: String,
    /// Die Marken in Originalgröße und deren Auflösung (Pixel je mm)
    stamps: Vec<Image>,
    px_per_mm: f64,
    doc_name: String,
}

thread_local! {
    static ENVELOPE: RefCell<Option<Envelope>> = const { RefCell::new(None) };
    /// Fenster geschlossen / erfolgreich gedruckt
    static DONE: Cell<bool> = const { Cell::new(false) };
    static PRINTED: Cell<bool> = const { Cell::new(false) };
}

fn with<R>(f: impl FnOnce(&mut Envelope) -> R) -> Option<R> {
    ENVELOPE.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn sc(dpi: f64, v: i32) -> i32 {
    (v as f64 * dpi).round() as i32
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

fn item(hwnd: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(hwnd, id) }
}

fn send(hwnd: HWND, id: i32, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { SendMessageW(item(hwnd, id), msg, wp, lp) }
}

fn set_text(hwnd: HWND, id: i32, s: &str) {
    unsafe { SetWindowTextW(item(hwnd, id), wide(s).as_ptr()) };
}

fn get_text(hwnd: HWND, id: i32) -> String {
    unsafe {
        let h = item(hwnd, id);
        let len = GetWindowTextLengthW(h).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

fn fill_combo(hwnd: HWND, id: i32, items: &[&str], sel: Option<usize>) {
    send(hwnd, id, CB_RESETCONTENT, 0, 0);
    for s in items {
        let w = wide(*s);
        send(hwnd, id, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    send(hwnd, id, CB_SETCURSEL, sel.unwrap_or(usize::MAX), 0);
}

fn combo_index(hwnd: HWND, id: i32) -> Option<usize> {
    usize::try_from(send(hwnd, id, CB_GETCURSEL, 0, 0)).ok()
}

/// Abstand aus einem Eingabefeld: leer = automatisch; Komma oder Punkt als Dezimalzeichen.
fn parse_mm(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 200.0))
}

fn format_mm(v: f64) -> String {
    let s = format!("{v:.1}");
    s.trim_end_matches(".0").replace('.', t(",", "."))
}

impl Envelope {
    fn rect(&self, r: (i32, i32, i32, i32)) -> RECT {
        let d = self.dpi;
        RECT { left: sc(d, r.0), top: sc(d, r.1), right: sc(d, r.0 + r.2), bottom: sc(d, r.1 + r.3) }
    }

    fn printer_name(&self) -> String {
        if self.settings.printer.is_empty() {
            crate::spooler::default_printer().unwrap_or_default()
        } else {
            self.settings.printer.clone()
        }
    }

    fn fill_printers(&mut self) {
        let mut printers = all_printers();
        let name = self.printer_name();
        if !name.is_empty() && !printers.contains(&name) {
            printers.push(name.clone());
        }
        let sel = printers.iter().position(|p| *p == name);
        let items: Vec<&str> = printers.iter().map(String::as_str).collect();
        fill_combo(self.hwnd, IDC_PRINTER, &items, sel);
        self.printers = printers;
    }

    /// Formate und Fächer des Druckers eintragen; ohne gemerktes Format ein Umschlagformat wählen.
    fn fill_printer_lists(&mut self) {
        let name = self.printer_name();
        let papers = crate::spooler::papers(&name);
        if self.settings.paper.is_empty() || !papers.iter().any(|(_, n)| *n == self.settings.paper) {
            self.settings.paper = logic::default_envelope_paper(&papers).unwrap_or_default();
        }
        let mut names: Vec<String> = papers.into_iter().map(|(_, n)| n).collect();
        if names.is_empty() {
            names.push(String::new());
        }
        let items: Vec<&str> = names.iter().map(|n| if n.is_empty() { t("Standardformat", "Default size") } else { n.as_str() }).collect();
        let sel = names.iter().position(|n| *n == self.settings.paper).or(Some(0));
        fill_combo(self.hwnd, IDC_PAPER, &items, sel);
        if let Some(i) = sel {
            self.settings.paper = names[i].clone();
        }
        self.papers = names;

        let trays: Vec<String> = crate::spooler::bins(&name).into_iter().map(|(_, n)| n).collect();
        if !trays.contains(&self.settings.tray) {
            self.settings.tray.clear();
        }
        let mut items = vec![t("Automatisch", "Automatic")];
        items.extend(trays.iter().map(String::as_str));
        let sel = trays.iter().position(|n| *n == self.settings.tray).map_or(0, |i| i + 1);
        fill_combo(self.hwnd, IDC_TRAY, &items, Some(sel));
        self.trays = trays;
    }

    fn open_printer(&mut self) {
        let name = self.printer_name();
        self.printer = None;
        if name.is_empty() {
            self.info = t("Bitte einen Drucker wählen.", "Please choose a printer.").into();
        } else {
            match EnvelopePrinter::open(&name, &self.settings.paper, &self.settings.tray) {
                Ok(p) => self.printer = Some(p),
                Err(e) => {
                    log_warn!("Umschlagdrucker {name} nicht bereit: {e:#}");
                    self.info = tr!("Drucker nicht bereit: {e:#}", "Printer not ready: {e:#}");
                }
            }
        }
        self.update();
    }

    /// Umschlaggröße (mm, Querformat: lange Seite waagerecht).
    fn envelope_mm(&self) -> (f64, f64) {
        let (w, h) = self.printer.as_ref().map_or(FALLBACK_ENVELOPE_MM, |p| p.page_mm());
        (w.max(h), w.min(h))
    }

    fn stamp_mm(&self, img: &Image) -> (f64, f64) {
        (img.w as f64 / self.px_per_mm, img.h as f64 / self.px_per_mm)
    }

    /// Abstand von rechts und oben für eine Marke (gemerkt oder mittig in der Frankierzone).
    fn offset(&self, img: &Image) -> (f64, f64) {
        let (sw, sh) = self.stamp_mm(img);
        let (ar, at) = logic::stamp_offset_auto(sw, sh);
        (self.settings.right_mm.unwrap_or(ar), self.settings.top_mm.unwrap_or(at))
    }

    /// Drehung beim Druck: gewählt, sonst 0° bei querliegender Druckseite und 90° bei hochkant.
    fn rotation(&self) -> u16 {
        self.settings.rotation.unwrap_or_else(|| match &self.printer {
            Some(p) if p.phys_w < p.phys_h => 90,
            _ => 0,
        })
    }

    /// Hinweistext unter den Einstellungen.
    fn update(&mut self) {
        if self.printer.is_some() {
            let (ew, eh) = self.envelope_mm();
            let first = self.stamps.first().cloned().unwrap_or_default();
            let (sw, sh) = self.stamp_mm(&first);
            let (r, top) = self.offset(&first);
            let zone = if logic::stamp_in_zone(sw, sh, r, top) {
                t("liegt in der Frankierzone (74 × 40 mm).", "lies within the franking zone (74 × 40 mm).")
            } else {
                t("ragt aus der Frankierzone (74 × 40 mm) heraus!", "extends beyond the franking zone (74 × 40 mm)!")
            };
            let mm = |v: f64| format!("{v:.0}");
            self.info = tr!(
                "Umschlag {} × {} mm. Marke {} × {} mm, {} mm von rechts, {} mm von oben – {zone}\n{} Umschlag/Umschläge, je Marke einer. Umschlag mit der Vorderseite so einlegen, wie Ihr Drucker es für Umschläge vorsieht.",
                "Envelope {} × {} mm. Stamp {} × {} mm, {} mm from the right, {} mm from the top – {zone}\n{} envelope(s), one per stamp. Insert the envelope front side as your printer expects for envelopes.",
                mm(ew),
                mm(eh),
                mm(sw),
                mm(sh),
                format_mm(r),
                format_mm(top),
                self.stamps.len()
            );
        }
        set_text(self.hwnd, IDC_INFO, &self.info);
        unsafe { InvalidateRect(self.hwnd, null(), 0) };
    }

    unsafe fn paint(&self, hdc: HDC) {
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(self.hwnd, &mut client);
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, client.right, client.bottom);
        let old_bmp = SelectObject(mem, bmp as _);
        FillRect(mem, &client, GetSysColorBrush(COLOR_BTNFACE));

        let pv = self.rect(PREVIEW);
        let gray = CreateSolidBrush(rgb(150, 150, 150));
        FillRect(mem, &pv, gray);
        DeleteObject(gray as _);

        // Umschlag maßstäblich, Frankierzone gestrichelt, Marke an ihrer Stelle
        let (ew, eh) = self.envelope_mm();
        let pad = sc(self.dpi, 10);
        let (x, y, w, h) = logic::fit_in(
            pv.right - pv.left - 2 * pad,
            pv.bottom - pv.top - 2 * pad,
            (ew * 10.0) as usize,
            (eh * 10.0) as usize,
        );
        let env = RECT { left: pv.left + pad + x, top: pv.top + pad + y, right: pv.left + pad + x + w, bottom: pv.top + pad + y + h };
        let white = CreateSolidBrush(rgb(255, 255, 255));
        FillRect(mem, &env, white);
        DeleteObject(white as _);
        let k = w as f64 / ew;
        let px = |mm: f64| (mm * k).round() as i32;

        let thin = CreatePen(PS_SOLID, 1, rgb(90, 90, 90));
        let zone_pen = CreatePen(PS_DOT, 1, rgb(0, 120, 200));
        let old_pen = SelectObject(mem, zone_pen as _);
        let old_brush = SelectObject(mem, GetStockObject(NULL_BRUSH));
        let (zw, zh) = logic::FRANKING_ZONE_MM;
        Rectangle(mem, env.right - px(zw), env.top, env.right, env.top + px(zh));
        if let Some(img) = self.stamps.first() {
            let (sw, sh) = self.stamp_mm(img);
            let (r, top) = self.offset(img);
            let sx = env.right - px(r) - px(sw);
            pdf::draw_image(mem, img, sx, env.top + px(top), px(sw), px(sh));
        }
        SelectObject(mem, thin as _);
        Rectangle(mem, env.left - 1, env.top - 1, env.right + 1, env.bottom + 1);

        BitBlt(hdc, 0, 0, client.right, client.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_pen);
        SelectObject(mem, old_brush);
        SelectObject(mem, old_bmp);
        DeleteObject(thin as _);
        DeleteObject(zone_pen as _);
        DeleteObject(bmp as _);
        DeleteDC(mem);
    }

    fn print(&mut self) -> Result<usize> {
        // Vor dem Druck neu öffnen: Drucker könnte inzwischen bereit sein
        self.open_printer();
        let Some(p) = &self.printer else { bail!("{}", self.info) };
        let (ew, eh) = self.envelope_mm();
        let rot = self.rotation();
        let mut items = Vec::new();
        for img in &self.stamps {
            let (sw, sh) = self.stamp_mm(img);
            let (r, top) = self.offset(img);
            let (x, y, w, h) = logic::envelope_rect(ew, eh, sw, sh, r, top, rot);
            items.push((img.clone().rotate(rot), p.to_device(x, y, w, h)));
        }
        p.print(&items, &tr!("{} (Umschlag)", "{} (envelope)", self.doc_name))?;
        log_info!(
            "{} Internetmarke(n) auf Umschlag gedruckt: {} -> {}, Format „{}“, Fach „{}“, Drehung {rot}°",
            items.len(),
            self.doc_name,
            self.printer_name(),
            self.settings.paper,
            self.settings.tray
        );
        Ok(items.len())
    }
}

fn on_command(hwnd: HWND, id: i32, code: u32) {
    match (id, code) {
        (IDC_PRINTER, CBN_SELCHANGE) => {
            with(|st| {
                let Some(name) = combo_index(hwnd, IDC_PRINTER).and_then(|i| st.printers.get(i)).cloned() else { return };
                if name == st.printer_name() {
                    return;
                }
                st.settings.printer = name;
                st.settings.paper.clear();
                st.settings.tray.clear();
                st.fill_printer_lists();
                st.open_printer();
            });
        }
        (IDC_PAPER, CBN_SELCHANGE) => {
            with(|st| {
                if let Some(p) = combo_index(hwnd, IDC_PAPER).and_then(|i| st.papers.get(i)).cloned() {
                    st.settings.paper = p;
                    st.open_printer();
                }
            });
        }
        (IDC_TRAY, CBN_SELCHANGE) => {
            with(|st| {
                st.settings.tray = match combo_index(hwnd, IDC_TRAY) {
                    Some(i) if i > 0 => st.trays.get(i - 1).cloned().unwrap_or_default(),
                    _ => String::new(),
                };
                st.open_printer();
            });
        }
        (IDC_ROTATION, CBN_SELCHANGE) => {
            with(|st| {
                st.settings.rotation = match combo_index(hwnd, IDC_ROTATION) {
                    Some(i) if i > 0 => Some((i as u16 - 1) * 90),
                    _ => None,
                };
                st.update();
            });
        }
        (IDC_RIGHT, EN_CHANGE) | (IDC_TOP, EN_CHANGE) => {
            let v = parse_mm(&get_text(hwnd, id));
            with(|st| {
                if id == IDC_RIGHT {
                    st.settings.right_mm = v;
                } else {
                    st.settings.top_mm = v;
                }
                st.update();
            });
        }
        (IDOK, _) => {
            let result = with(|st| {
                let r = st.print();
                if r.is_ok() {
                    save_settings(&st.settings);
                }
                r
            });
            match result {
                Some(Ok(_)) => unsafe {
                    PRINTED.with(|p| p.set(true));
                    DestroyWindow(hwnd);
                },
                Some(Err(e)) => ui::message(&tr!("Es wurde nichts gedruckt:\n{e:#}", "Nothing was printed:\n{e:#}"), true),
                None => {}
            }
        }
        (IDCANCEL, _) => unsafe {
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
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with(|st| st.paint(hdc));
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let st = ENVELOPE.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.take()));
            if let Some(st) = st {
                // Auch ohne Druck merken, was eingestellt wurde
                save_settings(&st.settings);
                DeleteObject(st.font as _);
            }
            DONE.with(|d| d.set(true));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Zeigt das Umschlag-Fenster über `parent` (modal) und gibt zurück, ob gedruckt wurde.
///
/// `stamps`: die gewählten Internetmarken in Originalgröße mit `px_per_mm` Pixeln je mm.
pub fn run(parent: HWND, stamps: Vec<Image>, px_per_mm: f64, doc_name: &str) -> bool {
    if stamps.is_empty() {
        return false;
    }
    DONE.with(|d| d.set(false));
    PRINTED.with(|p| p.set(false));
    let hwnd = match open_window(parent, stamps, px_per_mm, doc_name) {
        Ok(h) => h,
        Err(e) => {
            ui::message(&format!("{e:#}"), true);
            return false;
        }
    };
    unsafe {
        EnableWindow(parent, 0);
        let mut msg: MSG = std::mem::zeroed();
        while !DONE.with(|d| d.get()) {
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                // Programmende angefordert: an die äußere Schleife weitergeben
                if msg.message == WM_QUIT {
                    PostQuitMessage(msg.wParam as i32);
                }
                break;
            }
            if IsDialogMessageW(hwnd, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        EnableWindow(parent, 1);
        SetForegroundWindow(parent);
    }
    PRINTED.with(|p| p.get())
}

fn open_window(parent: HWND, stamps: Vec<Image>, px_per_mm: f64, doc_name: &str) -> Result<HWND> {
    let settings = load_settings();
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class = wide(CLASS);
        static REGISTER: Once = Once::new();
        REGISTER.call_once(|| {
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(wndproc);
            wc.hInstance = hinst;
            wc.lpszClassName = class.as_ptr();
            wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            wc.hbrBackground = 16usize as _; // COLOR_BTNFACE + 1
            RegisterClassW(&wc);
        });

        let dpi_raw = GetDpiForSystem().max(96);
        let d = dpi_raw as f64 / 96.0;
        let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
        ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, ncm.cbSize, &mut ncm as *mut _ as *mut _, 0, dpi_raw);
        let font = CreateFontIndirectW(&ncm.lfMessageFont);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        let mut rect = RECT { left: 0, top: 0, right: sc(d, CLIENT_W), bottom: sc(d, CLIENT_H) };
        AdjustWindowRectEx(&mut rect, style, 0, WS_EX_DLGMODALFRAME);
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        // Mittig über dem Etikettenfenster
        let mut pr: RECT = std::mem::zeroed();
        GetWindowRect(parent, &mut pr);
        let x = (pr.left + (pr.right - pr.left - w) / 2).max(0);
        let y = (pr.top + (pr.bottom - pr.top - h) / 2).max(0);
        let title = wide(t("Internetmarken auf Briefumschlag drucken", "Print stamps on envelopes"));
        let hwnd = CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            class.as_ptr(),
            title.as_ptr(),
            style,
            x,
            y,
            w,
            h,
            parent,
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            DeleteObject(font as _);
            bail!("{}", t("Das Fenster konnte nicht erstellt werden.", "The window could not be created."));
        }

        let ctl = |class: &str, text: &str, style: u32, r: (i32, i32, i32, i32), id: i32| {
            let c = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                sc(d, r.0),
                sc(d, r.1),
                sc(d, r.2),
                sc(d, r.3),
                hwnd,
                id as usize as HMENU,
                hinst,
                null(),
            );
            SendMessageW(c, WM_SETFONT, font as WPARAM, 1);
            c
        };
        let combo = WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST;
        let row = |i: i32| 16 + i * 32;
        let label = |i: i32, text: &str| ctl("STATIC", text, 0, (16, row(i) + 4, LABEL_W, 20), IDC_LABEL);
        label(0, t("Drucker:", "Printer:"));
        ctl("COMBOBOX", "", combo, (FIELD_X, row(0), FIELD_W, 300), IDC_PRINTER);
        label(1, t("Umschlagformat:", "Envelope size:"));
        ctl("COMBOBOX", "", combo, (FIELD_X, row(1), FIELD_W, 300), IDC_PAPER);
        label(2, t("Papierfach:", "Paper tray:"));
        ctl("COMBOBOX", "", combo, (FIELD_X, row(2), FIELD_W, 300), IDC_TRAY);
        label(3, t("Drehung beim Druck:", "Rotation when printing:"));
        ctl("COMBOBOX", "", combo, (FIELD_X, row(3), 150, 200), IDC_ROTATION);
        label(4, t("Abstand von rechts (mm):", "Distance from right (mm):"));
        ctl("EDIT", "", WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, (FIELD_X, row(4), 90, 24), IDC_RIGHT);
        label(5, t("Abstand von oben (mm):", "Distance from top (mm):"));
        ctl("EDIT", "", WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, (FIELD_X, row(5), 90, 24), IDC_TOP);
        ctl(
            "STATIC",
            t("leer = mittig in der Frankierzone", "empty = centred in the franking zone"),
            0,
            (FIELD_X + 100, row(4) + 4, FIELD_W - 100, 20),
            IDC_LABEL,
        );
        ctl("STATIC", "", 0, (16, 204, 588, 44), IDC_INFO);
        ctl("BUTTON", t("Drucken", "Print"), WS_TABSTOP | BS_DEFPUSHBUTTON, (356, 456, 120, 32), IDOK);
        ctl("BUTTON", t("Abbrechen", "Cancel"), WS_TABSTOP, (484, 456, 120, 32), IDCANCEL);

        let rotations = [t("Automatisch", "Automatic"), "0°", "90°", "180°", "270°"];
        let rot_sel = settings.rotation.map_or(0, |r| 1 + (r as usize / 90) % 4);
        fill_combo(hwnd, IDC_ROTATION, &rotations, Some(rot_sel));
        let cue = wide(t("automatisch", "automatic"));
        for (id, v) in [(IDC_RIGHT, settings.right_mm), (IDC_TOP, settings.top_mm)] {
            SendMessageW(item(hwnd, id), EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
            if let Some(v) = v {
                set_text(hwnd, id, &format_mm(v));
            }
        }

        let mut st = Envelope {
            hwnd,
            font,
            dpi: d,
            settings,
            printers: Vec::new(),
            papers: Vec::new(),
            trays: Vec::new(),
            printer: None,
            info: String::new(),
            stamps,
            px_per_mm,
            doc_name: doc_name.to_string(),
        };
        st.fill_printers();
        st.fill_printer_lists();
        st.open_printer();
        ENVELOPE.with(|s| *s.borrow_mut() = Some(st));
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(item(hwnd, IDOK));
        Ok(hwnd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abstand_lesen() {
        assert_eq!(parse_mm(""), None);
        assert_eq!(parse_mm("  "), None);
        assert_eq!(parse_mm("7,5"), Some(7.5));
        assert_eq!(parse_mm("12"), Some(12.0));
        assert_eq!(parse_mm("-3"), Some(0.0));
        assert_eq!(parse_mm("abc"), None);
    }

    #[test]
    fn einstellungen_lesen() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
        let s: Settings = serde_json::from_str(r#"{"printer":"HP","paper":"Umschlag DL","rotation":180,"right_mm":8.5}"#).unwrap();
        assert_eq!(s.rotation, Some(180));
        assert_eq!(s.right_mm, Some(8.5));
        assert_eq!(s.top_mm, None);
    }
}
