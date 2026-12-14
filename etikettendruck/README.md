# Etikettendruck

*Deutsch · [English](README.en.md)*

**Versandetiketten und Internetmarken aus einer PDF auf den Etikettendrucker oder Briefumschlag – ohne Umweg über A4.**

Etikettendruck öffnet eine PDF (z. B. ein DHL-Etikett im A4-Format), Sie ziehen mit der Maus einen Rahmen um das Etikett, und nur dieser Bereich kommt in voller Druckerauflösung aus dem Etikettendrucker (z. B. DYMO LabelWriter mit Etiketten 102 × 210 mm). Internetmarken der Deutschen Post werden auf dem A4-Bogen erkannt und einzeln in Originalgröße auf Etiketten oder direkt auf Briefumschläge gedruckt.

Das Programm ist aus dem Versandetikett-Fenster von [PDF-Ablage](../README.md) hervorgegangen, läuft aber **ganz eigenständig** – PDF-Ablage muss nicht installiert sein. Es ist freie Software unter der GNU General Public License (siehe [Lizenz](#lizenz)) und spricht Deutsch und Englisch, standardmäßig in der Sprache von Windows.

## Installation

1. Unter [Releases](https://github.com/areadox/pdf-drucker/releases) die neueste `Etikettendruck-Setup.exe` herunterladen (Releases mit dem Namen „Etikettendruck …“) und ausführen. Installiert wird ohne Administratorrechte nach `%LOCALAPPDATA%\Programs\Etikettendruck`, mit Startmenü-Eintrag.
2. Optional bei der Installation: **Rechtsklick auf PDF-Dateien → „Etikett drucken“** (standardmäßig an) und eine Desktop-Verknüpfung.
3. Etikettendruck erscheint außerdem unter **„Öffnen mit“** für PDF-Dateien. Ihr Standardprogramm für PDFs bleibt unverändert.

**Deinstallieren** über *Einstellungen → Apps*.

**Selbst bauen:** [Rust](https://rustup.rs) installieren, optional [Inno Setup 6](https://jrsoftware.org/isdl.php), dann im Ordner `etikettendruck` die Datei `build.bat` doppelklicken. Das Skript lädt `pdfium.dll` herunter und erzeugt `dist\Etikettendruck-Setup.exe` (ohne Inno Setup nur den Programmordner `dist\Etikettendruck`).

## PDF öffnen

- **Rechtsklick** auf die PDF → **„Etikett drucken“**
- **„Öffnen mit“ → Etikettendruck**
- PDF auf **Etikettendruck.exe** bzw. die Desktop-Verknüpfung ziehen
- Etikettendruck über das **Startmenü** starten – dann erscheint ein Öffnen-Dialog (er beginnt im Ordner der zuletzt geöffneten PDF, sonst in *Downloads*)
- Im offenen Fenster: **„Andere PDF öffnen …“** oder eine PDF ins Fenster **ziehen**

Die PDF wird beim Öffnen einmal eingelesen. Danach dürfen Sie sie verschieben oder löschen.

## Etikett drucken

1. PDF öffnen (siehe oben).
2. Rechts **Drucker** und **Format** wählen – nur beim ersten Mal nötig, beides wird gemerkt. Beim ersten Start ist ein Drucker vorgewählt, dessen Name nach Etikettendrucker aussieht (DYMO, LabelWriter, Zebra, Brother QL …).
3. Mit der Maus einen **Rahmen um das Etikett** ziehen. Rechts zeigt die Vorschau das Etikett im Format des Etikettendruckers.
4. **Etikett drucken**. Danach schließt sich das Fenster.

Der Bereich wird **je Etikettendrucker gemerkt** – beim nächsten Etikett desselben Anbieters genügt ein Klick.

- **Drehung:** „Automatisch“ dreht ein querliegendes Etikett auf hochkant liegende Etiketten (und umgekehrt); 0°, 90°, 180° und 270° lassen sich fest einstellen. Paketscheine und Internetmarken haben je eine eigene Drehung.
- **Schwarz/Weiß schärfen (Barcode):** harte Schwelle statt Graustufen – Barcodes werden auf Thermodruckern klarer. Standardmäßig an.
- Gedruckt wird in der Auflösung des Etikettendruckers, nicht verkleinert aus der Bildschirmansicht.
- Mehrseitige PDFs: mit ◀ ▶ blättern.

### Drucker und Format

Das Format gilt für Paketscheine und Internetmarken gleichermaßen, denn im Drucker steckt immer nur eine Rolle. Unter der Vorschau steht, mit welchem Format und welcher bedruckbaren Größe gedruckt wird.

- **„Automatisch (eingelegte Rolle)“** – Standard. Ein **DYMO LabelWriter 550, 550 Turbo oder 5XL** erkennt seine Rolle selbst. Etikettendruck fragt sie vor jedem Druck über **DYMO Connect** ab und nimmt das passende Format des Treibers. Beim Rollenwechsel – z. B. DHL-Rolle 2166659 ↔ 99012 für Internetmarken – müssen Sie nichts umstellen.
  - Voraussetzung: DYMO Connect ist installiert. Dessen Webdienst (`DYMO.WebApi.Win.Host.exe`, https://127.0.0.1:41951) startet Etikettendruck bei Bedarf selbst; die Abfrage bleibt auf Ihrem Rechner.
  - **Drucker ohne Rollenerkennung** (z. B. LabelWriter 450 / 450 Turbo, andere Marken) oder ohne DYMO Connect: Es gilt das Standardformat aus Windows (*Einstellungen → Drucker & Scanner → [Drucker] → Druckeinstellungen*). Nach einem Rollenwechsel dort umstellen – oder in Etikettendruck ein festes Format wählen.
- **Festes Format**, z. B. **2166659 DHL Labels** (102 × 210 mm), **99012 Large Address** (36 × 89 mm, gut für Internetmarken), 30252 Address (28 × 89 mm).

Ist der Drucker nicht erreichbar (aus, nicht angeschlossen), steht das unter der Vorschau; das Fenster bleibt offen, und Sie können einen anderen Drucker wählen.

### Internetmarken

Öffnen Sie einen Bogen Internetmarken der Deutschen Post (A4, bis zu 21 Marken), erkennt Etikettendruck die einzelnen Marken und zeigt sie grün umrandet:

- Jede Marke kommt in **Originalgröße** auf ein eigenes Etikett – auf die Rolle, die gerade im Drucker steckt. Die Etikettengröße dient nur dazu, die Marke mittig zu setzen und sie zu verkleinern, falls das Etikett kleiner ist als die Marke.
- **Klick auf eine Marke** schaltet sie aus bzw. wieder an; der Knopf zeigt, wie viele gedruckt werden.
- **„Stattdessen Bereich selbst wählen“** wechselt zur normalen Bereichswahl.
- Erkannt wird über das Seitenbild (Gruppen von Code und Text in Briefmarkengröße) und, falls vorhanden, den Text der PDF. Steht etwas Großes wie ein Paketschein auf der Seite, wird nichts erkannt.

#### Internetmarken auf Briefumschläge drucken

Statt auf Etiketten lassen sich die erkannten Marken auch direkt auf **Briefumschläge** drucken: **„… auf Briefumschlag drucken …“** öffnet ein kleines Fenster mit

- **Drucker** (vorgewählt: Windows-Standarddrucker), **Umschlagformat** (vorgewählt: ein Umschlagformat des Treibers, bevorzugt DL, sonst C6/5, C6, C5, C4) und **Papierfach** (z. B. manueller Einzug oder Umschlagfach),
- **Drehung beim Druck**: „Automatisch“ druckt im Querformat; landet die Marke auf dem Umschlag an der falschen Stelle (z. B. links unten), hier 180° bzw. 90°/270° wählen – je nachdem, wie Ihr Drucker Umschläge einzieht,
- **Abstand von rechts/oben (mm)**: leer = die Marke sitzt mittig in der **Frankierzone der Deutschen Post (74 × 40 mm rechts oben)**; mit eigenen Werten lässt sich ein Versatz des Druckers ausgleichen,
- einer maßstäblichen **Vorschau** des Umschlags mit Frankierzone und Marke und dem Hinweis, ob die Marke ganz in der Frankierzone liegt.

Jede gewählte Marke kommt in **Originalgröße** auf einen eigenen Umschlag. Die Einstellungen werden in `umschlag.json` gemerkt (siehe unten).

## Gespeicherte Daten

Alles liegt je Benutzer unter `%APPDATA%\Etikettendruck`:

| Datei | Inhalt |
|---|---|
| `einstellungen.json` | zuletzt gewählter Drucker (`printer`), Format (`paper`, leer = automatisch), Ordner der letzten PDF (`folder`), Sprache (`language`: leer = wie Windows, `de`, `en`) |
| `bereiche.json` | gemerkter Etikettbereich, Drehungen und „Schärfen“ je Etikettendrucker |
| `umschlag.json` | Briefumschläge: Drucker, Format, Papierfach, Drehung, Abstände (leer = mittig in der Frankierzone) |
| `etikettendruck.log` | Protokoll (u. a. erkannte Rolle, verwendetes Format und bedruckbare Größe bei jedem Druck) |

Etikettendruck sendet keine Daten und geht nicht ins Internet. Die einzige Verbindung ist die zu DYMO Connect auf Ihrem eigenen Rechner.

## Kommandozeile

```
Etikettendruck.exe                      PDF über den Öffnen-Dialog wählen
Etikettendruck.exe DATEI.pdf            diese PDF öffnen
Etikettendruck.exe selftest [--ergebnis DATEI]   PDF-Darstellung prüfen
Etikettendruck.exe make-test-pdf DATEI  Test-PDF erzeugen
Etikettendruck.exe version              Version anzeigen
```

## Fehlerbehebung

**Der Etikettendrucker blinkt bzw. Windows meldet eine Störung.**
Meist passt das Format nicht zur eingelegten Rolle – ein DYMO 550/5XL lehnt andere Formate ab. Beim 550/5XL „Automatisch (eingelegte Rolle)“ wählen, sonst das Format der eingelegten Rolle. Steht im Protokoll „Treiber übernimmt das Format … nicht“, in den Windows-Druckeinstellungen des Etikettendruckers das Format der Rolle als Standard einstellen und in Etikettendruck „Automatisch (eingelegte Rolle)“ wählen.

**Es kommen mehrere leere Etiketten heraus.**
Das Format ist länger als das Etikett – z. B. steht noch das 210 mm lange DHL-Format eingestellt, aber es steckt eine 89-mm-Rolle drin. Format wie oben anpassen.

**„pdfium.dll konnte nicht geladen werden“.**
`pdfium.dll` muss im selben Ordner wie `Etikettendruck.exe` liegen. Das Setup legt sie mit ab; beim Selbstbauen kopiert `build.bat` sie nach `dist\Etikettendruck`.

## Verhältnis zu PDF-Ablage

Etikettendruck und PDF-Ablage sind getrennte Programme mit getrennten Einstellungen. PDF-Ablage behält seine eigene Versandetikett-Funktion (Etikett direkt nach dem Speichern drucken). Etikettendruck ist für den Fall gedacht, dass Sie eine PDF, die schon irgendwo liegt (Download, E-Mail-Anhang), direkt als Etikett drucken möchten – ohne PDF-Drucker dazwischen. Den Code der beiden teilen sie nicht: Etikettendruck hat eine eigene Kopie der Etikett-Logik in diesem Ordner.

## Lizenz

Copyright (C) 2026 areadox

Etikettendruck ist freie Software: Sie können es unter den Bedingungen der [GNU General Public License](../LICENSE), Version 3 oder (nach Ihrer Wahl) jeder späteren Version, weitergeben und/oder verändern. Es wird ohne jede Gewährleistung bereitgestellt.

Zur Darstellung von PDFs wird [pdfium](https://pdfium.googlesource.com/pdfium/) verwendet (BSD-artige Lizenz, `pdfium-LICENSE.txt` im Programmordner).
