<div align="center">
  <img src="docs/assets/app-icon.png" width="112" height="112" alt="EasyLark App Icon" />
  <h1>EasyLark · 轻雀</h1>
  <p><strong>Write light, let ideas take flight. · 轻盈书写，灵雀成篇</strong></p>

  <p>
    <strong>English</strong> &nbsp;·&nbsp;
    <a href="README_ZH.md">简体中文</a> &nbsp;·&nbsp;
    <a href="https://davidzhanghui.github.io/easylark/">Landing Page</a> &nbsp;·&nbsp;
    <a href="docs/FEATURES.md">Full Feature List (ZH)</a>
  </p>

  <p>
    <a href="https://github.com/davidzhanghui/easylark/releases/latest"><img src="https://img.shields.io/github/v/release/davidzhanghui/easylark?label=release&color=22586A&style=flat-square" alt="Release" /></a>
    <a href="https://github.com/davidzhanghui/easylark/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/davidzhanghui/easylark/ci.yml?label=CI&style=flat-square" alt="CI" /></a>
    <img src="https://img.shields.io/badge/macOS-12%2B-0E2C37?style=flat-square&logo=apple" alt="macOS 12+" />
    <img src="https://img.shields.io/badge/Rust%20%2B%20GPUI-Metal%20Native-3B6CF6?style=flat-square&logo=rust" alt="Rust + GPUI" />
    <img src="https://img.shields.io/badge/Storage-Local--First%20SQLite-2EA866?style=flat-square" alt="Local-First SQLite" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-555555?style=flat-square" alt="MIT License" /></a>
  </p>
</div>

---

