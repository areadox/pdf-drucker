//! PDF ausdrucken: Seiten mit pdfium rendern und über die Windows-Druckschnittstelle (GDI) ausgeben.

use crate::logic::{self, Image};
use crate::i18n::t;
use crate::spooler;
use crate::util::wide;
use anyhow::{anyhow, bail, Context, Result};
use pdfium_render::prelude::*;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, GetDeviceCaps, SetBrushOrgEx, SetStretchBltMode, StretchDIBits, BITMAPINFO, CCHFORMNAME,
    DEVMODEW, DIB_RGB_COLORS, DMORIENT_LANDSCAPE, DMORIENT_PORTRAIT, DM_FORMNAME, DM_IN_BUFFER, DM_ORIENTATION, DM_OUT_BUFFER,
    DM_DEFAULTSOURCE, DM_PAPERLENGTH, DM_PAPERSIZE, DM_PAPERWIDTH, HALFTONE, HDC,
    HORZRES, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, SRCCOPY,
    VERTRES,
};
use windows_sys::Win32::Graphics::Printing::DocumentPropertiesW;
use windows_sys::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};

const MAX_DPI: i32 = 300;

fn pe<E: std::fmt::Debug>(e: E) -> anyhow::Error {
    anyhow!("{e:?}")
}

struct Dc(HDC);
impl Drop for Dc {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.0);
        }
    }
}

pub struct PdfPrinter {
    pdfium: Pdfium,
}

