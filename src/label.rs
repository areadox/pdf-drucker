//! Versandetikett: auf einer PDF-Seite den Etikettbereich wählen und nur diesen auf einen
//! Etikettendrucker drucken (z. B. DHL-Etikett auf DYMO 2166659, 102 × 210 mm).
//!
//! Läuft als eigener Prozess (`PDF-Ablage.exe etikett DATEI --drucker-id N`), den die Tray-App
//! nach dem Speichern startet. Der gewählte Bereich wird je Drucker gemerkt, weil Versandlabels
//! eines Anbieters immer gleich aufgebaut sind.

use crate::config::{self, PrinterConfig, APP_NAME};
use crate::logic::{self, Image};
use crate::pdf::{self, LabelPrinter, PdfPrinter};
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
    Rectangle, ScreenToClient, SelectObject, COLOR_BTNFACE, HDC, HFONT, NULL_BRUSH, PAINTSTRUCT, PS_SOLID, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SystemParametersInfoForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, ReleaseCapture, SetCapture, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetCursorPos, GetDlgItem, GetMessageW, GetSystemMetrics, IsDialogMessageW, LoadCursorW, LoadImageW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetCursor, SetForegroundWindow, SetWindowTextW, ShowWindow,
    TranslateMessage, HMENU, HTCLIENT, IDC_ARROW, IDC_CROSS, IMAGE_ICON, LR_DEFAULTCOLOR, MSG, NONCLIENTMETRICSW,
    SM_CXSCREEN, SM_CYSCREEN, SPI_GETNONCLIENTMETRICS, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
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
    /// None = automatisch
    rotation: Option<u16>,
    sharpen: bool,
}

