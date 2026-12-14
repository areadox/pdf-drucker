//! Reine Logik ohne Windows-Abhängigkeiten (lokal testbar).

use std::path::{Path, PathBuf};

/// Gerätenamen, die Windows nicht als Dateinamen zulässt (auch nicht mit Endung).
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
    "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Macht aus beliebigem Text einen gültigen Windows-Dateinamen (ohne Endung) mit höchstens
/// `max_len` UTF-16-Zeichen (so zählt Windows die Länge).
pub fn safe_name(text: &str, max_len: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let collapsed: String = collapsed
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    let trimmed = collapsed.trim_matches(|c| c == ' ' || c == '.');
    let mut cut = String::new();
    let mut len = 0;
    for c in trimmed.chars() {
        len += c.len_utf16();
        if len > max_len {
            break;
        }
        cut.push(c);
    }
    let cut = cut.trim_end_matches(|c| c == ' ' || c == '.');
    if cut.is_empty() {
        return crate::i18n::t("Druck", "Print").to_string();
    }
    // "CON", "nul.txt" usw. sind unter Windows keine gültigen Dateinamen
    let base = cut.split('.').next().unwrap_or("").trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(base)) {
        return format!("_{cut}");
    }
    cut.to_string()
}

/// Längster erlaubter Dateiname (ohne „.pdf“) für alle Speicherorte: Der vollständige Pfad
/// bleibt unter 260 Zeichen – auch mit Nummer „_9999“ –, damit Explorer, Backup-Programme
/// und ältere Software die Datei problemlos öffnen. Mindestens 20, höchstens 150 Zeichen.
pub fn max_stem_len<S: AsRef<str>>(dirs: &[S]) -> usize {
    const MAX_PATH: usize = 259;
    const RESERVE: usize = 1 + "_9999".len() + ".pdf".len(); // Trenner, Nummer, Endung
    let longest = dirs.iter().map(|d| d.as_ref().trim_end_matches(['\\', '/']).encode_utf16().count()).max().unwrap_or(0);
    MAX_PATH.saturating_sub(longest + RESERVE).clamp(20, 150)
}

/// Legt die fertig geschriebene Datei `part` als `ordner/stem.pdf` ab – oder, wenn es die schon
/// gibt, als `stem_2.pdf`, `stem_3.pdf`, … Eine vorhandene Datei wird nie überschrieben: Der
/// Zielname wird per Hardlink angelegt, und das schlägt fehl, wenn er schon existiert (auch
/// wenn ein anderes Programm ihn gerade erst angelegt hat). Auf Laufwerken ohne Hardlinks
/// (z. B. FAT32, manche NAS) wird stattdessen umbenannt.
pub fn place_file(part: &Path, folder: &Path, stem: &str) -> std::io::Result<PathBuf> {
    for n in 1..=9999u32 {
        let candidate =
            if n == 1 { folder.join(format!("{stem}.pdf")) } else { folder.join(format!("{stem}_{n}.pdf")) };
        if candidate.exists() {
            continue;
        }
        match std::fs::hard_link(part, &candidate) {
            Ok(()) => {
                let _ = std::fs::remove_file(part);
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                if candidate.exists() {
                    continue;
                }
                std::fs::rename(part, &candidate)?;
                return Ok(candidate);
            }
        }
    }
    Err(std::io::Error::other(tr!("Kein freier Dateiname für „{stem}“ gefunden.", "No free file name for “{stem}” found.")))
}

const PREFIXES: [(&str, &str); 3] =
    [("Microsoft Word - ", "Word"), ("Microsoft Excel - ", "Excel"), ("Microsoft PowerPoint - ", "PowerPoint")];
const EXTENSIONS: [&str; 16] = [
    ".pdf", ".docx", ".doc", ".xlsx", ".xls", ".pptx", ".ppt", ".txt", ".html", ".htm", ".odt",
    ".ods", ".rtf", ".jpg", ".jpeg", ".png",
];

/// Bereinigt den Dokumentnamen aus dem Druckauftrag ("Microsoft Word - Rechnung.docx" -> "Rechnung").
pub fn clean_document_name(doc: &str) -> String {
    let mut n = doc.trim();
    for (pre, _) in PREFIXES {
        if let Some(rest) = n.strip_prefix(pre) {
            n = rest;
        }
    }
    for ext in EXTENSIONS {
        let cut = n.len().saturating_sub(ext.len());
        if n.len() > ext.len() && n.is_char_boundary(cut) && n[cut..].eq_ignore_ascii_case(ext) {
            n = &n[..cut];
            break;
        }
    }
    n.trim().to_string()
}

/// Programmname aus dem Dokumentnamen, falls das Programm ihn voranstellt ("Microsoft Word - …").
pub fn program_from_document(doc: &str) -> Option<String> {
    PREFIXES.iter().find(|(pre, _)| doc.trim_start().starts_with(pre)).map(|(_, name)| name.to_string())
}

/// Lesbarer Programmname aus dem Namen der .exe ("WINWORD.EXE" -> "Word", "Lexware.exe" -> "Lexware").
/// `None` für Windows-Bestandteile, die nur „vorne“ liegen, aber nicht drucken (Explorer, Taskleiste …).
pub fn program_from_exe(exe: &str) -> Option<String> {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(exe).trim();
    let stem = if file.len() > 4 && file.is_char_boundary(file.len() - 4) && file[file.len() - 4..].eq_ignore_ascii_case(".exe")
    {
        &file[..file.len() - 4]
    } else {
        file
    };
    if stem.is_empty() {
        return None;
    }
    const IGNORE: [&str; 6] = ["explorer", "ShellExperienceHost", "SearchHost", "StartMenuExperienceHost", "LockApp", "PDF-Ablage"];
    if IGNORE.iter().any(|i| i.eq_ignore_ascii_case(stem)) {
        return None;
    }
    const KNOWN: [(&str, &str); 12] = [
        ("WINWORD", "Word"),
        ("EXCEL", "Excel"),
        ("POWERPNT", "PowerPoint"),
        ("OUTLOOK", "Outlook"),
        ("olk", "Outlook"),
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("AcroRd32", "Acrobat"),
        ("Acrobat", "Acrobat"),
        ("notepad", "Editor"),
        ("soffice.bin", "LibreOffice"),
    ];
    Some(KNOWN.iter().find(|(e, _)| e.eq_ignore_ascii_case(stem)).map(|(_, n)| n.to_string()).unwrap_or_else(|| stem.to_string()))
}

/// Platzhalter der Dateinamen-Vorlage. {zeit} ist der ältere Name von {uhrzeit}; die
/// englischen Namen {title} {date} {time} {program} gehen genauso.
pub const PLACEHOLDERS: [&str; 9] = ["titel", "datum", "uhrzeit", "zeit", "programm", "title", "date", "time", "program"];

/// Werte für die Platzhalter.
#[derive(Clone, Debug, Default)]
pub struct NameParts {
    pub titel: String,
    pub datum: String,
    pub uhrzeit: String,
    pub programm: String,
}

impl NameParts {
    fn get(&self, key: &str) -> Option<&str> {
        match key {
            "titel" | "title" => Some(&self.titel),
            "datum" | "date" => Some(&self.datum),
            "uhrzeit" | "zeit" | "time" => Some(&self.uhrzeit),
            "programm" | "program" => Some(&self.programm),
            _ => None,
        }
    }
}