impl PdfPrinter {
    /// Lädt pdfium.dll aus dem Programmordner.
    pub fn new() -> Result<Self> {
        let exe = std::env::current_exe()?;
        let dir = exe.parent().context(t("Programmordner unbekannt", "Program folder unknown"))?.to_path_buf();
        let bindings = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir))
            .or_else(|_| Pdfium::bind_to_system_library())
            .map_err(|e| anyhow!("{}", tr!("pdfium.dll konnte nicht geladen werden ({e:?})", "pdfium.dll could not be loaded ({e:?})")))?;
        Ok(Self { pdfium: Pdfium::new(bindings) })
    }

    pub fn page_count(&self, path: &Path) -> Result<usize> {
        let doc = self.pdfium.load_pdf_from_file(path, None).map_err(pe)?;
        Ok(doc.pages().len() as usize)
    }

    /// Größe der Seite `index` in Punkten (1/72 Zoll) und die Seitenzahl des Dokuments.
    /// `data`: die PDF im Speicher (siehe [`read_pdf`]).
    pub fn page_size(&self, data: &[u8], index: usize) -> Result<((f32, f32), usize)> {
        let doc = self.load(data)?;
        let page = doc.pages().get(index as u16).map_err(pe)?;
        Ok(((page.width().value, page.height().value), doc.pages().len() as usize))
    }

    /// Stellt die Seite `index` mit `scale` Pixeln je Punkt dar.
    pub fn render_page(&self, data: &[u8], index: usize, scale: f32) -> Result<Image> {
        let doc = self.load(data)?;
        render(&doc, index, scale)
    }

    /// Stellt die ersten `max` Seiten dar und liest ihren Text (klein geschrieben, leer wenn
    /// keiner lesbar ist) – die PDF wird dafür nur einmal geladen. Nicht darstellbare Seiten
    /// werden übersprungen.
    pub fn scan_pages(&self, data: &[u8], max: usize, scale: f32) -> Result<Vec<(usize, Image, String)>> {
        let doc = self.load(data)?;
        let count = (doc.pages().len() as usize).min(max);
        let mut out = Vec::with_capacity(count);
        for index in 0..count {
            let Ok(img) = render(&doc, index, scale) else { continue };
            let text = doc
                .pages()
                .get(index as u16)
                .ok()
                .and_then(|p| p.text().ok().map(|t| t.all().to_lowercase()))
                .unwrap_or_default();
            out.push((index, img, text));
        }
        Ok(out)
    }

    fn load<'a>(&'a self, data: &'a [u8]) -> Result<PdfDocument<'a>> {
        self.pdfium
            .load_pdf_from_byte_slice(data, None)
            .map_err(|e| anyhow!("{}", tr!("PDF konnte nicht geöffnet werden: {e:?}", "PDF could not be opened: {e:?}")))
    }

    /// Druckt alle Seiten der PDF `data` `copies`-mal (sortiert, in einem Auftrag) auf
    /// `printer`, aus dem Papierfach `tray` ("" = automatisch). Gibt die Seitenzahl zurück.
    pub fn print(&self, data: &[u8], printer: &str, tray: &str, copies: u32, doc_name: &str) -> Result<usize> {
        let doc = self.load(data)?;
        let devmode = if tray.trim().is_empty() {
            None
        } else {
            let dm = devmode_with_tray(printer, tray.trim());
            if dm.is_none() {
                log_warn!("Papierfach „{tray}“ bei {printer} nicht gefunden, drucke aus dem Standardfach.");
            }
            dm
        };
        let dc = create_dc(printer, devmode.as_deref())?;

        let caps = |i: u32| unsafe { GetDeviceCaps(dc.0, i as _) };
        let dpi = caps(LOGPIXELSX).min(caps(LOGPIXELSY)).clamp(72, MAX_DPI);
        let (paper_w, paper_h) = (caps(PHYSICALWIDTH), caps(PHYSICALHEIGHT));
        let (off_x, off_y) = (caps(PHYSICALOFFSETX), caps(PHYSICALOFFSETY));
        if paper_w <= 0 || paper_h <= 0 {
            bail!("{}", tr!("Drucker '{printer}' meldet kein Papierformat.", "Printer '{printer}' reports no paper size."));
        }

        let name = wide(doc_name);
        let info = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: name.as_ptr(),
            lpszOutput: null(),
            lpszDatatype: null(),
            fwType: 0,
        };
        if unsafe { StartDocW(dc.0, &info) } <= 0 {
            bail!("{}", tr!("Druckauftrag auf '{printer}' konnte nicht gestartet werden.", "Print job on '{printer}' could not be started."));
        }
        unsafe {
            SetStretchBltMode(dc.0, HALFTONE);
            SetBrushOrgEx(dc.0, 0, 0, null_mut());
        }

        let result = (|| -> Result<usize> {
            let config = PdfRenderConfig::new().scale_page_by_factor(dpi as f32 / 72.0);
            let mut pages = 0;
            let copies = copies.clamp(1, 9);
            for page in (0..copies).flat_map(|_| doc.pages().iter()) {
                let bitmap = page.render_with_config(&config).map_err(pe)?;
                let Some(Image { w, h, px }) = to_image(&bitmap) else {
                    bail!("{}", tr!("Seite {} konnte nicht dargestellt werden.", "Page {} could not be rendered.", pages + 1));
                };
                // Querformat-Seite auf Hochformat-Papier (oder umgekehrt) drehen
                let (w, h, px) = if (w > h) != (paper_w > paper_h) { logic::rotate90(w, h, &px) } else { (w, h, px) };
                let (x, y, dw, dh) = logic::fit_on_paper(paper_w, paper_h, off_x, off_y, w, h);

                let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
                bmi.bmiHeader.biSize = std::mem::size_of_val(&bmi.bmiHeader) as u32;
                bmi.bmiHeader.biWidth = w as i32;
                bmi.bmiHeader.biHeight = -(h as i32); // von oben nach unten
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;

                unsafe {
                    if StartPage(dc.0) <= 0 {
                        bail!("{}", tr!("Seite {} konnte nicht begonnen werden.", "Page {} could not be started.", pages + 1));
                    }
                    let lines = StretchDIBits(
                        dc.0,
                        x,
                        y,
                        dw,
                        dh,
                        0,
                        0,
                        w as i32,
                        h as i32,
                        px.as_ptr() as *const _,
                        &bmi,
                        DIB_RGB_COLORS,
                        SRCCOPY,
                    );
                    if lines == 0 {
                        bail!("{}", tr!("Seite {} konnte nicht an den Drucker übergeben werden.", "Page {} could not be sent to the printer.", pages + 1));
                    }
                    if EndPage(dc.0) <= 0 {
                        bail!("{}", tr!("Seite {} konnte nicht abgeschlossen werden.", "Page {} could not be finished.", pages + 1));
                    }
                }
                pages += 1;
            }
            Ok(pages / copies as usize)
        })();

        match result {
            Ok(pages) => {
                unsafe { EndDoc(dc.0) };
                Ok(pages)
            }
            Err(e) => {
                unsafe { AbortDoc(dc.0) };
                Err(e)
            }
        }
    }
}

