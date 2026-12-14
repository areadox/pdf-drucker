//! Versandetikett: auf einer PDF-Seite den Etikettbereich wählen und nur diesen auf einen
//! Etikettendrucker drucken (z. B. DHL-Etikett auf DYMO 2166659, 102 × 210 mm).
//!
//! Internetmarken der Deutschen Post werden erkannt: Jede Marke auf der Seite kommt in
//! Originalgröße auf ein eigenes Etikett – oder auf einen Briefumschlag (siehe `envelope`).
//!
//! Die PDF wird beim Start einmal in den Speicher gelesen: Danach darf sie verschoben oder
//! gelöscht werden (z. B. holt Paperless sie aus seinem Eingangsordner ab).
//!
//! Läuft als eigener Prozess (`PDF-Ablage.exe etikett DATEI --drucker-id N`), den die Tray-App
//! nach dem Speichern startet. Der gewählte Bereich wird je Drucker gemerkt, weil Versandlabels
//! eines Anbieters immer gleich aufgebaut sind.

use crate::config::{self, PrinterConfig, APP_NAME};
use crate::logic::{self, Image};
use crate::pdf::{self, LabelPrinter, PdfPrinter};
use crate::i18n::t;
use crate::ui;
use crate::util::wide;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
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
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetCursorPos, GetDlgItem, GetMessageW, GetSystemMetrics, IsDialogMessageW, LoadCursorW, LoadImageW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetCursor, SetForegroundWindow, SetWindowTextW, ShowWindow,
    TranslateMessage, HMENU, HTCLIENT, IDC_ARROW, IDC_CROSS, IDC_HAND, IMAGE_ICON, LR_DEFAULTCOLOR, MSG,
    NONCLIENTMETRICSW, SM_CXSCREEN, SM_CYSCREEN, SPI_GETNONCLIENTMETRICS, SW_HIDE, SW_SHOW, WM_CLOSE, WM_COMMAND,
    WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SETFONT,
    WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE, WS_VSCROLL,
};

const CLASS: &str = "PDFAblageLabelWnd";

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
const IDC_ENVELOPE: i32 = 213;
const IDC_LABEL: i32 = 0xFFFF;

const BS_DEFPUSHBUTTON: u32 = 0x0001;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_SETCURSEL: u32 = 0x014E;
const BN_CLICKED: u32 = 0;
const CBN_SELCHANGE: u32 = 1;

/// Auswahl der Drehung: Index 0 = automatisch, dann 0°, 90°, 180°, 270°
const ROTATIONS: [&str; 5] = ["Automatisch", "0°", "90°", "180°", "270°"];
/// Schwelle für „Schwarz/Weiß schärfen“
const THRESHOLD: u32 = 170;
/// Höchste Auflösung beim Etikettendruck (Pixel je Punkt, 600 dpi)
const MAX_PRINT_SCALE: f64 = 600.0 / 72.0;
/// Auflösung der Internetmarken für den Umschlagdruck (Punkte je Zoll)
const ENVELOPE_DPI: f64 = 300.0;
/// Auflösung für die Markenerkennung (Pixel je mm)
const DETECT_PX_PER_MM: f64 = 4.0;
/// Höchstens so viele Seiten nach Internetmarken durchsuchen
const DETECT_MAX_PAGES: usize = 20;

// Fensteraufbau in logischen Pixeln (96 dpi)
const CLIENT_W: i32 = 1100;
const CLIENT_H: i32 = 780;
const VIEW: (i32, i32, i32, i32) = (12, 44, 764, 724); // x, y, Breite, Höhe
const PANEL_X: i32 = 788;
const PANEL_W: i32 = 300;
const PREVIEW: (i32, i32, i32, i32) = (PANEL_X, 36, PANEL_W, 420);

/// Je Drucker gemerkte Auswahl.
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
    std::fs::read_to_string(config::label_file())
        .ok()
        .and_then(|t| serde_json::from_str::<HashMap<String, Memory>>(&t).ok())
        .and_then(|mut m| m.remove(key))
        .unwrap_or_default()
}

