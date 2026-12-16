# Etikettendruck

*Deutsch · [English](README.en.md)*

**Versandetiketten und Internetmarken aus einer PDF auf den Etikettendrucker oder Briefumschlag – ohne Umweg über A4. Internetmarken und DHL-Paketmarken auf Wunsch direkt kaufen.**

Etikettendruck öffnet eine PDF (z. B. ein DHL-Etikett im A4-Format), Sie ziehen mit der Maus einen Rahmen um das Etikett, und nur dieser Bereich kommt in voller Druckerauflösung aus dem Etikettendrucker (z. B. DYMO LabelWriter mit Etiketten 102 × 210 mm). Internetmarken der Deutschen Post werden auf dem A4-Bogen erkannt und einzeln in Originalgröße auf Etiketten oder direkt auf Briefumschläge gedruckt. Mit eigenen Zugangsdaten kauft Etikettendruck Internetmarken (Portokasse) und DHL-Paketmarken (Geschäftskunden) auch direkt über die Schnittstellen von Post und DHL – siehe [Marken kaufen](#marken-kaufen-internetmarke-und-dhl-paketmarke).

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
- Etikettendruck über das **Startmenü** starten – im Startfenster **„PDF öffnen …“** (der Dialog beginnt im Ordner der zuletzt geöffneten PDF, sonst in *Downloads*) oder die PDF ins Startfenster ziehen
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

## Marken kaufen: Internetmarke und DHL-Paketmarke

Etikettendruck kann Porto auch direkt über die Schnittstellen von Deutscher Post und DHL kaufen und gleich drucken – ohne Browser und ohne PDF dazwischen. Startfenster (Etikettendruck ohne PDF starten) → **„Internetmarke kaufen …“** bzw. **„DHL-Paketmarke erstellen …“**. Im Kauf-Fenster wählen Sie oben die **Art**.

- **Internetmarke** (Briefe, Postkarten, Waren- und Büchersendungen): Produkt und Anzahl wählen, kaufen. Der Betrag wird von Ihrer **Portokasse** abgebucht. Die Marken kommen in Originalgröße auf den Etikettendrucker oder auf Briefumschläge (siehe oben) – auswählbar unter „Drucken auf“. Für Fensterumschläge genügt die Marke; mit **„Absender und Empfänger mit auf die Marke drucken“** steht die Adresse mit auf der Marke (für Umschläge ohne Fenster). Produkte und Preise kommen von der Post und werden einmal am Tag aktualisiert.
- **DHL-Paketmarke (Online-Frankierung, ohne Vertrag)** – für alle, die keinen DHL-Geschäftskundenvertrag haben (DHL nennt das „unter 200 Pakete im Jahr“): Empfänger und Produkt wählen (Päckchen, Paket 2 kg, 5 kg, 10 kg … – Preise kommen von DHL, abhängig vom Empfängerland), **„Zur Bezahlung …“**. Etikettendruck legt die Sendung bei DHL in einen Warenkorb und öffnet die **Bezahlseite im Browser**; bezahlt wird dort (PayPal, Kreditkarte usw.). Danach die **Warenkorb-Nummer** aus der Bestätigung (Bestätigungsseite bzw. Betreff der Bestätigungs-E-Mail an die Absender-E-Mail) ins Feld **„Warenkorb-Nr.“** eintragen und **„Label abrufen“** – das Label wird als PDF geladen, gespeichert und im Etikettenfenster geöffnet. Statt der Warenkorb-Nummer geht auch die **PAKID** eines einzelnen Labels. Nennt DHL die Warenkorb-Nummer schon beim Anlegen, trägt Etikettendruck sie selbst ein.
- **DHL-Paketmarke (Geschäftskunden)** mit DHL-Vertrag: Empfänger, Produkt (Paket, Kleinpaket, Paket International, Europaket, Warenpost International) und Gewicht angeben. Das Label wird über Ihren **DHL-Geschäftskundenvertrag** abgerechnet, im gewählten Labelformat erstellt (Standard: Thermo-Etikett 103 × 199 mm, passt auf DYMO 102 × 210 mm) und danach im Etikettenfenster geöffnet – Bereich wählen, drucken, wie gewohnt.
- Vor jedem Kauf fragt Etikettendruck nach. Vor dem ersten Kauf einer Internetmarke zeigt es die [AGB INTERNETMARKE](https://www.internetmarke.de/agb.html) der Deutschen Post an; sie müssen akzeptiert werden (das wird gemerkt). Alles Gekaufte wird **sofort gespeichert** in `Dokumente\Etikettendruck\Käufe` (Antwort der Post, Marken als ZIP/PNG, DHL-Labels als PDF) und in `kaeufe.csv` protokolliert (Datum, Produkt, Betrag, Bestell- bzw. Sendungsnummer, Empfänger).
- **„Gekaufte Marken erneut drucken …“** druckt Marken aus dem Kauf-Ordner noch einmal. Wählen Sie dort die gespeicherte `…_Internetmarke_….json`, werden die Marken neu von der Post geladen – zum Beispiel, wenn nach dem Bezahlen das Herunterladen fehlschlug. Bezahlt wird dabei nicht noch einmal.

### Empfänger

Empfänger tippen Sie im Kauf-Fenster ein; benutzte Adressen werden gespeichert und stehen unter **„Gespeichert“** zur Auswahl. Mit **„CSV importieren …“** übernehmen Sie Adressen aus einer Datei (z. B. Export aus Shop oder Rechnungsprogramm). Erkannt werden Semikolon, Komma oder Tabulator und Überschriften wie *Name* bzw. *Vorname/Nachname*, *Firma*, *Straße* und *Hausnummer* (oder *Straße* mit Nummer in einer Spalte), *Adresszusatz*, *PLZ*, *Ort*, *Land*, *E-Mail*, *Telefon* – auch englisch (*name, company, street, zip, city, country …*) und mit Präfixen wie *Lieferadresse* oder *shipping_*. UTF-8 und Excel-Dateien (Windows-1252) werden gelesen.

Den **Absender** tragen Sie einmal unter **„Zugangsdaten & Absender …“** ein.

### Einrichtung (einmalig)

Sie brauchen ein Gewerbe: Die Internetmarke-Schnittstelle ist laut Nutzungsbedingungen nur für Unternehmer nach § 14 BGB.

1. **Portokasse** (für Internetmarken): unter [portokasse.deutschepost.de](https://portokasse.deutschepost.de) anlegen und aufladen.
2. **DHL-Entwicklerportal**: unter [developer.dhl.com](https://developer.dhl.com) registrieren und eine **App** anlegen. Der App diese Schnittstellen hinzufügen:
   - *Deutsche Post INTERNETMARKE (Post & Parcel Germany)* – den Zugang zusätzlich über das [Formular der Deutschen Post](https://www.deutschepost.de/formular-ima) beantragen; freigeschaltet wird nur zu Geschäftszeiten, das kann bis zu 24 Stunden dauern; die *Products API* ist damit automatisch freigeschaltet,
   - *DHL Parcel DE Private Shipping (Post & Parcel Germany)* – für DHL-Pakete **ohne Vertrag** (Online-Frankierung); braucht nur den API-Key,
   - *DHL Parcel DE Shipping (Post & Parcel Germany)* – nur für DHL-Pakete **mit Geschäftskundenvertrag**.
   
   **API-Key** und **API-Secret** der App notieren. Eine App darf mehrere dieser Schnittstellen haben; Etikettendruck nutzt für alle denselben API-Key.
3. In der **Portokasse** unter *Meine Daten → Geschäftsanwendungen* die App einmal **freigeben** – sonst meldet die Post „401 Unauthorized“.
4. **DHL-Pakete** brauchen ein **DHL-Geschäftskundenkonto** mit **EKP-Nummer** (10 Ziffern). Benutzer und Passwort sind die des [Post & DHL Geschäftskundenportals](https://geschaeftskunden.dhl.de) (am besten ein eigener Systembenutzer). Die **Teilnahme** je Produkt (2 Zeichen, meist `01`) steht dort unter *Vertragsdaten*.
5. In Etikettendruck **„Zugangsdaten & Absender …“** öffnen, alles eintragen, **„Verbindung testen“**, speichern. Für die Online-Frankierung reichen API-Key und ein vollständiger **Absender mit E-Mail-Adresse in Deutschland** – Portokasse und Geschäftskundendaten können leer bleiben.

**Internetmarken ohne Kosten ausprobieren (Entwickler-Portokasse):** Die Post stellt auf Wunsch eine Portokasse dauerhaft auf eine nicht abgerechnete *Entwickler-Portokasse* um. Dafür eine **neue** Portokasse registrieren (mit echter E-Mail-Adresse) und sie **vorher weder aufladen noch benutzen**. Dann eine E-Mail an [it-csp@deutschepost.de](mailto:it-csp@deutschepost.de) schicken mit der Bitte um Umstellung, der **ID der Portokasse** (steht nach der Anmeldung in der Portokasse) und der registrierten E-Mail-Adresse. Nach der Bestätigung lässt sie sich im Web-Frontend über *„Interne Aufladung“* mit jeweils bis zu 1.000 € Testguthaben füllen. Marken daraus tragen den Vermerk **„Muster“** und sind nicht gültig; die Entwickler-Portokasse ist nur für Tests erlaubt. Auch in ihr muss die App unter *Geschäftsanwendungen* freigegeben werden. In Etikettendruck tragen Sie dann einfach deren E-Mail und Passwort ein.

**Ohne DHL-Vertrag ausprobieren:** Mit API-Key und Secret allein lässt sich die **DHL-Testumgebung** einschalten. Dann gelten die öffentlichen Testzugänge von DHL; es entstehen keine Kosten, die Labels sind ungültig (Dateiname mit `_TEST`).

**Online-Frankierung in der Testumgebung:** Mit eingeschalteter DHL-Testumgebung gehen auch Warenkorb und Label-Abruf an die DHL-Sandbox. Deren Bezahlseite fragt nach einem Benutzer und Passwort, die Etikettendruck vor dem Öffnen anzeigt (öffentliche Testzugänge aus der DHL-Dokumentation).

**Gut zu wissen zur Online-Frankierung:** Die Sendung wird bei DHL nur vorbereitet – erst mit der Bezahlung im Browser entsteht eine Paketmarke. Absender- und Empfängerangaben dürfen nur Zeichen aus dem westeuropäischen Zeichensatz (Latin-1) enthalten und keines von `?*^!#%$:{}[]`; Etikettendruck entfernt solche Zeichen vor dem Senden. Für Packstation oder Postfiliale tragen Sie als Straße „Packstation“ bzw. „Postfiliale“, als Hausnummer deren Nummer und als Adresszusatz die Postnummer ein. Den Ablauf ohne eigenen Server mit Rückmeldung von DHL hat DHL nicht ausdrücklich beschrieben; falls „Label abrufen“ mit der Warenkorb-Nummer nicht klappt, öffnen Sie das Label von der DHL-Bestätigungsseite als PDF in Etikettendruck.

**Gut zu wissen:** Wird die Internetmarke-Schnittstelle 180 Tage lang nicht benutzt, kann die Post den Zugang beenden – dann neu beantragen. Produkte und Preise lädt Etikettendruck jeden Tag neu von der Post (zum 1. 1. 2027 gilt zum Beispiel eine neue Preisliste); mit **„Preise neu laden“** geht das auch sofort.

Die Passwörter und das API-Secret werden mit der Windows-Datenschutz-API verschlüsselt gespeichert und sind nur für Ihr Windows-Konto auf diesem Rechner lesbar.

## Gespeicherte Daten

Alles liegt je Benutzer unter `%APPDATA%\Etikettendruck`:

| Datei | Inhalt |
|---|---|
| `einstellungen.json` | zuletzt gewählter Drucker (`printer`), Format (`paper`, leer = automatisch), Ordner der letzten PDF (`folder`), Sprache (`language`: leer = wie Windows, `de`, `en`) |
| `bereiche.json` | gemerkter Etikettbereich, Drehungen und „Schärfen“ je Etikettendrucker |
| `umschlag.json` | Briefumschläge: Drucker, Format, Papierfach, Drehung, Abstände (leer = mittig in der Frankierzone) |
| `zugang.json` | Zugangsdaten für Post und DHL (Passwörter und Secret verschlüsselt), Absender, zuletzt gewählte Produkte |
| `empfaenger.json` | gespeicherte Empfänger |
| `internetmarke-produkte.json` | Produkte und Preise der Post (Zwischenspeicher für einen Tag) |
| `dhl-online-produkte.json` | Produkte und Preise der DHL Online-Frankierung (Zwischenspeicher für einen Tag) |
| `etikettendruck.log` | Protokoll (u. a. erkannte Rolle, verwendetes Format und bedruckbare Größe bei jedem Druck) |

Gekaufte Marken, Labels und das Kaufprotokoll liegen in `Dokumente\Etikettendruck\Käufe`.

Etikettendruck geht nur ins Internet, wenn Sie Marken kaufen: dann zu den Schnittstellen von Deutscher Post und DHL (`api-eu.dhl.com`, für Tests `api-sandbox.dhl.com`) und zum Herunterladen der gekauften Marken. Sonst sendet es keine Daten; die einzige weitere Verbindung ist die zu DYMO Connect auf Ihrem eigenen Rechner.

## Kommandozeile

```
Etikettendruck.exe                      Startfenster (PDF öffnen, Marken kaufen)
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