/// Liest die PDF in den Speicher. Danach darf die Datei verschoben oder gelöscht werden
/// (z. B. holt Paperless sie aus seinem Eingangsordner ab).
pub fn read_pdf(path: &Path) -> Result<Vec<u8>> {
    let data = std::fs::read(path).with_context(|| tr!("PDF nicht lesbar: {}", "PDF not readable: {}", path.display()))?;
    if data.is_empty() {
        bail!("{}", tr!("Die PDF ist leer: {}", "The PDF is empty: {}", path.display()));
    }
    Ok(data)
}

fn render(doc: &PdfDocument<'_>, index: usize, scale: f32) -> Result<Image> {
    let page = doc.pages().get(index as u16).map_err(pe)?;
    let bitmap = page.render_with_config(&PdfRenderConfig::new().scale_page_by_factor(scale)).map_err(pe)?;
    to_image(&bitmap).with_context(|| tr!("Seite {} konnte nicht dargestellt werden.", "Page {} could not be rendered.", index + 1))
}

/// pdfium-Bild in 32-Bit-Pixel umwandeln (`None` bei leerem oder unvollständigem Bild).
fn to_image(bitmap: &PdfBitmap) -> Option<Image> {
    let (w, h) = (bitmap.width() as usize, bitmap.height() as usize);
    let raw = bitmap.as_raw_bytes();
    let raw: &[u8] = &raw;
    if w == 0 || h == 0 || raw.len() < w * h * 4 {
        return None;
    }
    let stride = raw.len() / h;
    let mut px = Vec::with_capacity(w * h);
    for row in 0..h {
        let line = &raw[row * stride..row * stride + w * 4];
        px.extend(line.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])));
    }
    Some(Image { w, h, px })
}

/// Gibt ein Bild mit StretchDIBits aus (Ziel in Gerätekoordinaten).
///
/// # Safety
/// `dc` muss ein gültiger Gerätekontext sein.
pub unsafe fn draw_image(dc: HDC, img: &Image, x: i32, y: i32, w: i32, h: i32) -> bool {
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of_val(&bmi.bmiHeader) as u32;
    bmi.bmiHeader.biWidth = img.w as i32;
    bmi.bmiHeader.biHeight = -(img.h as i32); // von oben nach unten
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    SetStretchBltMode(dc, HALFTONE);
    SetBrushOrgEx(dc, 0, 0, null_mut());
    StretchDIBits(
        dc,
        x,
        y,
        w,
        h,
        0,
        0,
        img.w as i32,
        img.h as i32,
        img.px.as_ptr() as *const _,
        &bmi,
        DIB_RGB_COLORS,
        SRCCOPY,
    ) != 0
}

/// Drucker mit fest eingestelltem Papierformat, z. B. ein Etikettendrucker mit DHL-Etiketten.
///
/// Der Drucker wird nur für die Abfrage der Größe und für jeden Druck kurz geöffnet und gleich
/// wieder geschlossen: Mehrere gleichzeitig offene Verbindungen zum selben Drucker (Paketschein-
/// und Briefmarkenformat) brachten den DYMO-Treiber in eine Störung.
pub struct LabelPrinter {
    name: String,
    /// Druckereinstellungen mit dem gewählten Format (None = Standard des Druckers)
    devmode: Option<Vec<u64>>,
    /// Bedruckbare Fläche in Gerätepixeln
    pub width: i32,
    pub height: i32,
    /// Auflösung (Punkte je Zoll)
    pub dpi_x: i32,
    pub dpi_y: i32,
}

impl LabelPrinter {
    /// Öffnet `printer` mit dem Papierformat `paper` (Name wie im Treiber, "" = Standard des Druckers).
    pub fn open(printer: &str, paper: &str) -> Result<Self> {
        let devmode = if paper.trim().is_empty() { None } else { devmode_with_paper(printer, paper) };
        if !paper.trim().is_empty() && devmode.is_none() {
            log_warn!("Papierformat „{paper}“ bei {printer} nicht gefunden, nutze das Standardformat.");
        }
        let dc = create_dc(printer, devmode.as_deref())?;
        let caps = |i: u32| unsafe { GetDeviceCaps(dc.0, i as _) };
        let (width, height) = (caps(HORZRES), caps(VERTRES));
        if width <= 0 || height <= 0 {
            bail!("{}", tr!("Drucker '{printer}' meldet kein Papierformat.", "Printer '{printer}' reports no paper size."));
        }
        let (dpi_x, dpi_y) = (caps(LOGPIXELSX).max(72), caps(LOGPIXELSY).max(72));
        let mm = |px: i32, dpi: i32| px as f64 * 25.4 / dpi as f64;
        log_info!(
            "Etikettendrucker {printer}: Format „{}“, bedruckbar {:.0} × {:.0} mm, {dpi_x} dpi",
            if paper.trim().is_empty() { "Standard" } else { paper },
            mm(width, dpi_x),
            mm(height, dpi_y)
        );
        drop(dc);
        Ok(Self { name: printer.to_string(), devmode, width, height, dpi_x, dpi_y })
    }

