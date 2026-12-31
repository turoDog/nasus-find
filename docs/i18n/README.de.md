# nasus-find

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="README.en.md">English</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.es.md">Español</a> |
  <strong>Deutsch</strong> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.hi.md">हिन्दी</a>
</p>

Eine extrem schnelle Open-Source-Such-Workbench für Windows-Entwickler und KI-Power-User (entwickelt mit Rust + Tauri v2). Konzipiert als einheitlicher lokaler Einstiegspunkt, der schneller als die Windows-Suche ist und Entwicklungs- sowie KI-Workflows tiefgreifend unterstützt.

> Aktueller Stand: MVP 2 & Command-Deck-UI-Überarbeitung abgeschlossen -- aufbauend auf dem kompakten 32-B-In-Memory-Index, dem eigenständigen Nur-Lese-NTFS-MFT/USN-Dienst und der Volltextsuche mit `tantivy 0.27` + wörterbuchfreiem CJK-Bigram kommen eine einzeilige Befehlsleiste, 8 vollflächige Hell-/Dunkel-Themes, 4 dynamische Hintergründe, ein themenreaktives Radar-Pulse-Vektorlogo samt Tray-Icon sowie zweisprachige UI (zh-CN / English) hinzu.

## Vorschau

**Warmes Pergament (Hell) -- Volltextsuche und Sofortvorschau von KI-Gesprächen**

![Warmes Pergament Hell -- Volltextsuche und KI-Gesprächsvorschau](../images/showcase-light.png)

**Mitternachtskobalt (Dunkel + Glühwürmchen) -- Wissensdatenbank-Hervorhebung und Markdown-Vorschau**

![Mitternachtskobalt Dunkel -- Wissensdatenbank-Hervorhebung und Markdown-Vorschau](../images/showcase-dark.png)

**Nordischer Kiefernwald (Einstellungen) -- 8 Farbthemes, 4 dynamische Hintergründe, Sprache & Indexmodus**

![Nordischer Kiefernwald Einstellungen -- Aussehen, dynamische Hintergründe & Indexmodus](../images/showcase-settings.png)

## Hauptfunktionen

- **Kompakte, parallele Index-Engine**: 32-B-`CompactNode` + zusammenhängende UTF-8-`StringArena` + sparsamer `PinyinPool` + 4-B-Zeichen-Bitmasken-L2-Vorfilter + multithreaded Top-K-Suche. Gemessen bei **60.90 MB** RAM für 1,02 Mio. synthetische Knoten mit **1.92--13.31 ms** typischer Tastendruck-Latenz.
- **Dual-Modus-Schnellsuche (Workspace / Vollplatten-NTFS)**: Die Hauptanwendung läuft immer ohne UAC-Erhöhung mit schnellem `.gitignore`-fähigem Workspace-Scan und Echtzeit-Überwachung. Optional lässt sich der eigenständige 311-KB-Dienst `nasus-find-ntfs.exe` (einmalige explizite UAC-Bestätigung) installieren, um über eine SDDL-geschützte binäre Named Pipe millionenfache Vollplatten-NTFS-Suche mit 200-ms-USN-Deltas freizuschalten.
- **Pinyin- und CamelCase-freundlich**: Native Unterstützung für vollständiges Pinyin / Initialen, CamelCase-Abkürzungen, zusammengesetzte Windows-Suchsyntax, automatische Abwertung von `.gitignore`- und Rauschverzeichnissen sowie persistentes Frecency-Ranking.
- **Lokale KI-Sitzungen (Nur-Lese) & Volltextsuche (MVP 2)**: Strikt schreibgeschützte Parser für lokale Antigravity-/Gemini-, Codex- und Claude-Code-Verläufe. Die integrierte Engine aus `tantivy 0.27` + wörterbuchfreiem CJK-Bigram/Unigram durchsucht vollständige lange KI-Gespräche und konfigurierte Wissensverzeichnisse (Markdown / Notizen / Code) per `fts:`, `fts:ai:`, `fts:doc:` oder über den oberen Volltext-Tab -- inklusive hervorgehobener Snippets und automatischer Positionierung auf die passende Gesprächsrunde. Der 15-MB-`IndexWriter` wird nach jedem Commit sofort freigegeben und synchronisiert inkrementell per Fingerabdruck, ohne jemals die gesamte Festplatte im Volltext zu scannen.
- **Sofortige Rich-Media-Vorschau & effiziente Bedienung**: Syntax-Highlighting für Code, Umschaltung zwischen gerendertem Markdown und Quelltext, direkte Bildvorschau bis 4 MB (inkl. Sandbox-SVG), sortierter Ordner-Drilldown (Einzelklick zum Navigieren / Doppelklick zum Öffnen), entfernbare Filter-Chips, Suchverlauf und ziehbare, gespeicherte Trennlinie.
- **8 vollflächige Themes, dynamische Hintergründe & zweisprachige UI**: System-/Hell-/Dunkel-Modus kombiniert mit 8 abgestimmten Farbthemes, themenreaktivem Radar-Pulse-Vektorlogo, sofortiger Umschaltung zwischen vereinfachtem Chinesisch und Englisch sowie 4 optionalen Ambient-Effekten (Gewitterregen mit Fenstertropfen, Erster Schnee mit Schneedecke, Sternschnuppen und Glühwürmchen mit Leuchtring an der Trennlinie; standardmäßig aus mit 0 KB und automatischer Pause im Hintergrund).
- **Vollständiges Windows-Desktop-Erlebnis**: Einzelinstanz-Schutz mit Fokus-Weckfunktion bei erneutem Start, automatisches Ausblenden bei Fokusverlust (mit Schutz für native Dialoge), echte IDE-Erkennung (Cursor / VS Code / IntelliJ IDEA, ohne Konsolen-Flackern), anpassbarer globaler Shortcut und UAC-freier Autostart.

