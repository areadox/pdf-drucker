//! Das Fenster: auf einer PDF-Seite den Etikettbereich wählen und nur diesen auf einen
//! Etikettendrucker drucken (z. B. DHL-Etikett auf DYMO 2166659, 102 × 210 mm).
//!
//! Internetmarken der Deutschen Post werden erkannt: Jede Marke auf der Seite kommt in
//! Originalgröße auf ein eigenes Etikett – oder auf einen Briefumschlag (siehe `envelope`).
//!
//! Etikettendrucker und Format werden im Fenster gewählt und für den nächsten Start gemerkt.
//! Der gewählte Bereich wird je Etikettendrucker gemerkt, weil Versandlabels eines Anbieters
//! immer gleich aufgebaut sind.
//!
//! Die PDF wird beim Öffnen einmal in den Speicher gelesen: Danach darf sie verschoben oder
//! gelöscht werden.

use crate::config::{self, Settings, APP_NAME};
use crate::i18n::t;
use crate::logic::{self, Image};
use crate::pdf::{self, LabelPrinter, PdfPrinter};
use crate::ui;
use crate::util::wide;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Once;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontIndirectW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, EndPaint, FillRect, GetStockObject, GetSysColorBrush, InvalidateRect, PtInRect,
    Rectangle, ScreenToClient, SelectObject, COLOR_BTNFACE, HDC, HFONT, NULL_BRUSH, PAINTSTRUCT, PS_DOT, PS_SOLID,
    SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SystemParametersInfoForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, ReleaseCapture, SetCapture, SetFocus};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetCursorPos, GetDlgItem, GetMessageW, GetSystemMetrics, IsDialogMessageW, LoadCursorW, LoadImageW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetCursor, SetForegroundWindow, SetWindowTextW, ShowWindow,
    TranslateMessage, HMENU, HTCLIENT, IDC_ARROW, IDC_CROSS, IDC_HAND, IMAGE_ICON, LR_DEFAULTCOLOR, MSG,
    NONCLIENTMETRICSW, SM_CXSCREEN, SM_CYSCREEN, SPI_GETNONCLIENTMETRICS, SW_HIDE, SW_SHOW, WM_CLOSE, WM_COMMAND,
    WM_DESTROY, WM_DROPFILES, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR,
    WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const CLASS: &str = "EtikettendruckWnd";

// Steuerelemente
const IDOK: i32 = 1; // Drucken
const IDCANCEL: i32 = 2; // Schließen
const IDC_PREV: i32 = 201;
const IDC_NEXT: i32 = 202;
const IDC_PAGE: i32 = 203;
const IDC_ROTATION: i32 = 204;
const IDC_SHARPEN: i32 = 205;
const IDC_STATUS: i32 = 206;
const IDC_INFO: i32 = 207;
const IDC_HINT: i32 = 208;
const IDC_MODE: i32 = 209;
const IDC_PRINTER: i32 = 210;
const IDC_PAPER: i32 = 211;
const IDC_OPEN: i32 = 212;
const IDC_ENVELOPE: i32 = 213;
const IDC_LABEL: i32 = 0xFFFF;

const BS_DEFPUSHBUTTON: u32 = 0x0001;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const BN_CLICKED: u32 = 0;
const CBN_SELCHANGE: u32 = 1;

/// Auswahl der Drehung: Index 0 = automatisch, dann 0°, 90°, 180°, 270°
const ROTATIONS: [&str; 5] = ["Automatisch", "0°", "90°", "180°", "270°"];
/// Schwelle für „Schwarz/Weiß schärfen“
const THRESHOLD: u32 = 170;
/// Höchste Auflösung beim Etikettendruck (Pixel je Punkt, 600 dpi)
const MAX_PRINT_SCALE: f64 = 600.0 / 72.0;
/// Auflösung für die Markenerkennung (Pixel je mm)
const DETECT_PX_PER_MM: f64 = 4.0;
/// Höchstens so viele Seiten nach Internetmarken durchsuchen
const DETECT_MAX_PAGES: usize = 20;
/// Auflösung der Internetmarken für den Umschlagdruck (Punkte je Zoll)
const ENVELOPE_DPI: f64 = 300.0;
/// Etikettgröße für die Vorschau, solange kein Drucker bereit ist (102 × 210 mm bei 254 dpi)
const FALLBACK_LABEL: (i32, i32, i32) = (1019, 2099, 254);

// Fensteraufbau in logischen Pixeln (96 dpi)
const CLIENT_W: i32 = 1100;
const CLIENT_H: i32 = 780;
const VIEW: (i32, i32, i32, i32) = (12, 44, 764, 724); // x, y, Breite, Höhe
const PANEL_X: i32 = 788;
const PANEL_W: i32 = 300;
const PREVIEW: (i32, i32, i32, i32) = (PANEL_X, 36, PANEL_W, 360);

/// Je Etikettendrucker gemerkte Auswahl.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    /// Etikettbereich als Anteile der Seite (x0, y0, x1, y1)
    area: Option<[f64; 4]>,
    /// Drehung für den gewählten Bereich, None = automatisch
    rotation: Option<u16>,
    /// Drehung für Internetmarken (eigene Einstellung, weil die Formate verschieden sind)
    stamp_rotation: Option<u16>,
    sharpen: bool,
}

impl Default for Memory {
    fn default() -> Self {
        Self { area: None, rotation: None, stamp_rotation: None, sharpen: true }
    }
}

fn load_memory(key: &str) -> Memory {
    std::fs::read_to_string(config::areas_file())
        .ok()
        .and_then(|t| serde_json::from_str::<HashMap<String, Memory>>(&t).ok())
        .and_then(|mut m| m.remove(key))
        .unwrap_or_default()
}