    /// Druckt `img` zentriert und so groß wie möglich auf eine Seite.
    pub fn print(&self, img: &Image, doc_name: &str) -> Result<()> {
        self.print_pages(std::slice::from_ref(img), false, doc_name)
    }

    /// Druckt jedes Bild auf ein eigenes Etikett, zentriert. `actual_size`: Bilder sind in
    /// Druckerauflösung dargestellt und werden 1:1 gedruckt (nur verkleinert, wenn zu groß).
    pub fn print_pages(&self, imgs: &[Image], actual_size: bool, doc_name: &str) -> Result<()> {
        let name = wide(doc_name);
        let info = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: name.as_ptr(),
            lpszOutput: null(),
            lpszDatatype: null(),
            fwType: 0,
        };
        let printer = &self.name;
        let dc = create_dc(printer, self.devmode.as_deref())?;
        unsafe {
            if StartDocW(dc.0, &info) <= 0 {
                bail!("{}", tr!("Druckauftrag auf '{printer}' konnte nicht gestartet werden.", "Print job on '{printer}' could not be started."));
            }
            for (i, img) in imgs.iter().enumerate() {
                let fits = img.w as i32 <= self.width && img.h as i32 <= self.height;
                let (x, y, w, h) = if actual_size && fits {
                    ((self.width - img.w as i32) / 2, (self.height - img.h as i32) / 2, img.w as i32, img.h as i32)
                } else {
                    logic::fit_in(self.width, self.height, img.w, img.h)
                };
                let ok = StartPage(dc.0) > 0 && draw_image(dc.0, img, x, y, w, h) && EndPage(dc.0) > 0;
                if !ok {
                    AbortDoc(dc.0);
                    bail!("{}", tr!("Etikett {} konnte nicht an '{printer}' übergeben werden.", "Label {} could not be sent to '{printer}'.", i + 1));
                }
            }
            EndDoc(dc.0);
        }
        Ok(())
    }
}

/// Drucker für Briefumschläge: Umschlagformat im Querformat, optional aus einem bestimmten
/// Papierfach. Kennt die Lage der Druckseite, damit eine Internetmarke millimetergenau in der
/// Frankierzone landet.
pub struct EnvelopePrinter {
    name: String,
    devmode: Option<Vec<u64>>,
    /// Auflösung (Punkte je Zoll)
    pub dpi_x: i32,
    pub dpi_y: i32,
    /// Ganze Seite und deren nicht bedruckbarer Rand links/oben, in Gerätepixeln
    pub phys_w: i32,
    pub phys_h: i32,
    pub off_x: i32,
    pub off_y: i32,
    /// Bedruckbare Fläche in Gerätepixeln
    pub width: i32,
    pub height: i32,
}

