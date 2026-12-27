# RustIDM Pro — Test & Cross-Platform Audit Report (`v0.12.0`)

**Date:** 2026-12-27  
**Repository:** `https://github.com/houssem2055/rust-idm`  
**Commit Tested:** `2527b1a` (`v0.12.0`)

---

## 1. Local Test Results (Windows x64 GNU)

| Test Suite | Command | Result | Errors |
| :--- | :--- | :---: | :---: |
| **Library Unit Tests (`src/lib.rs`)** | `cargo test --all-targets` | **22 / 22 PASS** (`0.00s`) | None |
| **Integration Test (`tests/integration_tests.rs`)** | `test_multi_segment_http_download_end_to_end` | **1 / 1 PASS** (`0.66s`) | None |
| **Binary Builds** (`rust-idm`, `rust-idm-cli`, `rust-idm-mcp`) | `cargo test --all-targets` | **PASS** (0 warnings) | None |
| **Browser Extension JS (`background.js`)** | `node --check browser-extension/background.js` | **OK** | None |
| **Browser Extension JS (`popup.js`)** | `node --check browser-extension/popup.js` | **OK** | None |

### Passing Unit Tests (22/22)
- `categories::tests::test_category_folder`
- `engine::tests::test_build_segments_multi`
- `engine::tests::test_build_segments_no_range`
- `engine::tests::test_extract_torrent_display_name` *(fixed for Linux `/` and `\` separators in `v0.11.0`)*
- `engine::tests::test_is_ftp_url`
- `engine::tests::test_is_torrent_source`
- `engine::tests::test_is_within_schedule`
- `engine::tests::test_media_format_ytdlp_args`
- `engine::tests::test_parse_content_disposition`
- `engine::tests::test_parse_ytdlp_progress`
- `engine::tests::test_sanitize_filename`
- `engine::tests::test_torrent_downloaded_bytes_override`
- `i18n::tests::test_all_20_languages_have_core_keys`
- `notify::tests::test_escape_xml`
- `resolvers::tests::test_compute_format_sizes_from_json`
- `resolvers::tests::test_dropbox_rewrite`
- `resolvers::tests::test_github_blob_rewrite`
- `resolvers::tests::test_google_drive_rewrite`
- `resolvers::tests::test_mega_and_video_detection`
- `updater::tests::test_backup_exe_path_ends_with_bak`
- `updater::tests::test_is_newer_version`
- `verify::tests::test_hashes_match`

---

## 2. Cross-Platform CI / GitHub Releases Audit

### A. `v0.11.0` (After CI Fixes)
| Platform / Artifact | CI Status | Published in Release? | Notes |
| :--- | :---: | :---: | :--- |
| **Android APK** (`RustIDM-Pro-Android.apk`) | **SUCCESS** | ✅ Yes | Fixed by using pre-installed `$ANDROID_HOME` instead of `android-actions/setup-android@v3`. |
| **Linux x64** (`.AppImage`, `.deb`, `.tar.gz`, `.zip`) | **IN PROGRESS / UPLOADED** | ✅ Yes (4/4 files) | Fixed `extract_torrent_display_name` cross-platform path test. |
| **Windows ARM64** (`.zip`) | **IN PROGRESS / UPLOADED** | ✅ Yes (`.zip`) | `.msi` uses `continue-on-error: true` while WiX step is investigated. |
| **Windows x64** (`.zip` / `.msi`) | **IN PROGRESS** | ⏳ Pending | Build still running on GitHub Actions. |
| **macOS Apple Silicon** (`.dmg` / `.zip`) | **QUEUED** | ⏳ Pending | Waiting for GitHub macOS runner. |
| **macOS Intel** (`.dmg` / `.zip`) | **QUEUED** | ⏳ Pending | Previously passed on `v0.7.0`. |
| **Browser Extensions** (Edge/Chrome & Firefox `.zip`) | — | ✅ Yes (`v1.2.0`) | Uploaded to release. |

### B. `v0.12.0` (Latest Tag)
| Platform / Artifact | CI Status | Published in Release? |
| :--- | :---: | :---: |
| **Android APK** (`RustIDM-Pro-Android.apk`) | **SUCCESS** | ✅ Yes |
| **Windows x64 / ARM64** | **IN PROGRESS** | ⏳ Pending |
| **Linux x64** | **IN PROGRESS** | ⏳ Pending |
| **macOS Apple Silicon / Intel** | **QUEUED** | ⏳ Pending |

---

## 3. Historical Errors Found & Fixed

| # | Platform | Version | Error / Symptom | Status | Fix Applied |
| :-: | :--- | :---: | :--- | :---: | :--- |
| 1 | **Linux x64** | `v0.7.0` | `Run unit tests` failed on `test_extract_torrent_display_name` (`r"C:\tmp\my_archive.torrent"` on POSIX). | **FIXED (`v0.11.0`)** | Split on both `/` and `\` in `extract_torrent_display_name` (`src/engine.rs`). All 4 Linux packages now uploaded on `v0.11.0`. |
| 2 | **Android APK** | `v0.7.0`–`v0.10.0` | `Set up Android SDK` step failed under `android-actions/setup-android@v3`. | **FIXED (`v0.11.0`)** | Used runner's pre-installed `$ANDROID_HOME` with `sdkmanager --licenses` (`.github/workflows/android.yml`). APK now succeeds & uploads on `v0.11.0` & `v0.12.0`. |
| 3 | **Windows x64 & ARM64** | `v0.7.0` | `Build MSI installer (Windows)` failed, blocking `.zip` creation and release upload. | **MITIGATED (`v0.11.0`)** | Bumped `Package.wxs` version and added `continue-on-error: true` on the MSI step so `.zip` releases always upload. WiX MSI root cause still needs separate inspection of runner logs. |
| 4 | **Windows Local Build** | All | Default `PATH` places WinLibs MinGW (`C:\Program Files\...`) before `C:\mingw64\bin`, causing `ld.exe: cannot find C:/Program`. | **ENV WORKAROUND** | Always prepend `C:\mingw64\bin` to `PATH` when compiling locally with GNU toolchain. |
| 5 | **GUI (`src/ui.rs`)** | `v0.9.0` | `crate::updater` not found in binary crate. | **FIXED (`v0.9.0`)** | Changed to `rust_idm::updater`. |

---

## 4. Open / Remaining Issues & Limitations

1. **Windows `.msi` WiX v5 Build Failure (Needs Log Inspection):**  
   `Build MSI installer (Windows)` failed on `v0.7.0` (both `x64` and `arm64`). Because `continue-on-error: true` was added in `v0.11.0`, `.zip` packages now upload cleanly, **but the `.msi` error itself is not yet root-caused** (likely a WiX v5 ICE validation rule or `Condition=` attribute on `ChromeExtRegistry`/`EdgeExtRegistry` in `installer/Package.wxs`).
2. **macOS Runners Queued:**  
   macOS Apple Silicon and Intel jobs were still queued on GitHub Actions at the time of this report (`v0.11.0` and `v0.12.0`). `macOS Intel` previously succeeded on `v0.7.0`.
3. **Unimplemented Architectural Items:**
   - Migration from `downloads_state.json` to `SQLite`.
   - Splitting `rust-idm-daemon` into a standalone headless service.
4. **No Automated Unit Tests Yet for:**
   - `import_downloads_json` (`src/engine.rs`)
   - `FTP/FTPS` download end-to-end (requires mock FTP server or `curl`)
   - `SSE /events` streaming endpoint (`src/server.rs`)
   - `rust-idm-cli` and `rust-idm-mcp` binaries (currently `0` unit tests; verified compile-only)
5. **External/Manual Items (User Action Only):**
   - Browser extension store reviews (Edge, Firefox AMO, Opera) are pending store moderation.
   - Chrome Web Store submission not completed (requires login / $5 fee).
   - Google Play Console identity verification / payment profile suspension / draft app deletion require manual user action.
