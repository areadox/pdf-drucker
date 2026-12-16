//! Kleine Helfer für Formular-Fenster (Win32): Steuerelemente anlegen, Texte lesen und setzen,
//! Auswahllisten, modale Nachrichtenschleife und Rückfragen.

use crate::config::APP_NAME;
use crate::util::wide;
use anyhow::{bail, Result};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateFontIndirectW, DeleteObject, UpdateWindow, HFONT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SystemParametersInfoForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DispatchMessageW, GetDlgItem, GetMessageW, GetSystemMetrics,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW, LoadCursorW, LoadImageW, MessageBoxW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetCursor, SetForegroundWindow, SetWindowTextW, ShowWindow,
    TranslateMessage, HMENU, IDC_ARROW, IDC_WAIT, IDYES, IMAGE_ICON, LR_DEFAULTCOLOR, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_YESNO, MB_YESNOCANCEL, MSG, NONCLIENTMETRICSW,
    SM_CXSCREEN, SM_CYSCREEN, SPI_GETNONCLIENTMETRICS, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WM_QUIT, WM_SETFONT,
    WNDCLASSW, WNDPROC, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

pub const BS_DEFPUSHBUTTON: u32 = 0x0001;
pub const BS_AUTOCHECKBOX: u32 = 0x0003;
pub const CBS_DROPDOWNLIST: u32 = 0x0003;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const ES_PASSWORD: u32 = 0x0020;
pub const BM_GETCHECK: u32 = 0x00F0;
pub const BM_SETCHECK: u32 = 0x00F1;
pub const CB_ADDSTRING: u32 = 0x0143;
pub const CB_GETCURSEL: u32 = 0x0147;
pub const CB_RESETCONTENT: u32 = 0x014B;
pub const CB_SETCURSEL: u32 = 0x014E;
pub const EM_SETCUEBANNER: u32 = 0x1501;
pub const BN_CLICKED: u32 = 0;
pub const CBN_SELCHANGE: u32 = 1;
pub const IDOK: i32 = 1;
pub const IDCANCEL: i32 = 2;
pub const ID_LABEL: i32 = 0xFFFF;