impl EnvelopePrinter {
    /// Öffnet `printer` mit dem Format `paper` ("" = Standardformat) im Querformat, Papierfach
    /// `tray` ("" = automatisch).
    pub fn open(printer: &str, paper: &str, tray: &str) -> Result<Self> {
        let paper_id = (!paper.trim().is_empty())
            .then(|| spooler::papers(printer).into_iter().find(|(_, n)| n == paper).map(|(id, _)| id))
            .flatten();
        if !paper.trim().is_empty() && paper_id.is_none() {
            log_warn!("Umschlagformat „{paper}“ bei {printer} nicht gefunden, nutze das Standardformat.");
        }
        let size = paper_id.and_then(|id| spooler::paper_size(printer, id));
        let bin = (!tray.trim().is_empty())
            .then(|| spooler::bins(printer).into_iter().find(|(_, n)| n == tray.trim()).map(|(id, _)| id))
            .flatten();
        if !tray.trim().is_empty() && bin.is_none() {
            log_warn!("Papierfach „{tray}“ bei {printer} nicht gefunden, drucke aus dem Standardfach.");
        }
        let devmode = driver_devmode(printer, |d| {
            if let Some(id) = paper_id {
                d.dmFields &= !(DM_PAPERLENGTH | DM_PAPERWIDTH | DM_FORMNAME);
                d.dmFormName = [0; CCHFORMNAME as usize];
                d.dmFields |= DM_PAPERSIZE;
                d.Anonymous1.Anonymous1.dmPaperSize = id as i16;
                if let Some((w, h)) = size {
                    d.dmFields |= DM_PAPERWIDTH | DM_PAPERLENGTH;
                    d.Anonymous1.Anonymous1.dmPaperWidth = w as i16;
                    d.Anonymous1.Anonymous1.dmPaperLength = h as i16;
                }
            }
            d.dmFields |= DM_ORIENTATION;
            d.Anonymous1.Anonymous1.dmOrientation = DMORIENT_LANDSCAPE as i16;
            if let Some(b) = bin {
                d.dmFields |= DM_DEFAULTSOURCE;
                d.Anonymous1.Anonymous1.dmDefaultSource = b as i16;
            }
        });
        let dc = create_dc(printer, devmode.as_deref())?;
        let caps = |i: u32| unsafe { GetDeviceCaps(dc.0, i as _) };
        let (width, height) = (caps(HORZRES), caps(VERTRES));
        if width <= 0 || height <= 0 {
            bail!("{}", tr!("Drucker '{printer}' meldet kein Papierformat.", "Printer '{printer}' reports no paper size."));
        }
        let (dpi_x, dpi_y) = (caps(LOGPIXELSX).max(72), caps(LOGPIXELSY).max(72));
        let (phys_w, phys_h) = (caps(PHYSICALWIDTH).max(width), caps(PHYSICALHEIGHT).max(height));
        let (off_x, off_y) = (caps(PHYSICALOFFSETX).max(0), caps(PHYSICALOFFSETY).max(0));
        drop(dc);
        let p = Self { name: printer.to_string(), devmode, dpi_x, dpi_y, phys_w, phys_h, off_x, off_y, width, height };
        let (w, h) = p.page_mm();
        log_info!(
            "Umschlagdrucker {printer}: Format „{}“, Fach „{}“, Seite {w:.0} × {h:.0} mm, {dpi_x} dpi",
            if paper.trim().is_empty() { "Standard" } else { paper },
            if tray.trim().is_empty() { "automatisch" } else { tray.trim() }
        );
        Ok(p)
    }

    /// Größe der ganzen Seite in mm (so, wie der Drucker sie ausgibt).
    pub fn page_mm(&self) -> (f64, f64) {
        (self.phys_w as f64 * 25.4 / self.dpi_x as f64, self.phys_h as f64 * 25.4 / self.dpi_y as f64)
    }

    /// Rechteck in mm ab der Papierecke → Gerätepixel im bedruckbaren Bereich, notfalls so
    /// verschoben, dass es ganz auf der bedruckbaren Fläche liegt.
    pub fn to_device(&self, x: f64, y: f64, w: f64, h: f64) -> (i32, i32, i32, i32) {
        let px = |mm: f64, dpi: i32| (mm * dpi as f64 / 25.4).round() as i32;
        let (w, h) = (px(w, self.dpi_x).min(self.width), px(h, self.dpi_y).min(self.height));
        let x = (px(x, self.dpi_x) - self.off_x).clamp(0, self.width - w);
        let y = (px(y, self.dpi_y) - self.off_y).clamp(0, self.height - h);
        (x, y, w, h)
    }

    /// Druckt jedes Bild auf einen eigenen Umschlag, an die Stelle (Gerätepixel im bedruckbaren
    /// Bereich, siehe [`EnvelopePrinter::to_device`]).
    pub fn print(&self, items: &[(Image, (i32, i32, i32, i32))], doc_name: &str) -> Result<()> {
        let name = wide(doc_name);
        let info = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: name.as_ptr(),
            lpszOutput: null(),
            lpszDatatype: null(),
            fwType: 0,
        };
        let printer = &self.name;
        let dc = create_dc(printer, self.devmode.as_deref())?;
        unsafe {
            if StartDocW(dc.0, &info) <= 0 {
                bail!("{}", tr!("Druckauftrag auf '{printer}' konnte nicht gestartet werden.", "Print job on '{printer}' could not be started."));
            }
            for (i, (img, (x, y, w, h))) in items.iter().enumerate() {
                let ok = StartPage(dc.0) > 0 && draw_image(dc.0, img, *x, *y, *w, *h) && EndPage(dc.0) > 0;
                if !ok {
                    AbortDoc(dc.0);
                    bail!("{}", tr!("Umschlag {} konnte nicht an '{printer}' übergeben werden.", "Envelope {} could not be sent to '{printer}'.", i + 1));
                }
            }
            EndDoc(dc.0);
        }
        Ok(())
    }
}