## Installation & Bau aus dem Quellcode

**Direkter Download (Empfohlen)**: Lade die aktuelle Version über [GitHub Releases](https://github.com/turoDog/nasus-find/releases) herunter:

- `nasus-find_0.2.1_x64-setup.exe` (NSIS-Installer, sofort einsatzbereit im UAC-freien Workspace-Modus)
- `nasus-find_0.2.1_x64_en-US.msi` (Standard-Windows-Installer-MSI-Paket)
- Für die Vollplatten-NTFS-Suche über Millionen Dateien lade optional `nasus-find-ntfs.exe` in denselben Ordner herunter und klicke in den Einstellungen auf „Vollplattendienst installieren“.

**Entwicklung & Build aus dem Quellcode**: Voraussetzungen sind Windows 10/11, Rust (`rustc` / `cargo`), Visual Studio C++ Build Tools, Node.js (verifiziert ab v26+) sowie WebView2 Runtime (in Windows 11 enthalten).

Entwicklungsmodus mit Hot-Reload starten (Vite-Frontend + Tauri-Fenster):

```powershell
npm.cmd install
npm.cmd run tauri dev
```

Eigenständiges Release-Binary (eingebettetes Frontend, reine GUI) und optionalen NTFS-Dienst bauen:

```powershell
npm.cmd run build
cargo build -p nasus-find --release --features custom-protocol -j 1
cargo build -p nasus-find-ntfs --release -j 1
```

Die Binaries liegen anschließend unter `target\release\nasus-find.exe` und `target\release\nasus-find-ntfs.exe`.

Windows-Installer (NSIS / MSI) erstellen:

```powershell
npm.cmd run tauri build
```

## Suchsyntax (Echtzeitfilterung ohne zusätzlichen Speicherbedarf)

- **Volltextsuche**: `fts:verteilte Sperre` (durchsucht lange KI-Verläufe + Wissensdokumente mit Highlight-Snippets), `fts:ai: Redisson` (nur KI-Sitzungen), `fts:doc: ext:md Architektur` (nur Wissensdokumente), `fts:Architektur !veraltet` (Ausschluss)
- **Boolesche Operatoren & Ausschluss**: Leerzeichen für AND (unterstützt `"Phrasen in Anführungszeichen"`), `|` für OR (`makefile | *.rs`), `!` für NOT (`readme !node_modules`)
- **Platzhalter & Regex**: `*.rs`, `User*Service.java`, `regex:^IMG_\d+`
- **Dateiendungen & Kategorien**: `ext:rs;ts;tsx`, `noext:`, `kind:code|doc|image|video|audio|archive|config`, `file:` / `folder:` / `p:` / `ai:`
- **Größe & Änderungsdatum**: `size:>10mb`, `size:1mb..5mb`, `size:empty`, `dm:today`, `dm:7d`, `dm:2026-12-01..2026-12-30`
- **Windows-Pfadbereich & intelligentes Einfügen**: `D:\projects\ matcher`, `in:nasus`, `~/Desktop/`; eingefügte `file:///...`-Links, Anführungszeichen oder `:Zeile:Spalte` werden automatisch bereinigt

## Wichtige Tastenkombinationen

- `Alt + Space` (in den Einstellungen anpassbar mit automatischem Fallback): Zentriertes Suchfenster global ein-/ausblenden
- `Ctrl + /` oder `F1`: Integrierte Syntax- & Shortcut-Kurzübersicht öffnen/schließen (Beispiele per Klick einfügbar)
- `Ctrl + ,`: Einstellungen öffnen/schließen; `F5` / `Ctrl + R`: Index im Hintergrund neu aufbauen
- `↑` / `↓` oder `Ctrl + N` / `Ctrl + P`: Ergebnisse wechseln; `PageUp` / `PageDown`: Seitenweise blättern; `Ctrl + Tab`: Bereichs-Tabs durchschalten
- `Alt + 1` ~ `Alt + 9`: Einträge 1--9 direkt öffnen; `Alt + ↑ / ↓`: Suchverlauf durchblättern; `Alt + P`: Vorschau ein-/ausklappen; `Ctrl + L`: Suchfeld fokussieren & markieren
- `Enter`: Mit Standard-App öffnen; `Ctrl + Enter` / `Ctrl + O`: Im Explorer anzeigen; `Ctrl + E`: In bevorzugter IDE öffnen; `Ctrl + T`: Terminal im Verzeichnis öffnen
- `Ctrl + C`: Vollständigen Pfad oder KI-Gespräch kopieren; `Ctrl + Shift + C`: Nur Dateinamen kopieren; `Esc`: Schrittweise zurück oder Fenster ausblenden

## Dokumentation

- [Projekt-Roadmap & Verifizierung](../../ROADMAP.md)
- [Systemarchitektur](../architecture.md)

## Lizenz

Veröffentlicht unter der [MIT License](../../LICENSE).
