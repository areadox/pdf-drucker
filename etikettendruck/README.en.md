# Etikettendruck

*[Deutsch](README.md) · English*

**Shipping labels and stamps from a PDF straight to your label printer or envelope – no A4 detour.**

Etikettendruck ("label printing") opens a PDF (e.g. an A4 DHL label), you drag a frame around the label with the mouse, and only that area comes out of the label printer at full printer resolution (e.g. DYMO LabelWriter with 102 × 210 mm labels). Deutsche Post Internetmarke stamps are detected on the A4 sheet and printed one per label or directly on envelopes in original size.

The program grew out of the shipping label window of [PDF-Ablage](../README.en.md) but runs **completely on its own** – PDF-Ablage does not need to be installed. It is free software under the GNU General Public License (see [License](#license)) and speaks German and English, by default in the language of Windows.

## Installation

1. Download the latest `Etikettendruck-Setup.exe` from [Releases](https://github.com/areadox/pdf-drucker/releases) (releases named “Etikettendruck …”) and run it. It installs without administrator rights to `%LOCALAPPDATA%\Programs\Etikettendruck`, with a Start menu entry.
2. Optional during setup: **right-click on PDF files → “Print label”** (on by default) and a desktop shortcut.
3. Etikettendruck also appears under **“Open with”** for PDF files. Your default PDF program stays as it is.

**Uninstall** via *Settings → Apps*.

**Build it yourself:** install [Rust](https://rustup.rs), optionally [Inno Setup 6](https://jrsoftware.org/isdl.php), then double-click `build.bat` in the `etikettendruck` folder. The script downloads `pdfium.dll` and creates `dist\Etikettendruck-Setup.exe` (without Inno Setup only the program folder `dist\Etikettendruck`).

## Opening a PDF

- **Right-click** the PDF → **“Print label”**
- **“Open with” → Etikettendruck**
- Drag the PDF onto **Etikettendruck.exe** or the desktop shortcut
- Start Etikettendruck from the **Start menu** – an open dialog appears (it starts in the folder of the last PDF, otherwise in *Downloads*)
- In the open window: **“Open another PDF …”** or **drag** a PDF into the window

The PDF is read once when it is opened. After that you may move or delete it.

## Printing a label

1. Open the PDF (see above).
2. On the right, choose **Printer** and **Size** – only needed the first time, both are remembered. On first start a printer whose name looks like a label printer (DYMO, LabelWriter, Zebra, Brother QL …) is preselected.
3. Drag a **frame around the label** with the mouse. The preview on the right shows the label in the label printer's format.
4. **Print label**. The window then closes.

The area is **remembered per label printer** – the next label from the same carrier needs just one click.

- **Rotation:** “Automatic” turns a landscape label onto portrait labels (and vice versa); 0°, 90°, 180° and 270° can be set. Shipping labels and stamps each have their own rotation.
- **Sharpen black/white (barcode):** hard threshold instead of grey levels – barcodes come out crisper on thermal printers. On by default.
- Printing uses the label printer's resolution, not a scaled-down screen image.
- Multi-page PDFs: page with ◀ ▶.

### Printer and size

The size applies to shipping labels and stamps alike, since only one roll is in the printer at a time. Below the preview you see which size and printable area will be used.

- **“Automatic (loaded roll)”** – default. A **DYMO LabelWriter 550, 550 Turbo or 5XL** detects its roll. Etikettendruck asks **DYMO Connect** for it before each print and uses the matching driver size. When you change rolls – e.g. DHL roll 2166659 ↔ 99012 for stamps – nothing needs to be changed.
  - Requires DYMO Connect. Etikettendruck starts its web service (`DYMO.WebApi.Win.Host.exe`, https://127.0.0.1:41951) when needed; the query stays on your computer.
  - **Printers without roll detection** (e.g. LabelWriter 450 / 450 Turbo, other brands) or without DYMO Connect: the default size from Windows applies (*Settings → Printers & scanners → [printer] → Printing preferences*). Change it there after changing rolls – or choose a fixed size in Etikettendruck.
- **Fixed size**, e.g. **2166659 DHL Labels** (102 × 210 mm), **99012 Large Address** (36 × 89 mm, good for stamps), 30252 Address (28 × 89 mm).

If the printer cannot be reached (off, not connected), this is shown below the preview; the window stays open and you can choose another printer.

### Stamps (Internetmarke)

When you open a sheet of Deutsche Post stamps (A4, up to 21 stamps), Etikettendruck detects the individual stamps and outlines them in green:

- Each stamp is printed in **original size** on its own label – on the roll currently in the printer. The label size is only used to centre the stamp and to shrink it if the label is smaller than the stamp.
- **Click a stamp** to turn it off or on again; the button shows how many will be printed.
- **“Select an area myself instead”** switches to normal area selection.
- Detection uses the page image (groups of code and text in stamp size) and, if present, the PDF text. If something large like a shipping label is on the page, nothing is detected.

#### Printing stamps on envelopes

Instead of labels, the detected stamps can also be printed directly on **envelopes**: **“Print … on envelope(s) …”** opens a small window with

- **Printer** (preselected: Windows default printer), **envelope size** (preselected: an envelope size of the driver, preferably DL, otherwise C6/5, C6, C5, C4) and **paper tray** (e.g. manual feed or envelope tray),
- **Rotation when printing**: “Automatic” prints in landscape; if the stamp ends up in the wrong place on the envelope (e.g. bottom left), choose 180° or 90°/270° here – depending on how your printer feeds envelopes,
- **Distance from right/top (mm)**: empty = the stamp is centred in the **Deutsche Post franking zone (74 × 40 mm top right)**; your own values compensate for a printer offset,
- a true-to-scale **preview** of the envelope with franking zone and stamp, and a note whether the stamp lies entirely within the franking zone.

Each selected stamp is printed in **original size** on its own envelope. The settings are remembered in `umschlag.json` (see below).

## Stored data

Everything is stored per user in `%APPDATA%\Etikettendruck`:

| File | Contents |
|---|---|
| `einstellungen.json` | last chosen printer (`printer`), size (`paper`, empty = automatic), folder of the last PDF (`folder`), language (`language`: empty = like Windows, `de`, `en`) |
| `bereiche.json` | remembered label area, rotations and “sharpen” per label printer |
| `umschlag.json` | envelopes: printer, size, paper tray, rotation, distances (empty = centred in the franking zone) |
| `etikettendruck.log` | log (including detected roll, size used and printable area for each print) |

Etikettendruck sends no data and does not go online. The only connection is to DYMO Connect on your own computer.

## Command line

```
Etikettendruck.exe                      choose a PDF in the open dialog
Etikettendruck.exe FILE.pdf             open this PDF
Etikettendruck.exe selftest [--result FILE]   check PDF rendering
Etikettendruck.exe make-test-pdf FILE   create a test PDF
Etikettendruck.exe version              show version
```

## Troubleshooting

**The label printer blinks or Windows reports an error.**
Usually the size does not match the loaded roll – a DYMO 550/5XL rejects other sizes. On the 550/5XL choose “Automatic (loaded roll)”, otherwise the size of the loaded roll. If the log says the driver does not accept the size, set the roll's size as default in the label printer's Windows printing preferences and choose “Automatic (loaded roll)” in Etikettendruck.

**Several blank labels come out.**
The size is longer than the label – e.g. the 210 mm DHL size is still set but an 89 mm roll is loaded. Adjust the size as above.

**“pdfium.dll could not be loaded”.**
`pdfium.dll` must be in the same folder as `Etikettendruck.exe`. Setup installs it; when building yourself, `build.bat` copies it to `dist\Etikettendruck`.

## Relation to PDF-Ablage

Etikettendruck and PDF-Ablage are separate programs with separate settings. PDF-Ablage keeps its own shipping label feature (print the label right after saving). Etikettendruck is for printing a PDF that is already somewhere (download, e-mail attachment) directly as a label – without a PDF printer in between. They do not share code: Etikettendruck has its own copy of the label logic in this folder.

## License

Copyright (C) 2026 areadox

Etikettendruck is free software: you can redistribute it and/or modify it under the terms of the [GNU General Public License](../LICENSE), version 3 or (at your option) any later version. It comes without any warranty.

PDF rendering uses [pdfium](https://pdfium.googlesource.com/pdfium/) (BSD-style license, `pdfium-LICENSE.txt` in the program folder).
