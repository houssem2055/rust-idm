use serde::Deserialize;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CURRENT_EXT_VERSION: &str = "1.2.0";
const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/houssem2055/rust-idm/releases/latest";
const LATEST_EXT_MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/houssem2055/rust-idm/main/browser-extension/manifest.json";

#[derive(Debug, Deserialize)]
struct RemoteExtManifest {
    version: String,
}

/// Checks if a newer browser extension version is published on GitHub.
pub async fn check_for_extension_update() -> Option<String> {
    let client = reqwest::Client::builder()
        .user_agent("RustIDM-Updater/1.0")
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .ok()?;
    let resp = client.get(LATEST_EXT_MANIFEST_URL).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let m: RemoteExtManifest = resp.json().await.ok()?;
    if is_newer_version(CURRENT_EXT_VERSION, &m.version) {
        Some(m.version)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub html_url: String,
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

/// Returns the expected release asset filename for the current OS & CPU architecture.
pub fn platform_asset_name() -> Option<&'static str> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("rust-idm-windows-x64.zip")
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        Some("rust-idm-windows-arm64.zip")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("rust-idm-macos-apple-silicon.zip")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("rust-idm-macos-intel.zip")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("rust-idm-linux-x64.zip")
    } else {
        None
    }
}

/// Checks whether `latest` (e.g. `"v0.2.0"`) is strictly newer than `current` (e.g. `"0.1.0"`).
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches(['v', 'V'])
            .split(['-', '+'])
            .next()
            .unwrap_or("")
            .split('.')
            .filter_map(|p| p.parse::<u64>().ok())
            .collect()
    };

    let c = parse(current);
    let l = parse(latest);
    if l.is_empty() {
        return false;
    }

    for i in 0..3 {
        let cv = c.get(i).copied().unwrap_or(0);
        let lv = l.get(i).copied().unwrap_or(0);
        if lv > cv {
            return true;
        }
        if lv < cv {
            return false;
        }
    }
    false
}

/// Fetches the latest GitHub release metadata and returns `Some(UpdateInfo)` if newer.
pub async fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::Client::builder()
        .user_agent("RustIDM-Updater/1.0")
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Client error: {e}"))?;

    let resp = client
        .get(LATEST_RELEASE_API)
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API HTTP {}", resp.status()));
    }

    let rel: GhRelease = resp
        .json()
        .await
        .map_err(|e| format!("Invalid response: {e}"))?;

    if !is_newer_version(CURRENT_VERSION, &rel.tag_name) {
        return Ok(None);
    }

    let target_name = platform_asset_name();
    let matched_asset = target_name
        .and_then(|name| rel.assets.iter().find(|a| a.name == name));

    Ok(Some(UpdateInfo {
        version: rel.tag_name.trim_start_matches(['v', 'V']).to_string(),
        html_url: rel.html_url,
        asset_url: matched_asset.map(|a| a.browser_download_url.clone()),
        asset_name: matched_asset.map(|a| a.name.clone()),
    }))
}

/// Downloads the platform `.zip` release archive, extracts it to a temp folder,
/// launches a detached helper script that replaces the running executable(s),
/// restarts RustIDM Pro, and exits the current process cleanly.
pub async fn download_and_install_update(asset_url: &str) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent("RustIDM-Updater/1.0")
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| format!("Client error: {e}"))?;

    let resp = client
        .get(asset_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download HTTP {}", resp.status()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Read error: {e}"))?;

    let stage_dir = std::env::temp_dir().join("rustidm_auto_update");
    let _ = std::fs::remove_dir_all(&stage_dir);
    std::fs::create_dir_all(&stage_dir).map_err(|e| format!("Temp dir error: {e}"))?;

    let zip_path = stage_dir.join("update.zip");
    let extract_dir = stage_dir.join("extracted");
    std::fs::create_dir_all(&extract_dir).map_err(|e| format!("Extract dir error: {e}"))?;
    std::fs::write(&zip_path, &bytes).map_err(|e| format!("Write zip error: {e}"))?;

    extract_zip(&zip_path, &extract_dir)?;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Cannot locate current exe: {e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "Cannot locate install folder".to_string())?
        .to_path_buf();

    launch_replace_and_restart(&extract_dir, &install_dir, &current_exe, &stage_dir)?;
    Ok(())
}

