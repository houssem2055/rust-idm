# RustIDM Pro — Full Conversation & Project Context

> **Security Notice:** This file intentionally contains **only technical project context** (no passwords, API tokens, 2FA backup codes, or personal identity documents).

**Last Updated:** 2026-12-28  
**Repository:** `https://github.com/houssem2055/rust-idm.git` (`main`)  
**Local Path:** `C:\Users\djall\.gemini\antigravity\scratch\rust-idm`  
**Current Version:** `v0.21.0` (+ latest local fixes committed alongside this file)  
**Figma Design File (9 Screens — Desktop / Tablet / Phone):** `https://www.figma.com/design/PKlKIGHWFPGrD5WB4w9qBS`

---

## 1. Release History & Evolution (`v0.1.0` → `v0.21.0`)

- **`v0.1.0` – `v0.7.0`:**
  - Multi-segment HTTP/HTTPS engine (up to 16 parallel connections via `Range` requests, automatic fallback, rate limiter).
  - Native pure-Rust BitTorrent engine (`librqbit 9.1.0`, `default-features = false, features = ["rust-tls"]`, lazy session init) supporting `magnet:?`, local `.torrent`, and remote `.torrent`.
  - Smart Link Resolvers (`src/resolvers.rs`): Google Drive, Dropbox, OneDrive, MediaFire, GitHub blob, MEGA (`mega-get`/`megadl`), HLS (`.m3u8`), DASH (`.mpd`), and **40 registered video/audio/social domains** backed by `yt-dlp` (**1,756 live extractors** verified on this machine).
  - **18 Media Formats (`src/models.rs`):** `Best`, MP4 `12K (6480p)` → `144p`, `MKV`, `WebM`, `MP3`, `M4A`, `FLAC`, `WAV`, `OPUS` with exact per-format sizes via `yt-dlp -J --no-playlist`.
  - **Browser Extension (`browser-extension/` v1.2.0):** Manifest V3 (`onDeterminingFilename` + Firefox `onCreated` fallback), pause-before-handoff, `state === "in_progress"` + `< 60s` history guard, live toolbar badge, `Send Tab`, context menus, min-size filter, recent downloads list, and auto-update check via `GET /health` (`ext_version`).
  - **Mobile PWA (`src/mobile_ui.rs`) + LAN Server (`src/server.rs`):** Binds `0.0.0.0:45678`, fragmented TCP reader (`read_http_request`), `Access-Control-Allow-Private-Network: true`, optional LAN PIN (`X-RustIDM-Pin`, loopback bypassed), `Confirm Before Download` modal queue, and 20-language RTL Web UI.
  - **20 World Languages (`src/i18n.rs`):** `EN, AR, FR, ES, DE, PT, TR, RU, ZH, HI, BN, UR, FA, ID, JA, KO, IT, NL, PL, VI`.
  - **Auto Self-Updater (`src/updater.rs`):** Checks GitHub Releases API, downloads platform `.zip`, backs up current exe to `.bak`, replaces, and restarts.
  - **Desktop Features:** Single-instance guard, Deep Sleep (`--background`, `sleep(1000ms)`, `SetProcessWorkingSetSize`), Dark/OLED/Light themes, Desktop Toast Notifications (`src/notify.rs`), Auto-Sort Folders (`src/categories.rs`), SHA-256 & Windows Defender Scan (`src/verify.rs`), Batch download modal, Refresh Expired Link modal, Auto Subtitles (`.srt`), collapsible live speed graph.
  - **Cross-Platform CI & Installers:** Windows x64/ARM64 (`.msi` + `.zip`), macOS Apple Silicon/Intel (`.dmg` + `.zip`), Linux x64 (`.deb`, `.AppImage`, `.tar.gz`, `.zip`), Android APK (`android/`, Kotlin WebView + Share Sheet).
