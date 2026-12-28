<div align="center">

<img src="assets/hero-banner.svg" alt="RustIDM Pro Banner" width="100%" />

<br />

<a href="https://github.com/houssem2055/rust-idm/releases"><img src="assets/badges/release.svg" alt="Release v0.21.0" height="28" /></a>
<a href="https://github.com/houssem2055/rust-idm/actions"><img src="assets/badges/ci.svg" alt="CI Build Win Mac Linux" height="28" /></a>
<a href="LICENSE"><img src="assets/badges/license.svg" alt="License MIT" height="28" /></a>
<a href="https://www.rust-lang.org/"><img src="assets/badges/rust.svg" alt="Rust 1.101+" height="28" /></a>

<br />

**A blazing-fast, open-source IDM alternative built in pure Rust.**  
Multi-segment HTTP/HTTPS (16x) • Native BitTorrent (`magnet:` & `.torrent`) • FTP/FTPS • **1,756+ video/audio sites** (`yt-dlp` 16x fragments) • Browser auto-capture • Mobile PWA remote (live SSE + offline QR) • CLI & MCP server.

<br />

[Download Latest Release](https://github.com/houssem2055/rust-idm/releases) •
[Features](#-features) •
[Benchmarks](#-benchmarks-release-on-windows-x64) •
[Live Tests](#-verified-live-tests) •
[Figma Design](#-uiux-redesign-figma) •
[Test Report](TEST_REPORT.md) •
[Conversation Context](CONVERSATION_CONTEXT.md) •
[CLI & MCP](#-cli--mcp-server)

</div>

---

## ✨ Features (`v0.21.0`)

| Category | What's Included |
| :--- | :--- |
| **Multi-Segment HTTP Engine** | Up to **16 parallel connections** via HTTP `Range` requests with automatic fallback, per-segment progress bars, smoothed speed, ETA, and global speed limiter (`512 KB/s` → `Unlimited`). |
| **Turbo Video/Audio (`yt-dlp`)** | Supports **40 registered video/social domains** & **`1,756` live `yt-dlp` extractors** (YouTube, TikTok, Instagram, X/Twitter, Vimeo, Facebook, Twitch, Dailymotion, Kick, Rumble, Odysee, Bilibili, Reddit, Pinterest, SoundCloud, Bandcamp, etc.) with **`--concurrent-fragments 16`**, **`--http-chunk-size 10M`**, `--windows-filenames`, auto `deno` JS runtime, auto `ffmpeg` merging, subtitles (`.srt`), thumbnail/metadata embedding, and `cookies.txt`. |
| **Smart WinGet Auto-Discovery** | Automatically locates `yt-dlp`, `ffmpeg`, `deno`, and `curl` next to the app, on `PATH`, and inside Windows **WinGet** directories (`src/resolvers.rs::find_tool_path`). |
| **18 Formats (12K → 144p) + Exact Sizes** | Choose **Best**, **MP4 (`12K` → `144p`)**, **MKV**, **WebM**, or audio-only (**MP3, M4A, FLAC, WAV, OPUS**) with 5 quick 2-line quality cards showing live fetched sizes (`yt-dlp -J`). |
| **FTP / FTPS & Cloud Resolvers** | Native `ftp://` and `ftps://` downloads via `curl` (resume + proxy), plus automatic direct-link rewriting for **Google Drive, Dropbox, OneDrive, MediaFire, GitHub Blob**, **MEGA**, and **HLS (`.m3u8`) / DASH (`.mpd`)**. |
| **Native BitTorrent (`librqbit`)** | Pure-Rust lazy-loaded BitTorrent engine for **`magnet:?` links**, local & remote **`.torrent` files** with live peers/↓/↑ speeds, info hash, pause/resume, and **selective file picker (`📂 Files`)**. |
| **20 World Languages + Arabic BiDi/RTL** | Built-in `EN, AR, FR, ES, DE, PT, TR, RU, ZH, HI, BN, UR, FA, ID, JA, KO, IT, NL, PL, VI` (**580 verified translations = 20 × 29 keys**), pure-Rust **Arabic/Urdu/Persian glyph shaping & BiDi reordering** (`arabic_reshaper` + `unicode-bidi`), and **lazy-loaded heavy CJK/Indic fonts** (saving `126 MB` RAM!). |
| **Figma v2 Desktop UI (`egui`)** | Clean uncluttered sidebar, **4 wide KPI summary cards**, slim `6px` progress bars on active items, inline `Open`/`Folder`/`Pause`/`Delete` buttons, **dedicated `Settings` modal with sliding toggle switches**, **Compact Table View**, right-click context menus, **UI Scale (`90%–125%`)**, floating `Toast` alerts, **`F1` Shortcuts**, **`Ctrl+F` Search**, and cached **`System Status`** (zero CMD flashing!). |
| **Automation & Productivity** | **Keyboard shortcuts** (`Ctrl+N`, `Ctrl+F`, `Ctrl+A`, `Space`, `Delete`, `F1`), `SortBy`, **Batch URLs** (`.txt` import), **Refresh Expired Link**, **Auto-Sort Folders**, **Auto-Extract `.zip`**, **Import/Export JSON & CSV**, **Night Schedule** (`start_scheduler_loop`), **Proxy** (`HTTP/HTTPS/SOCKS5`), **Max Queue**, **Shutdown When Done**, **SHA-256 & Defender Scan**. |
| **Auto Self-Updater + Rollback** | Checks GitHub Releases automatically, downloads platform `.zip`, backs up current exe to `.bak`, replaces & restarts — plus **`↩ Rollback Update`** button (`src/updater.rs`). |
| **Browser Extension (`v1.2.0`)** | Submitted to **Microsoft Edge Add-ons** (`gfeeojlehkiajmhaipjdbndhlkfknafe`), **Firefox AMO** (`rustidm-pro@houssem2055.github.io`), and **Opera Add-ons** (`hiboddjmocppanomajpbacgidgfcjlfp`). |
| **Mobile PWA + Android APK** | Built-in Wi-Fi **Mobile PWA** with **live SSE push sync (`GET /events`)**, optional **LAN PIN**, **offline QR code modal (`qrcode 0.14`)**, and native **Android APK (`RustIDM-Pro-Android.apk`)** with Share Sheet. |
| **CLI & MCP Server** | Ships **`rust-idm-cli.exe`** (`6.66 MB`) and **`rust-idm-mcp.exe`** (`6.7 MB`, JSON-RPC 2.0 over stdio with 6 tools). |

---

## 📊 Benchmarks (`release` on Windows x64)

| Metric | Before Deep Sleep | `v0.16.0` (eager CJK fonts) | **`v0.16.1+` / `v0.21.0`** |
| :--- | :---: | :---: | :---: |
| **Binary Size (`rust-idm.exe`)** | `9.8 MB` | `10.1 MB` | **`10.1 MB`** |
| **Background CPU (`Deep Sleep`)** | `102%` (OpenGL spin) | `1.04%` | **`~1.0%` of 1 core** |
| **Background RAM (`Deep Sleep`)** | `90 MB` | `18.8 MB` | **`18.8 MB`** |
| **GUI Idle RAM (Working Set)** | `90.7 MB` | `221.1 MB` | **`95.0 MB` (`-126.1 MB` saved!)** |
| **GUI Idle Private Memory** | `90.5 MB` | `220.0 MB` | **`93.9 MB`** |
| **GUI Idle CPU (1 core)** | — | `0%` | **`0%–0.52%`** |

---

## ✅ Verified Live Tests

See the complete audit in [**TEST_REPORT.md**](TEST_REPORT.md) and full handover context in [**CONVERSATION_CONTEXT.md**](CONVERSATION_CONTEXT.md).

- **`cargo test --all-targets`:** **26 / 26 unit tests PASS** + **1 / 1 end-to-end integration test PASS**.
- **Real HTTP 1 MB (8 threads via `rust-idm-cli.exe`):** `1,048,576 bytes` in `4.38 s` (`SHA256` verified).
- **Real YouTube (`Me at the zoo`, `jNQXAC9IVRw`):** `475,990 bytes` `.mp4` merged via `ffmpeg` in `10.61–11.28 s` (peak **`23.51 MiB/s`** audio / **`12.15 MiB/s`** video).
- **Real FTP (`curl.exe`):** `ftp://test.rebex.net/readme.txt` (`379 bytes`).
- **Real GitHub Blob, Auto-Extract `.zip`, Live SSE `/events`, and MCP JSON-RPC `tools/list` (6 tools):** All **PASS**.

---

## 🎨 UI/UX Redesign (Figma)

Full 9-screen multi-device design system (**Desktop + Tablet + Phone**):  
**[Open Figma File — RustIDM Pro UI/UX Redesign v2](https://www.figma.com/design/PKlKIGHWFPGrD5WB4w9qBS)**

---

## 🏗 Architecture

<div align="center">
  <img src="assets/architecture.svg" alt="RustIDM Pro Architecture" width="100%" />
</div>

---

## ⬇️ Download & Installation

Grab pre-built packages from [**GitHub Releases**](https://github.com/houssem2055/rust-idm/releases) (**6 / 6 platforms green on CI**):

| Platform | Installer / Package | Portable Archive |
| :--- | :--- | :--- |
| **Windows (Intel / AMD)** | `rust-idm-windows-x64.msi` | `rust-idm-windows-x64.zip` |
| **Windows ARM (Snapdragon / Surface)** | `rust-idm-windows-arm64.msi` | `rust-idm-windows-arm64.zip` |
| **macOS (Apple Silicon M1–M4)** | `rust-idm-macos-apple-silicon.dmg` | `rust-idm-macos-apple-silicon.zip` |
| **macOS (Intel)** | `rust-idm-macos-intel.dmg` | `rust-idm-macos-intel.zip` |
| **Linux (Ubuntu / Debian / Mint / Kali)** | `rust-idm-linux-x64.deb` | `rust-idm-linux-x64.zip` |
| **Linux (Universal — All Distros)** | `rust-idm-linux-x64.AppImage` | `rust-idm-linux-x64.tar.gz` |
| **Android App (7.0+)** | `RustIDM-Pro-Android.apk` | — |
| **Browser Extension (Chrome/Edge/Opera)** | `browser-extension-rustidm-pro-v1.2.0.zip` | Manifest V3 |
| **Browser Extension (Firefox AMO)** | `browser-extension-rustidm-pro-firefox-v1.2.0.zip` | Gecko MV3 |

---

## ⌨️ CLI & MCP Server

### Terminal CLI (`rust-idm-cli`)
```powershell
rust-idm-cli add <URL|MAGNET|.TORRENT> [--dir <DIR>] [--name <FILENAME>] [--threads <1-16>] [--wait]
rust-idm-cli list
rust-idm-cli status <ID>
rust-idm-cli pause <ID>
rust-idm-cli resume <ID>
rust-idm-cli remove <ID> [--delete-file]
```

### MCP Server (`rust-idm-mcp`)
```json
{
  "mcpServers": {
    "rust-idm": {
      "command": "C:\\Users\\djall\\.gemini\\antigravity\\scratch\\rust-idm\\target\\release\\rust-idm-mcp.exe"
    }
  }
}
```
**Tools:** `add_download`, `list_downloads`, `get_download_status`, `pause_download`, `resume_download`, `remove_download`.

---

## 🛠 Building from Source

> **Windows GNU note:** If WinLibs (`C:\Program Files\...`) appears ahead of `C:\mingw64\bin` in `PATH`, prepend `C:\mingw64\bin` first.

```powershell
$env:PATH = "C:\mingw64\bin;$env:PATH"
cargo test --all-targets
cargo build --release --bins
```

---

## 📄 Privacy & License

- **Privacy Policy:** [PRIVACY_POLICY.md](PRIVACY_POLICY.md) — zero personal data collection, local-only communication.
- **License:** Distributed under the **[MIT License](LICENSE)** — free for personal and commercial use.
