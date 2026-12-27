use std::path::Path;

/// Computes the SHA-256 hex digest of a file using built-in OS tools (zero extra deps).
pub fn compute_sha256(path: &Path) -> Result<String, String> {
    if !path.exists() {
        return Err("File not found on disk".to_string());
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let cmd = format!(
            "(Get-FileHash -Algorithm SHA256 -LiteralPath '{}').Hash",
            path.to_string_lossy().replace('\'', "''")
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Hash error: {e}"))?;
        if !out.status.success() {
            return Err("Failed to compute SHA-256".to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_ascii_lowercase())
    }

    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("shasum")
            .args(["-a", "256"])
            .arg(path)
            .output()
            .map_err(|e| format!("shasum error: {e}"))?;
        if !out.status.success() {
            return Err("Failed to compute SHA-256".to_string());
        }
        let s = String::from_utf8_lossy(&out.stdout);
        Ok(s.split_whitespace().next().unwrap_or("").to_ascii_lowercase())
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let out = std::process::Command::new("sha256sum")
            .arg(path)
            .output()
            .map_err(|e| format!("sha256sum error: {e}"))?;
        if !out.status.success() {
            return Err("Failed to compute SHA-256".to_string());
        }
        let s = String::from_utf8_lossy(&out.stdout);
        Ok(s.split_whitespace().next().unwrap_or("").to_ascii_lowercase())
    }
}

/// Triggers a Windows Defender quick scan on a single downloaded file.
pub fn scan_with_defender(path: &Path) -> Result<String, String> {
    if !path.exists() {
        return Err("File not found on disk".to_string());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mp = r"C:\Program Files\Windows Defender\MpCmdRun.exe";
        if !Path::new(mp).exists() {
            return Err("Windows Defender CLI not found".to_string());
        }
        let out = std::process::Command::new(mp)
            .args(["-Scan", "-ScanType", "3", "-File"])
            .arg(path)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Defender scan error: {e}"))?;
        if out.status.success() {
            Ok("✓ Clean (No threats found)".to_string())
        } else {
            Err("⚠ Threat detected or scan interrupted".to_string())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Windows Defender scan is Windows-only".to_string())
    }
}

/// Compares a computed SHA-256 hex digest with a user-supplied expected hash (case-insensitive).
pub fn hashes_match(actual: &str, expected: &str) -> bool {
    let a = actual.trim().to_ascii_lowercase();
    let e = expected.trim().to_ascii_lowercase();
    !a.is_empty() && !e.is_empty() && a == e
}

#[cfg(test)]
mod tests {
    use super::hashes_match;

    #[test]
    fn test_hashes_match() {
        assert!(hashes_match("AbCd1234", "  abcd1234  "));
        assert!(!hashes_match("abcd1234", "abcd1235"));
        assert!(!hashes_match("", ""));
    }
}