/// Gerätekontext für `printer` mit den Einstellungen `devmode` (None = Standard des Druckers).
fn create_dc(printer: &str, devmode: Option<&[u64]>) -> Result<Dc> {
    let dm_ptr = devmode.map_or(null(), |b| b.as_ptr() as *const DEVMODEW);
    let hdc = unsafe { CreateDCW(wide("WINSPOOL").as_ptr(), wide(printer).as_ptr(), null(), dm_ptr) };
    if hdc.is_null() {
        bail!("{}", tr!("Drucker '{printer}' ist nicht erreichbar.", "Printer '{printer}' is not reachable."));
    }
    Ok(Dc(hdc))
}

/// Grundeinstellungen des Treibers (DEVMODE), von `edit` angepasst und vom Treiber geprüft.
fn driver_devmode(printer: &str, edit: impl FnOnce(&mut DEVMODEW)) -> Option<Vec<u64>> {
    let p = spooler::Printer::open(printer)?;
    let name = wide(printer);
    unsafe {
        let size = DocumentPropertiesW(null_mut(), p.handle(), name.as_ptr(), null_mut(), null(), 0);
        if size <= 0 {
            return None;
        }
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let dm = buf.as_mut_ptr() as *mut DEVMODEW;
        if DocumentPropertiesW(null_mut(), p.handle(), name.as_ptr(), dm, null(), DM_OUT_BUFFER) < 0 {
            return None;
        }
        edit(&mut *dm);
        if DocumentPropertiesW(null_mut(), p.handle(), name.as_ptr(), dm, dm, DM_IN_BUFFER | DM_OUT_BUFFER) < 0 {
            return None;
        }
        Some(buf)
    }
}

/// Papierformat (Nummer, Name) aus fertigen Druckereinstellungen.
fn devmode_paper(buf: &[u64]) -> (u16, String) {
    let d = unsafe { &*(buf.as_ptr() as *const DEVMODEW) };
    let id = unsafe { d.Anonymous1.Anonymous1.dmPaperSize } as u16;
    let end = d.dmFormName.iter().position(|&c| c == 0).unwrap_or(CCHFORMNAME as usize);
    (id, String::from_utf16_lossy(&d.dmFormName[..end]))
}

