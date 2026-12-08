//! Einstellungsfenster: bis zu fünf PDF-Drucker anlegen, umbenennen, entfernen und konfigurieren.
//!
//! Läuft im Haupt-Thread der Tray-App (oder eigenständig über den Befehl "einstellungen").

use crate::config::{self, Config, PrintOut, PrinterConfig, APP_NAME, MAX_DIRS, MAX_PRINTERS, MAX_PRINTS};
use crate::i18n::t;
use crate::util::wide;
use crate::{install, logic, spooler, ui};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, Once};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateFontIndirectW, DeleteObject, HFONT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SystemParametersInfoForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetDlgItem, GetMessageW,
    GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW, LoadCursorW, LoadImageW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow,
    TranslateMessage, HMENU, IDC_ARROW, IMAGE_ICON, LR_DEFAULTCOLOR, MSG, NONCLIENTMETRICSW, SM_CXSCREEN,
    SM_CYSCREEN, SPI_GETNONCLIENTMETRICS, SW_RESTORE, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_SETFONT,
    WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE, WS_VSCROLL,
};

/// Wird nach dem Speichern aufgerufen (Tray startet dann den Empfang für neue Drucker).
pub type Hook = Arc<dyn Fn() + Send + Sync>;

// Steuerelemente
const IDOK: i32 = 1;
const IDCANCEL: i32 = 2;
const IDC_LIST: i32 = 101;
const IDC_ADD: i32 = 102;
const IDC_REMOVE: i32 = 103;
const IDC_NAME: i32 = 110;
const IDC_DIRS: i32 = 111;
const IDC_DIR_ADD: i32 = 112;
const IDC_DIR_EDIT: i32 = 117;
const IDC_DIR_REMOVE: i32 = 118;
const IDC_PATTERN: i32 = 113;
const IDC_OPEN: i32 = 114;
const IDC_PRINT: i32 = 115;
/// Zeilen der Ausdrucke: Drucker, Papierfach, Anzahl (je + Zeilennummer)
const IDC_ROW_PRN: i32 = 130;
const IDC_ROW_TRAY: i32 = 140;
const IDC_ROW_COPIES: i32 = 150;
/// Höchste Anzahl je Ausdruck
const MAX_COPIES: usize = 9;
const IDC_SAVE: i32 = 120;
const IDC_CLOSE: i32 = 121;
const IDC_STATUS: i32 = 122;
const IDC_LABEL_ON: i32 = 123;
const IDC_LABEL_PRN: i32 = 124;
const IDC_LABEL_PAPER: i32 = 125;
const IDC_STAMP_PAPER: i32 = 126;
const IDC_LABEL: i32 = 0xFFFF;

// Stile und Meldungen der Standard-Steuerelemente
const ES_AUTOHSCROLL: u32 = 0x0080;
const BS_DEFPUSHBUTTON: u32 = 0x0001;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const LBS_NOTIFY: u32 = 0x0001;
const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const EM_SETSEL: u32 = 0x00B1;
const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETCURSEL: u32 = 0x0186;
const LB_GETCURSEL: u32 = 0x0188;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const BN_CLICKED: u32 = 0;
const CBN_SELCHANGE: u32 = 1;
const LBN_SELCHANGE: u32 = 1;
const LBN_DBLCLK: u32 = 2;

const CLASS: &str = "PDFAblageSettingsWnd";

struct Settings {
    hwnd: HWND,
    font: HFONT,
    cfg: Arc<Mutex<Config>>,
    on_saved: Option<Hook>,
    standalone: bool,
    working: Vec<PrinterConfig>,
    current: usize,
    /// Echte Drucker für die Ausdrucke (in den Zeilen ab Index 2: 0 = kein Ausdruck,
    /// 1 = Windows-Standarddrucker)
    targets: Vec<String>,
    /// Papierfächer je Ausdruck-Zeile (in der Auswahl ab Index 1: 0 = automatisch)
    row_trays: Vec<Vec<String>>,
    /// Speicherorte des gewählten Druckers (erster = Hauptordner)
    dirs: Vec<String>,
    /// Auswahl für den Etikettendrucker und dessen Papierformate (Index 0 = Standardformat)
    label_printers: Vec<String>,
    label_papers: Vec<String>,
}

thread_local! {
    static SETTINGS: RefCell<Option<Settings>> = const { RefCell::new(None) };
}

/// Führt `f` mit dem Fensterzustand aus (nicht, wenn er gerade anderweitig benutzt wird).
fn with<R>(f: impl FnOnce(&mut Settings) -> R) -> Option<R> {
    SETTINGS.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn item(hwnd: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(hwnd, id) }
}

fn send(hwnd: HWND, id: i32, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { SendMessageW(item(hwnd, id), msg, wp, lp) }
}