thread_local! {
    static KLASSEN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

pub struct Form {
    pub hwnd: HWND,
    pub font: HFONT,
    /// Faktor für die Bildschirmauflösung (1.0 = 96 dpi)
    pub dpi: f64,
}

pub fn sc(dpi: f64, v: i32) -> i32 {
    (v as f64 * dpi).round() as i32
}

impl Form {
    /// Legt ein Fenster mit `w` × `h` logischen Pixeln Innenfläche an, mittig über `parent`
    /// (oder dem Bildschirm). Es ist noch unsichtbar – nach dem Füllen [`Form::zeigen`] rufen.
    pub fn neu(class: &str, title: &str, parent: HWND, w: i32, h: i32, wndproc: WNDPROC, dialog: bool) -> Result<Form> {
        unsafe {
            let hinst = GetModuleHandleW(null());
            let class_w = wide(class);
            let neu = KLASSEN.with(|k| k.borrow_mut().insert(class.to_string()));
            if neu {
                let mut wc: WNDCLASSW = std::mem::zeroed();
                wc.lpfnWndProc = wndproc;
                wc.hInstance = hinst;
                wc.lpszClassName = class_w.as_ptr();
                wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
                wc.hbrBackground = 16usize as _; // COLOR_BTNFACE + 1
                wc.hIcon = LoadImageW(hinst, 1usize as *const u16, IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR) as _;
                RegisterClassW(&wc);
            }
            let dpi_raw = GetDpiForSystem().max(96);
            let dpi = dpi_raw as f64 / 96.0;
            let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
            ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
            SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, ncm.cbSize, &mut ncm as *mut _ as *mut _, 0, dpi_raw);
            let font = CreateFontIndirectW(&ncm.lfMessageFont);

            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN | if dialog { 0 } else { WS_MINIMIZEBOX };
            let ex: WINDOW_EX_STYLE = if dialog { WS_EX_DLGMODALFRAME } else { 0 };
            let mut rect = RECT { left: 0, top: 0, right: sc(dpi, w), bottom: sc(dpi, h) };
            AdjustWindowRectEx(&mut rect, style, 0, ex);
            let (ww, wh) = (rect.right - rect.left, rect.bottom - rect.top);
            let (x, y) = if parent.is_null() {
                ((GetSystemMetrics(SM_CXSCREEN) - ww) / 2, (GetSystemMetrics(SM_CYSCREEN) - wh) / 2)
            } else {
                let mut pr: RECT = std::mem::zeroed();
                GetWindowRect(parent, &mut pr);
                (pr.left + (pr.right - pr.left - ww) / 2, pr.top + (pr.bottom - pr.top - wh) / 2)
            };
            let hwnd = CreateWindowExW(
                ex,
                class_w.as_ptr(),
                wide(title).as_ptr(),
                style,
                x.max(0),
                y.max(0),
                ww,
                wh,
                parent,
                null_mut(),
                hinst,
                null(),
            );
            if hwnd.is_null() {
                DeleteObject(font as _);
                bail!("{}", crate::i18n::t("Das Fenster konnte nicht erstellt werden.", "The window could not be created."));
            }
            Ok(Form { hwnd, font, dpi })
        }
    }

    pub fn ctl(&self, class: &str, text: &str, style: u32, r: (i32, i32, i32, i32), id: i32) -> HWND {
        let d = self.dpi;
        // „&“ ist in Knöpfen und Beschriftungen ein Tastenkürzel-Zeichen
        let text = if class == "EDIT" { text.to_string() } else { text.replace('&', "&&") };
        unsafe {
            let c = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(&text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                sc(d, r.0),
                sc(d, r.1),
                sc(d, r.2),
                sc(d, r.3),
                self.hwnd,
                id as usize as HMENU,
                GetModuleHandleW(null()),
                null(),
            );
            SendMessageW(c, WM_SETFONT, self.font as WPARAM, 1);
            c
        }
    }

    /// Beschriftung, senkrecht passend zu einem Eingabefeld in Zeile `y`.
    pub fn label(&self, text: &str, x: i32, y: i32, w: i32) {
        self.ctl("STATIC", text, 0, (x, y + 4, w, 20), ID_LABEL);
    }

    /// Überschrift eines Abschnitts.
    pub fn header(&self, text: &str, x: i32, y: i32, w: i32) {
        self.ctl("STATIC", text, 0, (x, y, w, 20), ID_LABEL);
    }

    pub fn edit(&self, id: i32, x: i32, y: i32, w: i32, passwort: bool) -> HWND {
        let style = WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL | if passwort { ES_PASSWORD } else { 0 };
        self.ctl("EDIT", "", style, (x, y, w, 24), id)
    }

    pub fn combo(&self, id: i32, x: i32, y: i32, w: i32) -> HWND {
        self.ctl("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST, (x, y, w, 320), id)
    }

    pub fn button(&self, id: i32, text: &str, r: (i32, i32, i32, i32), standard: bool) -> HWND {
        self.ctl("BUTTON", text, WS_TABSTOP | if standard { BS_DEFPUSHBUTTON } else { 0 }, r, id)
    }

    pub fn check(&self, id: i32, text: &str, x: i32, y: i32, w: i32) -> HWND {
        self.ctl("BUTTON", text, WS_TABSTOP | BS_AUTOCHECKBOX, (x, y + 2, w, 22), id)
    }

    pub fn zeigen(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOW);
            SetForegroundWindow(self.hwnd);
        }
    }

    pub fn font_freigeben(&self) {
        unsafe { DeleteObject(self.font as _) };
    }
}

pub fn item(hwnd: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(hwnd, id) }
}

pub fn send(hwnd: HWND, id: i32, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { SendMessageW(item(hwnd, id), msg, wp, lp) }
}

pub fn set_text(hwnd: HWND, id: i32, s: &str) {
    unsafe { SetWindowTextW(item(hwnd, id), wide(s).as_ptr()) };
}

/// Text einer Beschriftung oder eines Knopfs („&“ wird angezeigt, nicht als Tastenkürzel).
pub fn set_label(hwnd: HWND, id: i32, s: &str) {
    set_text(hwnd, id, &s.replace('&', "&&"));
}

