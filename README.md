# PDF-Ablage

*Deutsch · [English](README.en.md)*

**Ein Zweck, keine Werbung, keine Bündel-Software – funktioniert einfach.**

PDF-Ablage ist ein virtueller PDF-Drucker für Windows. Alles, was Sie auf den Drucker **„PDF-Ablage“** drucken, landet ohne Nachfrage als PDF in einem festen Ordner – benannt nach Datum, Uhrzeit und Dokument, z. B. `2026-11-15_09-41-07_Rechnung 4711.pdf`.

Warum es PDF-Ablage gibt: Viele PDF-Drucker sind heute große Pakete mit Editor, Konverter, Werbung oder Zusatzangeboten. PDF-Ablage macht nur eine Sache – Ausdrucke zuverlässig als PDF ablegen. Das Setup ist rund 6 MB groß, enthält keine weiteren Programme, zeigt keine Werbung und sendet keine Daten (keine Telemetrie; ins Internet geht die App nur für die Update-Prüfung bei GitHub, die Sie abschalten können). Und weil ein PDF-Drucker, der nach einem Windows-Update plötzlich wieder einen Speichern-Dialog zeigt, im Alltag schlimmer ist als gar keiner, prüft PDF-Ablage seine Einrichtung regelmäßig selbst und repariert sie.

