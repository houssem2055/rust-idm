# RustIDM Pro

[![Build & Test](https://github.com/houssem2055/rust-idm/actions/workflows/ci.yml/badge.svg)](https://github.com/houssem2055/rust-idm/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: Windows x64](https://img.shields.io/badge/Platform-Windows%20x64-0078D6.svg)](https://github.com/houssem2055/rust-idm/releases)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)

A high-speed, lightweight, **IDM-style multi-threaded download manager** written in **Rust** with a modern Figma-designed desktop UI, background System Tray daemon, browser auto-capture extension, CLI tool, and MCP server.

---

## Key Features

- **Multi-Segment Download Engine (`tokio` + `reqwest`)**
  - Splits files into up to **16 parallel connections** using `HTTP Range` requests (with automatic fallback to single-stream when unsupported).
  - Real-time per-segment progress visualization, smoothed download speed, and ETA.
  - Persistent **Pause / Resume** across app restarts (`downloads_state.json` + `.rustidm.part`).
  - Global bandwidth speed limiter (`Unlimited`, `512 KB/s`, `1 MB/s`, `5 MB/s`, `10 MB/s`).
- **Automatic Download Interception**
  - **Local Capture Server (`127.0.0.1:45678`)** built into the app.
  - **Browser Extension (`browser-extension/`)** for Chrome, Edge, Brave, and Opera that intercepts browser downloads (`chrome.downloads.onCreated`) and routes them to RustIDM Pro.
  - **Clipboard Monitor** for detecting copied direct download links.
  - **`rustidm://` Windows Protocol** handler for launching downloads from anywhere.
- **Background Daemon & Low Resource Usage**
  - Runs silently in the **Windows System Tray** (`--background` flag) and supports **Run on Windows Startup**.
  - Zero-idle-repaint architecture when minimized to tray.
- **CLI & MCP Server Included**
  - `rust-idm-cli` for terminal automation.
  - `rust-idm-mcp` (JSON-RPC 2.0 over stdio) for AI agents and MCP clients.

---

## Installation

### Option 1: Windows MSI Installer (Recommended)
Download `RustIDM-Pro-0.1.0-x64.msi` from the [Releases](https://github.com/houssem2055/rust-idm/releases) page and run it, or install silently:

```powershell
msiexec /i RustIDM-Pro-0.1.0-x64.msi /qn
```

### Option 2: Browser Extension Setup
1. Open `chrome://extensions` (or `edge://extensions`).
2. Enable **Developer mode**.
3. Click **Load unpacked** and select the `browser-extension/` folder (accessible directly via the **Extension Folder** button inside the app).

---

## CLI Usage (`rust-idm-cli`)

```bash
# Queue a download (connects to running daemon or downloads directly)
rust-idm-cli add "https://example.com/archive.zip" --threads 8

# Download and wait with live terminal progress
rust-idm-cli add "https://example.com/archive.zip" --dir "D:\Downloads" --wait

# List, inspect, pause, resume, or remove downloads
rust-idm-cli list
rust-idm-cli status <ID_PREFIX>
rust-idm-cli pause <ID_PREFIX>
rust-idm-cli resume <ID_PREFIX>
rust-idm-cli remove <ID_PREFIX> --delete-file
```

---

## MCP Server (`rust-idm-mcp`)

Add `rust-idm-mcp.exe` to any MCP-compatible client configuration:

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

Available MCP tools: `add_download`, `list_downloads`, `get_download_status`, `pause_download`, `resume_download`, `remove_download`.

---

## Building from Source

```powershell
# Run unit tests
cargo test

# Build optimized release binaries (rust-idm, rust-idm-cli, rust-idm-mcp)
cargo build --release --bins

# Build MSI installer (requires WiX Toolset v7)
cd installer
wix build Package.wxs -o ..\target\release\RustIDM-Pro-0.1.0-x64.msi
```

---

## Project Structure

```text
rust-idm/
├── assets/              # Windows application icon & resource script
├── browser-extension/   # Manifest V3 Chrome/Edge download catcher
├── installer/           # WiX v7 MSI installer definition (Package.wxs)
├── src/
│   ├── bin/
│   │   ├── cli.rs       # rust-idm-cli binary
│   │   └── mcp.rs       # rust-idm-mcp stdio MCP server
│   ├── engine.rs        # Multi-segment async download engine & rate limiter
│   ├── icon.rs          # Programmatic brand icon generator
│   ├── lib.rs           # Shared library exports
│   ├── main.rs          # Desktop GUI entry point & System Tray handler
│   ├── models.rs        # DownloadItem, SegmentState & formatting helpers
│   ├── server.rs        # Local HTTP auto-capture & daemon control API
│   └── ui.rs            # Figma-designed egui desktop interface
├── build.rs             # Generates icon.ico and embeds Windows EXE resources
└── Cargo.toml
```

---

## License

This project is licensed under the [MIT License](LICENSE).