fn save_memory(key: &str, mem: &Memory) {
    if key.is_empty() {
        return;
    }
    let path = config::areas_file();
    let mut all: HashMap<String, Memory> =
        std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    all.insert(key.to_string(), mem.clone());
    let result = std::fs::create_dir_all(config::app_dir())
        .map_err(anyhow::Error::from)
        .and_then(|_| serde_json::to_string_pretty(&all).map_err(Into::into))
        .and_then(|t| std::fs::write(&path, t).map_err(Into::into));
    if let Err(e) = result {
        log_warn!("Etikettbereich nicht gespeichert ({}): {e:#}", path.display());
    }
}

fn rotation_index(r: Option<u16>) -> usize {
    match r {
        None => 0,
        Some(d) => 1 + (d as usize / 90) % 4,
    }
}

/// Eine erkannte Internetmarke.
#[derive(Clone, Debug, PartialEq)]
struct Stamp {
    page: usize,
    /// Anteile der Seite (x0, y0, x1, y1)
    area: [f64; 4],
    /// Wird gedruckt
    on: bool,
}

/// Sucht auf den ersten Seiten nach Internetmarken.
fn detect_all(pdf: &PdfPrinter, data: &[u8]) -> Vec<Stamp> {
    let scale = (DETECT_PX_PER_MM * 25.4 / 72.0) as f32;
    let pages = match pdf.scan_pages(data, DETECT_MAX_PAGES, scale) {
        Ok(p) => p,
        Err(e) => {
            log_warn!("Internetmarken-Erkennung übersprungen: {e:#}");
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for (page, img, text) in pages {
        let post = logic::is_internetmarke_text(&text);
        for area in logic::detect_stamps(&img, DETECT_PX_PER_MM, post) {
            out.push(Stamp { page, area, on: true });
        }
    }
    out
}

/// Ordner für den Öffnen-Dialog: zuletzt benutzter, sonst Downloads.
fn start_folder(settings: &Settings) -> Option<PathBuf> {
    let last = PathBuf::from(&settings.folder);
    if !settings.folder.is_empty() && last.is_dir() {
        return Some(last);
    }
    std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Downloads")).filter(|p| p.is_dir())
}

/// PDF über den Öffnen-Dialog wählen (`None` = abgebrochen).
pub fn pick_pdf(settings: &Settings) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(t("PDF mit Versandetikett oder Internetmarken öffnen", "Open PDF with shipping label or stamps"))
        .add_filter("PDF", &["pdf", "PDF"]);
    if let Some(dir) = start_folder(settings) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_file()
}

struct Label {
    hwnd: HWND,
    font: HFONT,
    /// Faktor für die Bildschirmauflösung (1.0 = 96 dpi)
    dpi: f64,
    settings: Settings,
    /// Einträge der Auswahllisten Drucker und Format (Format: ohne „Automatisch“ an Stelle 0)
    printers: Vec<String>,
    papers: Vec<String>,
    path: PathBuf,
    /// Die PDF im Speicher
    data: Vec<u8>,
    doc_name: String,
    pdf: PdfPrinter,
    /// Etikettendrucker – für Paketscheine (Bereich wählen) und Internetmarken dasselbe Format,
    /// denn im Drucker steckt nur eine Rolle. Internetmarken kommen in Originalgröße darauf;
    /// die Etikettengröße dient nur zum Mittig-Setzen und, falls nötig, Verkleinern.
    /// `None`: kein Drucker gewählt oder nicht erreichbar.
    printer: Option<LabelPrinter>,
    printer_info: String,
    page: usize,
    pages: usize,
    /// Aktuelle Seite in Bildschirmgröße und deren Pixel je Punkt
    view_img: Image,
    view_scale: f64,
    /// Wo die Seite im Fenster steht
    page_rect: RECT,
    preview_img: Image,
    mem: Memory,
    /// Erkannte Internetmarken und ob sie gerade benutzt werden (statt Bereich wählen)
    stamps: Vec<Stamp>,
    stamp_mode: bool,
    /// Startpunkt beim Ziehen (Anteile der Seite) und Auswahl vor dem Ziehen
    drag: Option<((f64, f64), Option<[f64; 4]>)>,
}

thread_local! {
    static LABEL: RefCell<Option<Label>> = const { RefCell::new(None) };
}

/// Führt `f` mit dem Fensterzustand aus (nicht, wenn er gerade anderweitig benutzt wird).
fn with<R>(f: impl FnOnce(&mut Label) -> R) -> Option<R> {
    LABEL.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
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

/// Auswahlliste neu füllen und Eintrag `sel` wählen (`None` = keiner).
fn fill_combo(hwnd: HWND, id: i32, items: &[&str], sel: Option<usize>) {
    send(hwnd, id, CB_RESETCONTENT, 0, 0);
    for s in items {
        let w = wide(*s);
        send(hwnd, id, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    send(hwnd, id, CB_SETCURSEL, sel.unwrap_or(usize::MAX), 0);
}

impl Label {
    fn rect(&self, r: (i32, i32, i32, i32)) -> RECT {
        let d = self.dpi;
        RECT { left: sc(d, r.0), top: sc(d, r.1), right: sc(d, r.0 + r.2), bottom: sc(d, r.1 + r.3) }
    }

    /// Bedruckbare Fläche (Gerätepixel) und Auflösung des Etiketts: (Breite, Höhe, dpi x, dpi y).
    fn label_dims(&self) -> (i32, i32, i32, i32) {
        match &self.printer {
            Some(p) => (p.width, p.height, p.dpi_x, p.dpi_y),
            None => (FALLBACK_LABEL.0, FALLBACK_LABEL.1, FALLBACK_LABEL.2, FALLBACK_LABEL.2),
        }
    }

    /// Liste der Drucker füllen; der eingestellte Drucker bleibt drin, auch wenn er gerade fehlt.
    fn fill_printers(&mut self) {
        let mut printers = crate::spooler::list_printers();
        if !self.settings.printer.is_empty() && !printers.contains(&self.settings.printer) {
            printers.push(self.settings.printer.clone());
        }
        let sel = printers.iter().position(|p| *p == self.settings.printer);
        let items: Vec<&str> = printers.iter().map(String::as_str).collect();
        fill_combo(self.hwnd, IDC_PRINTER, &items, sel);
        self.printers = printers;
    }

    /// Formate des eingestellten Druckers eintragen und das eingestellte wählen.
    fn fill_papers(&mut self) {
        let mut papers: Vec<String> = if self.settings.printer.is_empty() {
            Vec::new()
        } else {
            crate::spooler::papers(&self.settings.printer).into_iter().map(|(_, n)| n).collect()
        };
        let wanted = self.settings.paper.clone();
        if !wanted.is_empty() && !papers.contains(&wanted) {
            papers.push(wanted.clone());
        }
        let mut items = vec![t("Automatisch (eingelegte Rolle)", "Automatic (loaded roll)")];
        items.extend(papers.iter().map(String::as_str));
        let sel = papers.iter().position(|p| *p == wanted).map_or(0, |i| i + 1);
        fill_combo(self.hwnd, IDC_PAPER, &items, Some(sel));
        self.papers = papers;
    }

    /// Etikettendrucker mit dem eingestellten Format öffnen (Größe und Auflösung abfragen).
    /// Bei „Automatisch“ wird dabei die eingelegte Rolle abgefragt.
    fn open_printer(&mut self) {
        let name = self.settings.printer.clone();
        if name.is_empty() {
            self.printer = None;
            self.printer_info = t("Bitte einen Etikettendrucker wählen.", "Please choose a label printer.").into();
        } else {
            let paper = paper_for(&name, &self.settings.paper);
            match LabelPrinter::open(&name, &paper) {
                Ok(p) => {
                    let mm = |px: i32, dpi: i32| (px as f64 * 25.4 / dpi as f64).round();
                    let format = if paper.is_empty() { t("Standardformat", "Default size").to_string() } else { paper };
                    self.printer_info = tr!(
                        "Format: {format}\nbedruckbar {} × {} mm",
                        "Size: {format}\nprintable {} × {} mm",
                        mm(p.width, p.dpi_x),
                        mm(p.height, p.dpi_y)
                    );
                    self.printer = Some(p);
                }
                Err(e) => {
                    log_warn!("Etikettendrucker {name} nicht bereit: {e:#}");
                    self.printer = None;
                    self.printer_info = tr!("Drucker nicht bereit:\n{e:#}", "Printer not ready:\n{e:#}");
                }
            }
        }
        set_text(self.hwnd, IDC_INFO, &self.printer_info);
        self.update_preview();
    }

    /// Anderer Etikettendrucker gewählt: dessen Formate laden („Automatisch“ vorwählen), dessen
    /// gemerkten Bereich laden und ihn öffnen.
    fn printer_changed(&mut self) {
        let sel = send(self.hwnd, IDC_PRINTER, CB_GETCURSEL, 0, 0);
        let Some(name) = usize::try_from(sel).ok().and_then(|i| self.printers.get(i)).cloned() else { return };
        if name == self.settings.printer {
            return;
        }
        save_memory(&self.settings.printer, &self.mem);
        self.settings.printer = name;
        self.settings.paper.clear();
        config::save(&self.settings);
        self.mem = load_memory(&self.settings.printer);
        send(self.hwnd, IDC_SHARPEN, BM_SETCHECK, self.mem.sharpen as usize, 0);
        self.fill_papers();
        self.open_printer();
        self.update_mode();
    }

    fn paper_changed(&mut self) {
        let sel = send(self.hwnd, IDC_PAPER, CB_GETCURSEL, 0, 0);
        self.settings.paper = if sel <= 0 { String::new() } else { self.papers.get(sel as usize - 1).cloned().unwrap_or_default() };
        config::save(&self.settings);
        self.open_printer();
    }

    /// PDF einlesen, Internetmarken suchen und die erste Seite (bzw. die mit Marken) zeigen.
    fn open_pdf(&mut self, path: &Path) -> Result<()> {
        let data = pdf::read_pdf(path)?;
        let ((_, _), pages) = self.pdf.page_size(&data, 0)?;
        let stamps = detect_all(&self.pdf, &data);
        if !stamps.is_empty() {
            log_info!("{} Internetmarke(n) erkannt in {}", stamps.len(), path.display());
        }
        self.page = stamps.first().map_or(0, |s| s.page);
        self.pages = pages;
        self.stamp_mode = !stamps.is_empty();
        self.stamps = stamps;
        self.data = data;
        self.path = path.to_path_buf();
        self.doc_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(dir) = path.parent() {
            self.settings.folder = dir.to_string_lossy().into_owned();
            config::save(&self.settings);
        }
        unsafe {
            SetWindowTextW(self.hwnd, wide(&format!("{APP_NAME} – {}", self.doc_name)).as_ptr());
            ShowWindow(item(self.hwnd, IDC_MODE), if self.stamps.is_empty() { SW_HIDE } else { SW_SHOW });
        }
        set_text(self.hwnd, IDC_STATUS, "");
        self.load_page()?;
        self.update_mode();
        Ok(())
    }

    /// Seite `self.page` passend für die Anzeige darstellen.
    fn load_page(&mut self) -> Result<()> {
        let view = self.rect(VIEW);
        let ((pw, ph), pages) = self.pdf.page_size(&self.data, self.page)?;
        self.pages = pages;
        let (vw, vh) = ((view.right - view.left - 16) as f64, (view.bottom - view.top - 16) as f64);
        self.view_scale = (vw / pw.max(1.0) as f64).min(vh / ph.max(1.0) as f64);
        self.view_img = self.pdf.render_page(&self.data, self.page, self.view_scale as f32)?;
        let (x, y, w, h) = logic::fit_in(view.right - view.left, view.bottom - view.top, self.view_img.w, self.view_img.h);
        self.page_rect = RECT { left: view.left + x, top: view.top + y, right: view.left + x + w, bottom: view.top + y + h };
        set_text(self.hwnd, IDC_PAGE, &tr!("Seite {} / {}", "Page {} / {}", self.page + 1, self.pages));
        unsafe {
            EnableWindow(item(self.hwnd, IDC_PREV), (self.page > 0) as i32);
            EnableWindow(item(self.hwnd, IDC_NEXT), (self.page + 1 < self.pages) as i32);
        }
        self.update_preview();
        Ok(())
    }

    /// Texte und Knöpfe passend zur Betriebsart.
    fn update_mode(&mut self) {
        let h = self.hwnd;
        let selected = self.stamps.iter().filter(|s| s.on).count();
        if self.stamp_mode {
            set_text(
                h,
                IDC_HINT,
                &tr!(
                    "{} Internetmarke(n) erkannt – jede kommt auf ein eigenes Etikett. Klick auf eine Marke: aus/an.",
                    "{} stamp(s) detected – each goes on its own label. Click a stamp: off/on.",
                    self.stamps.len()
                ),
            );
            set_text(h, IDOK, &tr!("{selected} Internetmarke(n) drucken", "Print {selected} stamp(s)"));
            set_text(h, IDC_MODE, t("Stattdessen Bereich selbst wählen", "Select an area myself instead"));
            set_text(h, IDC_ENVELOPE, &tr!("{selected} auf Briefumschlag drucken …", "Print {selected} on envelope(s) …"));
        } else {
            set_text(
                h,
                IDC_HINT,
                t(
                    "Mit der Maus einen Rahmen um das Versandetikett ziehen. Der Bereich wird gemerkt.",
                    "Drag a frame around the shipping label with the mouse. The area is remembered.",
                ),
            );
            set_text(h, IDOK, t("Etikett drucken", "Print label"));
            set_text(h, IDC_MODE, t("Erkannte Internetmarken drucken", "Print detected stamps"));
        }
        unsafe { ShowWindow(item(h, IDC_ENVELOPE), if self.stamp_mode { SW_SHOW } else { SW_HIDE }) };
        send(h, IDC_ROTATION, CB_SETCURSEL, rotation_index(self.chosen_rotation()), 0);
        self.update_preview();
    }

    /// Gewählte Drehung der aktuellen Betriebsart (None = automatisch).
    fn chosen_rotation(&self) -> Option<u16> {
        if self.stamp_mode {
            self.mem.stamp_rotation
        } else {
            self.mem.rotation
        }
    }

    /// Drehung für ein Bild der Größe `w` × `h` (gewählt oder automatisch passend zum Etikett).
    fn rotation_for(&self, w: f64, h: f64) -> u16 {
        let (lw, lh, _, _) = self.label_dims();
        self.chosen_rotation().unwrap_or_else(|| logic::auto_rotation(w, h, lw as f64, lh as f64))
    }

    /// Größe eines Bereichs der aktuellen Seite in Punkten.
    fn area_points(&self, a: [f64; 4]) -> (f64, f64) {
        (
            (a[2] - a[0]).abs() * self.view_img.w as f64 / self.view_scale,
            (a[3] - a[1]).abs() * self.view_img.h as f64 / self.view_scale,
        )
    }

    /// Die Marke, die in der Vorschau gezeigt wird: erste gewählte auf dieser Seite.
    fn preview_stamp(&self) -> Option<&Stamp> {
        self.stamps.iter().find(|s| s.on && s.page == self.page)
    }

    fn update_preview(&mut self) {
        let area = if self.stamp_mode { self.preview_stamp().map(|s| s.area) } else { self.mem.area };
        self.preview_img = match area {
            Some(area) if self.view_img.w > 0 => {
                let (w, h) = self.area_points(area);
                let mut img = self.view_img.crop(area).rotate(self.rotation_for(w, h));
                if self.mem.sharpen {
                    img.sharpen(THRESHOLD);
                }
                img
            }
            _ => Image::default(),
        };
        unsafe { InvalidateRect(self.hwnd, null(), 0) };
    }

    /// Mausposition (Fensterkoordinaten) als Anteil der Seite, begrenzt auf die Seite.
    fn to_page(&self, x: i32, y: i32) -> (f64, f64) {
        let r = self.page_rect;
        let fx = (x - r.left) as f64 / (r.right - r.left).max(1) as f64;
        let fy = (y - r.top) as f64 / (r.bottom - r.top).max(1) as f64;
        (fx.clamp(0.0, 1.0), fy.clamp(0.0, 1.0))
    }

    fn area_on_screen(&self, a: [f64; 4]) -> RECT {
        let r = self.page_rect;
        let (w, h) = ((r.right - r.left) as f64, (r.bottom - r.top) as f64);
        RECT {
            left: r.left + (a[0].min(a[2]) * w).round() as i32,
            top: r.top + (a[1].min(a[3]) * h).round() as i32,
            right: r.left + (a[0].max(a[2]) * w).round() as i32,
            bottom: r.top + (a[1].max(a[3]) * h).round() as i32,
        }
    }

    /// Klick im Markenmodus: Marke unter der Maus an- oder abwählen.
    fn toggle_stamp(&mut self, x: i32, y: i32) {
        let (fx, fy) = self.to_page(x, y);
        let page = self.page;
        if let Some(s) = self
            .stamps
            .iter_mut()
            .find(|s| s.page == page && fx >= s.area[0] && fx <= s.area[2] && fy >= s.area[1] && fy <= s.area[3])
        {
            s.on = !s.on;
            self.update_mode();
        }
    }

    unsafe fn paint(&self, hdc: HDC) {
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(self.hwnd, &mut client);
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, client.right, client.bottom);
        let old_bmp = SelectObject(mem, bmp as _);
        FillRect(mem, &client, GetSysColorBrush(COLOR_BTNFACE));

        // Seite
        let gray = CreateSolidBrush(rgb(150, 150, 150));
        FillRect(mem, &self.rect(VIEW), gray);
        DeleteObject(gray as _);
        let r = self.page_rect;
        if self.view_img.w > 0 {
            pdf::draw_image(mem, &self.view_img, r.left, r.top, r.right - r.left, r.bottom - r.top);
        }

        // Auswahl bzw. erkannte Marken
        let red = CreatePen(PS_SOLID, sc(self.dpi, 3), rgb(220, 0, 0));
        let green = CreatePen(PS_SOLID, sc(self.dpi, 3), rgb(0, 160, 60));
        let off = CreatePen(PS_DOT, 1, rgb(120, 120, 120));
        let thin = CreatePen(PS_SOLID, 1, rgb(120, 120, 120));
        let old_pen = SelectObject(mem, red as _);
        let old_brush = SelectObject(mem, GetStockObject(NULL_BRUSH));
        if self.stamp_mode {
            for s in self.stamps.iter().filter(|s| s.page == self.page) {
                SelectObject(mem, if s.on { green } else { off } as _);
                let a = self.area_on_screen(s.area);
                Rectangle(mem, a.left, a.top, a.right, a.bottom);
            }
        } else if let Some(a) = self.mem.area {
            let s = self.area_on_screen(a);
            Rectangle(mem, s.left, s.top, s.right, s.bottom);
        }

        // Vorschau im Seitenverhältnis des Etiketts
        let (lw, lh, dpi_x, dpi_y) = self.label_dims();
        let pv = self.rect(PREVIEW);
        let (x, y, w, h) = logic::fit_in(pv.right - pv.left, pv.bottom - pv.top, lw.max(1) as usize, lh.max(1) as usize);
        let label = RECT { left: pv.left + x, top: pv.top + y, right: pv.left + x + w, bottom: pv.top + y + h };
        let white = CreateSolidBrush(rgb(255, 255, 255));
        FillRect(mem, &label, white);
        DeleteObject(white as _);
        if self.preview_img.w > 0 {
            let (ix, iy, iw, ih) = if self.stamp_mode {
                // Internetmarken in Originalgröße: Größe auf dem Etikett maßstäblich zeigen
                let px_per_dev = w as f64 / lw.max(1) as f64;
                let pts_per_px = 1.0 / self.view_scale;
                let mw = self.preview_img.w as f64 * pts_per_px * dpi_x as f64 / 72.0 * px_per_dev;
                let mh = self.preview_img.h as f64 * pts_per_px * dpi_y as f64 / 72.0 * px_per_dev;
                if mw <= w as f64 && mh <= h as f64 {
                    let (mw, mh) = (mw.round() as i32, mh.round() as i32);
                    ((w - mw) / 2, (h - mh) / 2, mw, mh)
                } else {
                    logic::fit_in(w, h, self.preview_img.w, self.preview_img.h)
                }
            } else {
                logic::fit_in(w, h, self.preview_img.w, self.preview_img.h)
            };
            pdf::draw_image(mem, &self.preview_img, label.left + ix, label.top + iy, iw, ih);
        }
        SelectObject(mem, thin as _);
        Rectangle(mem, label.left - 1, label.top - 1, label.right + 1, label.bottom + 1);

        BitBlt(hdc, 0, 0, client.right, client.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_pen);
        SelectObject(mem, old_brush);
        SelectObject(mem, old_bmp);
        for pen in [red, green, off, thin] {
            DeleteObject(pen as _);
        }
        DeleteObject(bmp as _);
        DeleteDC(mem);
    }

    /// Drucker für den Druck: bei „Automatisch“ vorher neu öffnen, damit eine inzwischen
    /// gewechselte Rolle berücksichtigt wird.
    fn ready_printer(&mut self) -> Result<()> {
        if self.settings.paper.is_empty() || self.printer.is_none() {
            self.open_printer();
        }
        if self.printer.is_none() {
            bail!("{}", self.printer_info);
        }
        Ok(())
    }

    /// Nur den gewählten Bereich in Druckerauflösung darstellen und drucken.
    fn print_area(&mut self) -> Result<()> {
        let area = self.mem.area.context(t(
            "Bitte zuerst mit der Maus einen Rahmen um das Etikett ziehen.",
            "Please drag a frame around the label with the mouse first.",
        ))?;
        self.ready_printer()?;
        let (pw, ph, _, _) = self.label_dims();
        let (cw, ch) = self.area_points(area);
        let rot = self.rotation_for(cw, ch);
        let (cw, ch) = if rot % 180 == 90 { (ch, cw) } else { (cw, ch) };
        let scale = (pw as f64 / cw.max(1.0)).min(ph as f64 / ch.max(1.0)).clamp(1.0, MAX_PRINT_SCALE);
        let page = self.pdf.render_page(&self.data, self.page, scale as f32)?;
        let mut img = page.crop(area).rotate(rot);
        if self.mem.sharpen {
            img.sharpen(THRESHOLD);
        }
        let printer = self.printer.as_ref().context("Etikettendrucker fehlt")?;
        printer.print(&img, &tr!("{} (Etikett)", "{} (label)", self.doc_name))?;
        log_info!(
            "Etikett gedruckt: {} -> {}, {}",
            self.path.display(),
            self.settings.printer,
            self.printer_info.replace('\n', ", ")
        );
        Ok(())
    }

    /// Die gewählten Internetmarken ungedreht in [`ENVELOPE_DPI`] für den Umschlagdruck.
    fn envelope_stamps(&self) -> Result<Vec<Image>> {
        if !self.stamps.iter().any(|s| s.on) {
            bail!("{}", t("Es ist keine Internetmarke gewählt. Klick auf eine Marke wählt sie an.", "No stamp is selected. Click a stamp to select it."));
        }
        let scale = (ENVELOPE_DPI / 72.0) as f32;
        let wanted: Vec<&Stamp> = self.stamps.iter().filter(|s| s.on).collect();
        let mut pages: Vec<usize> = wanted.iter().map(|s| s.page).collect();
        pages.dedup();
        let mut imgs = Vec::new();
        for page in pages {
            let rendered = self.pdf.render_page(&self.data, page, scale)?;
            for s in wanted.iter().filter(|s| s.page == page) {
                let mut img = rendered.crop(s.area);
                if self.mem.sharpen {
                    img.sharpen(THRESHOLD);
                }
                imgs.push(img);
            }
        }
        Ok(imgs)
    }

    /// Alle gewählten Internetmarken in Originalgröße, jede auf ein eigenes Etikett.
    fn print_stamps(&mut self) -> Result<usize> {
        if !self.stamps.iter().any(|s| s.on) {
            bail!("{}", t("Es ist keine Internetmarke gewählt. Klick auf eine Marke wählt sie an.", "No stamp is selected. Click a stamp to select it."));
        }
        self.ready_printer()?;
        let (_, _, dpi_x, dpi_y) = self.label_dims();
        let native = dpi_x.max(dpi_y) as f64 / 72.0;
        let scale = native.min(MAX_PRINT_SCALE);
        let wanted: Vec<&Stamp> = self.stamps.iter().filter(|s| s.on).collect();
        let mut imgs = Vec::new();
        let mut pages: Vec<usize> = wanted.iter().map(|s| s.page).collect();
        pages.dedup();
        for page in pages {
            let rendered = self.pdf.render_page(&self.data, page, scale as f32)?;
            for s in wanted.iter().filter(|s| s.page == page) {
                let img = rendered.crop(s.area);
                let rot = self.rotation_for(img.w as f64, img.h as f64);
                let mut img = img.rotate(rot);
                if self.mem.sharpen {
                    img.sharpen(THRESHOLD);
                }
                imgs.push(img);
            }
        }
        let printer = self.printer.as_ref().context("Etikettendrucker fehlt")?;
        printer.print_pages(&imgs, scale == native, &tr!("{} (Internetmarken)", "{} (stamps)", self.doc_name))?;
        log_info!(
            "{} Internetmarke(n) gedruckt: {} -> {}, {}",
            imgs.len(),
            self.path.display(),
            self.settings.printer,
            self.printer_info.replace('\n', ", ")
        );
        Ok(imgs.len())
    }
}

/// Andere PDF öffnen (Knopf oder hineingezogene Datei). Fehler werden gemeldet, die bisherige
/// PDF bleibt dann offen.
fn open_other(path: &Path) {
    let result = with(|st| {
        let before = st.path.clone();
        let r = st.open_pdf(path);
        // Erst beim Darstellen gescheitert (die neue PDF ist schon übernommen):
        if r.is_err() && st.path != before && !before.as_os_str().is_empty() {
            // Bisherige PDF wieder anzeigen
            let _ = st.open_pdf(&before);
        }
        r
    });
    if let Some(Err(e)) = result {
        ui::message(&format!("{e:#}"), true);
    }
}

fn on_command(hwnd: HWND, id: i32, code: u32) {
    match (id, code) {
        (IDC_PREV, BN_CLICKED) | (IDC_NEXT, BN_CLICKED) => {
            let result = with(|st| {
                let next = if id == IDC_NEXT { st.page + 1 } else { st.page.saturating_sub(1) };
                if next == st.page || next >= st.pages {
                    return Ok(());
                }
                st.page = next;
                st.load_page()
            });
            if let Some(Err(e)) = result {
                ui::message(&format!("{e:#}"), true);
            }
        }
        (IDC_PRINTER, CBN_SELCHANGE) => {
            with(|st| st.printer_changed());
        }
        (IDC_PAPER, CBN_SELCHANGE) => {
            with(|st| st.paper_changed());
        }
        (IDC_ROTATION, CBN_SELCHANGE) => {
            with(|st| {
                let sel = send(hwnd, IDC_ROTATION, CB_GETCURSEL, 0, 0).max(0) as u16;
                let rotation = if sel == 0 { None } else { Some((sel - 1) * 90) };
                if st.stamp_mode {
                    st.mem.stamp_rotation = rotation;
                } else {
                    st.mem.rotation = rotation;
                }
                st.update_preview();
            });
        }
        (IDC_SHARPEN, BN_CLICKED) => {
            with(|st| {
                st.mem.sharpen = send(hwnd, IDC_SHARPEN, BM_GETCHECK, 0, 0) == 1;
                st.update_preview();
            });
        }
        (IDC_MODE, BN_CLICKED) => {
            with(|st| {
                st.stamp_mode = !st.stamp_mode && !st.stamps.is_empty();
                st.update_mode();
            });
        }
        (IDC_ENVELOPE, BN_CLICKED) => {
            // Umschlag-Fenster außerhalb von `with`: es hat eine eigene Nachrichtenschleife
            let prepared = with(|st| st.envelope_stamps().map(|imgs| (imgs, st.doc_name.clone())));
            match prepared {
                Some(Ok((imgs, doc_name))) => {
                    if crate::envelope::run(hwnd, imgs, ENVELOPE_DPI / 25.4, &doc_name) {
                        with(|st| save_memory(&st.settings.printer, &st.mem));
                        unsafe { DestroyWindow(hwnd) };
                    }
                }
                Some(Err(e)) => ui::message(&format!("{e:#}"), true),
                None => {}
            }
        }
        (IDC_OPEN, BN_CLICKED) => {
            // Dialog außerhalb von `with`, damit das Fenster währenddessen neu zeichnen kann
            let settings = with(|st| st.settings.clone()).unwrap_or_default();
            if let Some(path) = pick_pdf(&settings) {
                open_other(&path);
            }
        }
        (IDOK, _) => {
            set_text(hwnd, IDC_STATUS, t("Wird gedruckt …", "Printing …"));
            let result = with(|st| {
                let r = if st.stamp_mode { st.print_stamps().map(|_| ()) } else { st.print_area() };
                if r.is_ok() {
                    save_memory(&st.settings.printer, &st.mem);
                }
                r
            });
            match result {
                Some(Ok(())) => unsafe {
                    DestroyWindow(hwnd);
                },
                Some(Err(e)) => {
                    set_text(hwnd, IDC_STATUS, "");
                    ui::message(&tr!("Es wurde nichts gedruckt:\n{e:#}", "Nothing was printed:\n{e:#}"), true);
                }
                None => {}
            }
        }
        (IDCANCEL, _) => unsafe {
            DestroyWindow(hwnd);
        },
        _ => {}
    }
}

fn mouse_pos(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32)
}

/// Erste Datei aus einem Drag & Drop.
unsafe fn dropped_file(drop: HDROP) -> Option<PathBuf> {
    let len = DragQueryFileW(drop, 0, null_mut(), 0);
    let path = (len > 0).then(|| {
        let mut buf = vec![0u16; len as usize + 1];
        DragQueryFileW(drop, 0, buf.as_mut_ptr(), buf.len() as u32);
        PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]))
    });
    DragFinish(drop);
    path
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            on_command(hwnd, (wp & 0xFFFF) as i32, ((wp >> 16) & 0xFFFF) as u32);
            0
        }
        WM_DROPFILES => {
            if let Some(path) = dropped_file(wp as HDROP) {
                open_other(&path);
            }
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
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            ScreenToClient(hwnd, &mut pt);
            let cursor = with(|st| {
                (PtInRect(&st.page_rect, pt) != 0).then_some(if st.stamp_mode { IDC_HAND } else { IDC_CROSS })
            })
            .flatten();
            match cursor {
                Some(c) => {
                    SetCursor(LoadCursorW(null_mut(), c));
                    1
                }
                None => DefWindowProcW(hwnd, msg, wp, lp),
            }
        }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_pos(lp);
            let started = with(|st| {
                if PtInRect(&st.page_rect, POINT { x, y }) == 0 {
                    return false;
                }
                if st.stamp_mode {
                    st.toggle_stamp(x, y);
                    return false;
                }
                st.drag = Some((st.to_page(x, y), st.mem.area));
                true
            });
            if started == Some(true) {
                SetCapture(hwnd);
            }
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = mouse_pos(lp);
            with(|st| {
                if let Some(((sx, sy), _)) = st.drag {
                    let (ex, ey) = st.to_page(x, y);
                    st.mem.area = Some([sx.min(ex), sy.min(ey), sx.max(ex), sy.max(ey)]);
                    st.update_preview();
                }
            });
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            with(|st| {
                if let Some((_, before)) = st.drag.take() {
                    // Versehentlicher Klick: vorherige Auswahl behalten
                    let tiny = st.mem.area.map_or(true, |a| {
                        let r = st.area_on_screen(a);
                        r.right - r.left < sc(st.dpi, 12) || r.bottom - r.top < sc(st.dpi, 12)
                    });
                    if tiny {
                        st.mem.area = before;
                    } else {
                        save_memory(&st.settings.printer, &st.mem);
                    }
                    st.update_preview();
                }
            });
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let st = LABEL.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.take()));
            if let Some(st) = st {
                save_memory(&st.settings.printer, &st.mem);
                config::save(&st.settings);
                DeleteObject(st.font as _);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Papierformat für den Druck: das eingestellte, oder bei „Automatisch“ (leer) das Format der
/// eingelegten Rolle, sofern der Drucker sie erkennt (DYMO 550/5XL über DYMO Connect). Sonst
/// leer = Standardformat des Druckers.
pub(crate) fn paper_for(printer: &str, setting: &str) -> String {
    if !setting.trim().is_empty() {
        return setting.to_string();
    }
    let Some(roll) = crate::dymo::loaded_roll(printer) else { return String::new() };
    let papers: Vec<String> = crate::spooler::papers(printer).into_iter().map(|(_, n)| n).collect();
    match logic::match_roll(&papers, &roll.sku, &roll.name) {
        Some(paper) => {
            log_info!(
                "Eingelegte Rolle in {printer}: {} ({}, noch {} Etiketten) -> Format „{paper}“",
                roll.name,
                roll.sku,
                roll.remaining.map_or("?".into(), |n| n.to_string())
            );
            paper
        }
        None => {
            log_warn!(
                "Eingelegte Rolle in {printer} ({} / {}) passt zu keinem Format des Treibers – nehme das Standardformat.",
                roll.name,
                roll.sku
            );
            String::new()
        }
    }
}

/// Etikettendrucker beim ersten Start: der erste, dessen Name nach Etikettendrucker aussieht.
pub(crate) fn guess_printer() -> String {
    crate::spooler::list_printers().into_iter().find(|n| logic::looks_like_label_printer(n)).unwrap_or_default()
}

/// Fenster mit der PDF `path` öffnen und bis zum Schließen laufen lassen.
pub fn run(path: &Path, mut settings: Settings) -> Result<i32> {
    if !path.is_file() {
        bail!("{}", tr!("PDF nicht gefunden: {}", "PDF not found: {}", path.display()));
    }
    if settings.printer.is_empty() {
        settings.printer = guess_printer();
        settings.paper.clear();
    }
    let mem = load_memory(&settings.printer);
    let st = Label {
        hwnd: null_mut(),
        font: null_mut(),
        dpi: 1.0,
        settings,
        printers: Vec::new(),
        papers: Vec::new(),
        path: PathBuf::new(),
        data: Vec::new(),
        doc_name: String::new(),
        pdf: PdfPrinter::new()?,
        printer: None,
        printer_info: String::new(),
        page: 0,
        pages: 0,
        view_img: Image::default(),
        view_scale: 1.0,
        page_rect: RECT { left: 0, top: 0, right: 0, bottom: 0 },
        preview_img: Image::default(),
        mem,
        stamps: Vec::new(),
        stamp_mode: false,
        drag: None,
    };
    open_window(st, path)?;

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let dlg = LABEL.with(|s| s.try_borrow().ok().and_then(|g| g.as_ref().map(|st| st.hwnd)));
            if let Some(h) = dlg {
                if IsDialogMessageW(h, &msg) != 0 {
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(0)
}

fn open_window(mut st: Label, path: &Path) -> Result<()> {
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
            wc.hIcon = LoadImageW(hinst, 1usize as *const u16, IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR) as _;
            RegisterClassW(&wc);
        });

        let dpi_raw = GetDpiForSystem().max(96);
        st.dpi = dpi_raw as f64 / 96.0;
        let d = st.dpi;
        let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
        ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, ncm.cbSize, &mut ncm as *mut _ as *mut _, 0, dpi_raw);
        st.font = CreateFontIndirectW(&ncm.lfMessageFont);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut rect = RECT { left: 0, top: 0, right: sc(d, CLIENT_W), bottom: sc(d, CLIENT_H) };
        AdjustWindowRectEx(&mut rect, style, 0, 0);
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let x = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2).max(0);
        let y = ((GetSystemMetrics(SM_CYSCREEN) - h) / 2).max(0);
        let title = wide(APP_NAME);
        let hwnd =
            CreateWindowExW(0, class.as_ptr(), title.as_ptr(), style, x, y, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            DeleteObject(st.font as _);
            bail!("{}", t("Das Fenster konnte nicht erstellt werden.", "The window could not be created."));
        }
        st.hwnd = hwnd;

        let font = st.font;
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
        ctl("STATIC", "", 0, (12, 16, 600, 20), IDC_HINT);
        ctl("BUTTON", "◀", WS_TABSTOP, (620, 10, 32, 28), IDC_PREV);
        ctl("STATIC", "", 0, (658, 16, 80, 20), IDC_PAGE);
        ctl("BUTTON", "▶", WS_TABSTOP, (744, 10, 32, 28), IDC_NEXT);

        ctl("STATIC", t("Etikett-Vorschau", "Label preview"), 0, (PANEL_X, 12, PANEL_W, 20), IDC_LABEL);
        ctl("STATIC", "", 0, (PANEL_X, 402, PANEL_W, 36), IDC_INFO);
        ctl("STATIC", t("Drucker:", "Printer:"), 0, (PANEL_X, 446, 64, 20), IDC_LABEL);
        ctl("COMBOBOX", "", combo, (PANEL_X + 68, 442, PANEL_W - 68, 300), IDC_PRINTER);
        ctl("STATIC", t("Format:", "Size:"), 0, (PANEL_X, 478, 64, 20), IDC_LABEL);
        ctl("COMBOBOX", "", combo, (PANEL_X + 68, 474, PANEL_W - 68, 300), IDC_PAPER);
        ctl("STATIC", t("Drehung:", "Rotation:"), 0, (PANEL_X, 510, 64, 20), IDC_LABEL);
        ctl("COMBOBOX", "", combo, (PANEL_X + 68, 506, 150, 200), IDC_ROTATION);
        ctl("BUTTON", t("Schwarz/Weiß schärfen (Barcode)", "Sharpen black/white (barcode)"), WS_TABSTOP | BS_AUTOCHECKBOX, (PANEL_X, 538, PANEL_W, 22), IDC_SHARPEN);
        ctl("BUTTON", "", WS_TABSTOP | BS_DEFPUSHBUTTON, (PANEL_X, 566, PANEL_W, 38), IDOK);
        ctl("BUTTON", "", WS_TABSTOP, (PANEL_X, 610, PANEL_W, 26), IDC_ENVELOPE);
        ctl("BUTTON", "", WS_TABSTOP, (PANEL_X, 642, PANEL_W, 26), IDC_MODE);
        ctl("BUTTON", t("Andere PDF öffnen …", "Open another PDF …"), WS_TABSTOP, (PANEL_X, 674, PANEL_W, 26), IDC_OPEN);
        ctl("BUTTON", t("Schließen", "Close"), WS_TABSTOP, (PANEL_X, 706, PANEL_W, 26), IDCANCEL);
        ctl("STATIC", "", 0, (PANEL_X, 738, PANEL_W, 38), IDC_STATUS);

        let rotations: Vec<&str> =
            ROTATIONS.iter().enumerate().map(|(i, r)| if i == 0 { t("Automatisch", "Automatic") } else { *r }).collect();
        fill_combo(hwnd, IDC_ROTATION, &rotations, Some(0));
        SendMessageW(item(hwnd, IDC_SHARPEN), BM_SETCHECK, st.mem.sharpen as usize, 0);
        DragAcceptFiles(hwnd, 1);

        st.fill_printers();
        st.fill_papers();
        st.open_printer();
        // Seite nicht darstellbar (z. B. beschädigte PDF): Fehlermeldung statt leerer Vorschau
        if let Err(e) = st.open_pdf(path) {
            DestroyWindow(hwnd);
            DeleteObject(st.font as _);
            return Err(e);
        }
        LABEL.with(|s| *s.borrow_mut() = Some(st));
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(item(hwnd, IDOK));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemerkte_auswahl() {
        let m: Memory = serde_json::from_str("{}").unwrap();
        assert_eq!(m, Memory::default());
        assert!(m.sharpen && m.area.is_none() && m.rotation.is_none());
        let m: Memory = serde_json::from_str(r#"{"area":[0.1,0.2,0.9,0.5],"rotation":270,"sharpen":false}"#).unwrap();
        assert_eq!(m.area, Some([0.1, 0.2, 0.9, 0.5]));
        assert_eq!(rotation_index(m.rotation), 4);
        assert_eq!(rotation_index(None), 0);
        assert_eq!(rotation_index(Some(90)), 2);
        assert_eq!(m.stamp_rotation, None);
    }
}
