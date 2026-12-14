//! Zugriff auf die Windows-Druckerverwaltung: Druckerliste, Papierformate, Papierfächer.

use crate::util::{from_wide_ptr, wide};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Graphics::Printing::{
    ClosePrinter, EnumPrintersW, GetDefaultPrinterW, GetPrinterW, OpenPrinterW, PRINTER_INFO_2W, PRINTER_INFO_4W,
};

const PRINTER_ENUM_LOCAL: u32 = 0x0000_0002;
const PRINTER_ENUM_CONNECTIONS: u32 = 0x0000_0004;

/// Ruft eine "zweimal aufrufen"-Funktion der Druck-API auf (erst Größe, dann Daten).
/// Gibt den (ausgerichteten) Puffer und die Anzahl der Einträge zurück.
fn two_pass(f: impl Fn(*mut u8, u32, &mut u32, &mut u32) -> i32) -> Option<(Vec<u64>, u32)> {
    let mut needed = 0u32;
    let mut count = 0u32;
    f(null_mut(), 0, &mut needed, &mut count);
    for _ in 0..3 {
        if needed == 0 {
            return Some((Vec::new(), 0));
        }
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let cb = needed;
        if f(buf.as_mut_ptr() as *mut u8, cb, &mut needed, &mut count) != 0 {
            return Some((buf, count));
        }
    }
    None
}

pub struct Printer(*mut c_void);

impl Printer {
    pub fn open(name: &str) -> Option<Printer> {
        let w = wide(name);
        let mut h: *mut c_void = null_mut();
        let ok = unsafe { OpenPrinterW(w.as_ptr(), &mut h, null()) };
        if ok == 0 || h.is_null() {
            None
        } else {
            Some(Printer(h))
        }
    }

    pub fn handle(&self) -> *mut c_void {
        self.0
    }

    /// Anschluss (Port) des Druckers.
    fn port(&self) -> Option<String> {
        let h = self.0;
        let (buf, _) = two_pass(|p, cb, need, _| unsafe { GetPrinterW(h, 2, p, cb, need) })?;
        if buf.is_empty() {
            return None;
        }
        let info = unsafe { &*(buf.as_ptr() as *const PRINTER_INFO_2W) };
        Some(unsafe { from_wide_ptr(info.pPortName) })
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        unsafe {
            ClosePrinter(self.0);
        }
    }
}

fn port_name(name: &str) -> Option<String> {
    Printer::open(name)?.port()
}

/// Alle installierten Drucker (lokal und Netzwerk), alphabetisch.
pub fn list_printers() -> Vec<String> {
    let Some((buf, count)) = two_pass(|p, cb, need, ret| unsafe {
        EnumPrintersW(PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS, null(), 4, p, cb, need, ret)
    }) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let infos = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, count as usize) };
    let mut names: Vec<String> = infos.iter().map(|p| unsafe { from_wide_ptr(p.pPrinterName) }).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names.retain(|n| !n.is_empty());
    names
}

/// Papierformate des Druckers aus dem Treiber: (Nummer, Name), z. B. (240, "2166659 DHL Labels").
pub fn papers(printer: &str) -> Vec<(u16, String)> {
    use windows_sys::Win32::Storage::Xps::{DC_PAPERNAMES, DC_PAPERS};
    capability_names(printer, DC_PAPERS, DC_PAPERNAMES, 64)
}

/// Größe des Papierformats Nummer `id` in Zehntelmillimetern (Breite, Höhe).
pub fn paper_size(printer: &str, id: u16) -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Storage::Xps::{DeviceCapabilitiesW, DC_PAPERSIZE, DC_PAPERS};
    let name = wide(printer);
    let port = port_name(printer).map(|p| wide(&p));
    let port_ptr = port.as_ref().map_or(null(), |p| p.as_ptr());
    unsafe {
        let n = DeviceCapabilitiesW(name.as_ptr(), port_ptr, DC_PAPERS, null_mut(), null());
        if n <= 0 {
            return None;
        }
        let mut ids = vec![0u16; n as usize];
        let mut sizes = vec![POINT { x: 0, y: 0 }; n as usize];
        if DeviceCapabilitiesW(name.as_ptr(), port_ptr, DC_PAPERS, ids.as_mut_ptr(), null()) != n
            || DeviceCapabilitiesW(name.as_ptr(), port_ptr, DC_PAPERSIZE, sizes.as_mut_ptr() as *mut u16, null()) != n
        {
            return None;
        }
        ids.iter().position(|&i| i == id).map(|i| (sizes[i].x, sizes[i].y)).filter(|&(w, h)| w > 0 && h > 0)
    }
}

/// Papierfächer des Druckers aus dem Treiber: (Nummer, Name), z. B. (258, "Fach 2").
pub fn bins(printer: &str) -> Vec<(u16, String)> {
    use windows_sys::Win32::Storage::Xps::{DC_BINNAMES, DC_BINS};
    capability_names(printer, DC_BINS, DC_BINNAMES, 24)
}

/// Standarddrucker von Windows.
pub fn default_printer() -> Option<String> {
    let mut size = 0u32;
    unsafe { GetDefaultPrinterW(null_mut(), &mut size) };
    if size == 0 {
        return None;
    }
    let mut buf = vec![0u16; size as usize];
    if unsafe { GetDefaultPrinterW(buf.as_mut_ptr(), &mut size) } == 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

/// Nummern und Namen einer Treiber-Fähigkeit (Papierformate, Fächer). `name_len`: Länge eines
/// Namens im Puffer (64 bei Formaten, 24 bei Fächern).
fn capability_names(printer: &str, ids_cap: u16, names_cap: u16, name_len: usize) -> Vec<(u16, String)> {
    use windows_sys::Win32::Storage::Xps::DeviceCapabilitiesW;
    if printer.trim().is_empty() {
        return Vec::new();
    }
    let name = wide(printer);
    let port = port_name(printer).map(|p| wide(&p));
    let port_ptr = port.as_ref().map_or(null(), |p| p.as_ptr());
    unsafe {
        let n = DeviceCapabilitiesW(name.as_ptr(), port_ptr, ids_cap, null_mut(), null());
        let m = DeviceCapabilitiesW(name.as_ptr(), port_ptr, names_cap, null_mut(), null());
        if n <= 0 || m != n {
            return Vec::new();
        }
        let n = n as usize;
        let mut ids = vec![0u16; n];
        let mut names = vec![0u16; n * name_len];
        if DeviceCapabilitiesW(name.as_ptr(), port_ptr, ids_cap, ids.as_mut_ptr(), null()) <= 0
            || DeviceCapabilitiesW(name.as_ptr(), port_ptr, names_cap, names.as_mut_ptr(), null()) <= 0
        {
            return Vec::new();
        }
        ids.into_iter()
            .zip(names.chunks_exact(name_len))
            .map(|(id, raw)| {
                let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
                (id, String::from_utf16_lossy(&raw[..end]).trim().to_string())
            })
            .filter(|(_, n)| !n.is_empty())
            .collect()
    }
}
