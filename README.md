<div align="center">

<img src="assets/hero-banner.svg" alt="RustIDM Pro Banner" width="100%" />

<br />

<a href="https://github.com/houssem2055/rust-idm/releases"><img src="assets/badges/release.svg" alt="Release v0.13.0" height="28" /></a>
<a href="https://github.com/houssem2055/rust-idm/actions"><img src="assets/badges/ci.svg" alt="CI Build Win Mac Linux" height="28" /></a>
<a href="LICENSE"><img src="assets/badges/license.svg" alt="License MIT" height="28" /></a>
<a href="https://www.rust-lang.org/"><img src="assets/badges/rust.svg" alt="Rust 1.101+" height="28" /></a>

<br />

**A blazing-fast, open-source IDM alternative built in pure Rust.**  
Multi-segment HTTP/HTTPS acceleration • Native BitTorrent (`magnet:` & `.torrent`) • Browser auto-capture • Mobile PWA remote • CLI & MCP server.

<br />

[Download Latest Release](https://github.com/houssem2055/rust-idm/releases) •
[Features](#-features) •
[Comparison](#-comparison) •
[Architecture](#-architecture) •
[Browser Extension](#-browser-extension-v112) •
[Mobile PWA](#-mobile-pwa-remote) •
[CLI & MCP](#-cli--mcp-server)

</div>

---

## ✨ Features

| Category | What's Included |
| :--- | :--- |
| **Multi-Segment HTTP Engine** | Splits downloads into up to **16 parallel connections** via HTTP `Range` requests with automatic fallback, per-segment progress bars, smoothed speed, ETA, and global speed limiter (`512 KB/s` → `Unlimited`). |
| **Smart Link Resolvers** | Automatic direct-link conversion for **Google Drive**, **Dropbox**, **OneDrive**, **MediaFire**, and **GitHub** blob links (`src/resolvers.rs`). |
| **35+ Video/Audio Sites & MEGA** | Supports **MEGA (`mega.nz`)** (via `mega-get` / `megadl`) and **35+ platforms** with automatic subdomain matching: **YouTube, TikTok, Instagram, X/Twitter, Vimeo, Facebook, Twitch, Kick, Rumble, Odysee, Bilibili, Reddit, Pinterest, Threads, SoundCloud, Bandcamp, Mixcloud, Audiomack**, and more (via `yt-dlp`). |
| **18 Formats (12K → 144p) + Exact Sizes** | Choose **Best**, **MP4 (`12K / 8K / 4K / 2K / 1080p / 720p / 480p / 360p / 240p / 144p`)**, **MKV**, **WebM**, or audio-only (**MP3, M4A, FLAC, WAV, OPUS**). Click **`Sizes`** to fetch exact server-reported sizes (`yt-dlp -J`). |
| **Full Auto Self-Update** | Checks **GitHub Releases** automatically on startup, notifies you, and provides **`🚀 Auto-Update Now`** to download, extract, replace, and restart automatically (`src/updater.rs`). |
| **20 World Languages + RTL** | Built-in `EN, AR, FR, ES, DE, PT, TR, RU, ZH, HI, BN, UR, FA, ID, JA, KO, IT, NL, PL, VI` with automatic Unicode font fallback and **RTL** layout for Arabic, Urdu & Persian (`src/i18n.rs`). |
| **Native BitTorrent (`librqbit`)** | Lazy-loaded pure-Rust BitTorrent engine supporting **`magnet:?` links**, local **`.torrent` files**, and remote `.torrent` URLs with live **peers, ↓/↑ speeds, info hash, pause/resume**, and disk delete. |
| **Browser Auto-Capture (`v1.1.2 / v1.1.3`)** | Submitted to **Microsoft Edge Add-ons** (`gfeeojlehkiajmhaipjdbndhlkfknafe`, auto-registered in MSI), **Firefox AMO** (`rustidm-pro@houssem2055.github.io`), and **Opera Add-ons** (`hiboddjmocppanomajpbacgidgfcjlfp`). |
| **Android App + Mobile PWA** | Built-in Wi-Fi **Mobile PWA** (20 languages + RTL) plus a native **Android App (`RustIDM-Pro-Android.apk`)** with **Share Sheet** support and Play Store AAB signing workflow. |
| **IDM-Style UX & Bulk Control** | **Multi-Select** (`Checkbox`, `Ctrl+Click`, `☑ All / ☐ None`), **Keyboard Shortcuts** (`Ctrl+N`, `Ctrl+A`, `Delete`, `Space`), **SortBy** dropdown, **Auto-Extract `.zip`**, **Embed Video Thumb/Meta**, **Import/Export JSON & CSV**, **Rollback Update** (`.bak`), **Proxy** (HTTP/HTTPS + `yt-dlp` SOCKS5), **`cookies.txt`**, **Night Schedule**, **Offline QR Code** for Mobile PWA, **Confirm Before Download** modal, **Desktop Toast Notifications**, Clipboard Monitor, and **`rustidm://`** protocol handler. |
| **Deep Sleep & Efficiency** | **Single-Instance guard**, zero-repaint idle state, and Windows working-set trim drop background usage from `102% CPU` down to **`~1.2%` of 1 core & `~19 MB` RAM**. |
| **Automation Ready** | Ships with **`rust-idm-cli`** for terminal/scripting and **`rust-idm-mcp`** (JSON-RPC 2.0 over stdio) for AI agents. |
| **Cross-Platform** | Automated CI builds & native installers for **Windows x64/ARM64 (`.msi`)**, **macOS Apple Silicon & Intel (`.dmg`)**, **Linux (`.deb`, `.AppImage`, `.tar.gz`)**, and **Android (`.apk`)**. |

---

## 📊 Comparison

| Feature | **RustIDM Pro** | IDM (Classic) | Free Download Manager | aria2 (CLI) |
| :--- | :---: | :---: | :---: | :---: |
| **Open Source (MIT)** | ✅ | ❌ | ❌ | ✅ |
| **Price** | **Free Forever** | \$24.95+ | Free | Free |
| **Multi-Segment HTTP (16x)** | ✅ | ✅ | ✅ | ✅ |
| **Built-in BitTorrent (`magnet:` / `.torrent`)** | ✅ | ❌ | ✅ | ✅ |
| **Browser Auto-Capture Extension** | ✅ | ✅ | ✅ | ⚠️ 3rd-party |
| **Mobile PWA Remote (Wi-Fi)** | ✅ | ❌ | ❌ | ⚠️ 3rd-party |
| **Confirm Before Download Dialog** | ✅ | ✅ | ✅ | ❌ |
| **Multi-Select Bulk Actions** | ✅ | ✅ | ✅ | ❌ |
| **Native Desktop Notifications** | ✅ | ✅ | ✅ | ❌ |
| **Windows x64 + ARM64** | ✅ | ⚠️ x64 | ⚠️ x64 | ✅ |
| **macOS Apple Silicon & Intel** | ✅ | ❌ | ✅ | ✅ |
| **Built-in MCP Server for AI Agents** | ✅ | ❌ | ❌ | ❌ |
| **Memory-Safe Rust Engine** | ✅ | ❌ C++ | ❌ C++ | ❌ C++ |

---

## 🚀 Background Resource Benchmark (Deep Sleep)

Measured on Windows (`rust-idm.exe` — **`9.8 MB`** release binary, **`17` threads**):

| Metric | Before Fix | After **Deep Sleep** | After **v0.3.2 Tuning** | Improvement |
| :--- | :---: | :---: | :---: | :---: |
| **Background CPU (1 core)** | `102%` (OpenGL spin) | `1.17%` | **`0.62%–0.94%`** (`<0.1%` total) | **~110–164× lower** |
| **Background RAM (Working Set)** | `90 MB` | `18.8 MB` | **`18.8–21.8 MB`** | **~4.5× lower** |
| **GUI Idle CPU (1 core)** | — | `1.04%` | **`0%`** | **Zero idle spin** |
| **GUI Private Memory (GPU/GL)** | — | `98.2 MB` | **`90.5 MB`** | **`-7.7 MB` saved** |
| **Torrent Engine RAM** | — | — | **`0 MB` until used** | Lazy init |

---

## 🏗 Architecture

<div align="center">
  <img src="assets/architecture.svg" alt="RustIDM Pro Architecture" width="100%" />
</div>

---

## ⬇️ Download & Installation

Grab the latest pre-built package for your platform from [**GitHub Releases**](https://github.com/houssem2055/rust-idm/releases):

| Platform | Installer / Package | Portable Archive |
| :--- | :--- | :--- |
| **Windows (Intel / AMD)** | `rust-idm-windows-x64.msi` | `rust-idm-windows-x64.zip` |
| **Windows ARM (Snapdragon / Surface)** | `rust-idm-windows-arm64.msi` | `rust-idm-windows-arm64.zip` |
| **macOS (Apple Silicon M1–M4)** | `rust-idm-macos-apple-silicon.dmg` | `rust-idm-macos-apple-silicon.zip` |
| **macOS (Intel)** | `rust-idm-macos-intel.dmg` | `rust-idm-macos-intel.zip` |
| **Linux (Ubuntu / Debian / Mint / Kali)** | `rust-idm-linux-x64.deb` | `rust-idm-linux-x64.zip` |
| **Linux (Universal — All Distros)** | `rust-idm-linux-x64.AppImage` | `rust-idm-linux-x64.tar.gz` |
| **Android App (7.0+)** | `RustIDM-Pro-Android.apk` | — |
| **Browser Extension (Chrome/Edge/Opera)** | `browser-extension-rustidm-pro-v1.1.2.zip` | Manifest V3 |
| **Browser Extension (Firefox AMO)** | `browser-extension-rustidm-pro-firefox-v1.1.3.zip` | Gecko MV3 |

> **Tip:** Every desktop release archive includes `rust-idm`, `rust-idm-cli`, `rust-idm-mcp`, and the `browser-extension/` folder.

---

## 🧩 Browser Extension (`v1.1.2`)

1. Open `chrome://extensions` (or `edge://extensions` / `brave://extensions`).
2. Enable **Developer mode** (top right).
3. Click **Load unpacked** and select the **`browser-extension/`** folder (not `icons/`).
4. Pin **RustIDM Pro** to the toolbar and verify the popup shows `● Connected to RustIDM (Active)`.

**What it handles automatically:**
- Captures downloads via `onDeterminingFilename` (resolves redirects & real filenames).
- Pauses the browser download **before** handoff so small files never finish early or get lost.
- Ignores old completed/cancelled history entries (`state === "in_progress"` + `< 60s` check).
- Right-click any **HTTP**, **HTTPS**, **`magnet:`**, or **`.torrent`** link → **Download with RustIDM Pro**.

---

## 📱 Mobile PWA Remote

1. Open **RustIDM Pro** on your PC and click **`📱 Copy Phone URL`** in the sidebar (e.g. `http://192.168.1.6:45678`).
2. Open that URL on your phone (connected to the **same Wi-Fi**).
3. Install it like a native app:
   - **Android (Chrome):** Menu `⋮` → **Install app / Add to Home screen**.
   - **iPhone (Safari):** Share → **Add to Home Screen**.

---

## ⌨️ CLI & MCP Server

### Terminal CLI (`rust-idm-cli`)
```bash
# Add HTTP/HTTPS, magnet link, or .torrent file
rust-idm-cli add "https://example.com/archive.zip" --threads 8
rust-idm-cli add "magnet:?xt=urn:btih:..."

# Wait for completion with live progress
rust-idm-cli add "https://example.com/file.iso" --dir "./downloads" --wait

# Manage downloads
rust-idm-cli list
rust-idm-cli status <ID_PREFIX>
rust-idm-cli pause <ID_PREFIX>
rust-idm-cli resume <ID_PREFIX>
rust-idm-cli remove <ID_PREFIX> --delete-file
```

### MCP Server (`rust-idm-mcp`)
```json
{
  "mcpServers": {
    "rust-idm": {
      "command": "C:\\Program Files\\RustIDM Pro\\rust-idm-mcp.exe",
      "args": []
    }
  }
}
```
**Tools:** `add_download`, `list_downloads`, `get_download_status`, `pause_download`, `resume_download`, `remove_download`.

---

## 🛠 Building from Source

```bash
# Run unit & end-to-end integration tests
cargo test

# Build optimized release binaries
cargo build --release --bins

# Windows MSI Installer (requires WiX Toolset v4+)
cd installer
wix build Package.wxs -o ../target/release/RustIDM-Pro-0.2.0-x64.msi
```

---

## 🤝 Contributing

Contributions, bug reports, and feature requests are welcome!  
Check out [CONTRIBUTING.md](CONTRIBUTING.md) and open an issue or pull request.

## 📄 Privacy & License

- **Privacy Policy:** [PRIVACY_POLICY.md](PRIVACY_POLICY.md) — zero personal data collection, local-only communication.
- **License:** Distributed under the **[MIT License](LICENSE)** — free for personal and commercial use.

<div align="center">
  <br />
  <img src="assets/logo.svg" alt="RustIDM Pro" width="44" />
  <br />
  <sub>If RustIDM Pro saves you time, consider giving it a ⭐ on GitHub!</sub>
</div>