/// Entfernt eine abschließende „.pdf“ aus der Vorlage (die Endung hängt PDF-Ablage selbst an).
fn strip_pdf(pattern: &str) -> &str {
    let p = pattern.trim();
    let cut = p.len().saturating_sub(4);
    if p.len() >= 4 && p.is_char_boundary(cut) && p[cut..].eq_ignore_ascii_case(".pdf") {
        &p[..cut]
    } else {
        p
    }
}

fn is_sep(c: char) -> bool {
    matches!(c, '_' | '-' | ' ' | '.')
}

/// Setzt die Platzhalter in die Dateinamen-Vorlage ein (Ergebnis ohne „.pdf“).
///
/// Ist ein Platzhalter leer (z. B. {programm}, wenn das Programm nicht erkennbar war), fällt
/// auch ein Trennzeichen daneben weg: „{datum}_{programm}_{titel}“ ergibt dann
/// „2026-11-15_Rechnung“ statt „2026-11-15__Rechnung“.
pub fn render_pattern(pattern: &str, parts: &NameParts) -> String {
    let pattern = strip_pdf(pattern);
    let mut out = String::new();
    let mut rest = pattern;
    let mut skip_sep = false;
    while let Some(c) = rest.chars().next() {
        if c == '{' {
            if let Some(end) = rest.find('}') {
                if let Some(value) = parts.get(&rest[1..end].to_lowercase()) {
                    let value = value.trim();
                    if value.is_empty() {
                        skip_sep = true;
                    } else {
                        out.push_str(value);
                        skip_sep = false;
                    }
                    rest = &rest[end + 1..];
                    continue;
                }
            }
        }
        if skip_sep && is_sep(c) && (out.is_empty() || out.ends_with(is_sep)) {
            // Trennzeichen eines leeren Platzhalters weglassen
        } else {
            out.push(c);
        }
        skip_sep = false;
        rest = &rest[c.len_utf8()..];
    }
    if skip_sep {
        // Vorlage endet mit einem leeren Platzhalter
        out.truncate(out.trim_end_matches(is_sep).len());
    }
    out
}

/// Prüft eine Dateinamen-Vorlage. `None` = in Ordnung, sonst eine Meldung für den Nutzer.
pub fn pattern_problem(pattern: &str) -> Option<String> {
    let p = strip_pdf(pattern);
    if p.trim().is_empty() {
        return Some(crate::i18n::t("Die Dateinamen-Vorlage darf nicht leer sein.", "The file name template must not be empty.").into());
    }
    let mut rest = p;
    while let Some(start) = rest.find('{') {
        let Some(len) = rest[start..].find('}') else { break };
        let key = &rest[start + 1..start + len];
        if !PLACEHOLDERS.contains(&key.to_lowercase().as_str()) {
            return Some(tr!(
                "Unbekannter Platzhalter „{{{key}}}“ in der Dateinamen-Vorlage.\n\
                 Möglich sind: {{titel}} {{datum}} {{uhrzeit}} {{programm}}",
                "Unknown placeholder “{{{key}}}” in the file name template.\n\
                 Allowed: {{title}} {{date}} {{time}} {{program}}"
            ));
        }
        rest = &rest[start + len + 1..];
    }
    None
}

/// Anschluss und Treiber eines Druckers in Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct PrinterState {
    pub port: String,
    pub driver: String,
}

/// Was an der Einrichtung in Windows nicht (mehr) stimmt – z. B. nach einem Windows-Update.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// Der Treiber „Microsoft Print to PDF“ ist nicht installiert
    DriverMissing,
    /// Der Anschluss (Named Pipe) ist nicht mehr registriert
    PortMissing,
    /// Den Drucker gibt es nicht (mehr)
    PrinterMissing(String),
    /// Der Drucker druckt an einen anderen Anschluss (z. B. „PORTPROMPT:“ → Speichern-Dialog)
    WrongPort { printer: String, port: String },
    /// Anschluss einer älteren PDF-Ablage-Version
    OldPort(String),
    /// Der Drucker nutzt einen anderen Treiber
    WrongDriver { printer: String, driver: String },
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::DriverMissing => f.write_str(crate::i18n::t(
                "Der Windows-Treiber „Microsoft Print to PDF“ fehlt.",
                "The Windows driver “Microsoft Print to PDF” is missing.",
            )),
            Problem::PortMissing => f.write_str(crate::i18n::t(
                "Der Anschluss von PDF-Ablage fehlt in Windows.",
                "The PDF-Ablage port is missing in Windows.",
            )),
            Problem::PrinterMissing(n) => {
                f.write_str(&tr!("Der Drucker „{n}“ fehlt in Windows.", "The printer “{n}” is missing in Windows."))
            }
            Problem::WrongPort { printer, port } => f.write_str(&tr!(
                "„{printer}“ druckt nicht mehr an PDF-Ablage (Anschluss jetzt: {port}).",
                "“{printer}” no longer prints to PDF-Ablage (port now: {port})."
            )),
            Problem::OldPort(n) => f.write_str(&tr!(
                "„{n}“ ist noch von einer älteren Version eingerichtet.",
                "“{n}” is still set up by an older version."
            )),
            Problem::WrongDriver { printer, driver } => f.write_str(&tr!(
                "„{printer}“ nutzt einen anderen Treiber („{driver}“).",
                "“{printer}” uses a different driver (“{driver}”)."
            )),
        }
    }
}

/// Erkennt den Treiber „Microsoft Print to PDF“ (wie bei der Einrichtung: Name passt auf *Print*PDF*).
pub fn is_pdf_driver(name: &str) -> bool {
    let n = name.to_lowercase();
    n.find("print").is_some_and(|i| n[i..].contains("pdf"))
}

/// Vergleicht die Einstellungen mit dem, was Windows meldet.
///
/// * `printers`: Namen der eingestellten Drucker
/// * `pipe`: Anschluss, auf den alle zeigen müssen
/// * `is_old_port`: erkennt Anschlüsse älterer Versionen
/// * `lookup`: Anschluss/Treiber eines Druckers, `None` = nicht vorhanden
/// * `ports`, `drivers`: Listen aus Windows, `None` = nicht lesbar (dann nicht prüfen)
pub fn diagnose(
    printers: &[String],
    pipe: &str,
    is_old_port: impl Fn(&str) -> bool,
    lookup: impl Fn(&str) -> Option<PrinterState>,
    ports: Option<&[String]>,
    drivers: Option<&[String]>,
) -> Vec<Problem> {
    let mut out = Vec::new();
    if drivers.is_some_and(|d| !d.iter().any(|n| is_pdf_driver(n))) {
        out.push(Problem::DriverMissing);
    }
    if ports.is_some_and(|p| !p.iter().any(|n| n.eq_ignore_ascii_case(pipe))) {
        out.push(Problem::PortMissing);
    }
    for name in printers {
        match lookup(name) {
            None => out.push(Problem::PrinterMissing(name.clone())),
            Some(st) => {
                if is_old_port(&st.port) {
                    out.push(Problem::OldPort(name.clone()));
                } else if !st.port.eq_ignore_ascii_case(pipe) {
                    out.push(Problem::WrongPort { printer: name.clone(), port: st.port });
                }
                if !is_pdf_driver(&st.driver) {
                    out.push(Problem::WrongDriver { printer: name.clone(), driver: st.driver });
                }
            }
        }
    }
    out
}

/// "v1.2.3" / "1.2" / "0.0.0-dev" -> (1, 2, 3)
pub fn parse_version(v: &str) -> (u32, u32, u32) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split('-').next().unwrap_or("");
    let mut it = core
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// Dreht ein Bild (32-Bit-Pixel, zeilenweise) um 90° im Uhrzeigersinn.
pub fn rotate90(width: usize, height: usize, px: &[u32]) -> (usize, usize, Vec<u32>) {
    let (nw, nh) = (height, width);
    let mut out = vec![0u32; px.len()];
    for y in 0..height {
        for x in 0..width {
            out[x * nw + (nw - 1 - y)] = px[y * width + x];
        }
    }
    (nw, nh, out)
}

