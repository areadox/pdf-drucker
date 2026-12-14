//! Hilfen für UTF-16-Zeichenketten der Windows-API.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// Nullterminierte UTF-16-Zeichenkette für die Windows-API.
pub fn wide<S: AsRef<OsStr> + ?Sized>(s: &S) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// Liest eine nullterminierte UTF-16-Zeichenkette.
///
/// # Safety
/// `p` muss null sein oder auf eine gültige, nullterminierte Zeichenkette zeigen.
pub unsafe fn from_wide_ptr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0;
    while *p.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
}
