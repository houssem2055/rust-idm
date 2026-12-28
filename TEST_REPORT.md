# RustIDM Pro — Test & Cross-Platform Audit Report (`v0.21.0`)

**Date:** 2026-12-28  
**Repository:** `https://github.com/houssem2055/rust-idm`  
**Latest Release Tag:** `v0.21.0`

---

## 1. Local Automated Tests (`cargo test --all-targets`)

| Test Suite | Result | Details |
| :--- | :---: | :--- |
| **Library Unit Tests (`src/lib.rs`)** | **26 / 26 PASS** (`0.01s`) | Engine, BitTorrent, FTP/FTPS, Resolvers, `yt-dlp` progress parser, `Night Schedule`, `import_downloads_json`, 20 languages × 29 keys (580 translations), Arabic/Urdu/Persian BiDi/RTL shaping, SHA-256 verify, Updater, Server headers |
| **Integration Test (`tests/integration_tests.rs`)** | **1 / 1 PASS** (`0.68s`) | `test_multi_segment_http_download_end_to_end` |
| **Release Binaries** | **PASS (0 warnings)** | `rust-idm.exe` (`10.1 MB`), `rust-idm-cli.exe` (`6.66 MB`), `rust-idm-mcp.exe` (`6.7 MB`) |
| **Browser Extension JS (`node --check`)** | **PASS** | `background.js` (exit 0), `popup.js` (exit 0) |

---

## 2. Real Live End-to-End Download & Endpoint Tests

| Feature / Endpoint | Method | Output / Status | Size | Time / Peak Speed |
| :--- | :--- | :--- | :---: | :--- |
| **HTTP 1 MB (8 threads)** | `rust-idm-cli.exe` | `http_1mb.bin` (`SHA256=BF79BE0C21A10056...`) | `1,048,576 bytes` | `4.38 s` ✅ |
| **GitHub Blob Resolver (4x)** | `rust-idm-cli.exe` | `github_LICENSE.txt` | `1,081 bytes` | Instant ✅ |
| **YouTube + `deno` + `ffmpeg` merge (16x)** | `yt-dlp` (`Me at the zoo`, `jNQXAC9IVRw`) | `Me at the zoo [jNQXAC9IVRw].mp4` | `475,990 bytes` (`464.8 KB`) | `10.61–11.28 s` • peak **`23.51 MiB/s`** audio / **`12.15 MiB/s`** video ✅ |
| **FTP** | `curl.exe` (`ftp://test.rebex.net/readme.txt`) | `ftp_readme.txt` | `379 bytes` | OK ✅ |
| **Auto-Extract `.zip`** | `Expand-Archive` | `sample_extracted/github_LICENSE.txt` | `770 bytes` (`sample.zip`) | OK ✅ |
| **MCP Server (`tools/list`)** | `rust-idm-mcp.exe` (stdio JSON-RPC 2.0) | 6 tools returned | Valid JSON-RPC | OK ✅ |
| **Live Server (`127.0.0.1:45678`)** | `GET /health`, `/list`, `/`, `/manifest.json`, `/sw.js`, `/icon.svg`, `/events` | All `HTTP 200` + SSE `text/event-stream` | — | `42–161 ms` ✅ |
| **Live `yt-dlp` Extractors** | `yt-dlp --list-extractors` | **`1,756` supported sites** | — | YouTube, TikTok, Instagram, X, Vimeo, FB, Twitch, Dailymotion, Reddit, SoundCloud, Kick, Rumble, Bilibili, Pinterest, Bandcamp ✅ |

---

## 3. Cross-Platform CI / GitHub Releases Matrix

| Platform | `v0.19.2` | `v0.20.0` | `v0.21.0` | Assets |
| :--- | :---: | :---: | :---: | :--- |
| **Windows x64** | ✅ PASS | ✅ PASS | ✅ PASS | `.zip` *(+ `.msi`)* |
| **Windows ARM64** | ✅ PASS | ✅ PASS | ✅ PASS | `.zip` |
| **Linux x64** | ✅ PASS | ✅ PASS | ✅ PASS | `.AppImage`, `.deb`, `.tar.gz`, `.zip` |
| **macOS Apple Silicon (M1–M4)** | ✅ PASS | ✅ PASS | ⏳ Queued | `.dmg`, `.zip` |
| **macOS Intel** | ✅ PASS | ✅ PASS | ⏳ Queued | `.dmg`, `.zip` |
| **Android APK** | ✅ PASS | ✅ PASS | ✅ PASS | `RustIDM-Pro-Android.apk` |
| **Browser Extensions** | ✅ Uploaded | ✅ Uploaded | ✅ Uploaded | Edge/Chrome & Firefox `v1.2.0` `.zip` |

---

## 4. Major Bugs Found & Resolved

1. **Linux CI path separator failure (`v0.11.0`):** Fixed `extract_torrent_display_name` to split on both `/` and `\`.
2. **Android SDK CI failure (`v0.11.0`):** Replaced `android-actions/setup-android@v3` with pre-installed `$ANDROID_HOME` + `sdkmanager`.
3. **Flashing CMD windows on Windows (`v0.17.1`):** Cached `System Status` checks (`status_cache`) and added `CREATE_NO_WINDOW`.
4. **GUI Idle RAM spike from eager CJK fonts (`v0.16.1`):** Lazy-loaded CJK/Indic fonts → dropped RAM from **`221.1 MB` → `95.0 MB` (`-126.1 MB`)**.
5. **YouTube not found when WinGet not in `PATH` (`v0.19.1`):** Added `resolvers::find_tool_path()` + `--ffmpeg-location` & `--js-runtimes deno:<path>`.
6. **Top toolbar overlap (`v0.19.2`):** Moved `● ON · 45678` pill into `right_to_left` layout (`96px`).
7. **YouTube `[Errno 2]` invalid filename (`latest`):** Added `--windows-filenames --trim-filenames 120` and `%(title).80s [%(id)s].%(ext)s`.
8. **Missing translations on new UI labels (`latest`):** Expanded `src/i18n.rs` to **29 core keys × 20 languages (580 verified translations)** and wired context menus & modal buttons.