#[cfg(windows)]
fn extract_zip(zip_path: &std::path::Path, extract_dir: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let cmd = format!(
        "Expand-Archive -Force -Path '{}' -DestinationPath '{}'",
        zip_path.to_string_lossy().replace('\'', "''"),
        extract_dir.to_string_lossy().replace('\'', "''")
    );
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &cmd,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Expand-Archive failed: {e}"))?;

    if !out.status.success() {
        return Err(format!(
            "Extract failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
fn extract_zip(zip_path: &std::path::Path, extract_dir: &std::path::Path) -> Result<(), String> {
    let out = std::process::Command::new("unzip")
        .args([
            "-o",
            &zip_path.to_string_lossy(),
            "-d",
            &extract_dir.to_string_lossy(),
        ])
        .output()
        .map_err(|e| format!("unzip failed: {e}"))?;

    if !out.status.success() {
        return Err(format!(
            "Extract failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn launch_replace_and_restart(
    extract_dir: &std::path::Path,
    install_dir: &std::path::Path,
    current_exe: &std::path::Path,
    stage_dir: &std::path::Path,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let script_path = stage_dir.join("apply_update.bat");
    let script = format!(
        "@echo off\r\n\
         timeout /t 2 /nobreak >nul\r\n\
         copy /Y \"{}\" \"{}.bak\" >nul\r\n\
         xcopy /Y /E /I \"{}\\*\" \"{}\" >nul\r\n\
         start \"\" \"{}\"\r\n\
         rmdir /S /Q \"{}\"\r\n",
        current_exe.to_string_lossy(),
        current_exe.to_string_lossy(),
        extract_dir.to_string_lossy(),
        install_dir.to_string_lossy(),
        current_exe.to_string_lossy(),
        stage_dir.to_string_lossy()
    );
    std::fs::write(&script_path, script).map_err(|e| format!("Script write error: {e}"))?;

    std::process::Command::new("cmd")
        .args(["/C", "start", "", "/min", &script_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to launch updater script: {e}"))?;

    std::process::exit(0);
}

#[cfg(not(windows))]
fn launch_replace_and_restart(
    extract_dir: &std::path::Path,
    install_dir: &std::path::Path,
    current_exe: &std::path::Path,
    stage_dir: &std::path::Path,
) -> Result<(), String> {
    let script_path = stage_dir.join("apply_update.sh");
    let script = format!(
        "#!/bin/sh\n\
         sleep 2\n\
         cp -rf \"{}\"/* \"{}/\"\n\
         chmod +x \"{}\"\n\
         \"{}\" &\n\
         rm -rf \"{}\"\n",
        extract_dir.to_string_lossy(),
        install_dir.to_string_lossy(),
        current_exe.to_string_lossy(),
        current_exe.to_string_lossy(),
        stage_dir.to_string_lossy()
    );
    std::fs::write(&script_path, script).map_err(|e| format!("Script write error: {e}"))?;
    let _ = std::process::Command::new("chmod")
        .args(["+x", &script_path.to_string_lossy()])
        .status();

    std::process::Command::new("sh")
        .arg(&script_path)
        .spawn()
        .map_err(|e| format!("Failed to launch updater script: {e}"))?;

    std::process::exit(0);
}

/// Path of the previous executable backup created by the self-updater.
pub fn backup_exe_path() -> Option<std::path::PathBuf> {
    let cur = std::env::current_exe().ok()?;
    let mut bak = cur.as_os_str().to_os_string();
    bak.push(".bak");
    Some(std::path::PathBuf::from(bak))
}

/// Returns true if a `.bak` executable backup exists and can be restored.
pub fn has_backup_exe() -> bool {
    backup_exe_path().map(|p| p.exists()).unwrap_or(false)
}

/// Restores `<current_exe>.bak` over the current binary and restarts the app.
pub fn rollback_from_backup() -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| format!("current_exe error: {e}"))?;
    let bak = backup_exe_path().ok_or_else(|| "Cannot determine backup path".to_string())?;
    if !bak.exists() {
        return Err("No backup executable (.bak) found".to_string());
    }
    let stage_dir = std::env::temp_dir().join("rust-idm-rollback");
    let _ = std::fs::create_dir_all(&stage_dir);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script_path = stage_dir.join("rollback.bat");
        let script = format!(
            "@echo off\r\n\
             timeout /t 2 /nobreak >nul\r\n\
             copy /Y \"{}\" \"{}\" >nul\r\n\
             start \"\" \"{}\"\r\n\
             rmdir /S /Q \"{}\"\r\n",
            bak.to_string_lossy(),
            current_exe.to_string_lossy(),
            current_exe.to_string_lossy(),
            stage_dir.to_string_lossy()
        );
        std::fs::write(&script_path, script).map_err(|e| format!("Script write error: {e}"))?;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", "/min", &script_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch rollback script: {e}"))?;
    }

    #[cfg(not(windows))]
    {
        let script_path = stage_dir.join("rollback.sh");
        let script = format!(
            "#!/bin/sh\n\
             sleep 2\n\
             cp -f \"{}\" \"{}\"\n\
             chmod +x \"{}\"\n\
             \"{}\" &\n\
             rm -rf \"{}\"\n",
            bak.to_string_lossy(),
            current_exe.to_string_lossy(),
            current_exe.to_string_lossy(),
            current_exe.to_string_lossy(),
            stage_dir.to_string_lossy()
        );
        std::fs::write(&script_path, script).map_err(|e| format!("Script write error: {e}"))?;
        let _ = std::process::Command::new("chmod")
            .args(["+x", &script_path.to_string_lossy()])
            .status();
        std::process::Command::new("sh")
            .arg(&script_path)
            .spawn()
            .map_err(|e| format!("Failed to launch rollback script: {e}"))?;
    }

    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.2.0", "0.2.1"));
        assert!(is_newer_version("0.9.9", "v1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.3.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", ""));
    }

    #[test]
    fn test_backup_exe_path_ends_with_bak() {
        let p = backup_exe_path().expect("backup path should resolve");
        assert!(p.to_string_lossy().ends_with(".bak"));
    }
}