/// Passt ein Bild zentriert auf das Papier ein. Koordinaten relativ zum bedruckbaren Bereich.
pub fn fit_on_paper(
    paper_w: i32,
    paper_h: i32,
    offset_x: i32,
    offset_y: i32,
    img_w: usize,
    img_h: usize,
) -> (i32, i32, i32, i32) {
    let scale = f64::min(paper_w as f64 / img_w as f64, paper_h as f64 / img_h as f64);
    let w = (img_w as f64 * scale).floor() as i32;
    let h = (img_h as f64 * scale).floor() as i32;
    let x = (paper_w - w) / 2 - offset_x;
    let y = (paper_h - h) / 2 - offset_y;
    (x, y, w, h)
}

/// Bild mit 32-Bit-Pixeln (BGRA wie bei pdfium und Windows-DIBs), zeilenweise von oben.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl Image {
    /// Ausschnitt `area` als Anteile der Bildgröße (x0, y0, x1, y1 jeweils 0..1).
    pub fn crop(&self, area: [f64; 4]) -> Image {
        if self.w == 0 || self.h == 0 || self.px.len() < self.w * self.h {
            return Image::default();
        }
        let (x0, y0, x1, y1) = area_to_px(area, self.w, self.h);
        let (w, h) = (x1 - x0, y1 - y0);
        let mut px = Vec::with_capacity(w * h);
        for y in y0..y1 {
            px.extend_from_slice(&self.px[y * self.w + x0..y * self.w + x1]);
        }
        Image { w, h, px }
    }

    /// Dreht im Uhrzeigersinn um 0, 90, 180 oder 270 Grad.
    pub fn rotate(self, degrees: u16) -> Image {
        let mut img = self;
        for _ in 0..(degrees / 90) % 4 {
            let (w, h, px) = rotate90(img.w, img.h, &img.px);
            img = Image { w, h, px };
        }
        img
    }

    /// Harte Schwarz/Weiß-Schwelle: Barcodes werden auf Thermodruckern klarer.
    pub fn sharpen(&mut self, threshold: u32) {
        for p in &mut self.px {
            let (b, g, r) = (*p & 0xFF, (*p >> 8) & 0xFF, (*p >> 16) & 0xFF);
            let lum = (299 * r + 587 * g + 114 * b) / 1000;
            *p = if lum < threshold { 0xFF00_0000 } else { 0xFFFF_FFFF };
        }
    }
}

/// Anteile (0..1) in ein Pixelrechteck umrechnen: geordnet, begrenzt, mindestens 1×1 Pixel.
pub fn area_to_px(area: [f64; 4], w: usize, h: usize) -> (usize, usize, usize, usize) {
    let conv = |a: f64, b: f64, max: usize| {
        let (lo, hi) = (a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0));
        let lo = ((lo * max as f64).floor() as usize).min(max.saturating_sub(1));
        let hi = ((hi * max as f64).ceil() as usize).clamp(lo + 1, max.max(lo + 1));
        (lo, hi)
    };
    let (x0, x1) = conv(area[0], area[2], w);
    let (y0, y1) = conv(area[1], area[3], h);
    (x0, y0, x1, y1)
}

/// Automatische Drehung: Ausschnitt quer und Etikett hoch (oder umgekehrt) -> 90°.
pub fn auto_rotation(sel_w: f64, sel_h: f64, label_w: f64, label_h: f64) -> u16 {
    if (sel_w > sel_h) != (label_w > label_h) {
        90
    } else {
        0
    }
}

/// Passt ein Bild zentriert in eine Fläche ein: (x, y, Breite, Höhe).
pub fn fit_in(box_w: i32, box_h: i32, img_w: usize, img_h: usize) -> (i32, i32, i32, i32) {
    fit_on_paper(box_w, box_h, 0, 0, img_w.max(1), img_h.max(1))
}

/// Sieht der Druckername nach einem Etikettendrucker aus?
pub fn looks_like_label_printer(name: &str) -> bool {
    let n = name.to_lowercase();
    ["dymo", "labelwriter", "label", "zebra", "etikett", " ql-", "brother ql", "rollo", "munbyn"]
        .iter()
        .any(|k| n.contains(k))
}

/// Nur Buchstaben und Ziffern, klein geschrieben ("99012 Large Address" -> "99012largeaddress").
fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Bekannte Artikelnummern von DYMO (EU-Nummer der Rolle -> Nummer im Formatnamen des Treibers).
const ROLL_SKUS: [(&str, &str); 1] = [("S0722400", "99012")];

/// Papierformat des Treibers zur eingelegten Rolle, wie DYMO Connect sie meldet
/// (z. B. sku "S0722400", name "LargeAddressS0722400" -> "99012 Large Address").
///
/// Reihenfolge: Artikelnummer im Formatnamen, bekannte Artikelnummer, dann gleiche Bezeichnung
/// ohne Nummern. Passt nichts eindeutig, `None` – dann gilt das Standardformat des Druckers.
pub fn match_roll(papers: &[String], sku: &str, name: &str) -> Option<String> {
    let sku = sku.trim();
    let number = |p: &str| p.split_whitespace().next().unwrap_or("").to_string();
    // 1. Artikelnummer steht so im Formatnamen ("2166659 DHL Labels")
    if !sku.is_empty() {
        if let Some(p) = papers.iter().find(|p| number(p).eq_ignore_ascii_case(sku)) {
            return Some(p.clone());
        }
    }
    // 2. Bekannte EU-Artikelnummer
    if let Some((_, num)) = ROLL_SKUS.iter().find(|(s, _)| s.eq_ignore_ascii_case(sku)) {
        if let Some(p) = papers.iter().find(|p| number(p) == *num) {
            return Some(p.clone());
        }
    }
    // 3. Gleiche Bezeichnung ohne Nummern ("LargeAddressS0722400" ~ "99012 Large Address")
    let letters = |s: &str| squash(s).chars().filter(|c| c.is_alphabetic()).collect::<String>();
    let wanted = letters(&name.to_lowercase().replace(&sku.to_lowercase(), ""));
    if wanted.len() < 3 {
        return None;
    }
    let hits: Vec<&String> = papers.iter().filter(|p| letters(p) == wanted).collect();
    match hits.as_slice() {
        [one] => Some((*one).clone()),
        _ => None,
    }
}

/// Sieht der Seitentext nach einer Internetmarke aus? „Deutsche Post“ ist in den PDFs der Post
/// meist eine Grafik; als Text stehen dort aber „IM“ mit Datum (z. B. „IM 24.09.26“) und der
/// hexadezimale Markencode in Gruppen wie „A0 0644 5279“ (mindestens zwei solche Zeilen).
pub fn is_internetmarke_text(text: &str) -> bool {
    let t = text.to_lowercase();
    if t.contains("deutsche post") || t.contains("internetmarke") {
        return true;
    }
    let date = |s: &str| {
        let c: Vec<char> = s.chars().take(8).collect();
        c.len() == 8
            && c.iter().enumerate().all(|(i, ch)| if i == 2 || i == 5 { *ch == '.' } else { ch.is_ascii_digit() })
    };
    let code = |line: &str| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        parts.len() == 3
            && parts[0].len() == 2
            && parts[1].len() == 4
            && parts[2].len() == 4
            // Der Markencode ist hexadezimal (0–9, A–F)
            && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_hexdigit()))
            && parts[1..].iter().all(|p| p.chars().any(|c| c.is_ascii_digit()))
    };
    let im_date = t.lines().any(|l| l.trim().strip_prefix("im").is_some_and(|r| date(r.trim_start())));
    im_date || t.lines().filter(|l| code(l.trim())).count() >= 2
}

