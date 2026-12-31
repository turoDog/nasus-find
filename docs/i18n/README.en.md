# nasus-find

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <strong>English</strong> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.hi.md">हिन्दी</a>
</p>

An open-source, ultra-fast local search workbench for Windows developers and AI power users (built with Rust + Tauri v2). Designed as a unified local entry point that is faster than Windows Search and deeply tailored to coding and AI workflows.

> Current status: MVP 2 & Command Deck UI refresh complete -- building on the 32-byte compact in-memory index, standalone read-only NTFS MFT / USN service, and `tantivy 0.27` + zero-dictionary CJK Bigram full-text search, it adds a fused single-row command bar, 8 full-surface light & dark themes, 4 ambient backgrounds, a theme-reactive Radar Pulse vector mark / tray icon, and zh-CN / English UI localization.

## Preview

**Warm Cream Parchment (Light) -- Full-Text Search & Instant AI Conversation Preview**

![Warm Cream Parchment Light -- Full-Text Search & AI Conversation Preview](../images/showcase-light.png)

**Twilight Cobalt (Dark + Fireflies) -- Knowledge Base Full-Text Highlight & Rendered Markdown Preview**

![Twilight Cobalt Dark -- Knowledge Base Highlight & Markdown Preview](../images/showcase-dark.png)

**Nordic Pine Forest (Settings) -- 8 Color Themes, 4 Ambient Backgrounds, Language & Indexing**

![Nordic Pine Forest Settings -- Appearance, Ambient Backgrounds & Index Mode](../images/showcase-settings.png)

## Key Features

- **Compact Concurrent Index Engine**: 32-byte `CompactNode` + contiguous UTF-8 `StringArena` + sparse `PinyinPool` + 4-byte ASCII bitmask L2 pre-filtering + multi-threaded sharded Top-K search. Benchmarked at **60.90 MB** RAM for 1.02M synthetic nodes with **1.92--13.31 ms** typical keystroke latency.
- **Dual-Mode Fast Indexing (Workspace / Full-Disk NTFS)**: The main desktop app always runs with zero UAC elevation using fast `.gitignore`-aware workspace scanning and live watching. Optionally install the standalone 311 KB service `nasus-find-ntfs.exe` (single explicit UAC prompt) to stream full-disk NTFS MFT snapshots and 200 ms USN Journal deltas over an SDDL-protected binary Named Pipe.
- **Chinese Pinyin & CamelCase Friendly**: Native support for full Pinyin / Pinyin initials, CamelCase abbreviations, rich Windows composite search syntax, automatic `.gitignore` and noisy-directory downranking, and persistent Frecency ranking.
- **Read-Only Local AI Sessions & Full-Text Search (MVP 2)**: Strictly read-only parsers for local Antigravity / Gemini, Codex, and Claude Code transcripts. Built-in `tantivy 0.27` + zero-dictionary CJK Bigram/Unigram engine lets you search entire long AI transcripts and configured knowledge directories (Markdown / notes / code) via `fts:`, `fts:ai:`, `fts:doc:`, or the top "正文 / Full-Text" tab, returning highlighted snippets and auto-centering preview on matching turns. Uses an ephemeral 15 MB `IndexWriter` with fingerprint incremental sync and never full-text scans the entire disk.
- **Rich Instant Preview & Efficient UX**: Syntax-highlighted code, rendered/source Markdown toggle, inline image preview up to 4 MB (including sandboxed SVG), sorted directory drill-down (single-click drill / double-click open), removable filter chips, search history navigation, and draggable remembered split pane.
- **8 Full-Surface Themes, Ambient Backgrounds & Bilingual UI**: System / Light / Dark modes paired with 8 full-surface color themes (Glacier Cobalt, Arctic Sky, Celadon Teal, Warm Coral, Periwinkle, Warm Sand, Meadow Mint, Warm Cream), theme-reactive Radar Pulse vector branding, instant Simplified Chinese / English switching, and 4 optional ambient effects -- Rainstorm (with windowpane rivulets), First Snow (with living snowdrifts), Meteor Shower, and Fireflies (with sidebar divider glow ring bursts; Off by default at 0 KB overhead, auto-pauses when hidden).
- **Complete Windows Desktop Experience**: Single-instance mutex with wake-on-relaunch, configurable hide-on-blur (with native dialog guard), real IDE detection (Cursor / VS Code / IntelliJ IDEA, zero console flash), customizable global hotkey, and zero-UAC launch at startup.

