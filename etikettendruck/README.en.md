# Etikettendruck

*[Deutsch](README.md) · English*

**Shipping labels and stamps from a PDF straight to your label printer or envelope – no A4 detour. Buy Internetmarke stamps and DHL parcel labels directly if you like.**

Etikettendruck ("label printing") opens a PDF (e.g. an A4 DHL label), you drag a frame around the label with the mouse, and only that area comes out of the label printer at full printer resolution (e.g. DYMO LabelWriter with 102 × 210 mm labels). Deutsche Post Internetmarke stamps are detected on the A4 sheet and printed one per label or directly on envelopes in original size. With your own access data, Etikettendruck also buys Internetmarke stamps (Portokasse) and DHL parcel labels (business customers) directly through the Deutsche Post and DHL APIs – see [Buying postage](#buying-postage-internetmarke-and-dhl-parcel-labels).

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
- Start Etikettendruck from the **Start menu** – in the start window click **“Open PDF …”** (the dialog starts in the folder of the last PDF, otherwise in *Downloads*) or drag the PDF onto the start window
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

## Buying postage: Internetmarke and DHL parcel labels

Etikettendruck can also buy postage directly through the Deutsche Post and DHL APIs and print it right away – no browser, no PDF in between. Start window (start Etikettendruck without a PDF) → **“Buy Internetmarke …”** or **“Create DHL parcel label …”**. In the purchase window you choose the **type** at the top.

- **Internetmarke** (letters, postcards, goods and book shipments): choose product and quantity, buy. The amount is debited from your **Portokasse**. The stamps are printed in original size on the label printer or on envelopes (see above) – selectable under “Print on”. For window envelopes the stamp is enough; with **“Print sender and recipient on the stamp”** the address is part of the stamp (for envelopes without a window). Products and prices come from Deutsche Post and are refreshed once a day.
- **DHL parcel label (online franking, no contract)** – for everyone without a DHL business customer contract (DHL calls this “fewer than 200 parcels a year”): choose recipient and product (Päckchen, Paket 2 kg, 5 kg, 10 kg … – prices come from DHL and depend on the recipient's country), click **“Go to payment …”**. Etikettendruck puts the shipment into a DHL shopping cart and opens the **payment page in the browser**; you pay there (PayPal, credit card etc.). Then enter the **shopping cart number** from the confirmation (confirmation page or subject of the confirmation e-mail sent to the sender e-mail) in the **“Cart number”** field and click **“Fetch label”** – the label is downloaded as a PDF, saved and opened in the label window. The **PAKID** of a single label works as well. If DHL already returns the cart number when the cart is created, Etikettendruck fills it in itself.
- **DHL parcel label (business customers)** with a DHL contract: enter recipient, product (Paket, Kleinpaket, Paket International, Europaket, Warenpost International) and weight. The label is billed via your **DHL business customer contract**, created in the chosen label format (default: thermal label 103 × 199 mm, fits DYMO 102 × 210 mm) and then opened in the label window – select the area and print as usual.
- Etikettendruck asks before every purchase. Before the first Internetmarke purchase it shows the Deutsche Post [INTERNETMARKE terms and conditions](https://www.internetmarke.de/agb.html); they must be accepted (this is remembered). Everything bought is **saved immediately** in `Documents\Etikettendruck\Käufe` (Deutsche Post response, stamps as ZIP/PNG, DHL labels as PDF) and logged in `kaeufe.csv` (date, product, amount, order or shipment number, recipient).
- **“Reprint purchased stamps …”** prints stamps from the purchase folder again. If you choose the saved `…_Internetmarke_….json`, the stamps are downloaded again from Deutsche Post – e.g. if the download failed after payment. You are not charged again.

### Recipients

Type recipients in the purchase window; used addresses are saved and can be picked under **“Saved”**. **“Import CSV …”** takes addresses from a file (e.g. an export from a shop or invoicing program). Semicolon, comma or tab and headers such as *Name* or *Vorname/Nachname*, *Firma*, *Straße* and *Hausnummer* (or street with number in one column), *PLZ*, *Ort*, *Land* are recognised – also in English (*name, company, street, zip, city, country …*) and with prefixes like *shipping_*. UTF-8 and Excel files (Windows-1252) are read.

Enter the **sender** once under **“Access data & sender …”**.

### Setup (once)

You need a registered business: according to its terms, the Internetmarke API is for entrepreneurs (§ 14 BGB) only.

1. **Portokasse** (for Internetmarke): create and top it up at [portokasse.deutschepost.de](https://portokasse.deutschepost.de).
2. **DHL developer portal**: register at [developer.dhl.com](https://developer.dhl.com) and create an **app**. Add these APIs to it:
   - *Deutsche Post INTERNETMARKE (Post & Parcel Germany)* – also request access via the [Deutsche Post form](https://www.deutschepost.de/formular-ima); approval only happens during business hours and may take up to 24 hours; the *Products API* is then enabled automatically,
   - *DHL Parcel DE Private Shipping (Post & Parcel Germany)* – for DHL parcels **without a contract** (online franking); needs only the API key,
   - *DHL Parcel DE Shipping (Post & Parcel Germany)* – only for DHL parcels **with a business customer contract**.
   
   Note the app's **API key** and **API secret**. One app may have several of these APIs; Etikettendruck uses the same API key for all of them.
3. In the **Portokasse**, approve the app once under *Meine Daten → Geschäftsanwendungen* – otherwise Deutsche Post answers “401 Unauthorized”.
4. **DHL parcels** need a **DHL business customer account** with an **EKP number** (10 digits). User and password are those of the [Post & DHL business customer portal](https://geschaeftskunden.dhl.de) (ideally a separate system user). The **participation** per product (2 characters, usually `01`) is listed there under *Vertragsdaten*.
5. In Etikettendruck open **“Access data & sender …”**, enter everything, **“Test connection”**, save. For online franking the API key and a complete **sender in Germany with an e-mail address** are enough – Portokasse and business customer data may stay empty.

**Trying Internetmarke without costs (developer Portokasse):** on request, Deutsche Post permanently converts a Portokasse into an unbilled *developer Portokasse*. Register a **new** Portokasse (with a real e-mail address) and **neither top it up nor use it before**. Then e-mail [it-csp@deutschepost.de](mailto:it-csp@deutschepost.de) asking for the conversion, with the **ID of the Portokasse** (shown after signing in to the Portokasse) and the registered e-mail address. After confirmation you can fill it with up to €1,000 of test credit at a time via *“Interne Aufladung”* in the web frontend. Stamps from it carry the note **“Muster”** and are not valid; the developer Portokasse may only be used for testing. The app must be approved under *Geschäftsanwendungen* there as well. In Etikettendruck simply enter its e-mail and password.

**Trying it without a DHL contract:** with just the API key and secret you can switch on the **DHL test environment**. DHL's public test credentials are used then; there are no costs and the labels are invalid (file name with `_TEST`).

**Online franking in the test environment:** with the DHL test environment switched on, shopping cart and label download also go to the DHL sandbox. Its payment page asks for a user and password, which Etikettendruck shows before opening it (public test credentials from the DHL documentation).

**Good to know about online franking:** the shipment is only prepared at DHL – a label only exists once you have paid in the browser. Sender and recipient may only contain characters from the Western European character set (Latin-1) and none of `?*^!#%$:{}[]`; Etikettendruck removes such characters before sending. For a Packstation or post office enter “Packstation” or “Postfiliale” as the street, its number as the house number and the Postnummer as address line 2. DHL does not explicitly describe the flow without your own server receiving DHL's notification; if “Fetch label” does not work with the cart number, open the label from DHL's confirmation page as a PDF in Etikettendruck.

**Good to know:** if the Internetmarke API is not used for 180 days, Deutsche Post may end the access – then request it again. Etikettendruck reloads products and prices from Deutsche Post every day (for example, a new price list applies from 1 January 2027); **“Reload prices”** does this immediately.

Passwords and the API secret are stored encrypted with the Windows data protection API and can only be read by your Windows account on this computer.

## Stored data

Everything is stored per user in `%APPDATA%\Etikettendruck`:

| File | Contents |
|---|---|
| `einstellungen.json` | last chosen printer (`printer`), size (`paper`, empty = automatic), folder of the last PDF (`folder`), language (`language`: empty = like Windows, `de`, `en`) |
| `bereiche.json` | remembered label area, rotations and “sharpen” per label printer |
| `umschlag.json` | envelopes: printer, size, paper tray, rotation, distances (empty = centred in the franking zone) |
| `zugang.json` | access data for Deutsche Post and DHL (passwords and secret encrypted), sender, last chosen products |
| `empfaenger.json` | saved recipients |
| `dhl-online-produkte.json` | products and prices of DHL online franking (cached for one day) |
| `internetmarke-produkte.json` | Deutsche Post products and prices (cached for one day) |
| `etikettendruck.log` | log (including detected roll, size used and printable area for each print) |

Purchased stamps, labels and the purchase log are stored in `Documents\Etikettendruck\Käufe`.

Etikettendruck only goes online when you buy postage: then it connects to the Deutsche Post and DHL APIs (`api-eu.dhl.com`, for tests `api-sandbox.dhl.com`) and downloads the purchased stamps. Otherwise it sends no data; the only other connection is to DYMO Connect on your own computer.

## Command line

```
Etikettendruck.exe                      start window (open PDF, buy postage)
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