/// Pixelrechteck (x0, y0, x1, y1), x1/y1 ausschließlich.
pub type PxRect = (usize, usize, usize, usize);

/// Findet zusammenhängende dunkle Bereiche (z. B. einzelne Briefmarken). Dunkle Pixel, die
/// höchstens `gap` Pixel auseinander liegen, gehören zum selben Bereich; ab `2 * gap` sicher nicht.
pub fn find_blocks(img: &Image, gap: usize) -> Vec<PxRect> {
    let cell = gap.max(1);
    let (gw, gh) = (img.w.div_ceil(cell), img.h.div_ceil(cell));
    let dark = |p: u32| {
        let (b, g, r) = (p & 0xFF, (p >> 8) & 0xFF, (p >> 16) & 0xFF);
        // Alles, was nicht (fast) weiß ist – auch hellgraue Kanten kleiner Schrift
        (299 * r + 587 * g + 114 * b) / 1000 < 200
    };
    // Zellen mit dunklen Pixeln
    let mut on = vec![false; gw * gh];
    for y in 0..img.h {
        for x in 0..img.w {
            if dark(img.px[y * img.w + x]) {
                on[(y / cell) * gw + x / cell] = true;
            }
        }
    }
    // Zusammenhängende Zellen (8 Nachbarn) zu Bereichen zusammenfassen
    let mut label = vec![usize::MAX; gw * gh];
    let mut count = 0;
    for start in 0..gw * gh {
        if !on[start] || label[start] != usize::MAX {
            continue;
        }
        label[start] = count;
        let mut stack = vec![start];
        while let Some(i) = stack.pop() {
            let (cx, cy) = ((i % gw) as isize, (i / gw) as isize);
            for dy in -1..=1isize {
                for dx in -1..=1isize {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if nx < 0 || ny < 0 || nx >= gw as isize || ny >= gh as isize {
                        continue;
                    }
                    let j = ny as usize * gw + nx as usize;
                    if on[j] && label[j] == usize::MAX {
                        label[j] = count;
                        stack.push(j);
                    }
                }
            }
        }
        count += 1;
    }
    // Genaue Grenzen aus den dunklen Pixeln
    let mut boxes = vec![(usize::MAX, usize::MAX, 0usize, 0usize); count];
    for y in 0..img.h {
        for x in 0..img.w {
            if dark(img.px[y * img.w + x]) {
                let b = &mut boxes[label[(y / cell) * gw + x / cell]];
                *b = (b.0.min(x), b.1.min(y), b.2.max(x + 1), b.3.max(y + 1));
            }
        }
    }
    boxes.sort_by_key(|b| (b.1, b.0));
    boxes
}

/// Enthält der Bereich `b` einen Matrixcode? Gesucht wird ein etwa quadratisches Feld von
/// 6–22 mm, in dem etwa die Hälfte der Pixel dunkel ist (Text und Logo sind kleiner oder
/// lichter). So wird eine Internetmarke auch erkannt, wenn die PDF keinen Text mehr enthält.
pub fn has_matrix_code(img: &Image, b: PxRect, px_per_mm: f64) -> bool {
    let sub = img.crop([
        b.0 as f64 / img.w as f64,
        b.1 as f64 / img.h as f64,
        b.2 as f64 / img.w as f64,
        b.3 as f64 / img.h as f64,
    ]);
    let gap = (0.6 * px_per_mm).round().max(1.0) as usize;
    find_blocks(&sub, gap).into_iter().any(|m| {
        let (w, h) = ((m.2 - m.0) as f64 / px_per_mm, (m.3 - m.1) as f64 / px_per_mm);
        if !(6.0..=22.0).contains(&w) || !(6.0..=22.0).contains(&h) || w / h < 0.75 || w / h > 1.33 {
            return false;
        }
        let mut dark = 0usize;
        for y in m.1..m.3 {
            for x in m.0..m.2 {
                let p = sub.px[y * sub.w + x];
                let (bl, g, r) = (p & 0xFF, (p >> 8) & 0xFF, (p >> 16) & 0xFF);
                if (299 * r + 587 * g + 114 * bl) / 1000 < 128 {
                    dark += 1;
                }
            }
        }
        let share = dark as f64 / ((m.2 - m.0) * (m.3 - m.1)).max(1) as f64;
        (0.25..=0.75).contains(&share)
    })
}

/// Findet Internetmarken auf einer Seite, die mit `px_per_mm` Pixeln je Millimeter dargestellt ist.
/// Gibt die Marken als Anteile der Seite zurück (mit 2 mm Rand), in Lesereihenfolge.
/// Leer, wenn die Seite nicht wie ein Bogen Internetmarken aussieht.
pub fn detect_stamps(img: &Image, px_per_mm: f64, has_post_text: bool) -> Vec<[f64; 4]> {
    let blocks = find_blocks(img, (4.0 * px_per_mm).round() as usize);
    let mm = |px: usize| px as f64 / px_per_mm;
    let is_stamp = |b: &PxRect| {
        let (w, h) = (mm(b.2 - b.0), mm(b.3 - b.1));
        (20.0..=80.0).contains(&w) && (10.0..=50.0).contains(&h)
    };
    // Etwas Großes (z. B. ein Paketschein) auf der Seite: keine Briefmarken-Seite. Schmale
    // Streifen unter 10 mm (Kopf-/Fußzeilen, Schnittlinien) zählen nicht als groß.
    if blocks.iter().any(|b| {
        let (w, h) = (mm(b.2 - b.0), mm(b.3 - b.1));
        (w > 80.0 && h >= 10.0) || (h > 50.0 && w >= 10.0)
    }) {
        return Vec::new();
    }
    let mut stamps: Vec<PxRect> = blocks.iter().copied().filter(is_stamp).collect();
    // Eine Marke allein braucht einen Beleg: Post-Text in der PDF oder ein Matrixcode im Bild
    let proven = has_post_text || stamps.len() >= 2 || stamps.iter().any(|s| has_matrix_code(img, *s, px_per_mm));
    if stamps.is_empty() || !proven {
        return Vec::new();
    }
    // Abgesplitterte Teile (z. B. eine Textzeile) der nächstgelegenen Marke zuschlagen,
    // wenn sie höchstens 6 mm entfernt sind; sonst ignorieren (Staub, Schnittmarken).
    // Lange Streifen (Fußzeile, Schnittlinie) gehören nie zu einer Marke.
    let near = (6.0 * px_per_mm) as usize;
    let small = |b: &PxRect| mm(b.2 - b.0) <= 80.0 && mm(b.3 - b.1) <= 50.0;
    for b in blocks.iter().filter(|b| !is_stamp(b) && small(b)) {
        let dist = |s: &PxRect| {
            let dx = s.0.saturating_sub(b.2).max(b.0.saturating_sub(s.2));
            let dy = s.1.saturating_sub(b.3).max(b.1.saturating_sub(s.3));
            dx.max(dy)
        };
        if let Some(s) = stamps.iter_mut().filter(|s| dist(s) <= near).min_by_key(|s| dist(s)) {
            *s = (s.0.min(b.0), s.1.min(b.1), s.2.max(b.2), s.3.max(b.3));
        }
    }
    // Lesereihenfolge: Zeilen (Mitte auf 10 mm gerundet), darin von links nach rechts
    stamps.sort_by_key(|b| (((b.1 + b.3) as f64 / 2.0 / px_per_mm / 10.0).round() as i64, b.0));
    let pad = 2.0 * px_per_mm;
    let (w, h) = (img.w as f64, img.h as f64);
    stamps
        .iter()
        .map(|b| {
            [
                ((b.0 as f64 - pad) / w).max(0.0),
                ((b.1 as f64 - pad) / h).max(0.0),
                ((b.2 as f64 + pad) / w).min(1.0),
                ((b.3 as f64 + pad) / h).min(1.0),
            ]
        })
        .collect()
}