pub fn get_text(hwnd: HWND, id: i32) -> String {
    unsafe {
        let h = item(hwnd, id);
        let len = GetWindowTextLengthW(h).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n]).trim().to_string()
    }
}

pub fn cue(hwnd: HWND, id: i32, text: &str) {
    let w = wide(text);
    send(hwnd, id, EM_SETCUEBANNER, 1, w.as_ptr() as LPARAM);
}

pub fn fill_combo<S: AsRef<str>>(hwnd: HWND, id: i32, items: &[S], sel: Option<usize>) {
    send(hwnd, id, CB_RESETCONTENT, 0, 0);
    for s in items {
        let w = wide(s.as_ref());
        send(hwnd, id, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    send(hwnd, id, CB_SETCURSEL, sel.unwrap_or(usize::MAX), 0);
}

pub fn combo_index(hwnd: HWND, id: i32) -> Option<usize> {
    usize::try_from(send(hwnd, id, CB_GETCURSEL, 0, 0)).ok()
}

pub fn set_combo(hwnd: HWND, id: i32, sel: Option<usize>) {
    send(hwnd, id, CB_SETCURSEL, sel.unwrap_or(usize::MAX), 0);
}

pub fn get_check(hwnd: HWND, id: i32) -> bool {
    send(hwnd, id, BM_GETCHECK, 0, 0) == 1
}

pub fn set_check(hwnd: HWND, id: i32, on: bool) {
    send(hwnd, id, BM_SETCHECK, on as usize, 0);
}

pub fn sichtbar(hwnd: HWND, id: i32, on: bool) {
    unsafe { ShowWindow(item(hwnd, id), if on { SW_SHOW } else { SW_HIDE }) };
}

/// Sanduhr zeigen und das Fenster neu zeichnen (vor einer längeren Netzwerkanfrage).
pub fn bitte_warten(hwnd: HWND) {
    unsafe {
        SetCursor(LoadCursorW(null_mut(), IDC_WAIT));
        UpdateWindow(hwnd);
    }
}

fn box_(parent: HWND, text: &str, flags: u32) -> i32 {
    unsafe { MessageBoxW(parent, wide(text).as_ptr(), wide(APP_NAME).as_ptr(), flags) }
}

pub fn info(parent: HWND, text: &str) {
    box_(parent, text, MB_ICONINFORMATION);
}

pub fn warnung(parent: HWND, text: &str) {
    box_(parent, text, MB_ICONWARNING);
}

pub fn fehler(parent: HWND, text: &str) {
    box_(parent, text, MB_ICONERROR);
}

pub fn ja_nein(parent: HWND, text: &str) -> bool {
    box_(parent, text, MB_ICONQUESTION | MB_YESNO) == IDYES
}

/// Ja / Nein / Abbrechen: Some(true) = Ja, Some(false) = Nein, None = Abbrechen.
pub fn ja_nein_abbrechen(parent: HWND, text: &str) -> Option<bool> {
    match box_(parent, text, MB_ICONQUESTION | MB_YESNOCANCEL) {
        IDYES => Some(true),
        7 => Some(false), // IDNO
        _ => None,
    }
}

/// Modale Schleife: `parent` gesperrt, bis `fertig()` wahr ist. Ein WM_QUIT wird an die äußere
/// Schleife weitergereicht.
pub fn modal(parent: HWND, hwnd: HWND, fertig: impl Fn() -> bool) {
    unsafe {
        if !parent.is_null() {
            EnableWindow(parent, 0);
        }
        let mut msg: MSG = std::mem::zeroed();
        while !fertig() {
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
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
        if !parent.is_null() {
            EnableWindow(parent, 1);
            SetForegroundWindow(parent);
        }
    }
}

/// Webseite im Standardbrowser öffnen.
pub fn link_oeffnen(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    unsafe {
        ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

/// Ordner im Explorer öffnen.
pub fn ordner_oeffnen(pfad: &std::path::Path) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let _ = std::fs::create_dir_all(pfad);
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(pfad.as_os_str()).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}
