//! Meldungen und Konsole.

use crate::config::APP_NAME;
use crate::util::wide;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_SETFOREGROUND, MB_TOPMOST,
};

static CONSOLE: AtomicBool = AtomicBool::new(false);

/// Für Kommandozeilen-Aufrufe: Ausgaben in die aufrufende Konsole statt in Fenster.
pub fn attach_console() {
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        if !h.is_null() && h != INVALID_HANDLE_VALUE {
            CONSOLE.store(true, Ordering::Relaxed);
        } else if AttachConsole(ATTACH_PARENT_PROCESS) != 0 {
            CONSOLE.store(true, Ordering::Relaxed);
        }
    }
}

pub fn has_console() -> bool {
    CONSOLE.load(Ordering::Relaxed)
}

/// Keine Fenster anzeigen (Konsole vorhanden oder ETIKETTENDRUCK_NO_GUI gesetzt, z. B. im Build-Test).
pub fn no_gui() -> bool {
    has_console() || std::env::var_os("ETIKETTENDRUCK_NO_GUI").is_some()
}

pub fn message(text: &str, error: bool) {
    if no_gui() {
        if error {
            eprintln!("{text}");
        } else {
            println!("{text}");
        }
        return;
    }
    let icon = if error { MB_ICONERROR } else { MB_ICONINFORMATION };
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide(APP_NAME).as_ptr(),
            icon | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}