/// Frankierzone der Deutschen Post: rechts oben auf der Aufschriftseite, 74 mm breit, 40 mm hoch.
pub const FRANKING_ZONE_MM: (f64, f64) = (74.0, 40.0);
/// Mindestabstand der Marke zum Rand des Umschlags (viele Drucker drucken nicht bis zum Rand)
pub const ENVELOPE_MIN_MARGIN_MM: f64 = 5.0;

/// Abstand der Marke vom rechten und oberen Rand (mm), damit sie mittig in der Frankierzone
/// sitzt – mindestens [`ENVELOPE_MIN_MARGIN_MM`].
pub fn stamp_offset_auto(stamp_w: f64, stamp_h: f64) -> (f64, f64) {
    let (zw, zh) = FRANKING_ZONE_MM;
    (((zw - stamp_w) / 2.0).max(ENVELOPE_MIN_MARGIN_MM), ((zh - stamp_h) / 2.0).max(ENVELOPE_MIN_MARGIN_MM))
}

/// Liegt die Marke ganz in der Frankierzone?
pub fn stamp_in_zone(stamp_w: f64, stamp_h: f64, right: f64, top: f64) -> bool {
    let (zw, zh) = FRANKING_ZONE_MM;
    right >= 0.0 && top >= 0.0 && right + stamp_w <= zw + 0.01 && top + stamp_h <= zh + 0.01
}

/// Lage der Marke auf der Druckseite (mm, ab der linken oberen Papierecke): (x, y, Breite, Höhe).
///
/// Der Umschlag ist `env_w` × `env_h` groß (Querformat, lange Seite waagerecht), die Marke steht
/// `right` mm vom rechten und `top` mm vom oberen Rand. `rotation` (0/90/180/270, im
/// Uhrzeigersinn) gibt an, wie der Drucker die Seite gegenüber dem Umschlag dreht – die Marke
/// muss dann ebenso gedreht gedruckt werden ([`Image::rotate`]).
pub fn envelope_rect(
    env_w: f64,
    env_h: f64,
    stamp_w: f64,
    stamp_h: f64,
    right: f64,
    top: f64,
    rotation: u16,
) -> (f64, f64, f64, f64) {
    let (ex, ey) = (env_w - right - stamp_w, top);
    match rotation % 360 {
        90 => (env_h - (ey + stamp_h), ex, stamp_h, stamp_w),
        180 => (env_w - ex - stamp_w, env_h - ey - stamp_h, stamp_w, stamp_h),
        270 => (ey, env_w - (ex + stamp_w), stamp_h, stamp_w),
        _ => (ex, ey, stamp_w, stamp_h),
    }
}

/// Papierformatnummern von Umschlägen (Windows DMPAPER_ENV_*), bevorzugte zuerst:
/// DL (110 × 220), C6/5 (114 × 229), C6 (114 × 162), C5 (162 × 229), C4 (229 × 324)
pub const ENVELOPE_PAPER_IDS: [u16; 5] = [27, 32, 31, 28, 30];

/// Erstes Umschlagformat aus der Formatliste eines Druckers (Nummer, Name): bekannte Nummern in
/// der Reihenfolge von [`ENVELOPE_PAPER_IDS`], sonst ein Name mit „Umschlag“, „Kuvert“ oder
/// „Envelope“.
pub fn default_envelope_paper(papers: &[(u16, String)]) -> Option<String> {
    ENVELOPE_PAPER_IDS
        .iter()
        .find_map(|id| papers.iter().find(|(i, _)| i == id))
        .or_else(|| {
            papers.iter().find(|(_, n)| {
                let n = n.to_lowercase();
                n.contains("umschlag") || n.contains("kuvert") || n.contains("envelope")
            })
        })
        .map(|(_, n)| n.clone())
}