- **`v0.8.0` (`a450000`):** Keyboard shortcuts (`Ctrl+N`, `Ctrl+A`, `Delete`, `Space`), `SortBy` dropdown, `Auto-Extract .zip`, `Embed Video Thumb/Meta` (`--embed-thumbnail --embed-metadata --embed-chapters`), `Import JSON`.
- **`v0.9.0` (`1f2e991`):** `↩ Rollback Update` (`.bak` restore), HTTP/HTTPS & `yt-dlp` SOCKS5 `Proxy` UI, `yt-dlp` `cookies.txt` picker, `Night Schedule` (`is_within_schedule`).
- **`v0.10.0` (`5467503`):** Active `start_scheduler_loop()` background enforcement (30s tick), offline QR Code modal (`qrcode 0.14` rendered directly on `egui::Painter`).
- **`v0.11.0` (`0377896`):** `FTP/FTPS` support via `curl` (`--continue-at -` + proxy), live Server-Sent Events push sync (`GET /events`), fixed cross-platform `extract_torrent_display_name` (`/` & `\`), fixed Android SDK CI step (uses pre-installed `$ANDROID_HOME`), made Windows MSI step `continue-on-error: true`.
- **`v0.12.0` (`2527b1a`):** Selective Torrent File Picker modal (`📂 Files` using `librqbit::ManagedTorrent::with_metadata` & `Session::update_only_files`).
- **`v0.13.0` (`0a5eef9`):** Version sync release with `25/25` unit tests (`server.rs` HTTP/PNA + `import_downloads_json` tests added in `a9c978c`).
- **`v0.14.0` (`1bd8e62`):** Compact Table View (`▤/▦`), Right-Click context menu, `UI Scale` (`90%/100%/115%/125%`), floating auto-expiring `Toast` notifications, `F1` Keyboard Shortcuts modal, `Ctrl+F` search focus, `System Status` diagnostics modal, polished Empty State.
- **`v0.15.0` (`6ae02ca`):** Collapsible sidebar (`◀ / ▶`), live summary bar, card context menu, quick quality presets, search filter inside `Select Torrent Files` modal.
- **`v0.15.1` (`be9fe71`):** Unicode font fallback fixes & Linux CJK/Indic fallback paths.
- **`v0.16.0` (`9d2761e`):** Pure-Rust Arabic/Urdu/Persian connected glyph shaping & BiDi visual reordering (`arabic_reshaper 0.4.2` + `unicode-bidi 0.3.18` via `shape_rtl_for_egui`).
- **`v0.16.1` (`3812571`):** Lazy-load heavy CJK/Indic fonts only when selected — **dropped GUI Idle RAM from `221.1 MB` → `95.0 MB` (`-126.1 MB` saved!)**.
- **`v0.17.0` (`e035fc0`):** Clean Figma v2 sidebar + dedicated `⚙ Settings & Preferences` modal.
- **`v0.17.1` (`ec91852`):** Cached `System Status` checks (`status_cache`) + `CREATE_NO_WINDOW` (`0x0800_0000`) to eliminate flashing CMD windows on Windows.
- **`v0.18.0` (`4bb299f`):** Figma v2 4 wide KPI summary cards (`TOTAL SPEED`, `ACTIVE`, `COMPLETED`, `FAILED`), slim `6px` progress bars only on incomplete downloads, inline card action buttons (`↗ Open`, `Folder`, `⏸/▶`, `🗑`).
- **`v0.18.1` (`d5b300b`):** Removed missing-glyph tofu boxes (`📱`, `🩺`, `📁`, `⏻`) and shortened toolbar text.
- **`v0.19.0` (`99160f7`):** Real sliding `36×20px` pill `Toggle Switch` rows with descriptions inside `Settings` modal (`toggle_row`).
- **`v0.19.1` (`1dd761e`):** Smart `find_tool_path()` auto-discovery for WinGet-installed `yt-dlp`, `ffmpeg`, `deno`, and `curl` + automatic `--ffmpeg-location` & `--js-runtimes deno:<path>`.
- **`v0.19.2` (`29bb803`):** Moved `● ON · 45678` pill into `right_to_left` toolbar layout (`96px`) to eliminate overlap permanently.
- **`v0.20.0` (`f60ceac`):** Upgraded `Add New Download` modal with smart link-type badge, `Paste` button, 2-row quality presets, right-aligned `Start Download`, and `ftp://`/`ftps://` URL validation fix.
- **`v0.20.1` (`c4dd2dc`):** Turbo YouTube `yt-dlp` acceleration (`--concurrent-fragments 16 --http-chunk-size 10M --buffer-size 16K --retries 10 --fragment-retries 10`).
- **`v0.21.0` (`01ffb33`):** Uncluttered Figma v2 top toolbar (contextual bulk `Delete (N)` only when multiple items selected).
- **Latest Patch (committed with this file):**
  - Clean Figma v2 download cards (removed circle checkbox clutter, stacked Title + Subtitle directly next to `[EXE/ISO/TORR]` badge).
  - Upgraded `Add New Download` modal with 5 two-line quality cards (`4K MP4`, `1080p`, `720p`, `MP3`, `FLAC`) displaying live fetched exact sizes, primary `Download Now` button.
  - Added 5 new translation keys (`kpi_speed`, `settings`, `system_status`, `open_file`, `paste`) across **all 20 languages** (**580 verified translations = 20 × 29**) and wired right-click context menus + modal `Cancel`/`Close` buttons to `tr(lang, ...)`.
  - Fixed YouTube **`[Errno 2]`** filename crash on non-ASCII/emoji titles with `--windows-filenames --trim-filenames 120` and output template `%(title).80s [%(id)s].%(ext)s`.

---

## 2. Build & Environment Quirks

- **Windows GNU Linker Quirk:** Default `PATH` puts WinLibs MinGW (`C:\Program Files\...`) ahead of `C:\mingw64\bin`, causing `ld.exe: cannot find C:/Program`. **Always prepend `C:\mingw64\bin` to `PATH` before running `cargo`:**
  ```powershell
  $env:PATH = "C:\mingw64\bin;$env:PATH"
  ```
- **Local Release Binaries (`target/release/`):**
  - `rust-idm.exe` (`10.1 MB`) — Desktop GUI
  - `rust-idm-cli.exe` (`6.66 MB`) — Terminal CLI
  - `rust-idm-mcp.exe` (`6.7 MB`) — MCP Server (JSON-RPC 2.0 over stdio, 6 tools)
- **Local External Tools (auto-discovered via `resolvers::find_tool_path`):**
  - `yt-dlp.exe` (`2026.12.12`) — WinGet Packages
  - `ffmpeg.exe` (`N-129398`) — WinGet Packages
  - `deno.exe` (`2.9.10`) — WinGet Packages
  - `curl.exe` (`8.23.0`) — Built into Windows
  - `mega-get` / `megadl` — **Not installed** (required only for `mega.nz` links).

---

## 3. Verified Benchmarks (`release` on Windows x64)

| Metric | `v0.3.2` | `v0.16.0` (eager CJK fonts) | `v0.16.1+` (lazy CJK fonts) |
| :--- | :---: | :---: | :---: |
| **Binary Size (`rust-idm.exe`)** | `9.8 MB` | `10.1 MB` | **`10.1 MB`** |
| **Threads (idle / running)** | `17` | `17` | **`9–17`** |
| **Deep Sleep RAM (`--background`)** | `18.8–21.8 MB` | `18.8 MB` | **`18.8 MB`** |
| **Deep Sleep CPU (1 core)** | `0.62%–0.94%` | `1.04%` | **`~1.0%`** |
| **GUI Idle RAM (Working Set)** | `90.7 MB` | `221.1 MB` ⚠️ | **`95.0 MB` (`-126 MB`!)** |
| **GUI Idle Private Memory** | `90.5 MB` | `220.0 MB` ⚠️ | **`93.9 MB`** |
| **GUI Idle CPU (1 core)** | `0%` | `0%` | **`0%–0.52%`** |

---

## 4. Verified Real-World Download & Live Endpoint Tests

- **Rust Unit Tests:** **`26 / 26` passed** (`0 failed`).
- **Rust Integration Test (`tests/integration_tests.rs`):** **`1 / 1` passed** (`test_multi_segment_http_download_end_to_end`).
- **Browser Extension JS (`node --check`):** `background.js` OK, `popup.js` OK.
- **HTTP 1 MB Multi-Segment (`rust-idm-cli.exe`, 8 threads):** `1,048,576 bytes` in `4.38 s` (`SHA256=BF79BE0C21A10056...`).
- **GitHub Blob Resolver (`rust-idm-cli.exe`, 4 threads):** `github_LICENSE.txt` (`1,081 bytes`).
- **YouTube Live Download + FFmpeg Merge (`Me at the zoo`, `jNQXAC9IVRw`):** `475,990 bytes` (`464.8 KB`) `.mp4` in `10.61–11.28 s` — peak **`12.15 MiB/s`** (video) and **`23.51 MiB/s`** (audio).
- **FTP (`curl.exe`):** `ftp://test.rebex.net/readme.txt` (`379 bytes`).
- **Auto-Extract `.zip`:** `sample.zip` → `sample_extracted/github_LICENSE.txt`.
- **MCP Server (`rust-idm-mcp.exe`):** Verified JSON-RPC 2.0 `tools/list` (6 tools).
- **Live LAN Server (`127.0.0.1:45678`):** `/health`, `/list`, `/`, `/manifest.json`, `/sw.js`, `/icon.svg` all HTTP 200; `/events` SSE returns `text/event-stream; charset=utf-8`.
- **Cross-Platform CI (`v0.19.2` & `v0.20.0`):** **6 / 6 platforms green** (Windows x64/ARM64, macOS Apple Silicon/Intel, Linux x64, Android APK) — **13 release assets published**.

---

## 5. Browser Extension Store Submissions (All 3 Submitted)

- **Microsoft Edge Add-ons:** `In review` (`v1.1.2`), Store ID `0RDCK99CXKCG`, CRX ID `gfeeojlehkiajmhaipjdbndhlkfknafe` (wired into `installer/Package.wxs`).
- **Firefox Add-ons (AMO):** `Awaiting Review` (`v1.1.3`), ID `rustidm-pro@houssem2055.github.io`, slug `rustidm-pro`.
- **Opera Add-ons:** `Awaiting moderation` (`v1.1.2`), Package ID `311567`, ID `hiboddjmocppanomajpbacgidgfcjlfp`.
- **Repo ZIPs (`v1.2.0`):** `browser-extension-rustidm-pro-v1.2.0.zip` & `browser-extension-rustidm-pro-firefox-v1.2.0.zip`.

---

## 6. Known Open Items & Architecture Options

1. **Pixel-perfect Figma (`100/100`) & native CSS RTL:** `egui` reaches `~85–90%` visual match with low RAM (`~95 MB`). Moving to `Slint` (pure Rust, `~40–70 MB` RAM) or `Tauri` (HTML/CSS/SVG + WebView2, `100%` Figma & native RTL, `~150–250 MB` RAM) are the two upgrade paths discussed.
2. **Remaining untranslated labels:** Core 29 keys cover all 20 languages (580 translations); some secondary labels inside `Settings` descriptions, `System Status`, and `Confirm Download` remain English-only.
3. **Optional architectural backlog:** Migration from `downloads_state.json` to `SQLite`, standalone `rust-idm-daemon` process split, and installing `mega-get`/`megadl` for `mega.nz` support.