impl Default for Memory {
    fn default() -> Self {
        Self { area: None, rotation: None, sharpen: true }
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

struct Label {
    hwnd: HWND,
    font: HFONT,
    /// Faktor für die Bildschirmauflösung (1.0 = 96 dpi)
    dpi: f64,
    path: PathBuf,
    doc_name: String,
    key: String,
    pdf: PdfPrinter,
    printer: LabelPrinter,
    printer_name: String,
    page: usize,
    pages: usize,
    /// Aktuelle Seite in Bildschirmgröße und deren Pixel je Punkt
    view_img: Image,
    view_scale: f64,
    /// Wo die Seite im Fenster steht
    page_rect: RECT,
    preview_img: Image,
    mem: Memory,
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

    /// Seite `self.page` passend für die Anzeige darstellen.
    fn load_page(&mut self) -> Result<()> {
        let view = self.rect(VIEW);
        let ((pw, ph), pages) = self.pdf.page_size(&self.path, self.page)?;
        self.pages = pages;
        let (vw, vh) = ((view.right - view.left - 16) as f64, (view.bottom - view.top - 16) as f64);
        self.view_scale = (vw / pw.max(1.0) as f64).min(vh / ph.max(1.0) as f64);
        self.view_img = self.pdf.render_page(&self.path, self.page, self.view_scale as f32)?;
        let (x, y, w, h) = logic::fit_in(view.right - view.left, view.bottom - view.top, self.view_img.w, self.view_img.h);
        self.page_rect = RECT { left: view.left + x, top: view.top + y, right: view.left + x + w, bottom: view.top + y + h };
        set_text(self.hwnd, IDC_PAGE, &format!("Seite {} / {}", self.page + 1, self.pages));
        unsafe {
            EnableWindow(item(self.hwnd, IDC_PREV), (self.page > 0) as i32);
            EnableWindow(item(self.hwnd, IDC_NEXT), (self.page + 1 < self.pages) as i32);
        }
        self.update_preview();
        Ok(())
    }

    /// Drehung für das Etikett (gewählt oder automatisch).
    fn rotation(&self) -> u16 {
        match (self.mem.rotation, self.mem.area) {
            (Some(r), _) => r,
            (None, Some(a)) => logic::auto_rotation(
                (a[2] - a[0]).abs() * self.view_img.w as f64,
                (a[3] - a[1]).abs() * self.view_img.h as f64,
                self.printer.width as f64,
                self.printer.height as f64,
            ),
            (None, None) => 0,
        }
    }

    fn update_preview(&mut self) {
        self.preview_img = match self.mem.area {
            Some(area) => {
                let mut img = self.view_img.crop(area).rotate(self.rotation());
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

        // Auswahl
        let pen = CreatePen(PS_SOLID, sc(self.dpi, 3), rgb(220, 0, 0));
        let old_pen = SelectObject(mem, pen as _);
        let old_brush = SelectObject(mem, GetStockObject(NULL_BRUSH));
        if let Some(a) = self.mem.area {
            let s = self.area_on_screen(a);
            Rectangle(mem, s.left, s.top, s.right, s.bottom);
        }

        // Vorschau im Seitenverhältnis des Etiketts
        let pv = self.rect(PREVIEW);
        let (x, y, w, h) = logic::fit_in(
            pv.right - pv.left,
            pv.bottom - pv.top,
            self.printer.width.max(1) as usize,
            self.printer.height.max(1) as usize,
        );
        let label = RECT { left: pv.left + x, top: pv.top + y, right: pv.left + x + w, bottom: pv.top + y + h };
        let white = CreateSolidBrush(rgb(255, 255, 255));
        FillRect(mem, &label, white);
        DeleteObject(white as _);
        if self.preview_img.w > 0 {
            let (ix, iy, iw, ih) = logic::fit_in(w, h, self.preview_img.w, self.preview_img.h);
            pdf::draw_image(mem, &self.preview_img, label.left + ix, label.top + iy, iw, ih);
        }
        let thin = CreatePen(PS_SOLID, 1, rgb(120, 120, 120));
        SelectObject(mem, thin as _);
        Rectangle(mem, label.left - 1, label.top - 1, label.right + 1, label.bottom + 1);

        BitBlt(hdc, 0, 0, client.right, client.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_pen);
        SelectObject(mem, old_brush);
        SelectObject(mem, old_bmp);
        DeleteObject(pen as _);
        DeleteObject(thin as _);
        DeleteObject(bmp as _);
        DeleteDC(mem);
    }

    /// Nur den gewählten Bereich in Druckerauflösung darstellen und drucken.
    fn print(&self) -> Result<()> {
        let area = self.mem.area.context("Bitte zuerst mit der Maus einen Rahmen um das Etikett ziehen.")?;
        let rot = self.rotation();
        // Größe des Ausschnitts in Punkten, gedreht wie auf dem Etikett
        let cw = (area[2] - area[0]).abs() * self.view_img.w as f64 / self.view_scale;
        let ch = (area[3] - area[1]).abs() * self.view_img.h as f64 / self.view_scale;
        let (cw, ch) = if rot % 180 == 90 { (ch, cw) } else { (cw, ch) };
        let scale = (self.printer.width as f64 / cw.max(1.0))
            .min(self.printer.height as f64 / ch.max(1.0))
            .clamp(1.0, MAX_PRINT_SCALE);
        let page = self.pdf.render_page(&self.path, self.page, scale as f32)?;
        let mut img = page.crop(area).rotate(rot);
        if self.mem.sharpen {
            img.sharpen(THRESHOLD);
        }
        self.printer.print(&img, &format!("{} (Etikett)", self.doc_name))?;
        log_info!("Etikett gedruckt: {} -> {}", self.path.display(), self.printer_name);
        Ok(())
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
                st.mem.rotation = if sel == 0 { None } else { Some((sel - 1) * 90) };
                st.update_preview();
            });
        }
        (IDC_SHARPEN, BN_CLICKED) => {
            with(|st| {
                st.mem.sharpen = send(hwnd, IDC_SHARPEN, BM_GETCHECK, 0, 0) == 1;
                st.update_preview();
            });
        }
        (IDOK, _) => {
            set_text(hwnd, IDC_STATUS, "Wird gedruckt …");
            let result = with(|st| {
                let r = st.print();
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
                    ui::message(&format!("Das Etikett wurde nicht gedruckt:\n{e:#}"), true);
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
            if with(|st| PtInRect(&st.page_rect, pt) != 0).unwrap_or(false) {
                SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
                1
            } else {
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_pos(lp);
            let started = with(|st| {
                if PtInRect(&st.page_rect, POINT { x, y }) == 0 {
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
            "Es ist kein Drucker mit Versandetikett eingerichtet.\n\n\
             In den Einstellungen bei einem Drucker „Versandetikett“ einschalten und einen Etikettendrucker wählen."
        );
    };
    if p.label_printer.trim().is_empty() {
        bail!("Bei „{}“ ist kein Etikettendrucker gewählt (Einstellungen → Versandetikett).", p.name);
    }
    Ok(p)
}

/// Befehl `etikett DATEI [--drucker-id N]`: Fenster zur Bereichsauswahl öffnen.
pub fn run(file: &str, printer_id: Option<u8>) -> Result<i32> {
    let path = PathBuf::from(file);
    if !path.is_file() {
        bail!("PDF nicht gefunden: {}", path.display());
    }
    let p = find_printer(printer_id)?;
    let pdf = PdfPrinter::new()?;
    let printer = LabelPrinter::open(&p.label_printer, &p.label_paper)
        .with_context(|| format!("Etikettendrucker „{}“", p.label_printer))?;
    let doc_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    open_window(Label {
        hwnd: null_mut(),
        font: null_mut(),
        dpi: 1.0,
        doc_name,
        key: p.id.to_string(),
        mem: load_memory(&p.id.to_string()),
        pdf,
        printer,
        printer_name: p.label_printer.clone(),
        page: 0,
        pages: 1,
        view_img: Image::default(),
        view_scale: 1.0,
        page_rect: RECT { left: 0, top: 0, right: 0, bottom: 0 },
        preview_img: Image::default(),
        drag: None,
        path,
    }, &p)?;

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
        let title = wide(&format!("{APP_NAME} – Versandetikett drucken ({})", p.name));
        let hwnd =
            CreateWindowExW(0, class.as_ptr(), title.as_ptr(), style, x, y, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            DeleteObject(st.font as _);
            bail!("Das Etikett-Fenster konnte nicht erstellt werden.");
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

        ctl(
            "STATIC",
            "Mit der Maus einen Rahmen um das Versandetikett ziehen. Der Bereich wird gemerkt.",
            0,
            (12, 16, 600, 20),
            IDC_LABEL,
        );
        ctl("BUTTON", "◀", WS_TABSTOP, (620, 10, 32, 28), IDC_PREV);
        ctl("STATIC", "", 0, (658, 16, 80, 20), IDC_PAGE);
        ctl("BUTTON", "▶", WS_TABSTOP, (744, 10, 32, 28), IDC_NEXT);

        ctl("STATIC", "Etikett-Vorschau", 0, (PANEL_X, 12, PANEL_W, 20), IDC_LABEL);
        let format = if p.label_paper.trim().is_empty() { "Standardformat" } else { p.label_paper.as_str() };
        ctl("STATIC", &format!("{}\n{format}", p.label_printer), 0, (PANEL_X, 466, PANEL_W, 40), IDC_INFO);
        ctl("STATIC", "Drehung:", 0, (PANEL_X, 518, 64, 20), IDC_LABEL);
        ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, (PANEL_X + 68, 514, 150, 200), IDC_ROTATION);
        ctl("BUTTON", "Schwarz/Weiß schärfen (Barcode)", WS_TABSTOP | BS_AUTOCHECKBOX, (PANEL_X, 548, PANEL_W, 22), IDC_SHARPEN);
        ctl("BUTTON", "Etikett drucken", WS_TABSTOP | BS_DEFPUSHBUTTON, (PANEL_X, 588, PANEL_W, 42), IDOK);
        ctl("BUTTON", "Schließen", WS_TABSTOP, (PANEL_X, 638, PANEL_W, 30), IDCANCEL);
        ctl("STATIC", "", 0, (PANEL_X, 680, PANEL_W, 60), IDC_STATUS);

        for r in ROTATIONS {
            let w = wide(r);
            SendMessageW(item(hwnd, IDC_ROTATION), CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        SendMessageW(item(hwnd, IDC_ROTATION), CB_SETCURSEL, rotation_index(st.mem.rotation), 0);
        SendMessageW(item(hwnd, IDC_SHARPEN), BM_SETCHECK, st.mem.sharpen as usize, 0);

        let loaded = st.load_page();
        LABEL.with(|s| *s.borrow_mut() = Some(st));
        if let Err(e) = loaded {
            DestroyWindow(hwnd);
            return Err(e);
        }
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
    }
}