## Installation & Build from Source

**Direct Download (Recommended)**: Grab the latest release from [GitHub Releases](https://github.com/turoDog/nasus-find/releases):

- `nasus-find_0.2.0_x64-setup.exe` (NSIS installer, ready out of the box in zero-UAC workspace mode)
- `nasus-find_0.2.0_x64_en-US.msi` (standard Windows Installer MSI package)
- To unlock full-disk NTFS search across millions of files, optionally download `nasus-find-ntfs.exe`, place it next to `nasus-find.exe`, and click "Install Full-Disk Service" in Settings.

**Develop & Build from Source**: Requires Windows 10/11, Rust (`rustc` / `cargo`), Visual Studio C++ Build Tools, Node.js (verified on v26+), and WebView2 Runtime (built into Windows 11).

Start dev mode with hot reload (launches Vite frontend + Tauri window):

```powershell
npm.cmd install
npm.cmd run tauri dev
```

Build standalone release binary (embedded frontend, pure GUI) and optional NTFS service:

```powershell
npm.cmd run build
cargo build -p nasus-find --release --features custom-protocol -j 1
cargo build -p nasus-find-ntfs --release -j 1
```

Binaries are output to `target\release\nasus-find.exe` and `target\release\nasus-find-ntfs.exe`.

Build Windows installers (NSIS / MSI):

```powershell
npm.cmd run tauri build
```

## Search Syntax (Zero-Memory-Overhead Live Filtering)

- **Full-Text Search**: `fts:distributed lock` (search AI transcripts + knowledge base docs with highlight snippets), `fts:ai: Redisson` (AI transcripts only), `fts:doc: ext:md architecture` (knowledge docs only), `fts:architecture !deprecated` (negation)
- **Boolean & Exclusion**: space for AND (supports `"quoted phrase"`), `|` for OR (`makefile | *.rs`), `!` for NOT (`readme !node_modules`)
- **Wildcards & Regex**: `*.rs`, `User*Service.java`, `regex:^IMG_\d+`
- **Extension & Kind**: `ext:rs;ts;tsx`, `noext:`, `kind:code|doc|image|video|audio|archive|config`, `file:` / `folder:` / `p:` / `ai:`
- **Size & Modified Date**: `size:>10mb`, `size:1mb..5mb`, `size:empty`, `dm:today`, `dm:7d`, `dm:2026-12-01..2026-12-30`
- **Windows Path Scope & Smart Paste**: `D:\projects\ matcher`, `in:nasus`, `~/Desktop/`; pasting `file:///...`, quoted paths, or `:line:col` is automatically cleaned

## Keyboard Shortcuts

- `Alt + Space` (customizable in Settings with automatic fallback): Toggle centered floating workbench globally
- `Ctrl + /` or `F1`: Toggle built-in syntax & shortcut cheat sheet (click any example to insert)
- `Ctrl + ,`: Toggle Settings panel; `F5` / `Ctrl + R`: Rebuild index in background
- `↑` / `↓` or `Ctrl + N` / `Ctrl + P`: Navigate results; `PageUp` / `PageDown`: Jump pages; `Ctrl + Tab`: Cycle scope tabs
- `Alt + 1` ~ `Alt + 9`: Instantly open items 1--9; `Alt + ↑ / ↓`: Browse recent search history; `Alt + P`: Toggle preview pane; `Ctrl + L`: Focus & select search input
- `Enter`: Open with default app; `Ctrl + Enter` / `Ctrl + O`: Reveal in Explorer; `Ctrl + E`: Open in preferred IDE; `Ctrl + T`: Open terminal in folder
- `Ctrl + C`: Copy full path or AI conversation; `Ctrl + Shift + C`: Copy filename only; `Esc`: Step back or hide window

## Documentation

- [Project Roadmap & Verification](../../ROADMAP.md)
- [System Architecture](../architecture.md)

## License

Licensed under the [MIT License](../../LICENSE).