PDF-Ablage ist **freie Software** unter der GNU General Public License (siehe [Lizenz](#lizenz)) und spricht **Deutsch und Englisch** – standardmäßig in der Sprache von Windows.

## Vergleich

| | PDF-Ablage | Microsoft Print to PDF | PDFCreator (kostenlose Version) | PDF24 Creator |
|---|---|---|---|---|
| Automatisch speichern ohne Dialog | ja | nein, fragt jedes Mal nach dem Dateinamen | ja (Profil-Einstellung) | ja (Einstellung je PDF-Drucker) |
| Werbung | nein | nein | ja, laut Hersteller in der kostenlosen Version | ¹ |
| Größe des Setups | ca. 6 MB | in Windows enthalten | ca. 150 MB | ca. 420 MB |
| Weitere Funktionen | nur Ablage, optional zusätzlicher Ausdruck | keine | Profile, Zusammenfügen, E-Mail, Aktionen | Editor, Konverter, OCR, Fax-Drucker u. v. m. |
| Prüft und repariert die eigene Druckereinrichtung | ja, beim Start und alle 5 Minuten | – | ¹ | ¹ |

¹ Dazu haben wir keine Herstellerangabe gefunden.
Stand: November 2026, Angaben laut Herstellerseiten bzw. Download-Portalen (heise Download, FossHub). Die anderen Programme können deutlich mehr als PDF-Ablage – wenn Sie PDFs bearbeiten, zusammenfügen oder umwandeln möchten, sind sie die bessere Wahl.

## Typische Einsatzfälle

- **Kleine Büros und Werkstätten:** Rechnungen, Lieferscheine und Auftragsbestätigungen werden beim Drucken automatisch als PDF abgelegt – ohne dass jemand jedes Mal einen Dateinamen eintippt.
- **Ältere Branchen- oder Warenwirtschaftssoftware**, die selbst kein PDF erzeugen kann: Einfach auf „PDF-Ablage“ drucken, die Rechnung liegt sofort im Rechnungsordner.
- **Ablage an mehreren Orten gleichzeitig**, z. B. lokal, in der Nextcloud und auf dem NAS.
- **Papier und PDF zugleich:** Die PDF wird gespeichert und zusätzlich auf Papier ausgegeben – auch mehrfach, z. B. eine Rechnung auf Briefpapier aus Fach 1, als Durchschlag aus Fach 2 und als Ablage aus Fach 3.
- **Versandetiketten (z. B. DHL):** Die PDF wird abgelegt, und nur das Etikett daraus kommt aus dem Etikettendrucker (z. B. DYMO LabelWriter mit Etiketten 102 × 210 mm).
- **Internetmarken der Deutschen Post:** werden auf dem A4-Bogen erkannt und einzeln in Originalgröße auf Etiketten gedruckt.

Sie können **bis zu fünf PDF-Drucker** einrichten, jeder mit eigenem Namen, eigener Dateinamen-Vorlage und eigenen Speicherorten – z. B. „PDF-Ablage Rechnungen“ in den Rechnungsordner und „PDF-Ablage Belege“ in den Belegordner. Jeder Drucker kann **bis zu fünf Speicherorte** haben; die PDF wird in allen abgelegt.

## Installation

1. Unter [Releases](../../releases) die neueste `PDF-Ablage-Setup.exe` herunterladen und ausführen. Installiert wird ohne Administratorrechte nach `%LOCALAPPDATA%\Programs\PDF-Ablage`, mit Startmenü-Eintrag und optionalem Autostart. Das Setup enthält nur PDF-Ablage selbst – keine Zusatzangebote.
2. Beim ersten Start richtet PDF-Ablage den Drucker in Windows ein. Dafür erscheint einmal eine **Administrator-Abfrage**, die Sie bestätigen.
3. Fertig: Im Druckdialog jedes Programms steht jetzt „PDF-Ablage“. Die PDFs landen standardmäßig in `Dokumente\PDF-Ablage`.

**Voraussetzungen:** Windows 10/11 oder Windows Server (64 Bit) mit dem Druckertreiber „Microsoft Print to PDF“. Weitere Laufzeitbibliotheken (z. B. „Visual C++ Redistributable“ / `vcruntime140.dll`) sind nicht nötig – ab Version 2.10.1 ist alles in PDF-Ablage enthalten.

**„Mit Windows starten“ ist Standard** – die App schaltet es beim ersten Start einmalig ein (auch nach einem Update). Schalten Sie es im Tray-Menü aus, bleibt es aus.

**Deinstallieren** über *Einstellungen → Apps*; dabei werden auch die Drucker entfernt. Ihre PDFs bleiben erhalten.

**Selbst bauen:** [Rust](https://rustup.rs) installieren, optional [Inno Setup 6](https://jrsoftware.org/isdl.php), dann `build.bat` doppelklicken. Das Skript lädt `pdfium.dll` herunter und erzeugt `dist\PDF-Ablage-Setup.exe` (ohne Inno Setup nur den Programmordner `dist\PDF-Ablage`).

## Einstellungen

Öffnen über **„Einstellungen …“** im Tray-Menü, per Doppelklick auf das Symbol im Infobereich oder durch erneutes Starten von PDF-Ablage über das Startmenü.

- **Links:** Liste der PDF-Drucker, **Hinzufügen** (bis zu 5) und **Entfernen**
- **Rechts**, für den gewählten Drucker:
  - **Name** – so erscheint der Drucker im Druckdialog
  - **Speicherorte** – bis zu 5; die PDF wird in allen gespeichert. Der erste ist der **Hauptordner**: Den öffnet „Zielordner öffnen“, und aus ihm wird die PDF geöffnet bzw. ausgedruckt.
  - **Dateiname** – Vorlage mit Platzhaltern, siehe unten
  - **PDF nach dem Speichern öffnen**
  - **PDF zusätzlich ausdrucken:** bis zu 4 Ausdrucke, je Zeile **Drucker** (Windows-Standarddrucker oder ein bestimmter), **Papierfach** („automatisch“ oder ein Fach des Druckers) und **Anzahl** (1–9). Zeilen mit „– kein Ausdruck –“ entfallen. Beispiel Rechnung: Zeile 1 Briefpapier aus Fach 1, Zeile 2 Durchschlag aus Fach 2, Zeile 3 Ablage aus Fach 3.
  - **Versandetikett** – nach dem Speichern öffnet sich ein Fenster, in dem Sie auf der PDF den Etikettbereich wählen; nur dieser wird auf den gewählten **Etikettendrucker** im gewählten **Format** gedruckt – bei „Automatisch (eingelegte Rolle)“ im Format der Rolle, die gerade drin ist (siehe [Versandetiketten](#versandetiketten-z-b-dhl) und [Etikettenformat und Rollenwechsel](#etikettenformat-und-rollenwechsel))
- **Hinzufügen** fragt, ob der neue Drucker Versandetiketten drucken soll. Bei „Ja“ sind Name („DHL-Etikett“), Dateiname, Etikettendrucker und Format schon vorausgefüllt – ein DYMO wird automatisch erkannt, als Format ist „Automatisch (eingelegte Rolle)“ gewählt (siehe unten).
- **Speichern** übernimmt alles sofort. Wurden Drucker hinzugefügt, umbenannt oder entfernt, richtet die App sie danach in Windows ein (eine Administrator-Abfrage).

### Tray-Menü

- Einstellungen … (auch per Doppelklick)
- Zielordner öffnen (bei mehreren Druckern als Untermenü)
- Benachrichtigung anzeigen
- Mit Windows starten
- **Drucker prüfen / reparieren …**
- Alle Drucker entfernen …
- **Sprache / Language:** Automatisch (wie Windows), Deutsch oder English – gilt sofort für Menü, Meldungen und alle danach geöffneten Fenster
- Protokoll öffnen
- Über PDF-Ablage … (Version, Lizenz, Quellcode)
- Nach Updates suchen … / Automatisch nach Updates suchen

### Einstellungsdatei

`C:\ProgramData\PDFDrucker\config.json` – normalerweise über das Einstellungsfenster bearbeitet, lässt sich aber auch direkt ändern.

| Schlüssel | Bedeutung |
|---|---|
| `printers` | Liste der PDF-Drucker (1 bis 5), siehe unten |
| `notify` | Benachrichtigung nach dem Speichern anzeigen (Fehler werden immer gemeldet) |
| `language` | Sprache der Oberfläche: leer = wie Windows, `de` oder `en` (das Protokoll bleibt immer Deutsch) |
| `auto_update_check` | beim Start nach Updates suchen |
| `autostart_default_applied` | Autostart wurde einmalig als Standard eingeschaltet (intern) |
| `github_token` | Lese-Token, nur bei privatem Repo nötig |

Je Drucker in `printers`:

| Schlüssel | Bedeutung |
|---|---|
| `id` | 1–5, bleibt beim Umbenennen gleich |
| `name` | Name des Druckers in Windows |
| `installed_name` | Name beim letzten Einrichten (intern, erkennt Umbenennungen) |
| `target_dir` | Hauptordner (erster Speicherort) |
| `extra_dirs` | weitere Speicherorte (bis zu 4) |
| `filename_pattern` | Dateinamen-Vorlage |
| `open_after_save` | PDF nach dem Speichern öffnen |
| `print_after_save` | gespeicherte PDF zusätzlich auf Papier ausdrucken (alle Einträge in `prints`) |
| `prints` | Ausdrucke (bis zu 4): je `printer` (leer = Windows-Standarddrucker), `tray` (Papierfach wie im Treiber, leer = automatisch) und `copies` (1–9) |
| `print_printer` | Drucker des ersten Ausdrucks – nur für ältere Versionen; ältere Einstellungen werden beim Start in `prints` übernommen |
| `label` | Versandetikett: nach dem Speichern Etikettbereich wählen und drucken |
| `label_printer` | Etikettendrucker dafür |
| `label_paper` | Papierformat des Etikettendruckers, Name wie im Treiber (leer = automatisch: eingelegte Rolle bei DYMO 550/5XL, sonst Standardformat aus Windows); gilt auch für Internetmarken |

Nach Änderungen an Namen oder an der Anzahl der Drucker: `PDF-Ablage.exe sync` als Administrator ausführen oder im Tray-Menü „Drucker prüfen / reparieren …“ wählen.

## Versandetiketten (z. B. DHL)

> **Etikett aus einer PDF drucken, die schon irgendwo liegt** (Download, E-Mail-Anhang)? Dafür gibt es das eigenständige Programm **[Etikettendruck](etikettendruck/README.md)** im Ordner `etikettendruck` – dasselbe Etikettenfenster, aber ohne PDF-Drucker dazwischen und ohne dass PDF-Ablage installiert sein muss. Etikettendruck kann außerdem Internetmarken und DHL-Paketmarken direkt über die Schnittstellen von Post und DHL kaufen.

Versandportale wie DHL liefern das Etikett meist als A4-PDF mit Hinweisen und Einlieferungsbeleg. Mit einem Versandetikett-Drucker kommt nur das Etikett aus dem Etikettendrucker:

1. Einstellungen → **Hinzufügen** → „Soll der neue Drucker Versandetiketten drucken?“ → **Ja**. Speicherort wählen (z. B. Paperless) und **Speichern**.
2. Im Versandportal das Etikett-PDF auf den Drucker **„DHL-Etikett“** drucken.
3. Die PDF wird wie gewohnt abgelegt, und das Fenster **„Versandetikett drucken“** öffnet sich: einmal mit der Maus einen Rahmen um das Etikett ziehen. Rechts zeigt die Vorschau das Etikett im Format des Etikettendruckers.
4. **Etikett drucken**. Der Bereich wird je Drucker gemerkt – beim nächsten Etikett genügt ein Klick.

- **Drehung:** „Automatisch“ dreht ein querliegendes Etikett auf hochkant liegende Etiketten (und umgekehrt); 0°, 90°, 180° und 270° lassen sich fest einstellen. Paketscheine und Internetmarken haben je eine eigene Drehung – eine feste Drehung für DHL-Etiketten gilt also nicht für Marken.
- **Schwarz/Weiß schärfen** macht Barcodes auf Thermodruckern klarer.
- Gedruckt wird in der Auflösung des Etikettendruckers, nicht verkleinert aus der Bildschirmansicht.
- Ausgelegt für DYMO LabelWriter 5XL mit Etiketten 2166659 (102 × 210 mm, im Treiber „2166659 DHL Labels“) und 99012 (36 × 89 mm) für Internetmarken. Andere Etikettendrucker gehen genauso, sofern ihr Treiber das Format anbietet.
- Die PDF wird beim Öffnen des Fensters einmal eingelesen. Holt z. B. Paperless sie gleich aus seinem Eingangsordner ab, lässt sich das Etikett trotzdem drucken.
- Lässt sich die PDF nicht darstellen (z. B. beschädigt), erscheint eine Fehlermeldung.
- Der Etikettendrucker wird nur für den Druck selbst kurz geöffnet – nie mehrfach gleichzeitig (das brachte den DYMO-Treiber in eine Störung).
- Das Format bekommt der Treiber über Nummer und Größe bzw. den Namen – je nachdem, was der Treiber übernimmt. Manche Treiber (z. B. DYMO 5XL) melden dabei einen anderen Formatnamen zurück, drucken aber in der richtigen Größe; das ist in Ordnung. Im Protokoll steht bei jedem Etikettdruck, welches Format verwendet wurde und wie groß die bedruckbare Fläche ist.
- Gemerkte Bereiche: `C:\ProgramData\PDFDrucker\etikett.json`.

### Etikettenformat und Rollenwechsel

Das Format stellen Sie in den Einstellungen beim Drucker unter „Versandetikett“ ein. Es gilt für Paketscheine und Internetmarken gleichermaßen, denn im Drucker steckt immer nur eine Rolle.

- **„Automatisch (eingelegte Rolle)“** – empfohlen und Standard für neue Etikettendrucker. Ein **DYMO LabelWriter 550, 550 Turbo oder 5XL** erkennt seine Rolle selbst (Chip im Rollenkern). PDF-Ablage fragt sie vor jedem Etikettdruck über **DYMO Connect** ab und nimmt das passende Format des Treibers. Beim Rollenwechsel – z. B. DHL-Rolle 2166659 für Paketscheine ↔ 99012 für Internetmarken – müssen Sie **nichts umstellen**, weder in PDF-Ablage noch in Windows.
  - Voraussetzung: DYMO Connect ist installiert. Dessen Webdienst (`DYMO.WebApi.Win.Host.exe`, https://127.0.0.1:41951) startet PDF-Ablage bei Bedarf selbst; die Abfrage bleibt auf Ihrem Rechner.
  - Im Protokoll steht bei jedem Etikettdruck die erkannte Rolle, die Zahl der verbleibenden Etiketten und das gewählte Format, z. B. *„Eingelegte Rolle in DYMO Label Writer 5XL …: LargeAddressS0722400 (S0722400, noch 255 Etiketten) -> Format „99012 Large Address““*.
  - Die Rolle wird über ihre Artikelnummer oder ihre Bezeichnung einem Treiberformat zugeordnet. Klappt das nicht eindeutig, nimmt PDF-Ablage das Standardformat aus Windows und vermerkt das im Protokoll.
  - **Drucker ohne Rollenerkennung** (z. B. **LabelWriter 450 / 450 Turbo**, andere Marken) oder **ohne DYMO Connect**: Es gilt das Standardformat, das in Windows unter *Einstellungen → Drucker & Scanner → [Drucker] → Druckeinstellungen* eingestellt ist. Nach einem Rollenwechsel dort das Format umstellen.
- **Ein festes Format** (z. B. „99012 Large Address“) – PDF-Ablage druckt immer in diesem Format, egal was in Windows eingestellt ist. Passt die eingelegte Rolle nicht dazu, blinkt ein 550/5XL und meldet eine Störung.

**Nach dem Update auf 2.9.0:** Bei bestehenden Etikettendruckern stand das Format bisher auf „Standardformat des Druckers“; das heißt jetzt „Automatisch (eingelegte Rolle)“ und gilt ohne Ihr Zutun. Haben Sie ein festes Format gewählt, stellen Sie es einmal auf „Automatisch (eingelegte Rolle)“ um.

Typische Formate: **2166659 DHL Labels** (102 × 210 mm, Paketscheine), **99012 Large Address** (36 × 89 mm, gut für Internetmarken), 30252 Address (28 × 89 mm), 11354 (57 × 32 mm).


### Internetmarken

Druckt man einen Bogen Internetmarken der Deutschen Post (A4, bis zu 21 Marken) auf einen Versandetikett-Drucker, erkennt PDF-Ablage die einzelnen Marken (Matrixcode mit „Deutsche Post“, Datum und Preis) und zeigt sie grün umrandet:

- Jede Marke kommt in **Originalgröße** auf ein eigenes Etikett – auf die Rolle, die gerade im Etikettendrucker steckt, also dasselbe Format wie für Paketscheine. Eine eigene Größenangabe ist nicht nötig: Die Etikettengröße dient nur dazu, die Marke mittig zu setzen und sie zu verkleinern, falls das Etikett kleiner ist als die Marke.
- Ein Klick auf eine Marke nimmt sie heraus oder wieder hinein – z. B. für Marken, die schon gedruckt sind.
- „Stattdessen Bereich selbst wählen“ schaltet auf die normale Bereichsauswahl um.
- Erkannt wird über das Seitenbild: Gruppen von Code und Text in Briefmarkengröße (etwa 20–80 × 10–50 mm). Steht etwas Großes wie ein Paketschein auf der Seite, wird nichts erkannt; schmale Streifen unter 10 mm wie Kopf- und Fußzeilen oder Schnittlinien stören nicht, solange sie nicht direkt an die Marken stoßen. Eine einzelne Marke wird erkannt, wenn sie einen Matrixcode enthält (etwa quadratisches Feld von 6–22 mm mit Code-Muster) oder der Text der PDF nach Internetmarke aussieht („IM“ mit Datum wie „IM 24.09.26“, mindestens zwei hexadezimale Markencodes wie „A0 0644 5279“). So klappt es auch, wenn das druckende Programm den Text in ein Bild umwandelt.

#### Internetmarken auf Briefumschläge drucken

Statt auf Etiketten lassen sich die erkannten Marken auch direkt auf **Briefumschläge** drucken: **„… auf Briefumschlag drucken …“** öffnet ein kleines Fenster mit

- **Drucker** (vorgewählt: Windows-Standarddrucker), **Umschlagformat** (vorgewählt: ein Umschlagformat des Treibers, bevorzugt DL, sonst C6/5, C6, C5, C4) und **Papierfach** (z. B. manueller Einzug oder Umschlagfach),
- **Drehung beim Druck**: „Automatisch“ druckt im Querformat; landet die Marke auf dem Umschlag an der falschen Stelle (z. B. links unten), hier 180° bzw. 90°/270° wählen – je nachdem, wie Ihr Drucker Umschläge einzieht,
- **Abstand von rechts/oben (mm)**: leer = die Marke sitzt mittig in der **Frankierzone der Deutschen Post (74 × 40 mm rechts oben)**; mit eigenen Werten lässt sich ein Versatz des Druckers ausgleichen,
- einer maßstäblichen **Vorschau** des Umschlags mit Frankierzone und Marke und dem Hinweis, ob die Marke ganz in der Frankierzone liegt.

Jede gewählte Marke kommt in **Originalgröße** auf einen eigenen Umschlag. Die Einstellungen werden in `C:\ProgramData\PDFDrucker\umschlag.json` gemerkt (für alle PDF-Ablage-Drucker gemeinsam). Das Fenster erscheint wie das Etikettenfenster nur bei Druckern, für die „Versandetikett“ eingeschaltet ist.

## Dateinamen-Vorlage

Standard: `{datum}_{uhrzeit}_{titel}.pdf` → `2026-11-15_09-41-07_Rechnung 4711.pdf`

| Platzhalter | Wird ersetzt durch | Beispiel |
|---|---|---|
| `{titel}` | Dokumentname aus dem Druckauftrag, ohne Programm-Vorsatz und Endung („Microsoft Word - Angebot.docx“ → „Angebot“) | `Angebot` |
| `{datum}` | Datum | `2026-11-15` |
| `{uhrzeit}` | Uhrzeit (Stunden-Minuten-Sekunden) | `09-41-07` |
| `{programm}` | Programm, aus dem gedruckt wurde | `Word`, `Excel`, `Edge`, `Faktura` |

- Groß-/Kleinschreibung der Platzhalter ist egal. `{zeit}` aus älteren Versionen funktioniert weiterhin wie `{uhrzeit}`. Die englischen Namen `{title}`, `{date}`, `{time}` und `{program}` gehen genauso.
- Die Endung `.pdf` dürfen Sie in die Vorlage schreiben oder weglassen – sie wird immer genau einmal angehängt.
- Ein unbekannter Platzhalter (z. B. Tippfehler `{tittel}`) wird beim Speichern der Einstellungen gemeldet.
- **`{programm}`** wird aus dem Dokumentnamen erkannt (Word, Excel, PowerPoint) und sonst aus dem Programmfenster, das beim Drucken im Vordergrund war. Das trifft fast immer; druckt ein Programm aber im Hintergrund, während Sie in einem anderen Fenster arbeiten, steht dort das andere Programm. Lässt sich nichts erkennen, entfällt der Platzhalter samt Trennzeichen: `{datum}_{programm}_{titel}` ergibt dann `2026-11-15_Angebot`.

Damit jeder Dateiname unter Windows gültig ist, gilt außerdem:

- **Ungültige Zeichen** `< > : " / \ | ? *` und Steuerzeichen werden durch `_` ersetzt, mehrfache Leerzeichen zusammengefasst, Punkte und Leerzeichen am Anfang und Ende entfernt.
- **Reservierte Namen** wie `CON`, `NUL` oder `COM1` bekommen ein `_` vorangestellt.
- **Zu lange Namen** werden gekürzt: höchstens 150 Zeichen, und der vollständige Pfad bleibt unter 260 Zeichen, damit Explorer, Backup-Programme und ältere Software die Datei problemlos öffnen.
- **Gleicher Name:** Es wird nie überschrieben. Gibt es die Datei schon, heißt die neue `…_2.pdf`, `…_3.pdf` usw.
- PDFs werden erst unter einem Zwischennamen (`.part`) geschrieben und dann abgelegt – so synchronisieren Cloud-Ordner keine halben Dateien.

## Zuverlässigkeit nach Windows-Updates

Windows-Updates können Drucker verändern: Der Anschluss wird zurückgesetzt (dann öffnet „Microsoft Print to PDF“ plötzlich wieder einen Speichern-Dialog), ein Drucker verschwindet oder der Treiber wird ausgetauscht. PDF-Ablage prüft deshalb **beim Start und danach alle 5 Minuten**, ob

- jeder eingestellte Drucker in Windows vorhanden ist,
- er noch auf PDF-Ablage zeigt (Anschluss `\\.\pipe\PDFAblage`),
- er den Treiber „Microsoft Print to PDF“ nutzt,
- der Anschluss und der Treiber in Windows registriert sind.

Stimmt etwas nicht, meldet PDF-Ablage das sofort per Benachrichtigung und startet die Reparatur. Dafür zeigt Windows eine **Administrator-Abfrage**; nach dem Bestätigen richtet PDF-Ablage die Drucker neu ein und meldet das Ergebnis. Lehnen Sie die Abfrage ab, erhalten Sie eine Fehlermeldung, und PDF-Ablage fragt bei denselben Problemen nicht alle 5 Minuten erneut – über **„Drucker prüfen / reparieren …“** im Tray-Menü können Sie es jederzeit wieder anstoßen. Alles wird im Protokoll festgehalten.

Die Prüfung selbst braucht keine Administratorrechte und kostet praktisch keine Rechenzeit.

### Selbstreparatur selbst testen

Im Ordner `scripts` liegt `drucker-defekt-simulieren.ps1`. Es verändert den Drucker so, wie es ein Windows-Update tun kann. PowerShell **als Administrator** öffnen und im Repo-Ordner ausführen:

```powershell
# Ggf. einmalig für diese Sitzung Skripte erlauben
Set-ExecutionPolicy -Scope Process Bypass

# Anschluss auf den Speichern-Dialog umstellen (der häufigste Fall nach Updates)
.\scripts\drucker-defekt-simulieren.ps1 -Fall Anschluss

# Weitere Fälle: anderer Treiber, Drucker gelöscht, Drucker und Anschluss gelöscht
.\scripts\drucker-defekt-simulieren.ps1 -Fall Treiber
.\scripts\drucker-defekt-simulieren.ps1 -Fall Drucker
.\scripts\drucker-defekt-simulieren.ps1 -Fall Alles
```

Danach sollte die laufende Tray-App innerhalb von 5 Minuten eine Meldung und die Administrator-Abfrage zeigen – sofort, wenn Sie im Tray-Menü „Drucker prüfen / reparieren …“ wählen. Anschließend eine Testseite auf „PDF-Ablage“ drucken: Sie muss ohne Dialog im Zielordner landen.

Mit `-Automatisch` prüft das Skript die Reparatur ohne Tray-App: `pruefen` muss den Fehler finden, `reparieren` ihn beheben und `pruefen` danach sauber sein. Liegt PDF-Ablage nicht im Standardordner, geben Sie den Pfad mit `-Exe` an, einen anderen Drucker mit `-Drucker`.

Dieselben vier Fälle werden auch bei jedem Build automatisch auf Windows getestet (siehe unten).

## Fehlerbehebung

**Beim Drucken erscheint ein Speichern-Dialog.**
Der Drucker zeigt nicht mehr auf PDF-Ablage. Im Tray-Menü „Drucker prüfen / reparieren …“ wählen und die Administrator-Abfrage bestätigen. Läuft PDF-Ablage nicht, zuerst über das Startmenü starten.

**Die PDF kommt nicht an, der Auftrag steht mit „Fehler“ in der Druckwarteschlange.**
PDF-Ablage läuft nicht. Die App über das Startmenü starten – wartende Aufträge werden automatisch abgeholt. Damit das nicht wieder passiert, im Tray-Menü „Mit Windows starten“ einschalten.

**„Speicherort nicht erreichbar“.**
Ein Ordner (z. B. ein Netzlaufwerk) war nicht verfügbar. Die PDF liegt trotzdem in allen anderen Speicherorten. Den Ordner prüfen oder in den Einstellungen ändern.

**Der zusätzliche Ausdruck funktioniert nicht.**
In den Einstellungen bei „PDF zusätzlich ausdrucken“ in jeder Zeile einen echten Drucker wählen. Kommt das Papier aus dem falschen Fach, das Fach in der Zeile fest einstellen statt „automatisch“; findet der Treiber ein eingestelltes Fach nicht mehr, wird aus dem Standardfach gedruckt und das im Protokoll vermerkt. Alle Ausdrucke klappen auch, wenn der Speicherort (z. B. Paperless) die PDF schon abgeholt hat. Auf einen PDF-Ablage-Drucker wird nie ausgedruckt (das ergäbe eine Endlosschleife) – ist einer davon Windows-Standarddrucker, bitte einen bestimmten Drucker auswählen.

**Windows SmartScreen oder Microsoft Defender warnt.**
Setup und Programm sind nicht signiert. Bei SmartScreen „Weitere Informationen“ → „Trotzdem ausführen“. Meldet Defender einen Fund, ist das ein Fehlalarm; Sie können ihn unter [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/en-us/wdsi/filesubmission) melden.

**Der Etikettendrucker blinkt bzw. Windows meldet eine Störung.**
Meist passt das gewählte Format nicht zur eingelegten Rolle – ein DYMO LabelWriter 550/5XL erkennt seine Rolle und lehnt andere Formate ab. Beim 550/5XL das Format auf „Automatisch (eingelegte Rolle)“ stellen, sonst das Format der eingelegten Rolle wählen. Im Protokoll steht bei jedem Etikettdruck, mit welchem Format und welcher Größe gedruckt wurde. Steht im Protokoll „Treiber übernimmt das Format … nicht“, setzt der Treiber das gewählte Format nicht um: Dann in Windows unter *Drucker → Druckeinstellungen* des Etikettendruckers das Format der eingelegten Rolle als Standard einstellen und in PDF-Ablage „Automatisch (eingelegte Rolle)“ wählen. Druckt der Etikettendrucker auch aus der Software des Herstellers (z. B. DYMO Connect) nicht, liegt es am Drucker selbst: Warteschlange leeren, Rolle neu einlegen, Drucker aus- und einschalten.

**Es kommen mehrere leere Etiketten heraus.**
Das Format ist länger als das Etikett – z. B. steht in Windows noch das 210 mm lange DHL-Format, aber es steckt eine 89-mm-Rolle drin. Beim 550/5XL das Format auf „Automatisch (eingelegte Rolle)“ stellen; bei anderen Etikettendruckern in den Windows-Druckeinstellungen das Format der eingelegten Rolle einstellen.

**Die Rolle wird nicht erkannt (Protokoll: „Rolle … nicht abfragbar“ oder kein Eintrag „Eingelegte Rolle“).**
Prüfen Sie, ob DYMO Connect installiert ist und den Drucker samt Rolle anzeigt. Läuft der Webdienst nicht von selbst an, starten Sie einmal `C:\Program Files (x86)\DYMO\DYMO Connect\DYMO.WebApi.Win.Host.exe`. Bis dahin gilt das Standardformat aus Windows. Der LabelWriter 450 kann seine Rolle grundsätzlich nicht erkennen.

**Der Etikettendrucker zieht nur ein kleines Stück ein und surrt dann lange (LabelWriter 450).**
Das ist ein mechanisches Problem und hat nichts mit PDF-Ablage zu tun: Rolle neu einlegen (Etiketten laufen von der Unterseite der Rolle ab, Spule ganz links, Etikett an der linken Kante des Schlitzes), klemmende oder an der Walze klebende Etiketten mit dem Freigabehebel entfernen. Hilft das nicht, ist vermutlich Einzug oder Sensor defekt.

**Wo finde ich Details?**
Im Protokoll: Tray-Menü → „Protokoll öffnen“ bzw. `C:\ProgramData\PDFDrucker\pdf_drucker.log`. Dort stehen jede gespeicherte PDF, jede Druckerprüfung mit gefundenen Problemen und das Ergebnis jeder Reparatur. Wird das Protokoll größer als 2 MB, wird es beim nächsten Start nach `pdf_drucker.old.log` verschoben. Mit `PDF-Ablage.exe pruefen` in einer Eingabeaufforderung sehen Sie den aktuellen Zustand der Drucker.

## Funktionsweise

1. Jeder PDF-Ablage-Drucker nutzt den eingebauten Windows-Treiber **Microsoft Print to PDF** – PDF-Ablage installiert keinen eigenen Treiber.
2. Alle PDF-Ablage-Drucker teilen sich einen Anschluss, die Named Pipe `\\.\pipe\PDFAblage`. Windows übergibt jeden Druckauftrag einzeln an die App und arbeitet die Aufträge nacheinander ab – auch viele direkt hintereinander oder auf mehreren Druckern gleichzeitig gedruckte Dokumente kommen vollständig und getrennt an.
3. Beim Empfang liest die App aus der Druckwarteschlange, welcher Drucker gerade druckt und wie das Dokument heißt – damit passen Drucker und Name immer zur Datei. Kommt einmal eine leere Übertragung an, startet die App den Auftrag neu.
4. Die PDF wird nach der Dateinamen-Vorlage des Druckers in jedem seiner Speicherorte gespeichert.
5. Für den zusätzlichen Ausdruck rendert sie die Seiten mit [pdfium](https://pdfium.googlesource.com/pdfium/) und schickt sie über die Windows-Druckschnittstelle an den gewählten Drucker – ohne Acrobat oder andere PDF-Programme.
6. Eingerichtet werden Drucker und Anschluss mit den PowerShell-Befehlen von Windows (`Add-PrinterPort`, `Add-Printer`, `Set-Printer`); geprüft wird über die Druck-API von Windows ohne Administratorrechte.

## Updates

Die App prüft beim Start (und über **„Nach Updates suchen …“** im Menü), ob unter [Releases](../../releases) eine neuere Version liegt. Auf Nachfrage lädt sie das neue Setup, installiert es still im Hintergrund und startet neu. Die automatische Prüfung lässt sich im Tray-Menü abschalten.

- Nur falls das Repo **privat** ist, braucht die App einen GitHub-Token: [Fine-grained Token](https://github.com/settings/personal-access-tokens/new) nur für dieses Repo mit **Contents: Read-only** anlegen und in `config.json` bei `github_token` eintragen.

**Neue Version veröffentlichen:** unter [Actions → EXE bauen](../../actions/workflows/build.yml) auf **„Run workflow“** klicken, Version eintragen (z. B. `2.4.0`) und starten. Der Build testet die App auf Windows (alte Einstellungen übernehmen, drei Drucker einrichten, 10 Dokumente gleichzeitig auf alle drei drucken und Ordner, Dateinamen und Vorlagen prüfen, Ablage in drei Speicherorten und Verhalten bei einem nicht erreichbaren Speicherort prüfen, zusätzlichen Ausdruck prüfen, Drucker umbenennen und entfernen, **Selbstreparatur bei verbogenem Anschluss, gelöschtem Drucker, fremdem Treiber und fehlendem Anschluss**, Drucken ohne laufende App, Tray-App und Einstellungsfenster starten), setzt die Versionsnummer und legt ein Release mit dem Setup an. Alternativ einen Git-Tag `v2.4.0` pushen.

## Kommandozeile

```
PDF-Ablage.exe                          Tray-App starten (läuft sie schon: Einstellungen öffnen)
PDF-Ablage.exe help                     Hilfe (in der eingestellten Sprache; englische Befehlsnamen gehen ebenso)
PDF-Ablage.exe einstellungen            Einstellungsfenster öffnen
PDF-Ablage.exe pruefen                  Drucker, Anschluss und Treiber prüfen (Exit-Code 1 bei Problemen)
PDF-Ablage.exe reparieren               Probleme beheben (Administrator, ohne Fenster, Ergebnis im Protokoll)
PDF-Ablage.exe sync                     alle Drucker gemäß Einstellungen einrichten (Administrator)
PDF-Ablage.exe install [--name NAME] [--ordner PFAD]   ersten Drucker einrichten (Administrator)
PDF-Ablage.exe uninstall                alle PDF-Ablage-Drucker entfernen (Administrator)
PDF-Ablage.exe run                      Empfang ohne Tray
PDF-Ablage.exe autostart [--aus]
PDF-Ablage.exe config
PDF-Ablage.exe print DATEI [DRUCKER]    PDF ausdrucken
PDF-Ablage.exe etikett DATEI [--drucker-id N]   Versandetikett aus der PDF wählen und drucken
PDF-Ablage.exe selftest [DRUCKER]       Darstellung/Testdruck prüfen
PDF-Ablage.exe version
```

## Projektaufbau

| Datei | Inhalt |
|---|---|
| `src/main.rs` | Befehle der Kommandozeile (deutsche und englische Befehlsnamen) |
| `src/i18n.rs` | Sprache der Oberfläche (Deutsch/Englisch) |
| `src/tray.rs` | Tray-Symbol, Menü, Benachrichtigungen, regelmäßige Druckerprüfung und Selbstreparatur |
| `src/settings.rs` | Einstellungsfenster |
| `src/config.rs` | Einstellungen (bis zu 5 Drucker), Übernahme alter Einstellungen (mit Tests) |
| `src/watch.rs` | Empfang über die Named Pipe, Ablage in allen Speicherorten, Neustart leerer Übertragungen, Druck-Warteschlange |
| `src/spooler.rs` | Druckerliste, Druckaufträge, Dokumentname, Anschlüsse und Treiber |
| `src/pdf.rs` | PDF rendern (pdfium) und drucken (GDI), Etikettendrucker mit festem Papierformat |
| `src/label.rs` | Fenster „Versandetikett drucken“: Bereich wählen, Internetmarken, Vorschau, Etikettendruck |
| `src/envelope.rs` | Fenster „Internetmarken auf Briefumschlag drucken“: Drucker, Format, Fach, Lage, Vorschau mit Frankierzone |
| `src/install.rs` | Drucker in Windows anlegen/umbenennen/reparieren/entfernen, Prüfung, Autostart |
| `src/update.rs` | Updates über GitHub Releases |
| `src/logic.rs` | Dateinamen-Vorlage und -Bereinigung, Druckerprüfung, Versionen, Test-PDF, Bildausschnitt/Drehung fürs Etikett, Erkennung von Internetmarken (mit Tests) |
| `src/logging.rs` | Protokoll |
| `installer/pdf-ablage.iss` | Inno-Setup-Installer |
| `scripts/drucker-defekt-simulieren.ps1` | kaputten Drucker simulieren, Selbstreparatur testen |
| `docs/website-text.md` | Text für areadox.de (Deutsch/Englisch) |
| `README.en.md` | englische Anleitung |
| `LICENSE` | GNU General Public License v3 |

## Unterstützen

Wenn Ihnen das Programm hilft, freue ich mich über einen Kaffee: [ko-fi.com/areadox](https://ko-fi.com/areadox) – freiwillig und ohne Gegenleistung.

## Lizenz

Copyright (C) 2026 areadox

PDF-Ablage ist freie Software: Sie dürfen es unter den Bedingungen der **GNU General Public License, Version 3** oder (nach Ihrer Wahl) jeder späteren Version weitergeben und verändern – auch gewerblich. Wer eine veränderte Version weitergibt, muss deren Quellcode ebenfalls unter der GPL offenlegen. PDF-Ablage wird ohne jede Gewährleistung bereitgestellt. Den vollständigen Text finden Sie in [LICENSE](LICENSE); er liegt auch dem Setup bei.

## Hinweise

- `pdfium.dll` stammt aus [bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) (BSD-Lizenz, liegt als `pdfium-LICENSE.txt` bei).
- PDF-Ablage sammelt keine Nutzungsdaten. Netzwerkzugriffe gibt es nur für die Update-Prüfung bei GitHub.
