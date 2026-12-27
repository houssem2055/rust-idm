<div align="center">

<img src="assets/hero-banner.svg" alt="RustIDM Pro Banner" width="100%" />

<br />

<a href="https://github.com/houssem2055/rust-idm/releases"><img src="assets/badges/release.svg" alt="Release v0.2.0" height="28" /></a>
<a href="https://github.com/houssem2055/rust-idm/actions"><img src="assets/badges/ci.svg" alt="CI Build Win Mac ARM" height="28" /></a>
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
| **MEGA & Video Sites** | Supports **MEGA (`mega.nz`)** links (via `mega-get` / `megadl`) and video platforms — **YouTube, TikTok, Instagram, X/Twitter, Vimeo, Facebook, Twitch, Dailymotion** (via `yt-dlp`, if installed). |
| **Native BitTorrent (`librqbit`)** | Lazy-loaded pure-Rust BitTorrent engine supporting **`magnet:?` links**, local **`.torrent` files**, and remote `.torrent` URLs with live **peers, ↓/↑ speeds, info hash, pause/resume**, and disk delete. |
| **Browser Auto-Capture (`v1.1.2`)** | Manifest V3 extension for **Chrome, Edge, Brave & Opera** using `onDeterminingFilename` + pause-before-handoff, right-click **"Download with RustIDM Pro"** context menu, manual URL/magnet sender, and diagnostics popup. |
| **Mobile PWA Remote** | Built-in responsive **Progressive Web App** served over your local Wi-Fi (`http://<PC_IP>:45678`). Install it on **Android** or **iPhone** to add links/magnets and pause/resume/delete downloads from your couch. |
| **IDM-Style UX & Bulk Control** | **Multi-Select** (`Checkbox`, `Ctrl+Click`, `☑ All / ☐ None`) for bulk Resume/Pause/Delete, **Confirm Before Download** modal, **Desktop Toast Notifications**, Clipboard Monitor, and **`rustidm://`** protocol handler. |
| **Deep Sleep & Efficiency** | **Single-Instance guard**, zero-repaint idle state, and Windows working-set trim drop background usage from `102% CPU` down to **`~1.2%` of 1 core & `~19 MB` RAM**. |
| **Automation Ready** | Ships with **`rust-idm-cli`** for terminal/scripting and **`rust-idm-mcp`** (JSON-RPC 2.0 over stdio) for AI agents. |
| **Cross-Platform** | Automated CI builds for **Windows x64**, **Windows ARM64**, **macOS Apple Silicon (M1–M4)**, and **macOS Intel**. |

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

Measured on Windows with `rust-idm.exe --background`:

| Metric | Before Fix | After Idle Skip | After **Deep Sleep** | Improvement |
| :--- | :---: | :---: | :---: | :---: |
| **CPU (1 core)** | `102%` (OpenGL spin) | `2.6%` | **`~1.2%`** (`~0.1%` total) | **~85× lower** |
| **RAM (Working Set)** | `90 MB` | `83.1 MB` | **`18.8 MB`** | **~4.8× lower** |
| **Torrent Engine RAM** | — | — | **`0 MB` until used** | Lazy init |

---

## 🏗 Architecture

<div align="center">
  <img src="assets/architecture.svg" alt="RustIDM Pro Architecture" width="100%" />
</div>

---

## ⬇️ Download & Installation

Grab the latest pre-built package for your platform from [**GitHub Releases**](https://github.com/houssem2055/rust-idm/releases):

| Platform | Artifact | Architecture |
| :--- | :--- | :--- |
| **Windows (Intel / AMD)** | `rust-idm-windows-x64.zip` | `x86_64-pc-windows-msvc` |
| **Windows ARM (Snapdragon / Surface)** | `rust-idm-windows-arm64.zip` | `aarch64-pc-windows-msvc` |
| **macOS (Apple Silicon M1–M4)** | `rust-idm-macos-apple-silicon.zip` | `aarch64-apple-darwin` |
| **macOS (Intel)** | `rust-idm-macos-intel.zip` | `x86_64-apple-darwin` |
| **Browser Extension (Store-ready)** | `browser-extension-rustidm-pro-v1.1.2.zip` | Chrome / Edge / Brave / Opera |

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

## 📄 License

Distributed under the **[MIT License](LICENSE)** — free for personal and commercial use.

<div align="center">
  <br />
  <img src="assets/logo.svg" alt="RustIDM Pro" width="44" />
  <br />
  <sub>If RustIDM Pro saves you time, consider giving it a ⭐ on GitHub!</sub>
</div>