fn text(hwnd: HWND, id: i32) -> String {
    unsafe {
        let h = item(hwnd, id);
        let len = GetWindowTextLengthW(h).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

fn set_text(hwnd: HWND, id: i32, s: &str) {
    unsafe { SetWindowTextW(item(hwnd, id), wide(s).as_ptr()) };
}

fn checked(hwnd: HWND, id: i32) -> bool {
    send(hwnd, id, BM_GETCHECK, 0, 0) == 1
}

fn set_checked(hwnd: HWND, id: i32, on: bool) {
    send(hwnd, id, BM_SETCHECK, on as usize, 0);
}

fn enable(hwnd: HWND, id: i32, on: bool) {
    unsafe { EnableWindow(item(hwnd, id), on as i32) };
}

impl Settings {
    /// Felder des gewählten Druckers in die Arbeitskopie übernehmen.
    fn store(&mut self) {
        let h = self.hwnd;
        let prints = self.read_prints();
        let Some(p) = self.working.get_mut(self.current) else { return };
        p.name = text(h, IDC_NAME).trim().to_string();
        let dirs = self.dirs.clone();
        p.set_dirs(&dirs);
        p.filename_pattern = text(h, IDC_PATTERN).trim().to_string();
        p.open_after_save = checked(h, IDC_OPEN);
        p.print_after_save = checked(h, IDC_PRINT);
        p.prints = prints;
        p.print_printer = p.prints.first().map(|o| o.printer.clone()).unwrap_or_default();
        p.label = checked(h, IDC_LABEL_ON);
        let sel = send(h, IDC_LABEL_PRN, CB_GETCURSEL, 0, 0);
        p.label_printer = if sel < 0 { String::new() } else { self.label_printers.get(sel as usize).cloned().unwrap_or_default() };
        let sel = send(h, IDC_LABEL_PAPER, CB_GETCURSEL, 0, 0);
        p.label_paper = if sel <= 0 { String::new() } else { self.label_papers.get(sel as usize - 1).cloned().unwrap_or_default() };
        let sel = send(h, IDC_STAMP_PAPER, CB_GETCURSEL, 0, 0);
        p.stamp_paper = if sel <= 0 { String::new() } else { self.label_papers.get(sel as usize - 1).cloned().unwrap_or_default() };
    }

    /// Ausdrucke aus den Zeilen lesen (Zeilen mit „kein Ausdruck“ entfallen).
    fn read_prints(&self) -> Vec<PrintOut> {
        let h = self.hwnd;
        let mut out = Vec::new();
        for i in 0..MAX_PRINTS {
            let row = i as i32;
            let sel = send(h, IDC_ROW_PRN + row, CB_GETCURSEL, 0, 0);
            if sel <= 0 {
                continue;
            }
            let printer = if sel == 1 { String::new() } else { self.targets.get(sel as usize - 2).cloned().unwrap_or_default() };
            let t = send(h, IDC_ROW_TRAY + row, CB_GETCURSEL, 0, 0);
            let tray = if t <= 0 {
                String::new()
            } else {
                self.row_trays.get(i).and_then(|v| v.get(t as usize - 1)).cloned().unwrap_or_default()
            };
            let copies = (send(h, IDC_ROW_COPIES + row, CB_GETCURSEL, 0, 0).max(0) + 1) as u8;
            out.push(PrintOut { printer, tray, copies });
        }
        out
    }

    /// Papierfächer des Druckers der Zeile `row` eintragen und `wanted` auswählen.
    fn fill_trays(&mut self, row: usize, wanted: &str) {
        let h = self.hwnd;
        let id = IDC_ROW_TRAY + row as i32;
        let sel = send(h, IDC_ROW_PRN + row as i32, CB_GETCURSEL, 0, 0);
        let printer = match sel {
            s if s <= 0 => None,
            1 => spooler::default_printer(),
            s => self.targets.get(s as usize - 2).cloned(),
        };
        let mut trays: Vec<String> =
            printer.map(|p| spooler::bins(&p).into_iter().map(|(_, n)| n).collect()).unwrap_or_default();
        if !wanted.is_empty() && !trays.iter().any(|t| t == wanted) {
            trays.push(wanted.to_string());
        }
        send(h, id, CB_RESETCONTENT, 0, 0);
        let auto = wide(t("Fach: automatisch", "Tray: automatic"));
        send(h, id, CB_ADDSTRING, 0, auto.as_ptr() as LPARAM);
        for t in &trays {
            let w = wide(t);
            send(h, id, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        let pos = trays.iter().position(|t| t == wanted).map_or(0, |i| i + 1);
        send(h, id, CB_SETCURSEL, pos, 0);
        if let Some(v) = self.row_trays.get_mut(row) {
            *v = trays;
        }
    }

    /// Ausdruck-Zeilen mit den Einträgen `prints` füllen.
    fn fill_prints(&mut self, prints: &[PrintOut]) {
        let h = self.hwnd;
        let default = spooler::default_printer().unwrap_or_else(|| "–".into());
        self.row_trays = vec![Vec::new(); MAX_PRINTS];
        for i in 0..MAX_PRINTS {
            let row = i as i32;
            let out = prints.get(i);
            send(h, IDC_ROW_PRN + row, CB_RESETCONTENT, 0, 0);
            let first = [
                t("– kein Ausdruck –", "– no printout –").to_string(),
                tr!("Windows-Standarddrucker ({default})", "Windows default printer ({default})"),
            ];
            for name in first.iter().chain(self.targets.iter()) {
                let w = wide(name);
                send(h, IDC_ROW_PRN + row, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            }
            let sel = match out {
                None => 0,
                Some(o) if o.printer.is_empty() => 1,
                Some(o) => self.targets.iter().position(|t| *t == o.printer).map_or(1, |i| i + 2),
            };
            send(h, IDC_ROW_PRN + row, CB_SETCURSEL, sel, 0);
            send(h, IDC_ROW_COPIES + row, CB_RESETCONTENT, 0, 0);
            for n in 1..=MAX_COPIES {
                let w = wide(&format!("{n}×"));
                send(h, IDC_ROW_COPIES + row, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            }
            let copies = out.map_or(1, |o| o.copies.clamp(1, MAX_COPIES as u8)) as usize;
            send(h, IDC_ROW_COPIES + row, CB_SETCURSEL, copies - 1, 0);
            self.fill_trays(i, out.map_or("", |o| o.tray.as_str()));
        }
    }

    /// Ausdruck-Zeilen nur bei eingeschaltetem Ausdruck bedienbar; leere Zeilen ohne Fach/Anzahl.
    fn update_print_controls(&self) {
        let h = self.hwnd;
        let on = checked(h, IDC_PRINT);
        for row in 0..MAX_PRINTS as i32 {
            let used = send(h, IDC_ROW_PRN + row, CB_GETCURSEL, 0, 0) > 0;
            enable(h, IDC_ROW_PRN + row, on);
            enable(h, IDC_ROW_TRAY + row, on && used);
            enable(h, IDC_ROW_COPIES + row, on && used);
        }
    }

    /// Papierformate des Etikettendruckers eintragen und `wanted` (Paketschein) bzw.
    /// `wanted_stamp` (Internetmarken) auswählen.
    fn fill_papers(&mut self, printer: &str, wanted: &str, wanted_stamp: &str) {
        let h = self.hwnd;
        let mut papers: Vec<String> = if printer.is_empty() {
            Vec::new()
        } else {
            spooler::papers(printer).into_iter().map(|(_, n)| n).collect()
        };
        for w in [wanted, wanted_stamp] {
            if !w.is_empty() && !papers.iter().any(|p| p == w) {
                papers.push(w.to_string());
            }
        }
        for (id, first, want) in [
            (IDC_LABEL_PAPER, t("Standardformat des Druckers", "Printer's default size"), wanted),
            (IDC_STAMP_PAPER, t("wie Paketschein", "same as shipping label"), wanted_stamp),
        ] {
            send(h, id, CB_RESETCONTENT, 0, 0);
            let first = wide(first);
            send(h, id, CB_ADDSTRING, 0, first.as_ptr() as LPARAM);
            for p in &papers {
                let w = wide(p);
                send(h, id, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            }
            let sel = papers.iter().position(|p| p == want).map_or(0, |i| i + 1);
            send(h, id, CB_SETCURSEL, sel, 0);
        }
        self.label_papers = papers;
    }

    /// Anderer Etikettendrucker gewählt: dessen Formate laden, passendes DHL-Format vorschlagen.
    fn label_printer_changed(&mut self) {
        let sel = send(self.hwnd, IDC_LABEL_PRN, CB_GETCURSEL, 0, 0);
        let printer = if sel < 0 { String::new() } else { self.label_printers.get(sel as usize).cloned().unwrap_or_default() };
        let names: Vec<String> = spooler::papers(&printer).into_iter().map(|(_, n)| n).collect();
        let guess = logic::guess_label_paper(&names).unwrap_or_default();
        let stamp = logic::guess_stamp_paper(&names).unwrap_or_default();
        self.fill_papers(&printer, &guess, &stamp);
    }

    fn update_label_controls(&self) {
        let on = checked(self.hwnd, IDC_LABEL_ON);
        enable(self.hwnd, IDC_LABEL_PRN, on);
        enable(self.hwnd, IDC_LABEL_PAPER, on);
        enable(self.hwnd, IDC_STAMP_PAPER, on);
    }

    /// Felder mit dem gewählten Drucker füllen.
    fn load(&mut self) {
        let h = self.hwnd;
        let Some(p) = self.working.get(self.current).cloned() else { return };
        set_text(h, IDC_NAME, &p.name);
        self.dirs = p.all_dirs();
        self.refresh_dirs(0);
        set_text(h, IDC_PATTERN, &p.filename_pattern);
        set_checked(h, IDC_OPEN, p.open_after_save);
        set_checked(h, IDC_PRINT, p.print_after_save);
        set_checked(h, IDC_LABEL_ON, p.label);

        // Druckerauswahl: Standarddrucker + echte Drucker (keine PDF-Ablage-Drucker)
        let own: Vec<String> = self.working.iter().map(|w| w.name.clone()).collect();
        let saved_own: Vec<String> = self.cfg.lock().map(|c| c.printers.iter().map(|w| w.name.clone()).collect()).unwrap_or_default();
        let mut targets: Vec<String> = spooler::list_printers(None)
            .into_iter()
            .filter(|n| !own.iter().chain(saved_own.iter()).any(|o| o.eq_ignore_ascii_case(n)))
            .collect();
        for o in &p.prints {
            if !o.printer.is_empty() && !targets.contains(&o.printer) {
                targets.push(o.printer.clone());
            }
        }
        self.targets = targets.clone();
        self.fill_prints(&p.prints);
        self.update_print_controls();

        // Etikettendrucker: dieselben echten Drucker
        let mut label_printers = targets.clone();
        if !p.label_printer.is_empty() && !label_printers.contains(&p.label_printer) {
            label_printers.push(p.label_printer.clone());
        }
        send(h, IDC_LABEL_PRN, CB_RESETCONTENT, 0, 0);
        for t in &label_printers {
            let w = wide(t);
            send(h, IDC_LABEL_PRN, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        let label_sel = label_printers.iter().position(|t| *t == p.label_printer);
        send(h, IDC_LABEL_PRN, CB_SETCURSEL, label_sel.map_or(usize::MAX, |i| i), 0);
        self.label_printers = label_printers;
        self.fill_papers(if label_sel.is_some() { &p.label_printer } else { "" }, &p.label_paper, &p.stamp_paper);
        self.update_label_controls();
        self.targets = targets;
    }

    /// Liste links neu aufbauen, Knöpfe freigeben/sperren.
    fn refresh(&mut self) {
        let h = self.hwnd;
        send(h, IDC_LIST, LB_RESETCONTENT, 0, 0);
        for p in &self.working {
            let label = wide(if p.name.is_empty() { t("(ohne Namen)", "(no name)") } else { &p.name });
            send(h, IDC_LIST, LB_ADDSTRING, 0, label.as_ptr() as LPARAM);
        }
        send(h, IDC_LIST, LB_SETCURSEL, self.current, 0);
        enable(h, IDC_ADD, self.working.len() < MAX_PRINTERS);
        enable(h, IDC_REMOVE, self.working.len() > 1);
    }

    /// Liste der Speicherorte neu aufbauen und `sel` auswählen.
    fn refresh_dirs(&mut self, sel: usize) {
        let h = self.hwnd;
        send(h, IDC_DIRS, LB_RESETCONTENT, 0, 0);
        for (i, d) in self.dirs.iter().enumerate() {
            let label = if i == 0 { tr!("{d}   (Hauptordner)", "{d}   (main folder)") } else { d.clone() };
            let w = wide(&label);
            send(h, IDC_DIRS, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        if !self.dirs.is_empty() {
            send(h, IDC_DIRS, LB_SETCURSEL, sel.min(self.dirs.len() - 1), 0);
        }
        enable(h, IDC_DIR_ADD, self.dirs.len() < MAX_DIRS);
        enable(h, IDC_DIR_EDIT, !self.dirs.is_empty());
        enable(h, IDC_DIR_REMOVE, self.dirs.len() > 1);
    }

    fn selected_dir(&self) -> Option<usize> {
        let sel = send(self.hwnd, IDC_DIRS, LB_GETCURSEL, 0, 0);
        (sel >= 0 && (sel as usize) < self.dirs.len()).then_some(sel as usize)
    }

    fn add(&mut self, label: bool) {
        self.store();
        let Some(id) = Config::free_id(&self.working) else { return };
        let mut p = PrinterConfig::new(id);
        let mut n = id;
        while self.working.iter().any(|w| w.name.eq_ignore_ascii_case(&p.name)) {
            n += 1;
            p = PrinterConfig { id, ..PrinterConfig::new(n) };
        }
        if label {
            // Versandetikett-Drucker: Name, Dateiname, Etikettendrucker und Format vorschlagen
            let taken = |name: &str| self.working.iter().any(|w| w.name.eq_ignore_ascii_case(name));
            p.name = (1..=MAX_PRINTERS + 1)
                .map(|i| {
                    let base = t("DHL-Etikett", "DHL label");
                    if i == 1 { base.to_string() } else { format!("{base} {i}") }
                })
                .find(|n| !taken(n))
                .unwrap_or_else(|| p.name.clone());
            p.filename_pattern = "{datum}_{uhrzeit}_DHL_{titel}.pdf".into();
            p.label = true;
            let own: Vec<String> = self.working.iter().map(|w| w.name.clone()).collect();
            p.label_printer = spooler::list_printers(None)
                .into_iter()
                .filter(|n| !own.iter().any(|o| o.eq_ignore_ascii_case(n)))
                .find(|n| logic::looks_like_label_printer(n))
                .unwrap_or_default();
            let papers: Vec<String> = spooler::papers(&p.label_printer).into_iter().map(|(_, n)| n).collect();
            p.label_paper = logic::guess_label_paper(&papers).unwrap_or_default();
            p.stamp_paper = logic::guess_stamp_paper(&papers).unwrap_or_default();
        }
        self.working.push(p);
        self.current = self.working.len() - 1;
        self.refresh();
        self.load();
        unsafe {
            SetFocus(item(self.hwnd, IDC_NAME));
        }
        send(self.hwnd, IDC_NAME, EM_SETSEL, 0, -1);
    }

    fn remove_current(&mut self) {
        if self.working.len() <= 1 {
            return;
        }
        self.working.remove(self.current);
        self.current = self.current.min(self.working.len() - 1);
        self.refresh();
        self.load();
    }
}

fn validate(working: &[PrinterConfig], saved: &Config) -> Result<(), String> {
    let mut names: Vec<&str> = Vec::new();
    for p in working {
        config::validate_printer_name(&p.name)?;
        if names.iter().any(|n| n.eq_ignore_ascii_case(&p.name)) {
            return Err(tr!("Der Name „{}“ ist doppelt vergeben.", "The name “{}” is used twice.", p.name));
        }
        names.push(&p.name);
        if p.all_dirs().is_empty() {
            return Err(tr!("Bitte für „{}“ mindestens einen Speicherort angeben.", "Please enter at least one location for “{}”.", p.name));
        }
        if let Some(msg) = logic::pattern_problem(&p.filename_pattern) {
            return Err(tr!("„{}“: {msg}", "“{}”: {msg}", p.name));
        }
        if p.print_after_save && p.prints.is_empty() {
            return Err(tr!(
                "„{}“: Bitte mindestens einen Drucker für den Ausdruck wählen.",
                "“{}”: Please choose at least one printer for the printout.",
                p.name
            ));
        }
        if p.label && p.label_printer.trim().is_empty() {
            return Err(tr!(
                "„{}“: Bitte für das Versandetikett einen Etikettendrucker wählen.",
                "“{}”: Please choose a label printer for the shipping label.",
                p.name
            ));
        }
        // Name darf nicht zu einem fremden Drucker gehören
        if let Some(port) = spooler::port_name(&p.name) {
            if !config::is_our_port(&port) && !saved.is_own_printer(&p.name) {
                return Err(tr!(
                    "Der Name „{}“ gehört bereits zu einem anderen Drucker.",
                    "The name “{}” already belongs to another printer.",
                    p.name
                ));
            }
        }
    }
    for p in working {
        let own = |name: &str| working.iter().any(|o| o.name.eq_ignore_ascii_case(name));
        if p.label && own(&p.label_printer) {
            return Err(tr!(
                "„{}“: Der Etikettendrucker darf kein PDF-Ablage-Drucker sein.",
                "“{}”: The label printer must not be a PDF-Ablage printer.",
                p.name
            ));
        }
        if p.print_after_save && p.prints.iter().any(|o| own(&o.printer)) {
            return Err(tr!(
                "„{}“ kann nicht auf einen PDF-Ablage-Drucker ausdrucken (Endlosschleife).",
                "“{}” cannot print to a PDF-Ablage printer (endless loop).",
                p.name
            ));
        }
    }
    Ok(())
}

fn save() {
    let Some((hwnd, working, cfg, hook)) = with(|st| {
        st.store();
        (st.hwnd, st.working.clone(), st.cfg.clone(), st.on_saved.clone())
    }) else {
        return;
    };
    let old = cfg.lock().map(|c| c.clone()).unwrap_or_default();
    if let Err(msg) = validate(&working, &old) {
        ui::message(&msg, true);
        return;
    }
    let mut new = old.clone();
    new.printers = working;
    if let Err(e) = config::save(&new) {
        ui::message(&tr!("Einstellungen konnten nicht gespeichert werden:\n{e:#}", "Settings could not be saved:\n{e:#}"), true);
        return;
    }
    if let Ok(mut c) = cfg.lock() {
        *c = new.clone();
    }
    log_info!("Einstellungen gespeichert ({} Drucker)", new.printers.len());
    if let Some(hook) = hook {
        hook();
    }

    let pairs = |c: &Config| c.printers.iter().map(|p| (p.id, p.name.to_lowercase())).collect::<Vec<_>>();
    let needs_sync = pairs(&old) != pairs(&new) || !install::windows_problems(&new).is_empty();
    let status = if !needs_sync {
        t("Gespeichert.", "Saved.")
    } else if ui::run_elevated("sync") {
        install::note_sync_started();
        t("Gespeichert. Die Drucker werden jetzt in Windows eingerichtet …", "Saved. The printers are now being set up in Windows …")
    } else {
        t(
            "Gespeichert, aber noch nicht in Windows übernommen (Administratorrechte nötig). \
             Nachholen über „Drucker prüfen / reparieren …“ im Tray-Menü.",
            "Saved, but not yet applied in Windows (administrator rights needed). \
             Do it later via “Check / repair printers …” in the tray menu.",
        )
    };
    set_text(hwnd, IDC_STATUS, status);
    with(|st| st.refresh());
}

fn pick_folder(start: &str) -> Option<String> {
    rfd::FileDialog::new()
        .set_title(t("Speicherort für PDFs wählen", "Choose a location for PDFs"))
        .set_directory(start)
        .pick_folder()
        .map(|f| f.to_string_lossy().into_owned())
}

/// Speicherort hinzufügen (`index` = None) oder ändern.
fn edit_dir(index: Option<usize>) {
    let Some((start, others)) = with(|st| {
        let start = index
            .and_then(|i| st.dirs.get(i).cloned())
            .or_else(|| st.dirs.first().cloned())
            .unwrap_or_default();
        let others: Vec<String> =
            st.dirs.iter().enumerate().filter(|(i, _)| Some(*i) != index).map(|(_, d)| d.clone()).collect();
        (start, others)
    }) else {
        return;
    };
    // Dialog außerhalb des Fensterzustands öffnen (er hat eine eigene Nachrichtenschleife)
    let Some(folder) = pick_folder(&start) else { return };
    if others.iter().any(|d| config::same_dir(d, &folder)) {
        ui::message(&tr!("„{folder}“ ist bereits ein Speicherort dieses Druckers.", "“{folder}” is already a location of this printer."), true);
        return;
    }
    with(|st| {
        let sel = match index {
            Some(i) if i < st.dirs.len() => {
                st.dirs[i] = folder;
                i
            }
            _ => {
                if st.dirs.len() >= MAX_DIRS {
                    return;
                }
                st.dirs.push(folder);
                st.dirs.len() - 1
            }
        };
        st.refresh_dirs(sel);
    });
}

fn remove_dir() {
    with(|st| {
        if st.dirs.len() <= 1 {
            return;
        }
        if let Some(i) = st.selected_dir() {
            st.dirs.remove(i);
            st.refresh_dirs(i.saturating_sub(1));
        }
    });
}

fn close(hwnd: HWND) {
    let dirty = with(|st| {
        st.store();
        let saved = st.cfg.lock().map(|c| c.printers.clone()).unwrap_or_default();
        st.working != saved
    })
    .unwrap_or(false);
    if dirty && !ui::ask(t("Die Änderungen wurden noch nicht gespeichert.\n\nTrotzdem schließen?", "The changes have not been saved yet.\n\nClose anyway?"), APP_NAME) {
        return;
    }
    unsafe { DestroyWindow(hwnd) };
}

fn on_command(hwnd: HWND, id: i32, code: u32) {
    match (id, code) {
        (IDC_LIST, LBN_SELCHANGE) => {
            with(|st| {
                let sel = send(st.hwnd, IDC_LIST, LB_GETCURSEL, 0, 0);
                if sel >= 0 && (sel as usize) < st.working.len() && sel as usize != st.current {
                    st.store();
                    st.current = sel as usize;
                    st.refresh();
                    st.load();
                }
            });
        }
        (IDC_ADD, BN_CLICKED) => {
            let can_add = with(|st| st.working.len() < MAX_PRINTERS).unwrap_or(false);
            if can_add {
                let label = ui::ask(
                    t(
                        "Soll der neue Drucker Versandetiketten drucken?\n\n\
                         Ja: z. B. für DHL – nach dem Speichern wählen Sie auf der PDF den Etikettbereich, \
                         und nur dieser wird auf einem Etikettendrucker (z. B. DYMO) gedruckt. Internetmarken der Post werden erkannt und einzeln auf Etiketten gedruckt.\n\n\
                         Nein: normaler PDF-Drucker.",
                        "Should the new printer print shipping labels?\n\n\
                         Yes: e.g. for DHL – after saving you select the label area on the PDF, \
                         and only that area is printed on a label printer (e.g. DYMO). Deutsche Post Internetmarken (stamps) are detected and printed one per label.\n\n\
                         No: a normal PDF printer.",
                    ),
                    t("Drucker hinzufügen", "Add printer"),
                );
                with(|st| st.add(label));
            }
        }
        (IDC_PRINT, BN_CLICKED) => {
            with(|st| {
                // Eingeschaltet, aber noch kein Drucker gewählt: Standarddrucker vorschlagen
                if checked(hwnd, IDC_PRINT) && send(hwnd, IDC_ROW_PRN, CB_GETCURSEL, 0, 0) <= 0 {
                    send(hwnd, IDC_ROW_PRN, CB_SETCURSEL, 1, 0);
                    st.fill_trays(0, "");
                }
                st.update_print_controls();
            });
        }
        (id, CBN_SELCHANGE) if (IDC_ROW_PRN..IDC_ROW_PRN + MAX_PRINTS as i32).contains(&id) => {
            with(|st| {
                st.fill_trays((id - IDC_ROW_PRN) as usize, "");
                st.update_print_controls();
            });
        }
        (IDC_LABEL_ON, BN_CLICKED) => {
            with(|st| st.update_label_controls());
        }
        (IDC_LABEL_PRN, CBN_SELCHANGE) => {
            with(|st| st.label_printer_changed());
        }
        (IDC_REMOVE, BN_CLICKED) => {
            let name = with(|st| st.working.get(st.current).map(|p| p.name.clone())).flatten();
            if let Some(name) = name {
                let q = format!(
                    "Drucker „{name}“ entfernen?\n\nEr wird beim Speichern auch aus Windows entfernt. \
                     Die bereits gespeicherten PDFs bleiben erhalten."
                );
                if ui::ask(&q, APP_NAME) {
                    with(|st| st.remove_current());
                }
            }
        }
        (IDC_DIR_ADD, BN_CLICKED) => edit_dir(None),
        (IDC_DIR_EDIT, BN_CLICKED) | (IDC_DIRS, LBN_DBLCLK) => {
            if let Some(i) = with(|st| st.selected_dir()).flatten() {
                edit_dir(Some(i));
            }
        }
        (IDC_DIR_REMOVE, BN_CLICKED) => remove_dir(),
        (IDC_SAVE, BN_CLICKED) | (IDOK, _) => save(),
        (IDC_CLOSE, BN_CLICKED) | (IDCANCEL, _) => close(hwnd),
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
            close(hwnd);
            0
        }
        WM_DESTROY => {
            let st = SETTINGS.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.take()));
            if let Some(st) = st {
                DeleteObject(st.font as _);
                if st.standalone {
                    PostQuitMessage(0);
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Für die Nachrichtenschleife: Tab, Enter und Esc im Einstellungsfenster.
pub fn is_dialog_message(msg: &MSG) -> bool {
    let hwnd = SETTINGS.with(|s| s.try_borrow().ok().and_then(|g| g.as_ref().map(|st| st.hwnd)));
    match hwnd {
        Some(h) => unsafe { IsDialogMessageW(h, msg) != 0 },
        None => false,
    }
}

/// Öffnet das Einstellungsfenster (oder holt es nach vorne, wenn es schon offen ist).
pub fn open(cfg: Arc<Mutex<Config>>, on_saved: Option<Hook>, standalone: bool) {
    let existing = SETTINGS.with(|s| s.try_borrow().ok().and_then(|g| g.as_ref().map(|st| st.hwnd)));
    if let Some(h) = existing {
        unsafe {
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
        return;
    }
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

        let dpi = GetDpiForSystem().max(96);
        let s = dpi as f64 / 96.0;
        let sc = |v: i32| (v as f64 * s).round() as i32;

        let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
        ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, ncm.cbSize, &mut ncm as *mut _ as *mut _, 0, dpi);
        let font = CreateFontIndirectW(&ncm.lfMessageFont);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rect = RECT { left: 0, top: 0, right: sc(660), bottom: sc(602) };
        AdjustWindowRectEx(&mut rect, style, 0, 0);
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let x = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2).max(0);
        let y = ((GetSystemMetrics(SM_CYSCREEN) - h) / 2).max(0);
        let title = wide(&tr!("{APP_NAME} – Einstellungen", "{APP_NAME} – Settings"));
        let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), style, x, y, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            log_error!("Einstellungsfenster konnte nicht erstellt werden.");
            return;
        }

        let ctl = |class: &str, text: &str, style: u32, ex: u32, r: (i32, i32, i32, i32), id: i32| {
            let c = CreateWindowExW(
                ex,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                sc(r.0),
                sc(r.1),
                sc(r.2),
                sc(r.3),
                hwnd,
                id as usize as HMENU,
                hinst,
                null(),
            );
            SendMessageW(c, WM_SETFONT, font as WPARAM, 1);
            c
        };

        // Links: Druckerliste
        ctl("STATIC", t("PDF-Drucker (höchstens 5):", "PDF printers (at most 5):"), 0, 0, (12, 12, 190, 18), IDC_LABEL);
        ctl("LISTBOX", "", WS_TABSTOP | WS_VSCROLL | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT, WS_EX_CLIENTEDGE, (12, 32, 190, 516), IDC_LIST);
        ctl("BUTTON", t("Hinzufügen", "Add"), WS_TABSTOP, 0, (12, 556, 93, 28), IDC_ADD);
        ctl("BUTTON", t("Entfernen", "Remove"), WS_TABSTOP, 0, (109, 556, 93, 28), IDC_REMOVE);

        // Rechts: Einstellungen des gewählten Druckers
        let x = 220;
        ctl("STATIC", t("Name des Druckers (so erscheint er beim Drucken):", "Printer name (as shown when printing):"), 0, 0, (x, 12, 428, 18), IDC_LABEL);
        ctl("EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE, (x, 32, 428, 24), IDC_NAME);
        ctl("STATIC", t("Speicherorte (bis zu 5 – die PDF wird in allen gespeichert):", "Locations (up to 5 – the PDF is saved in all of them):"), 0, 0, (x, 66, 428, 18), IDC_LABEL);
        ctl("LISTBOX", "", WS_TABSTOP | WS_VSCROLL | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT, WS_EX_CLIENTEDGE, (x, 86, 338, 98), IDC_DIRS);
        ctl("BUTTON", t("Hinzufügen …", "Add …"), WS_TABSTOP, 0, (x + 344, 86, 84, 28), IDC_DIR_ADD);
        ctl("BUTTON", t("Ändern …", "Change …"), WS_TABSTOP, 0, (x + 344, 121, 84, 28), IDC_DIR_EDIT);
        ctl("BUTTON", t("Entfernen", "Remove"), WS_TABSTOP, 0, (x + 344, 156, 84, 28), IDC_DIR_REMOVE);
        ctl("STATIC", t("Dateiname (Platzhalter: {titel} {datum} {uhrzeit} {programm}):", "File name (placeholders: {title} {date} {time} {program}):"), 0, 0, (x, 196, 428, 18), IDC_LABEL);
        ctl("EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE, (x, 216, 428, 24), IDC_PATTERN);
        ctl("BUTTON", t("PDF nach dem Speichern öffnen (aus dem Hauptordner)", "Open the PDF after saving (from the main folder)"), WS_TABSTOP | BS_AUTOCHECKBOX, 0, (x, 252, 428, 22), IDC_OPEN);
        ctl("BUTTON", t("PDF zusätzlich ausdrucken (z. B. Briefpapier, Durchschlag, Ablage):", "Also print the PDF (e.g. letterhead, copy, file copy):"), WS_TABSTOP | BS_AUTOCHECKBOX, 0, (x, 280, 428, 22), IDC_PRINT);
        for row in 0..MAX_PRINTS as i32 {
            let y = 306 + row * 30;
            ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, 0, (x + 20, y, 206, 240), IDC_ROW_PRN + row);
            ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, 0, (x + 232, y, 140, 240), IDC_ROW_TRAY + row);
            ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, 0, (x + 378, y, 50, 240), IDC_ROW_COPIES + row);
        }
        ctl("BUTTON", t("Versandetikett (z. B. DHL): Etikettbereich wählen und drucken auf:", "Shipping label (e.g. DHL): select the label area and print on:"), WS_TABSTOP | BS_AUTOCHECKBOX, 0, (x, 430, 428, 22), IDC_LABEL_ON);
        ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, 0, (x + 20, 456, 230, 240), IDC_LABEL_PRN);
        ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, 0, (x + 256, 456, 172, 240), IDC_LABEL_PAPER);
        ctl("STATIC", t("Internetmarken (einzeln) auf Format:", "Stamps (Internetmarke, one each) on size:"), 0, 0, (x + 20, 491, 232, 18), IDC_LABEL);
        ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, 0, (x + 256, 488, 172, 240), IDC_STAMP_PAPER);

        // Unten
        ctl("STATIC", "", 0, 0, (x, 524, 428, 20), IDC_STATUS);
        ctl("BUTTON", t("Speichern", "Save"), WS_TABSTOP | BS_DEFPUSHBUTTON, 0, (x + 254, 556, 84, 28), IDC_SAVE);
        ctl("BUTTON", t("Schließen", "Close"), WS_TABSTOP, 0, (x + 344, 556, 84, 28), IDC_CLOSE);

        let working = cfg.lock().map(|c| c.printers.clone()).unwrap_or_default();
        SETTINGS.with(|s| {
            *s.borrow_mut() = Some(Settings {
                hwnd,
                font,
                cfg,
                on_saved,
                standalone,
                working,
                current: 0,
                targets: Vec::new(),
                row_trays: vec![Vec::new(); MAX_PRINTS],
                dirs: Vec::new(),
                label_printers: Vec::new(),
                label_papers: Vec::new(),
            })
        });
        with(|st| {
            st.refresh();
            st.load();
        });
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(item(hwnd, IDC_LIST));
    }
}

/// Einstellungen ohne laufende Tray-App (Befehl "einstellungen").
pub fn run_standalone() {
    open(Arc::new(Mutex::new(config::load())), None, true);
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if is_dialog_message(&msg) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