**EasyLark · 轻雀** (formerly *Stonebrook*) is a local-first block document editor for macOS, written in **Rust + [GPUI](https://github.com/zed-industries/zed)** (Zed's GPU UI framework) and rendered directly with Metal.

The editor and its interface are built from scratch: block editing, a pinyin-searchable `/` slash menu, a floating selection toolbar, and paste-from-web that preserves structure—plus four built-in full-screen editors for **boards, hand-drawn sketches, spreadsheets, and multi-view databases**.

No account. No cloud. Every word and canvas stays in a single local SQLite database on your Mac (only link cards and optional update checks touch the network, and both can be turned off in Settings).

> **Version 2.8.5** · macOS 12+ only (AppKit, WKWebView, AVFoundation).  
> The English UI dictionary (`assets/i18n/en.tsv`) covers the main window (sidebar, menus, command palette, settings, slash menu, toolbars). Some full-screen sub-editors remain in Simplified Chinese.

<p align="center">
  <a href="docs/assets/easylark-promo.mp4"><img src="docs/assets/promo-poster.png" width="760" alt="EasyLark · 轻雀 Promo Film"></a><br>
  <a href="docs/assets/easylark-promo.mp4">▶ Watch the 48s Promo Video</a> · <sub>Slash menu · Paste from web · Mermaid &amp; KaTeX · Boards &amp; Excalidraw · IronCalc spreadsheets · 100K-row databases · Local SQLite</sub>
</p>

---

## Why EasyLark?

Modern all-in-one workspaces often wrap a heavy browser runtime around a remote cloud database. **EasyLark · 轻雀** takes the opposite path:

- **Native Speed at Scale**: Direct Metal GPU drawing via GPUI with virtual list painting (`Vec<Arc<Block>>`), built and stress-tested against million-character documents (`src/seed.rs`).
- **Four Full-Screen Studios in One App**: Double-click any embedded block to open a full-screen **Board** (60 templates, ~23,000 assets), **Excalidraw-compatible Sketch**, **IronCalc Spreadsheet** (497 Excel functions), or **Multi-View Database** (table, kanban, gallery, Gantt, calendar, form).
- **Zero Lock-In Local Vault**: Stored in `~/EasyLark/easylark.db` (WAL mode + FTS5 full-text search) plus relative `assets/`. Copy the folder and you have a complete, portable backup.

---

## Screenshots & Interactive Preview

| Main Workspace & Light / Dark Themes | Paste-from-Web & Offline Mermaid / KaTeX |
| :---: | :---: |
| ![Dark Theme](docs/screenshots/dark.webp) | ![Diagrams and Math](docs/screenshots/diagram.webp) |
| **Boards (60 Templates, ~23k Assets)** | **Excalidraw-Compatible Sketches** |
| ![Architecture Board](docs/screenshots/board-arch.webp) | ![Hand-drawn Sketch](docs/screenshots/sketch.webp) |
| **IronCalc Spreadsheets (497 Functions)** | **Multi-View Databases (100K-Row Tested)** |
| ![Spreadsheet](docs/screenshots/sheet.webp) | ![Database Grid](docs/screenshots/base-grid.webp) |

Explore the interactive `/` slash menu sandbox and all screenshots on the **[Landing Page](https://davidzhanghui.github.io/easylark/)**.

---

## Features

| Area | Capabilities |
| --- | --- |
| **Block Document Editor** | 6 heading levels, nested ordered/bulleted/to-do lists, quotes, callouts, 21-language syntax-highlighted code blocks, tables, columns, image crop & scale, Markdown shortcuts, comments, synced blocks, templates |
| **Paste & Export** | Paste from web browsers preserving headings, lists, tables, and code blocks; copy writes both HTML and Markdown; import Markdown / Feishu DocxXML; export Markdown / HTML / PDF |
| **Diagrams & Formulas** | Built-in offline Mermaid-style renderer (flowchart, sequence, class, state, ER, Gantt, pie, mind map, timeline); block and inline KaTeX math (`$...$` / `$$...$$`) |
| **Boards** | Shapes, orthogonal/curved connectors, sticky notes, frames, swimlanes, freehand, mind maps, ~23,000 vector assets, 60 templates; convert Mermaid / PlantUML into editable shapes |
| **Sketches** | Excalidraw-compatible hand-drawn whiteboard: bound arrows, text containers, frames; opens/saves `.excalidraw` / Obsidian files and exchanges clipboard data with excalidraw.com |
| **Spreadsheets** | Embedded IronCalc engine (497 functions), formula autocomplete, conditional formatting & data bars, validation, dropdowns, filter/sort, freeze panes, multi-sheet, `.xlsx` / CSV |
| **Databases** | 21 field types, formulas and relation lookups; Table / Kanban / Gallery / Gantt / Calendar / Form views; bidirectional virtual scrolling stress-tested at 100,000 rows |
| **Rich Blocks & Productivity** | Link cards, video, file attachments (code / PDF / Office / audio / archive preview), HTML blocks, countdowns, buttons, timelines; document tree, FTS5 search, pinyin command palette (`⇧⌘P`), outline, presentation (`F5`), focus mode, writing heatmap |

---

## Architecture

```mermaid
flowchart TB
    subgraph UI["UI Thread · GPUI + Metal"]
        WS["Workspace<br/>Sidebar / Top Bar / Outline / Command Palette"]
        ED["Block Editor<br/>list() Virtual Rendering"]
        EMB["Full-Screen Studios<br/>Board / Sketch / Spreadsheet / Database"]
    end
    subgraph Core["Model & Registry"]
        MODEL["DocContent<br/>Vec&lt;Arc&lt;Block&gt;&gt;"]
        OBJ["Objects Registry<br/>Embed{kind,id} → LRU Cache"]
    end
    subgraph Render["Local Rendering Services"]
        CANVAS["canvas<br/>2D Scene Graph / Roughr Sketch / SVG·PNG"]
        DIAG["diagram<br/>Mermaid Parser + Sugiyama Layout"]
        WEB["webview<br/>Non-persistent WKWebView: KaTeX / HTML / PDF"]
        IMG["media<br/>Background Image / Video Poster Decode + LRU"]
    end
    subgraph IO["Storage & Exchange"]
        CONV["convert<br/>HTML ⇄ Blocks ⇄ Markdown"]
        RD[("Read-Only Conn<br/>query_only")]
        WQ["Single Writer Thread<br/>Ordered Queue · Coalesce by Key"]
        DB[("SQLite · WAL + FTS5<br/>~/EasyLark/easylark.db")]
    end
    WS --> ED --> MODEL
    WS --> EMB --> OBJ
    ED --> DIAG --> CANVAS
    ED --> WEB
    ED --> IMG
    CONV <--> MODEL
    MODEL -- "idle 0.6s" --> WQ
    OBJ -- "snapshot / idle 0.4s" --> WQ
    WQ --> DB
    RD --> DB
    WS --> RD
```

### Data Durability & Local Isolation

- **Storage Location**: `~/EasyLark/` (override with `EASYLARK_DATA_DIR`), containing `easylark.db`, `assets/` (referenced via relative `stonebrook://asset/<name>` URIs), and `recovery/`.
- **Single-Writer WAL Pipeline**: All mutations flow through one sequential background writer thread with key coalescing (`src/store.rs`), while the UI reads from a `query_only` WAL connection without blocking. Window close/quit drains pending writes cleanly.
- **Corruption & Migration Safeguards**: Unparseable documents or embed payloads are backed up verbatim to `recovery/` before refusing to overwrite; schema migrations snapshot `recovery/pre-migrate-v<N>-<time>.db` first.
- **Non-Persistent WebView Sandbox**: Offscreen/embedded `WKWebView` instances use non-persistent data stores (no cookies or localStorage) and block navigation outside local content; link-card fetching rejects private/loopback IPs on every redirect hop.

---

## Project Structure

```text
easylark/
├── .github/workflows/          # macOS CI (fmt/clippy/test/fuzz) & dual-arch Release
├── assets/                     # AppIcon.icns, logo.{svg,png}, i18n/en.tsv, iconlib, themes, katex
├── docs/
│   ├── index.html              # Bilingual interactive landing page (GitHub Pages / Cloudflare / Vercel)
│   ├── FEATURES.md             # Complete feature reference (Chinese)
│   ├── VENDOR_PATCHES.md       # Local patches applied to GPUI & IronCalc
│   ├── screenshots/            # Real application screenshots (.webp)
│   └── assets/                 # app-icon.{svg,png}, easylark-promo.mp4, promo-poster.png, covers/
├── scripts/
│   ├── build.sh                # Format/lint/test → release build → dist/轻雀.app + DMG
│   └── check.sh                # Pre-commit & CI verification gate
├── src/
│   ├── main.rs                 # Entry point, global shortcuts, menus, flush_all on exit
│   ├── store.rs                # SQLite WAL + FTS5, background writer queue, migrations
│   ├── model.rs                # Block & RichText model, forward-compatible JSON serialization
│   ├── objects.rs / embed.rs   # EmbedEditor trait & LRU object lifecycle
│   ├── editor/                 # Core block editor (EditCore, DocSession, ops, nav, clip, input, render)
│   ├── workspace.rs / workspace/ # Window chrome, settings, command palette, presentation, PDF export
│   ├── convert.rs              # HTML / Markdown / Feishu DocxXML import & export
│   ├── canvas/ / diagram/      # 2D scene graph, shared geometry, Mermaid/PlantUML Sugiyama layout
│   ├── board/ / sketch/        # Full-screen Board & Excalidraw-compatible Sketch studios
│   ├── sheet/ / base/          # IronCalc Spreadsheet & 6-view Database studios
│   ├── updater.rs              # In-app GitHub Releases updater (SHA-256 + Ed25519 verified)
│   └── autotest.rs             # Scripted end-to-end UI driver (dev feature)
├── tests/                      # Block fixture round-trip tests
└── vendor/                     # Patched GPUI 0.2.2 & IronCalc 0.9.1
```

---

## Quick Start

### Option 1: Download Prebuilt macOS Release

Download the DMG for your Mac from [GitHub Releases](https://github.com/davidzhanghui/easylark/releases):

- Apple Silicon (`M1–M4`): `EasyLark-<version>-arm64.dmg`
- Intel (`x86_64`): `EasyLark-<version>-x86_64.dmg`

Drag **`轻雀.app`** into **Applications**. Release builds are signed (`ShuLan App Signing` in CI or ad-hoc locally); if Gatekeeper blocks the first launch, allow it under **System Settings → Privacy & Security → Open Anyway**.

### Option 2: Build from Source

Requirements: **macOS 12+**, **Rust 1.85+** (`rustup update`), and **Xcode Command Line Tools** (`xcode-select --install`). No Metal toolchain installation is required (shaders compile at runtime via GPUI `runtime_shaders`).

```bash
git clone https://github.com/davidzhanghui/easylark.git
cd easylark

# Run directly in release mode (includes dev features)
cargo run --release

# Full verification + release packaging → dist/轻雀.app & dist/轻雀-<version>.dmg
scripts/build.sh

# Fast package & launch (quits existing running instance first)
scripts/build.sh --fast --run
```

`scripts/build.sh` flags: `--fast` (skip fmt/clippy/tests), `--dev` (keep scripted test & benchmark menu), `--no-dmg` (`.app` only), `--run` (launch after build).

---

## Testing & Verification

```bash
scripts/check.sh                    # fmt --check + clippy (-D warnings) + cargo test
cargo test                          # Unit & round-trip fixture tests
STONEBROOK_FUZZ_SEEDS=2000 STONEBROOK_FUZZ_STEPS=300 cargo test --release random_edits
```

Scripted end-to-end tests (`STONEBROOK_SCRIPT=script.txt`, requires `dev` feature) drive the real GPUI keyboard, IME, clipboard HTML, and mouse pipelines—see `src/autotest.rs`.

---

## Shortcuts

| Action | Shortcut |
| --- | --- |
| New document / subdocument | `⌘N` / `⇧⌘N` |
| Quick open (FTS5) / Command palette / Settings | `⌘P` / `⇧⌘P` / `⌘,` |
| Find in document | `⌘F` (`⌘G` / `⇧⌘G` next / prev) |
| Bold / Italic / Underline / Strike / Code / Link | `⌘B` / `⌘I` / `⌘U` / `⇧⌘X` / `⌘E` / `⌘K` |
| Body / Headings 1–4 | `⌥⌘0` / `⌥⌘1`–`⌥⌘4` |
| Ordered / Bulleted / To-do / Quote / Code block | `⇧⌘7` / `⇧⌘8` / `⇧⌘9` / `⇧⌘.` / `⌥⌘C` |
| Toggle to-do / Duplicate block / Move block | `⌘↵` / `⌘D` / `⌃⌘↑` `⌃⌘↓` |
| Sidebar / Outline / Focus / Light-Dark / Perf HUD | `⌘\` / `⇧⌘O` / `⇧⌘F` / `⇧⌘D` / `⌥⌘P` |
| Presentation mode | `F5` |

---

## Known Limits

- macOS 12+ only. No cloud sync or multi-user collaboration by design.
- Full-text FTS5 trigram index skips queries shorter than 3 characters and falls back to linear scan.
- Some interactions (trackpad drag feel, system file dialogs, video playback, IME inside boards/tables) should be verified on a real Mac in addition to scripted tests.

---

## "Qing / Easy" Series Family · [Easy Series](https://easy-series.zkf15138.workers.dev/)

| Product | Chinese Name | Positioning | Repository |
| --- | --- | --- | --- |
| **EasyLib** | 轻阅 | Zero-dependency native iOS/iPadOS e-book reader, RSS/AIHOT & AI companion | [davidzhanghui/easylib](https://github.com/davidzhanghui/easylib) |
| **EasyBook** | 轻书 | 42 classics, 777 question-driven deep book teardowns (static HTML) | [davidzhanghui/easybook](https://github.com/davidzhanghui/easybook) |
| **EasyGame** | 轻游 | 31 zero-dependency classic mini-games (Web & Tauri v2 desktop) | [davidzhanghui/easygame](https://github.com/davidzhanghui/easygame) |
| **EasyMail** | 轻邮 | Local-first multi-account macOS email client & archiver | [davidzhanghui/easymail](https://github.com/davidzhanghui/easymail) |
| **EasyBar** | 轻吧 | macOS selection toolbar & 12-in-1 desktop Deck (Pure Swift) | [davidzhanghui/easybar](https://github.com/davidzhanghui/easybar) |
| **EasyLark** | **轻雀** | **Local-first block editor with boards, sketches, sheets & databases (Rust + GPUI)** | [davidzhanghui/easylark](https://github.com/davidzhanghui/easylark) |

---

## License

[MIT](LICENSE)