/// Druckereinstellungen (DEVMODE) mit dem Papierformat `paper` im Hochformat.
///
/// Der Formatname (dmFormName) entscheidet bei Treibern wie dem von DYMO, welches Etikett der
/// Drucker erwartet; passt er nicht zur eingelegten Rolle, meldet ein LabelWriter 5XL eine
/// Störung. Treiber übernehmen das Format unterschiedlich, deshalb zwei Wege:
/// 1. Nummer und Größe ohne Namen – der Treiber trägt den passenden Namen selbst ein.
/// 2. Nur der Name.
///
/// Genommen wird der erste Weg, nach dem Treiber den gewünschten Namen meldet.
fn devmode_with_paper(printer: &str, paper: &str) -> Option<Vec<u64>> {
    let paper_id = spooler::papers(printer).into_iter().find(|(_, n)| n == paper)?.0;
    let size = spooler::paper_size(printer, paper_id);
    let form: Vec<u16> = paper.encode_utf16().collect();
    let base = |d: &mut DEVMODEW| {
        d.dmFields &= !(DM_PAPERLENGTH | DM_PAPERWIDTH | DM_FORMNAME | DM_PAPERSIZE);
        d.dmFormName = [0; CCHFORMNAME as usize];
        d.dmFields |= DM_ORIENTATION;
        d.Anonymous1.Anonymous1.dmOrientation = DMORIENT_PORTRAIT as i16;
    };
    let by_number = driver_devmode(printer, |d| {
        base(d);
        d.dmFields |= DM_PAPERSIZE;
        d.Anonymous1.Anonymous1.dmPaperSize = paper_id as i16;
        if let Some((w, h)) = size {
            d.dmFields |= DM_PAPERWIDTH | DM_PAPERLENGTH;
            d.Anonymous1.Anonymous1.dmPaperWidth = w as i16;
            d.Anonymous1.Anonymous1.dmPaperLength = h as i16;
        }
    });
    let ok = |buf: &Option<Vec<u64>>| buf.as_deref().map(devmode_paper).is_some_and(|(id, f)| id == paper_id && f == paper);
    if ok(&by_number) {
        return by_number;
    }
    // Manche Treiber (z. B. DYMO 5XL) melden einen anderen Formatnamen zurück, drucken aber nach
    // der übergebenen Breite und Länge – das reicht: Größe übernommen = Format übernommen
    let size_kept = |buf: &Option<Vec<u64>>| {
        let (Some(b), Some((w, h))) = (buf.as_deref(), size) else { return false };
        let d = unsafe { &*(b.as_ptr() as *const DEVMODEW) };
        let (dw, dh) = unsafe { (d.Anonymous1.Anonymous1.dmPaperWidth, d.Anonymous1.Anonymous1.dmPaperLength) };
        d.dmFields & (DM_PAPERWIDTH | DM_PAPERLENGTH) == (DM_PAPERWIDTH | DM_PAPERLENGTH)
            && (dw as i32 - w).abs() <= 2
            && (dh as i32 - h).abs() <= 2
    };
    if size_kept(&by_number) {
        return by_number;
    }
    let by_name = (form.len() < CCHFORMNAME as usize)
        .then(|| {
            driver_devmode(printer, |d| {
                base(d);
                d.dmFormName[..form.len()].copy_from_slice(&form);
                d.dmFields |= DM_FORMNAME;
            })
        })
        .flatten();
    if ok(&by_name) {
        log_info!("{printer}: Format „{paper}“ über den Namen übergeben.");
        return by_name;
    }
    let report = |b: &Option<Vec<u64>>| {
        b.as_deref().map(devmode_paper).map_or("–".to_string(), |(id, f)| format!("„{f}“ ({id})"))
    };
    log_warn!(
        "{printer}: Treiber übernimmt das Format „{paper}“ ({paper_id}) nicht – per Nummer: {}, per Name: {}. \
         Bitte in den Druckeinstellungen von Windows dieses Format als Standard setzen und in \
         PDF-Ablage „Automatisch (eingelegte Rolle)“ wählen.",
        report(&by_number),
        report(&by_name)
    );
    by_number.or(by_name)
}

/// Druckereinstellungen (DEVMODE) mit dem Papierfach `tray` (Name wie im Treiber).
fn devmode_with_tray(printer: &str, tray: &str) -> Option<Vec<u64>> {
    let bin = spooler::bins(printer).into_iter().find(|(_, n)| n == tray)?.0;
    driver_devmode(printer, |d| {
        d.dmFields |= DM_DEFAULTSOURCE;
        d.Anonymous1.Anonymous1.dmDefaultSource = bin as i16;
    })
}

pub fn write_test_pdf(path: &Path) -> Result<()> {
    std::fs::write(path, logic::test_pdf_bytes()).with_context(|| format!("{} nicht schreibbar", path.display()))
}

/// Prüft PDF-Darstellung und optional einen Testdruck (für den Build und zur Fehlersuche).
pub fn cmd_selftest(printer: Option<String>, result_file: Option<String>) -> Result<i32> {
    use crate::config::{APP_NAME, APP_VERSION};
    let mut lines = vec![format!("{APP_NAME} {APP_VERSION}")];
    let outcome = (|| -> Result<()> {
        let pdf = std::env::temp_dir().join("pdf-ablage-selftest.pdf");
        write_test_pdf(&pdf)?;
        let p = PdfPrinter::new()?;
        lines.push(format!("Darstellung ok: {} Seiten", p.page_count(&pdf)?));
        if let Some(printer) = &printer {
            let n = p.print(&read_pdf(&pdf)?, printer, "", 1, "PDF-Ablage Selbsttest")?;
            lines.push(format!("Druck ok: {n} Seiten an '{printer}'"));
        }
        Ok(())
    })();
    let code = match outcome {
        Ok(()) => 0,
        Err(e) => {
            lines.push(format!("FEHLER: {e:#}"));
            1
        }
    };
    let text = lines.join("\n");
    match result_file {
        Some(f) => std::fs::write(f, &text)?,
        None => crate::ui::message(&text, code != 0),
    }
    Ok(code)
}