/// Zweiseitige Test-PDF (Hoch- und Querformat).
pub fn test_pdf_bytes() -> Vec<u8> {
    let pages = [
        (595, 842, "PDF-Ablage Testseite 1 - Hochformat"),
        (842, 595, "PDF-Ablage Testseite 2 - Querformat"),
    ];
    let mut objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".into(),
    ];
    for (i, (w, h, text)) in pages.iter().enumerate() {
        let content = format!(
            "2 w 20 20 {} {} re S\nBT /F1 24 Tf 60 {} Td ({}) Tj ET\n",
            w - 40,
            h - 40,
            h - 80,
            text
        );
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] \
             /Resources << /Font << /F1 7 0 R >> >> /Contents {} 0 R >>",
            4 + i * 2
        ));
        objs.push(format!("<< /Length {} >>\nstream\n{}endstream", content.len(), content));
    }
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).as_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objs.len() + 1,
            xref
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marke_in_frankierzone() {
        // Internetmarke etwa 62 × 30 mm: mittig in 74 × 40
        let (r, t) = stamp_offset_auto(62.0, 30.0);
        assert!((r - 6.0).abs() < 1e-9 && (t - 5.0).abs() < 1e-9);
        assert!(stamp_in_zone(62.0, 30.0, r, t));
        // kleine Marke: mittig, nicht am Rand
        assert_eq!(stamp_offset_auto(40.0, 20.0), (17.0, 10.0));
        // zu große Marke: Mindestabstand, liegt nicht ganz in der Zone
        assert_eq!(stamp_offset_auto(80.0, 45.0), (5.0, 5.0));
        assert!(!stamp_in_zone(80.0, 45.0, 5.0, 5.0));
    }

    #[test]
    fn umschlag_lage() {
        // DL 220 × 110, Marke 60 × 30, 10 mm von rechts, 8 mm von oben
        let r = envelope_rect(220.0, 110.0, 60.0, 30.0, 10.0, 8.0, 0);
        assert_eq!(r, (150.0, 8.0, 60.0, 30.0));
        // 180°: links unten
        assert_eq!(envelope_rect(220.0, 110.0, 60.0, 30.0, 10.0, 8.0, 180), (10.0, 72.0, 60.0, 30.0));
        // 90° im Uhrzeigersinn: Seite 110 × 220, Marke rechts unten... gedreht 30 × 60
        let (x, y, w, h) = envelope_rect(220.0, 110.0, 60.0, 30.0, 10.0, 8.0, 90);
        assert_eq!((x, y, w, h), (72.0, 150.0, 30.0, 60.0));
        assert!(x + w <= 110.0 && y + h <= 220.0);
        // 270°
        let (x, y, w, h) = envelope_rect(220.0, 110.0, 60.0, 30.0, 10.0, 8.0, 270);
        assert_eq!((x, y, w, h), (8.0, 10.0, 30.0, 60.0));
    }

    #[test]
    fn umschlagformat_finden() {
        let p = |v: &[(u16, &str)]| v.iter().map(|(i, n)| (*i, n.to_string())).collect::<Vec<_>>();
        assert_eq!(default_envelope_paper(&p(&[(9, "A4"), (31, "Umschlag C6"), (27, "Umschlag DL")])), Some("Umschlag DL".into()));
        assert_eq!(default_envelope_paper(&p(&[(9, "A4"), (300, "Kuvert lang")])), Some("Kuvert lang".into()));
        assert_eq!(default_envelope_paper(&p(&[(9, "A4"), (1, "Letter")])), None);
    }

    #[test]
    fn dateinamen() {
        assert_eq!(safe_name("Rechnung: 12/2026?", 80), "Rechnung_ 12_2026_");
        assert_eq!(safe_name("  ..  ", 80), "Druck");
        assert_eq!(safe_name("", 80), "Druck");
        assert_eq!(safe_name("a   b\tc\r\nd", 80), "a b c d");
        assert_eq!(safe_name("Überweisung ÄÖÜ", 5), "Überw");
        assert_eq!(safe_name("abc.", 80), "abc");
        assert_eq!(safe_name("<>|*\"", 80), "_____");
        assert_eq!(safe_name("Bericht\u{0}\u{7}", 80), "Bericht__");
    }

    #[test]
    fn reservierte_namen() {
        assert_eq!(safe_name("CON", 80), "_CON");
        assert_eq!(safe_name("nul.txt", 80), "_nul.txt");
        assert_eq!(safe_name("com1", 80), "_com1");
        assert_eq!(safe_name("Console", 80), "Console");
        assert_eq!(safe_name("LPT10", 80), "LPT10");
    }

    #[test]
    fn kuerzen() {
        let lang = "x".repeat(500);
        assert_eq!(safe_name(&lang, 150).len(), 150);
        // Gekürzt wird nie mitten in einem Zeichen; Emojis zählen als zwei UTF-16-Zeichen
        assert_eq!(safe_name("ab😀cd", 3), "ab");
        assert_eq!(safe_name("ab😀cd", 4), "ab😀");
        // Kein Leerzeichen/Punkt am Ende nach dem Kürzen
        assert_eq!(safe_name("abc defg", 4), "abc");
        // Pfadlänge: kurzer Ordner -> 150, langer Ordner -> weniger, nie unter 20
        assert_eq!(max_stem_len(&[r"C:\Ablage"]), 150);
        let tief = format!(r"C:\{}", "o".repeat(150));
        assert_eq!(max_stem_len(&[r"C:\Ablage".to_string(), tief.clone()]), 259 - tief.len() - 10);
        assert_eq!(max_stem_len(&[format!(r"C:\{}", "o".repeat(300))]), 20);
        assert_eq!(max_stem_len::<&str>(&[]), 150);
        // Ordner + Name + Nummer + Endung bleiben unter 260 Zeichen
        let name = safe_name(&"y".repeat(400), max_stem_len(&[tief.as_str()]));
        assert!(format!(r"{tief}\{name}_9999.pdf").len() <= 259);
    }

    fn teile() -> NameParts {
        NameParts {
            titel: "Rechnung".into(),
            datum: "2026-11-15".into(),
            uhrzeit: "21-55-03".into(),
            programm: "Word".into(),
        }
    }

    #[test]
    fn vorlage() {
        let t = teile();
        assert_eq!(render_pattern("{datum}_{uhrzeit}_{titel}.pdf", &t), "2026-11-15_21-55-03_Rechnung");
        assert_eq!(render_pattern("{datum}_{uhrzeit}_{titel}", &t), "2026-11-15_21-55-03_Rechnung");
        // Älterer Platzhalter {zeit} und Groß-/Kleinschreibung
        assert_eq!(render_pattern("{datum}_{zeit}_{TITEL}.PDF", &t), "2026-11-15_21-55-03_Rechnung");
        assert_eq!(render_pattern("{programm} - {titel}", &t), "Word - Rechnung");
        assert_eq!(render_pattern("Beleg {titel} {titel}", &t), "Beleg Rechnung Rechnung");
        // Unbekannte Platzhalter und einzelne Klammern bleiben stehen
        assert_eq!(render_pattern("{foo}_{titel}", &t), "{foo}_Rechnung");
        assert_eq!(render_pattern("a{b_{titel}", &t), "a{b_Rechnung");
        // Werte werden nicht noch einmal ersetzt
        let mut t2 = teile();
        t2.titel = "{datum}".into();
        assert_eq!(render_pattern("{titel}", &t2), "{datum}");
    }

    #[test]
    fn vorlage_leerer_platzhalter() {
        let mut t = teile();
        t.programm.clear();
        assert_eq!(render_pattern("{datum}_{programm}_{titel}", &t), "2026-11-15_Rechnung");
        assert_eq!(render_pattern("{programm}_{titel}", &t), "Rechnung");
        assert_eq!(render_pattern("{titel}_{programm}", &t), "Rechnung");
        assert_eq!(render_pattern("{titel} - {programm}.pdf", &t), "Rechnung");
        // Gewollte Trennzeichen ohne leeren Platzhalter bleiben
        assert_eq!(render_pattern("{titel}__{datum}", &t), "Rechnung__2026-11-15");
    }

    #[test]
    fn vorlage_und_bereinigung_zusammen() {
        let mut t = teile();
        t.titel = clean_document_name("Microsoft Word - Angebot: Müller/Schmidt?.docx");
        t.programm = program_from_document("Microsoft Word - Angebot.docx").unwrap();
        let stem = safe_name(&render_pattern(crate_default(), &t), 150);
        assert_eq!(stem, "2026-11-15_21-55-03_Angebot_ Müller_Schmidt_");
        assert!(!stem.chars().any(|c| "<>:\"/\\|?*".contains(c)));
    }

    fn crate_default() -> &'static str {
        "{datum}_{uhrzeit}_{titel}.pdf"
    }

    #[test]
    fn vorlage_pruefen() {
        assert_eq!(pattern_problem("{datum}_{uhrzeit}_{titel}.pdf"), None);
        assert_eq!(pattern_problem("{datum}_{zeit}_{titel}"), None);
        assert_eq!(pattern_problem("Rechnung"), None);
        assert_eq!(pattern_problem("{Programm}-{TITEL}"), None);
        assert!(pattern_problem("").is_some());
        assert!(pattern_problem(".pdf").is_some());
        assert!(pattern_problem("{datum}_{name}").unwrap().contains("{name}"));
    }

    #[test]
    fn programme() {
        assert_eq!(program_from_document("Microsoft Excel - Liste.xlsx").as_deref(), Some("Excel"));
        assert_eq!(program_from_document("Rechnung 4711"), None);
        assert_eq!(program_from_exe(r"C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE").as_deref(), Some("Word"));
        assert_eq!(program_from_exe("msedge.exe").as_deref(), Some("Edge"));
        assert_eq!(program_from_exe(r"C:\Lexware\Faktura.exe").as_deref(), Some("Faktura"));
        assert_eq!(program_from_exe(r"C:\Windows\explorer.exe"), None);
        assert_eq!(program_from_exe("PDF-Ablage.exe"), None);
        assert_eq!(program_from_exe(""), None);
    }

    #[test]
    fn dokumentnamen() {
        assert_eq!(clean_document_name("Microsoft Word - Rechnung.docx"), "Rechnung");
        assert_eq!(clean_document_name("Testdokument.pdf"), "Testdokument");
        assert_eq!(clean_document_name("Angebot.PDF"), "Angebot");
        assert_eq!(clean_document_name("Google - Suche"), "Google - Suche");
        assert_eq!(clean_document_name(".pdf"), ".pdf");
        assert_eq!(clean_document_name("Größe.txt"), "Größe");
    }

    #[test]
    fn druckerpruefung() {
        let pipe = r"\\.\pipe\PDFAblage";
        let gut = || Some(PrinterState { port: pipe.into(), driver: "Microsoft Print To PDF".into() });
        let namen = vec!["PDF-Ablage".to_string(), "PDF-Ablage 2".to_string()];
        let ports = vec!["LPT1:".to_string(), "PORTPROMPT:".to_string(), pipe.to_lowercase()];
        let treiber = vec!["Microsoft XPS Document Writer v4".to_string(), "Microsoft Print To PDF".to_string()];
        let alt = |p: &str| p.ends_with("eingang.pdf");

        // Alles in Ordnung
        assert!(diagnose(&namen, pipe, alt, |_| gut(), Some(&ports), Some(&treiber)).is_empty());
        // Listen nicht lesbar -> nur Drucker prüfen
        assert!(diagnose(&namen, pipe, alt, |_| gut(), None, None).is_empty());

        // Nach einem Update: Drucker 2 weg, Drucker 1 auf Speichern-Dialog umgestellt
        let p = diagnose(
            &namen,
            pipe,
            alt,
            |n| (n == "PDF-Ablage").then(|| PrinterState { port: "PORTPROMPT:".into(), driver: "Microsoft Print To PDF".into() }),
            Some(&ports),
            Some(&treiber),
        );
        assert_eq!(
            p,
            vec![
                Problem::WrongPort { printer: "PDF-Ablage".into(), port: "PORTPROMPT:".into() },
                Problem::PrinterMissing("PDF-Ablage 2".into()),
            ]
        );
        assert!(p[0].to_string().contains("PORTPROMPT:"));

        // Anschluss und Treiber entfernt, Drucker mit fremdem Treiber
        let p = diagnose(
            &namen[..1],
            pipe,
            alt,
            |_| Some(PrinterState { port: pipe.into(), driver: "Microsoft XPS Document Writer v4".into() }),
            Some(&ports[..2]),
            Some(&treiber[..1]),
        );
        assert_eq!(
            p,
            vec![
                Problem::DriverMissing,
                Problem::PortMissing,
                Problem::WrongDriver { printer: "PDF-Ablage".into(), driver: "Microsoft XPS Document Writer v4".into() },
            ]
        );

        // Anschluss einer älteren Version
        let p = diagnose(
            &namen[..1],
            pipe,
            alt,
            |_| Some(PrinterState { port: r"C:\ProgramData\PDFDrucker\spool\eingang.pdf".into(), driver: "Microsoft Print to PDF".into() }),
            None,
            None,
        );
        assert_eq!(p, vec![Problem::OldPort("PDF-Ablage".into())]);

        assert!(is_pdf_driver("Microsoft Print To PDF"));
        assert!(!is_pdf_driver("PDF Printer Print"));
        assert!(!is_pdf_driver("Microsoft XPS Document Writer"));
    }

    #[test]
    fn rolle_zuordnen() {
        let papers: Vec<String> = ["30252 Address", "99012 Large Address", "2166659 DHL Labels", "1744907 4 in x 6 in"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // So meldet DYMO Connect die 99012-Rolle
        assert_eq!(match_roll(&papers, "S0722400", "LargeAddressS0722400").as_deref(), Some("99012 Large Address"));
        // Unbekannte EU-Nummer, aber gleiche Bezeichnung
        assert_eq!(match_roll(&papers, "S0999999", "LargeAddressS0999999").as_deref(), Some("99012 Large Address"));
        assert_eq!(match_roll(&papers, "S0888888", "Address").as_deref(), Some("30252 Address"));
        // Artikelnummer steht im Formatnamen
        assert_eq!(match_roll(&papers, "2166659", "irgendwas").as_deref(), Some("2166659 DHL Labels"));
        assert_eq!(match_roll(&papers, "", "DHLLabels").as_deref(), Some("2166659 DHL Labels"));
        // Nichts Passendes oder zu wenig Information
        assert_eq!(match_roll(&papers, "S0123456", "NameBadge"), None);
        assert_eq!(match_roll(&papers, "", ""), None);
        assert_eq!(match_roll(&[], "S0722400", "LargeAddressS0722400"), None);
    }

    #[test]
    fn versionen() {
        assert_eq!(parse_version("v1.2.3"), (1, 2, 3));
        assert_eq!(parse_version("0.0.0-dev"), (0, 0, 0));
        assert_eq!(parse_version("v1.10"), (1, 10, 0));
        assert!(parse_version("v2.0.0") > parse_version("1.2.0"));
        assert!(parse_version("1.10.0") > parse_version("1.9.9"));
    }

    #[test]
    fn drehen() {
        // 3x2 -> 2x3, im Uhrzeigersinn
        let px = [1, 2, 3, 4, 5, 6];
        let (w, h, r) = rotate90(3, 2, &px);
        assert_eq!((w, h), (2, 3));
        assert_eq!(r, vec![4, 1, 5, 2, 6, 3]);
    }

    #[test]
    fn einpassen() {
        // A4 bei 600 dpi, Bild A4 bei 300 dpi -> füllt das Papier
        let (x, y, w, h) = fit_on_paper(4960, 7016, 100, 100, 2480, 3508);
        assert_eq!((w, h), (4960, 7016));
        assert_eq!((x, y), (-100, -100));
    }

    #[test]
    fn bild_ausschnitt_und_drehen() {
        // 4x2: Zeile 0 = 1 2 3 4, Zeile 1 = 5 6 7 8
        let img = Image { w: 4, h: 2, px: (1..=8).collect() };
        let c = img.crop([0.5, 0.0, 1.0, 1.0]);
        assert_eq!((c.w, c.h, c.px.clone()), (2, 2, vec![3, 4, 7, 8]));
        // Vertauschte und überstehende Koordinaten
        assert_eq!(img.crop([1.2, 1.0, 0.5, -0.3]), c);
        // Leeres Bild (Seite nicht darstellbar): leerer Ausschnitt statt Absturz
        assert_eq!(Image::default().crop([0.1, 0.1, 0.5, 0.5]), Image::default());
        assert_eq!(Image::default().rotate(90), Image::default());
        // Winziger Ausschnitt bleibt mindestens 1 Pixel
        assert_eq!(img.crop([0.0, 0.0, 0.0, 0.0]).px, vec![1]);
        assert_eq!(img.clone().rotate(0), img);
        assert_eq!(img.clone().rotate(360), img);
        let r = img.clone().rotate(180);
        assert_eq!((r.w, r.h, r.px), (4, 2, vec![8, 7, 6, 5, 4, 3, 2, 1]));
        let r = img.clone().rotate(270);
        assert_eq!((r.w, r.h, r.px), (2, 4, vec![4, 8, 3, 7, 2, 6, 1, 5]));
    }

    #[test]
    fn schwarz_weiss() {
        let mut img = Image { w: 3, h: 1, px: vec![0xFF10_1010, 0xFFF0_F0F0, 0xFFFF_0000] };
        img.sharpen(170);
        assert_eq!(img.px, vec![0xFF00_0000, 0xFFFF_FFFF, 0xFF00_0000]);
    }

    #[test]
    fn etikett_drehung_und_format() {
        assert_eq!(auto_rotation(560.0, 290.0, 1019.0, 2099.0), 90);
        assert_eq!(auto_rotation(290.0, 560.0, 1019.0, 2099.0), 0);
        assert_eq!(fit_in(100, 200, 50, 50), (0, 50, 100, 100));
        assert!(looks_like_label_printer("DYMO Label Writer 5XL on DYMOLW5XL319ac7E"));
        assert!(!looks_like_label_printer("Brother HL-L6210DW series Printer"));
    }

    /// Weiße Seite mit schwarzen Rechtecken (x, y, w, h in Pixeln).
    fn seite(w: usize, h: usize, rects: &[(usize, usize, usize, usize)]) -> Image {
        let mut img = Image { w, h, px: vec![0xFFFF_FFFF; w * h] };
        for &(x, y, rw, rh) in rects {
            for yy in y..y + rh {
                for xx in x..x + rw {
                    img.px[yy * w + xx] = 0xFF00_0000;
                }
            }
        }
        img
    }

    #[test]
    fn internetmarke_am_text() {
        // So steht es in einer echten Internetmarke (Logo „Deutsche Post“ ist eine Grafik)
        assert!(is_internetmarke_text("IM 24.09.26
1,10
A0 0644 5279
00 0000 001A
"));
        assert!(is_internetmarke_text("A0 0644 5279
00 0000 001A"));
        assert!(is_internetmarke_text("Deutsche Post"));
        // Kunden- und Rechnungsnummern in ähnlichen Gruppen sind keine Markencodes
        assert!(!is_internetmarke_text("Kd 4711 0815
Re 2026 0042
"));
        assert!(!is_internetmarke_text("A0 0644 5279
"));
        assert!(!is_internetmarke_text("Rechnung Nr. 4711
IMPORT 2026
im Auftrag"));
        assert!(!is_internetmarke_text(""));
    }

    /// Matrixcode-ähnliches Muster: Rand schwarz, innen Schachbrett aus `m`-Pixel-Modulen.
    fn matrix(img: &mut Image, x: usize, y: usize, size: usize, m: usize) {
        for yy in 0..size {
            for xx in 0..size {
                let rand = xx < m || yy >= size - m;
                if rand || ((xx / m) + (yy / m)) % 2 == 0 {
                    img.px[(y + yy) * img.w + x + xx] = 0xFF00_0000;
                }
            }
        }
    }

    #[test]
    fn einzelne_marke_am_matrixcode() {
        // A4 bei 4 px/mm, eine Marke: Matrixcode 12 mm, rechts daneben Textzeilen, kein PDF-Text
        let mut img = seite(840, 1188, &[(232, 160, 100, 10), (232, 176, 60, 10), (232, 212, 70, 8), (232, 224, 70, 8)]);
        matrix(&mut img, 176, 180, 48, 2);
        let s = detect_stamps(&img, 4.0, false);
        assert_eq!(s.len(), 1);
        // Volle schwarze Fläche statt Code ist kein Matrixcode
        let flaeche = seite(840, 1188, &[(232, 160, 100, 10), (232, 176, 60, 10), (176, 180, 48, 48), (232, 212, 70, 8)]);
        assert!(detect_stamps(&flaeche, 4.0, false).is_empty());
    }

    #[test]
    fn bloecke_finden() {
        // Zwei Teile mit 3 px Abstand gehören zusammen, ein dritter weit weg nicht
        let img = seite(100, 50, &[(10, 10, 10, 10), (23, 10, 5, 5), (70, 30, 10, 10)]);
        let b = find_blocks(&img, 4);
        assert_eq!(b, vec![(10, 10, 28, 20), (70, 30, 80, 40)]);
        assert!(find_blocks(&seite(20, 20, &[]), 4).is_empty());
    }

    #[test]
    fn internetmarken_erkennen() {
        // A4 bei 2 px/mm: 3 Marken (Matrixcode 12 mm + Text 25 × 12 mm, 3 mm Abstand)
        let marke = |x: usize, y: usize| [(x, y, 24, 24), (x + 30, y - 10, 50, 24)];
        let mut rects = Vec::new();
        for (x, y) in [(40, 60), (200, 60), (40, 200)] {
            rects.extend(marke(x, y));
        }
        let img = seite(420, 594, &rects);
        let s = detect_stamps(&img, 2.0, true);
        assert_eq!(s.len(), 3);
        // Lesereihenfolge: oben links, oben rechts, unten links
        assert!(s[0][0] < s[1][0] && s[0][1] < s[2][1]);
        // Rand von 2 mm (4 px) um Code und Text
        assert!((s[0][0] - 36.0 / 420.0).abs() < 1e-9 && (s[0][3] - 88.0 / 594.0).abs() < 1e-9);
        // Abgesplitterte Textzeile neben einer Marke gehört dazu, Staub weit weg nicht
        let mut mit_teil = rects.clone();
        mit_teil.push((112, 220, 16, 8));
        mit_teil.push((400, 580, 2, 2));
        let s2 = detect_stamps(&seite(420, 594, &mit_teil), 2.0, true);
        assert_eq!(s2.len(), 3);
        assert!((s2[2][2] - 132.0 / 420.0).abs() < 1e-9);
        // Eine einzelne Marke aus vollen Flächen: nur mit Post-Text (kein Matrixmuster)
        let eine = seite(420, 594, &marke(40, 60));
        assert_eq!(detect_stamps(&eine, 2.0, true).len(), 1);
        assert!(detect_stamps(&eine, 2.0, false).is_empty());
        // Fußzeile über die ganze Breite und eine Schnittlinie: Marken werden trotzdem erkannt
        // und nicht mit der Fußzeile zusammengelegt
        let mut mit_fuss = rects.clone();
        mit_fuss.push((20, 560, 380, 6));
        mit_fuss.push((20, 140, 380, 1));
        let s3 = detect_stamps(&seite(420, 594, &mit_fuss), 2.0, true);
        assert_eq!(s3.len(), 3);
        assert!(s3.iter().all(|a| (a[2] - a[0]) * 210.0 < 80.0));
        // Paketschein (großer Rahmen) daneben: keine Briefmarken-Seite
        rects.push((20, 300, 200, 280));
        assert!(detect_stamps(&seite(420, 594, &rects), 2.0, true).is_empty());
    }

    #[test]
    fn nie_ueberschreiben() {
        let dir = std::env::temp_dir().join(format!("pdfablage-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ablegen = |inhalt: &[u8]| {
            let part = dir.join("x.pdf.part");
            std::fs::write(&part, inhalt).unwrap();
            let ziel = place_file(&part, &dir, "x").unwrap();
            assert!(!part.exists(), "Zwischendatei bleibt liegen");
            ziel
        };
        let a = ablegen(b"eins");
        let b = ablegen(b"zwei");
        let c = ablegen(b"drei");
        assert_eq!(a.file_name().unwrap(), "x.pdf");
        assert_eq!(b.file_name().unwrap(), "x_2.pdf");
        assert_eq!(c.file_name().unwrap(), "x_3.pdf");
        assert_eq!(std::fs::read(&a).unwrap(), b"eins");
        assert_eq!(std::fs::read(&b).unwrap(), b"zwei");
        // Lücke wird genutzt, vorhandene Dateien bleiben unangetastet
        std::fs::remove_file(&b).unwrap();
        assert_eq!(ablegen(b"vier").file_name().unwrap(), "x_2.pdf");
        assert_eq!(std::fs::read(&c).unwrap(), b"drei");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_pdf() {
        let pdf = test_pdf_bytes();
        let s = String::from_utf8_lossy(&pdf);
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.trim_end().ends_with("%%EOF"));
        // xref-Offsets zeigen auf die Objekte
        let xref_pos: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(s[xref_pos..].starts_with("xref"));
        for (i, line) in s[xref_pos..].lines().skip(3).take(7).enumerate() {
            let off: usize = line[..10].parse().unwrap();
            assert!(s[off..].starts_with(&format!("{} 0 obj", i + 1)), "Objekt {}", i + 1);
        }
    }
}
