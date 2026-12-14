; Inno-Setup-Skript für Etikettendruck
; Bauen:  iscc /DMyAppVersion=1.2.3 installer\etikettendruck.iss
; Erwartet den Programmordner unter dist\Etikettendruck (Etikettendruck.exe + pdfium.dll).

#ifndef MyAppVersion
  #define MyAppVersion "0.0.0"
#endif
#define MyAppName "Etikettendruck"
#define MyAppExe "Etikettendruck.exe"
#define MyAppUrl "https://github.com/areadox/pdf-drucker/tree/main/etikettendruck"

[Setup]
AppId={{575C85A3-63A4-4A73-92B4-DFA7454B9F2B}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher=areadox
AppPublisherURL={#MyAppUrl}
AppSupportURL={#MyAppUrl}
VersionInfoVersion={#MyAppVersion}
VersionInfoDescription={#MyAppName} Setup
; Installation nur für den aktuellen Benutzer -> keine Adminrechte
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Etikettendruck-Setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#MyAppExe}
UninstallDisplayName={#MyAppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
; Sprache wie Windows (Deutsch oder Englisch), ohne Auswahldialog
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage

[Languages]
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
de.DesktopIcon=Desktop-Verknüpfung anlegen
en.DesktopIcon=Create a desktop shortcut
de.ContextMenu=Rechtsklick auf PDF-Dateien: „Etikett drucken“
en.ContextMenu=Right-click on PDF files: “Print label”
de.ContextVerb=Etikett drucken
en.ContextVerb=Print label
de.StartNow=%1 jetzt starten
en.StartNow=Start %1 now

[Tasks]
Name: "contextmenu"; Description: "{cm:ContextMenu}"
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Flags: unchecked

[Files]
Source: "..\dist\Etikettendruck\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"; Tasks: desktopicon

[Registry]
; In „Öffnen mit“ für PDF-Dateien anbieten (ändert nicht das Standardprogramm für PDFs)
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExe}"; ValueType: string; ValueName: "FriendlyAppName"; \
  ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExe}\SupportedTypes"; ValueType: string; ValueName: ".pdf"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExe}\shell\open\command"; ValueType: string; \
  ValueData: """{app}\{#MyAppExe}"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\.pdf\OpenWithList\{#MyAppExe}"; Flags: uninsdeletekey
; Rechtsklick-Menü auf PDF-Dateien
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.pdf\shell\Etikettendruck"; ValueType: string; \
  ValueData: "{cm:ContextVerb}"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.pdf\shell\Etikettendruck"; ValueType: string; \
  ValueName: "Icon"; ValueData: """{app}\{#MyAppExe}"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.pdf\shell\Etikettendruck\command"; ValueType: string; \
  ValueData: """{app}\{#MyAppExe}"" ""%1"""; Tasks: contextmenu

[Run]
Filename: "{app}\{#MyAppExe}"; Description: "{cm:StartNow,{#MyAppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
