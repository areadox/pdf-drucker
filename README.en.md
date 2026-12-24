# PDF-Ablage

*[Deutsch](README.md) · English*

**One purpose, no ads, no bundled software – it just works.**

PDF-Ablage is a virtual PDF printer for Windows. Whatever you print to the printer **“PDF-Ablage”** is saved as a PDF in a fixed folder without any dialog – named after date, time and document, e.g. `2026-11-15_09-41-07_Invoice 4711.pdf`.

Why PDF-Ablage exists: many PDF printers today are large packages with editors, converters, ads or extra offers. PDF-Ablage does one thing only – reliably file printouts as PDFs. The setup is about 6 MB, contains no other programs, shows no ads and sends no data (no telemetry; the app only goes online to check GitHub for updates, which you can turn off). And because a PDF printer that suddenly shows a save dialog again after a Windows update is worse than none in daily use, PDF-Ablage regularly checks its own setup and repairs it.

PDF-Ablage is **free software** under the GNU General Public License (see [License](#license)) and speaks **German and English** – by default in the language of Windows.

## Comparison

| | PDF-Ablage | Microsoft Print to PDF | PDFCreator (free edition) | PDF24 Creator |
|---|---|---|---|---|
| Save automatically without a dialog | yes | no, asks for the file name every time | yes (profile setting) | yes (setting per PDF printer) |
| Ads | no | no | yes, according to the vendor in the free edition | ¹ |
| Setup size | approx. 6 MB | included in Windows | approx. 150 MB | approx. 420 MB |
| Other features | filing only, optional extra printouts | none | profiles, merging, e-mail, actions | editor, converter, OCR, fax printer and more |
| Checks and repairs its own printer setup | yes, at start and every 5 minutes | – | ¹ | ¹ |

¹ We found no vendor information on this.
As of November 2026, according to vendor pages and download portals (heise Download, FossHub). The other programs can do much more than PDF-Ablage – if you want to edit, merge or convert PDFs, they are the better choice.

## Typical uses

- **Small offices and workshops:** invoices, delivery notes and order confirmations are filed as PDFs automatically when printed – nobody has to type a file name each time.
- **Older industry or inventory software** that cannot create PDFs itself: just print to “PDF-Ablage” and the invoice is in the invoice folder right away.
- **Filing in several places at once**, e.g. locally, in Nextcloud and on the NAS.
- **Paper and PDF at the same time:** the PDF is saved and also printed on paper – even several times, e.g. an invoice on letterhead from tray 1, as a copy from tray 2 and as a file copy from tray 3.
- **Shipping labels (e.g. DHL):** the PDF is filed, and only the label from it comes out of the label printer (e.g. DYMO LabelWriter with 102 × 210 mm labels).
- **Deutsche Post Internetmarken (stamps):** are detected on the A4 sheet and printed one by one in original size on labels.

You can set up **up to five PDF printers**, each with its own name, file name template and locations – e.g. “PDF-Ablage Invoices” into the invoice folder and “PDF-Ablage Receipts” into the receipts folder. Each printer can have **up to five locations**; the PDF is saved in all of them.

## Installation

1. Download the latest `PDF-Ablage-Setup.exe` from [Releases](../../releases) and run it. It installs without administrator rights to `%LOCALAPPDATA%\Programs\PDF-Ablage`, with a Start menu entry and optional autostart. The setup contains only PDF-Ablage itself – no extra offers. It runs in German or English, depending on Windows.
2. On first start, PDF-Ablage sets up the printer in Windows. An **administrator prompt** appears once; please confirm it.
3. Done: “PDF-Ablage” now appears in every program's print dialog. By default, PDFs go to `Documents\PDF-Ablage`.

**Requirements:** Windows 10/11 or Windows Server (64-bit) with the “Microsoft Print to PDF” printer driver. No additional runtime libraries (e.g. “Visual C++ Redistributable” / `vcruntime140.dll`) are needed – from version 2.10.1 everything is included in PDF-Ablage.

**“Start with Windows” is the default** – the app turns it on once at first start (also after an update). If you turn it off in the tray menu, it stays off.

**Uninstall** via *Settings → Apps*; this also removes the printers. Your PDFs are kept.

**Build it yourself:** install [Rust](https://rustup.rs), optionally [Inno Setup 6](https://jrsoftware.org/isdl.php), then double-click `build.bat`. The script downloads `pdfium.dll` and creates `dist\PDF-Ablage-Setup.exe` (without Inno Setup only the program folder `dist\PDF-Ablage`).

## Settings

Open them via **“Settings …”** in the tray menu, by double-clicking the icon in the notification area, or by starting PDF-Ablage again from the Start menu.

- **Left:** list of PDF printers, **Add** (up to 5) and **Remove**
- **Right**, for the selected printer:
  - **Name** – how the printer appears in the print dialog
  - **Locations** – up to 5; the PDF is saved in all of them. The first one is the **main folder**: “Open target folder” opens it, and the PDF is opened or printed from it.
  - **File name** – template with placeholders, see below
  - **Open the PDF after saving**
  - **Also print the PDF:** up to 4 printouts, each row with **printer** (Windows default printer or a specific one), **paper tray** (“automatic” or a tray of the printer) and **number of copies** (1–9). Rows set to “– no printout –” are skipped. Example invoice: row 1 letterhead from tray 1, row 2 copy from tray 2, row 3 file copy from tray 3.
  - **Shipping label** – after saving, a window opens in which you select the label area on the PDF; only that area is printed on the chosen **label printer** in the chosen **size** – with “Automatic (loaded roll)” in the size of the roll currently loaded (see [Shipping labels](#shipping-labels-eg-dhl) and [Label size and changing rolls](#label-size-and-changing-rolls))
- **Add** asks whether the new printer should print shipping labels. With “Yes”, name (“DHL label”), file name, label printer and size are already filled in – a DYMO is detected automatically, and the size is set to “Automatic (loaded roll)” (see below).
- **Save** applies everything immediately. If printers were added, renamed or removed, the app then sets them up in Windows (one administrator prompt).

### Tray menu

- Settings … (also by double-click)
- Open target folder (submenu if there are several printers)
- Show notifications
- Start with Windows
- **Sprache / Language:** Automatic (like Windows), Deutsch or English – applies at once to the menu, messages and all windows opened afterwards
- **Check / repair printers …**
- Remove all printers …
- Open log
- About PDF-Ablage … (version, license, source code)
- Check for updates … / Check for updates automatically

### Settings file

`C:\ProgramData\PDFDrucker\config.json` – usually edited via the settings window, but it can also be changed directly.

| Key | Meaning |
|---|---|
| `printers` | list of PDF printers (1 to 5), see below |
| `notify` | show a notification after saving (errors are always reported) |
| `language` | user interface language: empty = like Windows, `de` or `en` (the log is always in German) |
| `auto_update_check` | check for updates at start |
| `autostart_default_applied` | autostart was turned on once as the default (internal) |
| `github_token` | read token, only needed if the repository is private |

Per printer in `printers`:

| Key | Meaning |
|---|---|
| `id` | 1–5, stays the same when renaming |
| `name` | printer name in Windows |
| `installed_name` | name at the last setup (internal, detects renames) |
| `target_dir` | main folder (first location) |
| `extra_dirs` | further locations (up to 4) |
| `filename_pattern` | file name template |
| `open_after_save` | open the PDF after saving |
| `print_after_save` | also print the saved PDF on paper (all entries in `prints`) |
| `prints` | printouts (up to 4): each with `printer` (empty = Windows default printer), `tray` (paper tray as named by the driver, empty = automatic) and `copies` (1–9) |
| `print_printer` | printer of the first printout – only for older versions; older settings are moved to `prints` at start |
| `label` | shipping label: select the label area after saving and print it |
| `label_printer` | label printer for it |
| `label_paper` | paper size of the label printer, name as in the driver (empty = automatic: loaded roll on a DYMO 550/5XL, otherwise the default size set in Windows); also used for Internetmarken |

After changing names or the number of printers: run `PDF-Ablage.exe sync` as administrator or choose “Check / repair printers …” in the tray menu.

## Shipping labels (e.g. DHL)

> **Printing a label from a PDF you already have** (download, e-mail attachment)? There is a standalone program for that: **[Etikettendruck](etikettendruck/README.en.md)** in the `etikettendruck` folder – the same label window, but without a PDF printer in between and without PDF-Ablage having to be installed. Etikettendruck can also buy Internetmarke stamps and DHL parcel labels directly through the Deutsche Post and DHL APIs.

Shipping portals such as DHL usually deliver the label as an A4 PDF with notes and a posting receipt. With a shipping label printer, only the label comes out of the label printer:

1. Settings → **Add** → “Should the new printer print shipping labels?” → **Yes**. Choose a location (e.g. Paperless) and **Save**.
2. In the shipping portal, print the label PDF to the printer **“DHL label”**.
3. The PDF is filed as usual, and the window **“Print shipping label”** opens: drag a frame around the label with the mouse once. On the right, the preview shows the label in the size of the label printer.
4. **Print label**. The area is remembered per printer – for the next label, one click is enough.

- **Rotation:** “Automatic” turns a landscape label onto portrait labels (and vice versa); 0°, 90°, 180° and 270° can be set fixed. Shipping labels and Internetmarken each have their own rotation – a fixed rotation for DHL labels does not apply to stamps.
- **Sharpen black/white** makes barcodes clearer on thermal printers.
- Printing uses the resolution of the label printer, not a scaled-down screen view.
- Designed for the DYMO LabelWriter 5XL with 2166659 labels (102 × 210 mm, “2166659 DHL Labels” in the driver) and 99012 (36 × 89 mm) for Internetmarken. Other label printers work the same way if their driver offers the size.
- The PDF is read once when the window opens. If, for example, Paperless picks it up from its consume folder right away, the label can still be printed.
- If the PDF cannot be rendered (e.g. damaged), an error message appears.
- The label printer is only opened briefly for printing itself – never several times at once (that put the DYMO driver into an error state).
- The size is passed to the driver by number and size, or by name – whichever the driver accepts. Some drivers (e.g. DYMO 5XL) report a different size name back but print in the correct size; that is fine. For every label print, the log shows which size was used and how large the printable area is.
- Remembered areas: `C:\ProgramData\PDFDrucker\etikett.json`.

### Label size and changing rolls

You set the size in the settings of the printer under “Shipping label”. It applies to shipping labels and Internetmarken alike, because there is only ever one roll in the printer.

- **“Automatic (loaded roll)”** – recommended and the default for new label printers. A **DYMO LabelWriter 550, 550 Turbo or 5XL** recognises its roll itself (chip in the roll core). Before every label print, PDF-Ablage asks **DYMO Connect** for it and uses the matching size of the driver. When you change rolls – e.g. DHL roll 2166659 for shipping labels ↔ 99012 for Internetmarken – you **do not need to change anything**, neither in PDF-Ablage nor in Windows.
  - Requirement: DYMO Connect is installed. PDF-Ablage starts its web service (`DYMO.WebApi.Win.Host.exe`, https://127.0.0.1:41951) itself if needed; the query stays on your computer.
  - For every label print, the log shows the detected roll, the number of labels left and the chosen size, e.g. *“Eingelegte Rolle in DYMO Label Writer 5XL …: LargeAddressS0722400 (S0722400, noch 255 Etiketten) -> Format „99012 Large Address“”*.
  - The roll is matched to a driver size by its article number or its name. If that is not unambiguous, PDF-Ablage uses the default size from Windows and notes this in the log.
  - **Printers without roll detection** (e.g. **LabelWriter 450 / 450 Turbo**, other brands) or **without DYMO Connect**: the default size set in Windows under *Settings → Printers & scanners → [printer] → Printing preferences* applies. After changing rolls, change the size there.
- **A fixed size** (e.g. “99012 Large Address”) – PDF-Ablage always prints in this size, whatever is set in Windows. If the loaded roll does not match, a 550/5XL blinks and reports an error.

**After updating to 2.9.0:** for existing label printers the size used to be “Printer's default size”; this is now called “Automatic (loaded roll)” and applies without you doing anything. If you chose a fixed size, switch it once to “Automatic (loaded roll)”.

Typical sizes: **2166659 DHL Labels** (102 × 210 mm, shipping labels), **99012 Large Address** (36 × 89 mm, good for Internetmarken), 30252 Address (28 × 89 mm), 11354 (57 × 32 mm).


### Internetmarken (Deutsche Post stamps)

If you print a sheet of Deutsche Post Internetmarken (A4, up to 21 stamps) to a shipping label printer, PDF-Ablage detects the individual stamps (matrix code with “Deutsche Post”, date and price) and outlines them in green:

- Each stamp goes in **original size** on its own label – on the roll currently in the label printer, i.e. the same size as for shipping labels. No separate size setting is needed: the label size is only used to center the stamp and to shrink it if the label is smaller than the stamp.
- Clicking a stamp removes it or adds it back – e.g. for stamps that have already been printed.
- “Select an area myself instead” switches to the normal area selection.
- Detection works on the page image: groups of code and text in stamp size (about 20–80 × 10–50 mm). If there is something large such as a parcel label on the page, nothing is detected; narrow strips under 10 mm such as headers, footers or cut lines do not interfere as long as they do not touch the stamps directly. A single stamp is detected if it contains a matrix code (roughly square field of 6–22 mm with a code pattern) or if the text of the PDF looks like an Internetmarke (“IM” with a date such as “IM 24.09.26”, at least two hexadecimal stamp codes such as “A0 0644 5279”). This also works if the printing program turns the text into an image.

#### Printing stamps on envelopes

Instead of labels, the detected stamps can also be printed directly on **envelopes**: **“Print … on envelope(s) …”** opens a small window with

- **Printer** (preselected: Windows default printer), **envelope size** (preselected: an envelope size of the driver, preferably DL, otherwise C6/5, C6, C5, C4) and **paper tray** (e.g. manual feed or envelope tray),
- **Rotation when printing**: “Automatic” prints in landscape; if the stamp ends up in the wrong place on the envelope (e.g. bottom left), choose 180° or 90°/270° here – depending on how your printer feeds envelopes,
- **Distance from right/top (mm)**: empty = the stamp is centred in the **Deutsche Post franking zone (74 × 40 mm top right)**; your own values compensate for a printer offset,
- a true-to-scale **preview** of the envelope with franking zone and stamp, and a note whether the stamp lies entirely within the franking zone.

Each selected stamp is printed in **original size** on its own envelope. The settings are remembered in `C:\ProgramData\PDFDrucker\umschlag.json` (shared by all PDF-Ablage printers). Like the label window, it only appears for printers with “Shipping label” turned on.

## File name template

Default: `{datum}_{uhrzeit}_{titel}.pdf` → `2026-11-15_09-41-07_Invoice 4711.pdf`

| Placeholder | Replaced by | Example |
|---|---|---|
| `{title}` or `{titel}` | document name from the print job, without program prefix and extension (“Microsoft Word - Offer.docx” → “Offer”) | `Offer` |
| `{date}` or `{datum}` | date | `2026-11-15` |
| `{time}` or `{uhrzeit}` | time (hours-minutes-seconds) | `09-41-07` |
| `{program}` or `{programm}` | program that printed | `Word`, `Excel`, `Edge`, `Faktura` |

- Upper/lower case of placeholders does not matter. `{zeit}` from older versions still works like `{uhrzeit}`.
- You may write the `.pdf` extension in the template or leave it out – it is always added exactly once.
- An unknown placeholder (e.g. the typo `{titel2}`) is reported when saving the settings.
- **`{program}`** is detected from the document name (Word, Excel, PowerPoint) and otherwise from the program window that was in front when printing. That is almost always right; but if a program prints in the background while you work in another window, the other program is used. If nothing can be detected, the placeholder and its separator are dropped: `{date}_{program}_{title}` then gives `2026-11-15_Offer`.

To make every file name valid on Windows:

- **Invalid characters** `< > : " / \ | ? *` and control characters are replaced by `_`, multiple spaces are merged, dots and spaces at the start and end are removed.
- **Reserved names** such as `CON`, `NUL` or `COM1` get a leading `_`.
- **Names that are too long** are shortened: at most 150 characters, and the full path stays under 260 characters so that Explorer, backup programs and older software can open the file without problems.
- **Same name:** nothing is ever overwritten. If the file already exists, the new one is called `…_2.pdf`, `…_3.pdf` and so on.
- PDFs are first written under a temporary name (`.part`) and then filed – so cloud folders never sync half-written files.

## Reliability after Windows updates

Windows updates can change printers: the port is reset (then “Microsoft Print to PDF” suddenly shows a save dialog again), a printer disappears or the driver is replaced. That is why PDF-Ablage checks **at start and then every 5 minutes** whether

- every configured printer exists in Windows,
- it still points to PDF-Ablage (port `\\.\pipe\PDFAblage`),
- it uses the “Microsoft Print to PDF” driver,
- the port and the driver are registered in Windows.

If something is wrong, PDF-Ablage reports it immediately with a notification and starts the repair. Windows shows an **administrator prompt** for this; after you confirm, PDF-Ablage sets up the printers again and reports the result. If you decline the prompt, you get an error message, and PDF-Ablage does not ask again every 5 minutes for the same problems – you can start it again at any time via **“Check / repair printers …”** in the tray menu. Everything is recorded in the log.

The check itself needs no administrator rights and costs practically no computing time.

### Test the self-repair yourself

The `scripts` folder contains `drucker-defekt-simulieren.ps1`. It changes the printer the way a Windows update can. Open PowerShell **as administrator** and run it in the repository folder:

```powershell
# Allow scripts for this session if needed
Set-ExecutionPolicy -Scope Process Bypass

# Switch the port to the save dialog (the most common case after updates)
.\scripts\drucker-defekt-simulieren.ps1 -Fall Anschluss

# Other cases: different driver, printer deleted, printer and port deleted
.\scripts\drucker-defekt-simulieren.ps1 -Fall Treiber
.\scripts\drucker-defekt-simulieren.ps1 -Fall Drucker
.\scripts\drucker-defekt-simulieren.ps1 -Fall Alles
```

The running tray app should then show a message and the administrator prompt within 5 minutes – immediately if you choose “Check / repair printers …” in the tray menu. Afterwards, print a test page to “PDF-Ablage”: it must land in the target folder without a dialog.

With `-Automatisch`, the script checks the repair without the tray app: `check` must find the problem, `repair` must fix it, and `check` must be clean afterwards. If PDF-Ablage is not in the default folder, pass the path with `-Exe`, and another printer with `-Drucker`.

The same four cases are also tested automatically on Windows with every build (see below).

## Troubleshooting

**A save dialog appears when printing.**
The printer no longer points to PDF-Ablage. Choose “Check / repair printers …” in the tray menu and confirm the administrator prompt. If PDF-Ablage is not running, start it from the Start menu first.

**The PDF does not arrive, the job shows “Error” in the print queue.**
PDF-Ablage is not running. Start the app from the Start menu – waiting jobs are picked up automatically. To prevent this, turn on “Start with Windows” in the tray menu.

**“Location not reachable”.**
A folder (e.g. a network drive) was not available. The PDF is still in all other locations. Check the folder or change it in the settings.

**The extra printout does not work.**
In the settings under “Also print the PDF”, choose a real printer in each row. If the paper comes from the wrong tray, set the tray in the row instead of “automatic”; if the driver no longer finds a configured tray, the default tray is used and this is noted in the log. All printouts also work if the location (e.g. Paperless) has already picked up the PDF. PDF-Ablage never prints to a PDF-Ablage printer (that would be an endless loop) – if one of them is the Windows default printer, please choose a specific printer.

**Windows SmartScreen or Microsoft Defender warns.**
Setup and program are not signed. With SmartScreen, click “More info” → “Run anyway”. If Defender reports a detection, it is a false positive; you can report it at [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/en-us/wdsi/filesubmission).

**The label printer blinks or Windows reports an error.**
Usually the chosen size does not match the loaded roll – a DYMO LabelWriter 550/5XL recognises its roll and rejects other sizes. On a 550/5XL set the size to “Automatic (loaded roll)”, otherwise choose the size of the loaded roll. For every label print, the log shows which size was used. If the log says “Treiber übernimmt das Format … nicht” (driver does not accept the size), the driver does not apply the chosen size: then set the size of the loaded roll as the default in Windows under *Printers → Printing preferences* of the label printer and choose “Automatic (loaded roll)” in PDF-Ablage. If the label printer does not print from the manufacturer's software either (e.g. DYMO Connect), the problem is the printer itself: clear the queue, reload the roll, turn the printer off and on.

**Several blank labels come out.**
The size is longer than the label – e.g. Windows still has the 210 mm DHL size set, but an 89 mm roll is loaded. On a 550/5XL set the size to “Automatic (loaded roll)”; on other label printers set the size of the loaded roll in the Windows printing preferences.

**The roll is not detected (log: “Rolle … nicht abfragbar” or no “Eingelegte Rolle” entry).**
Check that DYMO Connect is installed and shows the printer and roll. If the web service does not start by itself, run `C:\Program Files (x86)\DYMO\DYMO Connect\DYMO.WebApi.Win.Host.exe` once. Until then, the default size from Windows applies. The LabelWriter 450 cannot detect its roll at all.

**The label printer feeds only a small bit and then whirs for a long time (LabelWriter 450).**
This is a mechanical problem and has nothing to do with PDF-Ablage: reload the roll (labels come off the bottom of the roll, spool all the way left, label against the left edge of the slot), remove jammed labels or labels stuck to the roller using the release lever. If that does not help, the feed or sensor is probably faulty.

**Where can I find details?**
In the log: tray menu → “Open log”, or `C:\ProgramData\PDFDrucker\pdf_drucker.log`. It lists every saved PDF, every printer check with the problems found and the result of every repair. The log is always in German. If it grows beyond 2 MB, it is moved to `pdf_drucker.old.log` at the next start. Run `PDF-Ablage.exe check` in a command prompt to see the current state of the printers.

## How it works

1. Every PDF-Ablage printer uses the built-in Windows driver **Microsoft Print to PDF** – PDF-Ablage does not install a driver of its own.
2. All PDF-Ablage printers share one port, the named pipe `\\.\pipe\PDFAblage`. Windows hands each print job to the app individually and processes them one after another – even many documents printed right after each other or on several printers at once arrive complete and separate.
3. When receiving, the app reads from the print queue which printer is printing and what the document is called – so printer and name always match the file. If an empty transfer arrives, the app restarts the job.
4. The PDF is saved in each of the printer's locations using the printer's file name template.
5. For extra printouts, the pages are rendered with [pdfium](https://pdfium.googlesource.com/pdfium/) and sent to the chosen printer via the Windows print interface – without Acrobat or other PDF programs.
6. Printers and port are set up with Windows' PowerShell commands (`Add-PrinterPort`, `Add-Printer`, `Set-Printer`); the check uses the Windows print API without administrator rights.

## Updates

At start (and via **“Check for updates …”** in the menu), the app checks whether there is a newer version under [Releases](../../releases). On request, it downloads the new setup, installs it silently in the background and restarts. The automatic check can be turned off in the tray menu.

- Only if the repository is **private**, the app needs a GitHub token: create a [fine-grained token](https://github.com/settings/personal-access-tokens/new) for this repository only with **Contents: Read-only** and enter it in `config.json` under `github_token`.

**Publishing a new version:** under [Actions → EXE bauen](../../actions/workflows/build.yml), click **“Run workflow”**, enter the version (e.g. `2.8.0`) and start it. The build tests the app on Windows (taking over old settings, setting up three printers, printing 10 documents to all three at once and checking folders, file names and templates, filing in three locations and the behaviour with an unreachable location, extra printouts, renaming and removing printers, **self-repair with a changed port, deleted printer, different driver and missing port**, printing without the app running, starting the tray app and settings window), sets the version number and creates a release with the setup. Alternatively, push a Git tag `v2.8.0`.

## Command line

German and English command names both work; the help text follows the language setting.

```
PDF-Ablage.exe                          start the tray app (if already running: open settings)
PDF-Ablage.exe help                     help
PDF-Ablage.exe settings                 open the settings window
PDF-Ablage.exe check                    check printers, port and driver (exit code 1 on problems)
PDF-Ablage.exe repair                   fix problems (administrator, no window, result in the log)
PDF-Ablage.exe sync                     set up all printers as configured (administrator)
PDF-Ablage.exe install [--name NAME] [--folder PATH]   set up the first printer (administrator)
PDF-Ablage.exe uninstall                remove all PDF-Ablage printers (administrator)
PDF-Ablage.exe run                      receive print jobs without tray
PDF-Ablage.exe autostart [--off]
PDF-Ablage.exe config
PDF-Ablage.exe print FILE [PRINTER]     print a PDF
PDF-Ablage.exe label FILE [--printer-id N]   pick the shipping label from the PDF and print it
PDF-Ablage.exe selftest [PRINTER]       check rendering/test print
PDF-Ablage.exe version
```

## Project structure

| File | Content |
|---|---|
| `src/main.rs` | command line commands (German and English names) |
| `src/i18n.rs` | user interface language (German/English) |
| `src/tray.rs` | tray icon, menu, notifications, regular printer check and self-repair |
| `src/settings.rs` | settings window |
| `src/config.rs` | settings (up to 5 printers), taking over old settings (with tests) |
| `src/watch.rs` | receiving via the named pipe, filing in all locations, restarting empty transfers, print queue |
| `src/spooler.rs` | printer list, print jobs, document name, ports, drivers, paper sizes and trays |
| `src/pdf.rs` | rendering PDFs (pdfium) and printing (GDI), label printer with fixed paper size |
| `src/label.rs` | “Print shipping label” window: select area, Internetmarken, preview, label printing |
| `src/envelope.rs` | “Print stamps on envelopes” window: printer, size, tray, position, preview with franking zone |
| `src/install.rs` | creating/renaming/repairing/removing printers in Windows, check, autostart |
| `src/update.rs` | updates via GitHub Releases |
| `src/logic.rs` | file name template and cleanup, printer check, versions, test PDF, crop/rotation for labels, Internetmarken detection (with tests) |
| `src/logging.rs` | log |
| `installer/pdf-ablage.iss` | Inno Setup installer (German/English) |
| `scripts/drucker-defekt-simulieren.ps1` | simulate a broken printer, test the self-repair |
| `docs/website-text.md` | text for areadox.de (German/English) |
| `LICENSE` | GNU General Public License v3 |

## Support

If the program helps you, I'd appreciate a coffee: [ko-fi.com/areadox](https://ko-fi.com/areadox) – voluntary, no strings attached.

## License

Copyright (C) 2026 areadox

PDF-Ablage is free software: you can redistribute it and/or modify it under the terms of the **GNU General Public License, version 3** or (at your option) any later version – including commercially. Anyone who distributes a modified version must also publish its source code under the GPL. PDF-Ablage is provided without any warranty. The full text is in [LICENSE](LICENSE); it is also included with the setup.

## Notes

- `pdfium.dll` comes from [bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) (BSD license, included as `pdfium-LICENSE.txt`).
- PDF-Ablage collects no usage data. Network access only happens for the update check on GitHub.