fn save_memory(key: &str, mem: &Memory) {
    let path = config::label_file();
    let mut all: HashMap<String, Memory> =
        std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    all.insert(key.to_string(), mem.clone());
    let result = serde_json::to_string_pretty(&all)
        .map_err(anyhow::Error::from)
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

struct Label {
    hwnd: HWND,
    font: HFONT,
    /// Faktor für die Bildschirmauflösung (1.0 = 96 dpi)
    dpi: f64,
    path: PathBuf,
    /// Die PDF im Speicher
    data: Vec<u8>,
    doc_name: String,
    key: String,
    pdf: PdfPrinter,
    /// Etikettendrucker – für Paketscheine (Bereich wählen) und Internetmarken dasselbe Format,
    /// denn im Drucker steckt nur eine Rolle. Internetmarken kommen in Originalgröße darauf;
    /// die Etikettengröße dient nur zum Mittig-Setzen und, falls nötig, Verkleinern.
    printer: LabelPrinter,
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

impl Label {
    fn rect(&self, r: (i32, i32, i32, i32)) -> RECT {
        let d = self.dpi;
        RECT { left: sc(d, r.0), top: sc(d, r.1), right: sc(d, r.0 + r.2), bottom: sc(d, r.1 + r.3) }
    }

    /// Der Etikettendrucker (für beide Betriebsarten derselbe).
    fn active_printer(&self) -> &LabelPrinter {
        &self.printer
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
            set_text(h, IDC_INFO, &self.printer_info);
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
            set_text(h, IDC_INFO, &self.printer_info);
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
        let p = self.active_printer();
        self.chosen_rotation().unwrap_or_else(|| logic::auto_rotation(w, h, p.width as f64, p.height as f64))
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
            Some(area) => {
                let (w, h) = self.area_points(area);
                let mut img = self.view_img.crop(area).rotate(self.rotation_for(w, h));
                if self.mem.sharpen {
                    img.sharpen(THRESHOLD);
                }
                img
            }
            None => Image::default(),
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
        pdf::draw_image(mem, &self.view_img, r.left, r.top, r.right - r.left, r.bottom - r.top);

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
        let printer = self.active_printer();
        let pv = self.rect(PREVIEW);
        let (x, y, w, h) = logic::fit_in(
            pv.right - pv.left,
            pv.bottom - pv.top,
            printer.width.max(1) as usize,
            printer.height.max(1) as usize,
        );
        let label = RECT { left: pv.left + x, top: pv.top + y, right: pv.left + x + w, bottom: pv.top + y + h };
        let white = CreateSolidBrush(rgb(255, 255, 255));
        FillRect(mem, &label, white);
        DeleteObject(white as _);
        if self.preview_img.w > 0 {
            let (ix, iy, iw, ih) = if self.stamp_mode {
                // Internetmarken in Originalgröße: Größe auf dem Etikett maßstäblich zeigen
                let px_per_dev = w as f64 / printer.width.max(1) as f64;
                let pts_per_px = 1.0 / self.view_scale;
                let mw = self.preview_img.w as f64 * pts_per_px * printer.dpi_x as f64 / 72.0 * px_per_dev;
                let mh = self.preview_img.h as f64 * pts_per_px * printer.dpi_y as f64 / 72.0 * px_per_dev;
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

    /// Nur den gewählten Bereich in Druckerauflösung darstellen und drucken.
    fn print_area(&self) -> Result<()> {
        let area = self.mem.area.context(t(
            "Bitte zuerst mit der Maus einen Rahmen um das Etikett ziehen.",
            "Please drag a frame around the label with the mouse first.",
        ))?;
        let (cw, ch) = self.area_points(area);
        let rot = self.rotation_for(cw, ch);
        let (cw, ch) = if rot % 180 == 90 { (ch, cw) } else { (cw, ch) };
        let scale = (self.printer.width as f64 / cw.max(1.0))
            .min(self.printer.height as f64 / ch.max(1.0))
            .clamp(1.0, MAX_PRINT_SCALE);
        let page = self.pdf.render_page(&self.data, self.page, scale as f32)?;
        let mut img = page.crop(area).rotate(rot);
        if self.mem.sharpen {
            img.sharpen(THRESHOLD);
        }
        self.printer.print(&img, &tr!("{} (Etikett)", "{} (label)", self.doc_name))?;
        log_info!("Etikett gedruckt: {} -> {}", self.path.display(), self.printer_info.replace('\n', ", "));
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
    fn print_stamps(&self) -> Result<usize> {
        let printer = self.active_printer();
        let wanted: Vec<&Stamp> = self.stamps.iter().filter(|s| s.on).collect();
        if wanted.is_empty() {
            bail!("{}", t("Es ist keine Internetmarke gewählt. Klick auf eine Marke wählt sie an.", "No stamp is selected. Click a stamp to select it."));
        }
        let native = printer.dpi_x.max(printer.dpi_y) as f64 / 72.0;
        let scale = native.min(MAX_PRINT_SCALE);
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
        printer.print_pages(&imgs, scale == native, &tr!("{} (Internetmarken)", "{} (stamps)", self.doc_name))?;
        log_info!("{} Internetmarke(n) gedruckt: {} -> {}", imgs.len(), self.path.display(), self.printer_info.replace('\n', ", "));
        Ok(imgs.len())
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
                        with(|st| save_memory(&st.key, &st.mem));
                        unsafe { DestroyWindow(hwnd) };
                    }
                }
                Some(Err(e)) => ui::message(&format!("{e:#}"), true),
                None => {}
            }
        }
        (IDOK, _) => {
            set_text(hwnd, IDC_STATUS, t("Wird gedruckt …", "Printing …"));
            let result = with(|st| {
                let r = if st.stamp_mode { st.print_stamps().map(|_| ()) } else { st.print_area() };
                if r.is_ok() {
                    save_memory(&st.key, &st.mem);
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
                        save_memory(&st.key, &st.mem);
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
                save_memory(&st.key, &st.mem);
                DeleteObject(st.font as _);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Etikett-Drucker aus der Konfiguration: der mit `id`, sonst der erste mit Versandetikett.
fn find_printer(id: Option<u8>) -> Result<PrinterConfig> {
    let cfg = config::load();
    let p = match id {
        Some(id) => cfg.printer(id).cloned(),
        None => cfg.printers.iter().find(|p| p.label).cloned(),
    };
    let Some(p) = p.filter(|p| p.label) else {
        bail!(
            "{}",
            t(
                "Es ist kein Drucker mit Versandetikett eingerichtet.\n\n\
                 In den Einstellungen bei einem Drucker „Versandetikett“ einschalten und einen Etikettendrucker wählen.",
                "No printer with shipping label is set up.\n\n\
                 In the settings, turn on “Shipping label” for a printer and choose a label printer.",
            )
        );
    };
    if p.label_printer.trim().is_empty() {
        bail!(
            "{}",
            tr!(
                "Bei „{}“ ist kein Etikettendrucker gewählt (Einstellungen → Versandetikett).",
                "No label printer is chosen for “{}” (settings → shipping label).",
                p.name
            )
        );
    }
    Ok(p)
}

fn printer_info(printer: &str, paper: &str) -> String {
    let format = if paper.trim().is_empty() { t("Standardformat", "Default size") } else { paper };
    format!("{printer}\n{format}")
}

/// Papierformat für den Druck: das eingestellte, oder bei „Automatisch“ (leer) das Format der
/// eingelegten Rolle, sofern der Drucker sie erkennt (DYMO 550/5XL über DYMO Connect). Sonst
/// leer = Standardformat des Druckers.
fn paper_for(printer: &str, setting: &str) -> String {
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

/// Befehl `etikett DATEI [--drucker-id N]`: Fenster zur Bereichsauswahl öffnen.
pub fn run(file: &str, printer_id: Option<u8>) -> Result<i32> {
    let path = PathBuf::from(file);
    if !path.is_file() {
        bail!("{}", tr!("PDF nicht gefunden: {}", "PDF not found: {}", path.display()));
    }
    let p = find_printer(printer_id)?;
    let pdf = PdfPrinter::new()?;
    let data = pdf::read_pdf(&path)?;
    let paper = paper_for(&p.label_printer, &p.label_paper);
    let printer = LabelPrinter::open(&p.label_printer, &paper)
        .with_context(|| tr!("Etikettendrucker „{}“", "Label printer “{}”", p.label_printer))?;

    // Internetmarken erkennen
    let ((_, _), pages) = pdf.page_size(&data, 0)?;
    let stamps = detect_all(&pdf, &data);
    if !stamps.is_empty() {
        log_info!("{} Internetmarke(n) erkannt in {}", stamps.len(), path.display());
    }
    let first_stamp_page = stamps.first().map_or(0, |s| s.page);

    let doc_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    open_window(
        Label {
            hwnd: null_mut(),
            font: null_mut(),
            dpi: 1.0,
            doc_name,
            key: p.id.to_string(),
            mem: load_memory(&p.id.to_string()),
            pdf,
            printer,
            printer_info: printer_info(&p.label_printer, &paper),
            page: first_stamp_page,
            pages,
            view_img: Image::default(),
            view_scale: 1.0,
            page_rect: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            preview_img: Image::default(),
            stamp_mode: !stamps.is_empty(),
            stamps,
            drag: None,
            path,
            data,
        },
        &p,
    )?;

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

fn open_window(mut st: Label, p: &PrinterConfig) -> Result<()> {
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
        let title = wide(&tr!("{APP_NAME} – Versandetikett drucken ({})", "{APP_NAME} – Print shipping label ({})", p.name));
        let hwnd =
            CreateWindowExW(0, class.as_ptr(), title.as_ptr(), style, x, y, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            DeleteObject(st.font as _);
            bail!("{}", t("Das Etikett-Fenster konnte nicht erstellt werden.", "The label window could not be created."));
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

        ctl("STATIC", "", 0, (12, 16, 600, 20), IDC_HINT);
        ctl("BUTTON", "◀", WS_TABSTOP, (620, 10, 32, 28), IDC_PREV);
        ctl("STATIC", "", 0, (658, 16, 80, 20), IDC_PAGE);
        ctl("BUTTON", "▶", WS_TABSTOP, (744, 10, 32, 28), IDC_NEXT);

        ctl("STATIC", t("Etikett-Vorschau", "Label preview"), 0, (PANEL_X, 12, PANEL_W, 20), IDC_LABEL);
        ctl("STATIC", "", 0, (PANEL_X, 466, PANEL_W, 40), IDC_INFO);
        ctl("STATIC", t("Drehung:", "Rotation:"), 0, (PANEL_X, 518, 64, 20), IDC_LABEL);
        ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, (PANEL_X + 68, 514, 150, 200), IDC_ROTATION);
        ctl("BUTTON", t("Schwarz/Weiß schärfen (Barcode)", "Sharpen black/white (barcode)"), WS_TABSTOP | BS_AUTOCHECKBOX, (PANEL_X, 548, PANEL_W, 22), IDC_SHARPEN);
        ctl("BUTTON", "", WS_TABSTOP | BS_DEFPUSHBUTTON, (PANEL_X, 584, PANEL_W, 40), IDOK);
        ctl("BUTTON", "", WS_TABSTOP, (PANEL_X, 632, PANEL_W, 28), IDC_ENVELOPE);
        ctl("BUTTON", "", WS_TABSTOP, (PANEL_X, 666, PANEL_W, 28), IDC_MODE);
        ctl("BUTTON", t("Schließen", "Close"), WS_TABSTOP, (PANEL_X, 700, PANEL_W, 28), IDCANCEL);
        ctl("STATIC", "", 0, (PANEL_X, 734, PANEL_W, 40), IDC_STATUS);
        if st.stamps.is_empty() {
            ShowWindow(item(hwnd, IDC_MODE), SW_HIDE);
        }

        for r in ROTATIONS.iter().enumerate().map(|(i, r)| if i == 0 { t("Automatisch", "Automatic") } else { *r }) {
            let w = wide(r);
            SendMessageW(item(hwnd, IDC_ROTATION), CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        SendMessageW(item(hwnd, IDC_SHARPEN), BM_SETCHECK, st.mem.sharpen as usize, 0);

        // Seite nicht darstellbar (z. B. beschädigte PDF): Fehlermeldung statt leerer Vorschau
        if let Err(e) = st.load_page() {
            DestroyWindow(hwnd);
            DeleteObject(st.font as _);
            return Err(e);
        }
        st.update_mode();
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
        // Ältere etikett.json ohne eigene Drehung für Internetmarken: automatisch
        assert_eq!(m.stamp_rotation, None);
    }
}
