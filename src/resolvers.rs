use crate::models::MediaFormat;
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

/// Video, audio, and social platforms supported via `yt-dlp`.
/// Matched by exact domain OR any subdomain (e.g. `clips.twitch.tv`, `artist.bandcamp.com`).
const VIDEO_HOSTS: &[&str] = &[
    // Video & Streaming
    "youtube.com",
    "youtu.be",
    "tiktok.com",
    "instagram.com",
    "x.com",
    "twitter.com",
    "vimeo.com",
    "facebook.com",
    "fb.watch",
    "dailymotion.com",
    "dai.ly",
    "twitch.tv",
    "kick.com",
    "rumble.com",
    "odysee.com",
    "bitchute.com",
    "bilibili.com",
    "b23.tv",
    "vk.com",
    "vkvideo.ru",
    "ok.ru",
    "streamable.com",
    "loom.com",
    "ted.com",
    "coub.com",
    "wistia.com",
    "d.tube",
    // Social
    "reddit.com",
    "v.redd.it",
    "pinterest.com",
    "pin.it",
    "threads.net",
    "snapchat.com",
    "linkedin.com",
    "tumblr.com",
    // Audio & Music
    "soundcloud.com",
    "bandcamp.com",
    "mixcloud.com",
    "audiomack.com",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedSource {
    /// A direct HTTP/HTTPS URL ready for the multi-segment engine.
    DirectHttp(String),
    /// A video/social page URL to download using `yt-dlp` (if installed).
    VideoYtDlp(String),
    /// A MEGA public file/folder link (`mega.nz` / `mega.co.nz`).
    MegaLink(String),
}

pub fn is_mega_url(s: &str) -> bool {
    let lower = s.trim().to_lowercase();
    lower.contains("mega.nz/") || lower.contains("mega.co.nz/")
}

pub fn is_stream_manifest(s: &str) -> bool {
    let lower = s.trim().to_lowercase();
    let without_query = lower.split('?').next().unwrap_or(&lower);
    without_query.ends_with(".m3u8") || without_query.ends_with(".mpd")
}

pub fn is_video_url(s: &str) -> bool {
    if is_stream_manifest(s) {
        return true;
    }
    let Ok(parsed) = Url::parse(s.trim()) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_lowercase()) else {
        return false;
    };
    VIDEO_HOSTS
        .iter()
        .any(|v| host == *v || host.ends_with(&format!(".{v}")))
}

/// Synchronously classifies and rewrites share URLs that don't require network requests.
pub fn classify_and_rewrite(raw_url: &str) -> ResolvedSource {
    let trimmed = raw_url.trim();

    if is_mega_url(trimmed) {
        return ResolvedSource::MegaLink(trimmed.to_string());
    }

    if is_video_url(trimmed) {
        return ResolvedSource::VideoYtDlp(trimmed.to_string());
    }

    if let Some(gdrive) = rewrite_google_drive(trimmed) {
        return ResolvedSource::DirectHttp(gdrive);
    }
    if let Some(dropbox) = rewrite_dropbox(trimmed) {
        return ResolvedSource::DirectHttp(dropbox);
    }
    if let Some(onedrive) = rewrite_onedrive(trimmed) {
        return ResolvedSource::DirectHttp(onedrive);
    }
    if let Some(gh) = rewrite_github_blob(trimmed) {
        return ResolvedSource::DirectHttp(gh);
    }

    ResolvedSource::DirectHttp(trimmed.to_string())
}

/// Full async resolver (also scrapes MediaFire download pages for the direct link).
pub async fn resolve_url_async(client: &Client, raw_url: &str) -> Result<ResolvedSource> {
    let initial = classify_and_rewrite(raw_url);
    match initial {
        ResolvedSource::DirectHttp(url) if is_mediafire_page(&url) => {
            let direct = resolve_mediafire(client, &url).await?;
            Ok(ResolvedSource::DirectHttp(direct))
        }
        other => Ok(other),
    }
}

fn rewrite_google_drive(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_lowercase();
    if host != "drive.google.com" {
        return None;
    }

    // Format 1: https://drive.google.com/file/d/<ID>/view...
    let segments: Vec<&str> = parsed.path_segments()?.collect();
    if segments.len() >= 3 && segments[0] == "file" && segments[1] == "d" {
        let id = segments[2];
        if !id.is_empty() {
            return Some(format!(
                "https://drive.usercontent.google.com/download?id={id}&export=download&confirm=t"
            ));
        }
    }

    // Format 2: https://drive.google.com/open?id=<ID> or /uc?id=<ID>
    for (k, v) in parsed.query_pairs() {
        if k == "id" && !v.is_empty() {
            return Some(format!(
                "https://drive.usercontent.google.com/download?id={v}&export=download&confirm=t"
            ));
        }
    }
    None
}

fn rewrite_dropbox(raw: &str) -> Option<String> {
    let mut parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_lowercase();
    if host != "www.dropbox.com" && host != "dropbox.com" {
        return None;
    }

    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| k != "dl")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    parsed.query_pairs_mut().clear().extend_pairs(pairs).append_pair("dl", "1");
    Some(parsed.to_string())
}

fn rewrite_onedrive(raw: &str) -> Option<String> {
    let mut parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_lowercase();
    if host != "1drv.ms" && host != "onedrive.live.com" {
        return None;
    }

    let has_dl = parsed.query_pairs().any(|(k, _)| k == "download");
    if !has_dl {
        parsed.query_pairs_mut().append_pair("download", "1");
    }
    Some(parsed.to_string())
}

fn rewrite_github_blob(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_lowercase();
    if host != "github.com" {
        return None;
    }

    let segs: Vec<&str> = parsed.path_segments()?.collect();
    // github.com/{owner}/{repo}/blob/{branch}/{path...}
    if segs.len() >= 5 && segs[2] == "blob" {
        let owner = segs[0];
        let repo = segs[1];
        let rest = segs[3..].join("/");
        return Some(format!(
            "https://raw.githubusercontent.com/{owner}/{repo}/{rest}"
        ));
    }
    None
}

fn is_mediafire_page(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let host = parsed.host_str().unwrap_or("").to_lowercase();
    (host == "www.mediafire.com" || host == "mediafire.com")
        && parsed.path().starts_with("/file/")
}

async fn resolve_mediafire(client: &Client, page_url: &str) -> Result<String> {
    let html = client
        .get(page_url)
        .send()
        .await?
        .text()
        .await?;

    // Look for direct download URL href="https://downloadXXXX.mediafire.com/..."
    let needle = "https://download";
    let mut search_from = 0;
    while let Some(pos) = html[search_from..].find(needle) {
        let start = search_from + pos;
        let tail = &html[start..];
        let end = tail
            .find(['"', '\'', ' ', '<', '>'])
            .unwrap_or(tail.len());
        let candidate = &tail[..end];
        if candidate.contains(".mediafire.com/") {
            return Ok(candidate.to_string());
        }
        search_from = start + needle.len();
    }

    Err(anyhow!("Could not extract direct download link from MediaFire page"))
}

/// Locates an external CLI tool (`yt-dlp`, `ffmpeg`, `deno`, `curl`) even when it is
/// installed via WinGet/Scoop and not yet in the inherited `PATH`.
pub fn find_tool_path(name: &str) -> std::path::PathBuf {
    let exe_name = if cfg!(windows) && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    // 1. Check alongside the current RustIDM binary
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let p = dir.join(&exe_name);
            if p.exists() {
                return p;
            }
        }
    }

    // 2. Check PATH explicitly
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let p = dir.join(&exe_name);
            if p.exists() {
                return p;
            }
        }
    }

    // 3. On Windows, search WinGet Links & Packages directories
    #[cfg(windows)]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            let winget = std::path::PathBuf::from(local_app_data).join("Microsoft").join("WinGet");
            let link = winget.join("Links").join(&exe_name);
            if link.exists() {
                return link;
            }
            let pkgs = winget.join("Packages");
            if let Ok(entries) = std::fs::read_dir(&pkgs) {
                let target_lower = exe_name.to_ascii_lowercase();
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Some(found) = find_file_recursive(&path, &target_lower, 4) {
                        return found;
                    }
                }
            }
        }
    }

    std::path::PathBuf::from(&exe_name)
}

#[cfg(windows)]
fn find_file_recursive(
    dir: &std::path::Path,
    target_lower: &str,
    depth: usize,
) -> Option<std::path::PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case(target_lower))
                .unwrap_or(false)
            {
                return Some(p);
            }
        } else if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, target_lower, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

/// Runs `yt-dlp -J --no-playlist <url>` and computes estimated file sizes (in bytes)
/// for each `MediaFormat` option based on the site's reported `filesize` / `filesize_approx`.
pub fn fetch_video_format_sizes(url: &str) -> Result<HashMap<MediaFormat, u64>> {
    let ytdlp = find_tool_path("yt-dlp");
    let mut cmd = std::process::Command::new(&ytdlp);
    cmd.args(["-J", "--no-playlist", "--no-warnings"]);
    let deno = find_tool_path("deno");
    if deno.exists() {
        cmd.args(["--js-runtimes", &format!("deno:{}", deno.to_string_lossy())]);
    }
    cmd.arg(url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let out = cmd
        .output()
        .map_err(|e| anyhow!("yt-dlp not found or failed: {e}"))?;
    if !out.status.success() {
        return Err(anyhow!(
            "yt-dlp failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }

    let json: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| anyhow!("Invalid yt-dlp JSON: {e}"))?;

    Ok(compute_format_sizes_from_json(&json))
}

pub fn compute_format_sizes_from_json(json: &Value) -> HashMap<MediaFormat, u64> {
    let mut sizes = HashMap::new();
    let Some(formats) = json.get("formats").and_then(|v| v.as_array()) else {
        return sizes;
    };

    let format_size = |f: &Value| -> Option<u64> {
        f.get("filesize")
            .or_else(|| f.get("filesize_approx"))
            .and_then(|v| v.as_u64())
            .filter(|&s| s > 0)
    };

    let best_audio_bytes: u64 = formats
        .iter()
        .filter(|f| {
            let vcodec = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
            let acodec = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("none");
            vcodec == "none" && acodec != "none"
        })
        .filter_map(format_size)
        .max()
        .unwrap_or(0);

    let best_video_overall = formats
        .iter()
        .filter(|f| f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none") != "none")
        .filter_map(format_size)
        .max()
        .unwrap_or(0);

    if best_video_overall > 0 {
        let total = best_video_overall + best_audio_bytes;
        sizes.insert(MediaFormat::Best, total);
        sizes.insert(MediaFormat::MkvBest, total);
        sizes.insert(MediaFormat::WebmBest, total);
    }

    let height_map = [
        (MediaFormat::Mp4_12k, 6480u64),
        (MediaFormat::Mp4_8k, 4320),
        (MediaFormat::Mp4_4k, 2160),
        (MediaFormat::Mp4_2k, 1440),
        (MediaFormat::Mp4_1080p, 1080),
        (MediaFormat::Mp4_720p, 720),
        (MediaFormat::Mp4_480p, 480),
        (MediaFormat::Mp4_360p, 360),
        (MediaFormat::Mp4_240p, 240),
        (MediaFormat::Mp4_144p, 144),
    ];

    for (fmt, max_h) in height_map {
        // Pick the largest stream whose height <= max_h
        let best_vid = formats
            .iter()
            .filter(|f| {
                let h = f.get("height").and_then(|v| v.as_u64()).unwrap_or(0);
                let vcodec = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
                vcodec != "none" && h > 0 && h <= max_h
            })
            .filter_map(|f| {
                let acodec = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("none");
                let sz = format_size(f)?;
                let h = f.get("height").and_then(|v| v.as_u64()).unwrap_or(0);
                let total = if acodec == "none" {
                    sz + best_audio_bytes
                } else {
                    sz
                };
                Some((h, total))
            })
            .max_by_key(|(h, sz)| (*h, *sz));

        if let Some((_, total)) = best_vid {
            sizes.insert(fmt, total);
        }
    }

    if best_audio_bytes > 0 {
        sizes.insert(MediaFormat::Mp3Audio, best_audio_bytes);
        sizes.insert(MediaFormat::M4aAudio, best_audio_bytes);
        sizes.insert(MediaFormat::OpusAudio, best_audio_bytes);
    }

    sizes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_google_drive_rewrite() {
        let url = "https://drive.google.com/file/d/1AbCdEfGhIjKlMnOpQr/view?usp=sharing";
        assert_eq!(
            classify_and_rewrite(url),
            ResolvedSource::DirectHttp(
                "https://drive.usercontent.google.com/download?id=1AbCdEfGhIjKlMnOpQr&export=download&confirm=t".to_string()
            )
        );
    }

    #[test]
    fn test_dropbox_rewrite() {
        let url = "https://www.dropbox.com/s/abc123/archive.zip?dl=0";
        assert_eq!(
            classify_and_rewrite(url),
            ResolvedSource::DirectHttp(
                "https://www.dropbox.com/s/abc123/archive.zip?dl=1".to_string()
            )
        );
    }

    #[test]
    fn test_github_blob_rewrite() {
        let url = "https://github.com/houssem2055/rust-idm/blob/main/README.md";
        assert_eq!(
            classify_and_rewrite(url),
            ResolvedSource::DirectHttp(
                "https://raw.githubusercontent.com/houssem2055/rust-idm/main/README.md".to_string()
            )
        );
    }

    #[test]
    fn test_mega_and_video_detection() {
        assert!(is_mega_url("https://mega.nz/file/AbCd1234#SecretKey"));
        assert!(is_video_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_video_url("https://music.youtube.com/watch?v=abc"));
        assert!(is_video_url("https://youtu.be/dQw4w9WgXcQ"));
        assert!(is_video_url("https://www.tiktok.com/@user/video/123456"));
        assert!(is_video_url("https://clips.twitch.tv/SomeClip"));
        assert!(is_video_url("https://soundcloud.com/artist/track"));
        assert!(is_video_url("https://artist.bandcamp.com/track/song"));
        assert!(is_video_url("https://old.reddit.com/r/rust/comments/abc/title/"));
        assert!(is_video_url("https://rumble.com/v12345-title.html"));
        assert!(is_video_url("https://www.bilibili.com/video/BV1xx411c7mD"));
        assert!(!is_video_url("https://example.com/movie.mp4"));
        assert!(!is_video_url("https://notyoutube.com/watch?v=123"));
        assert!(is_video_url("https://cdn.example.com/live/master.m3u8?token=xyz"));
        assert!(is_video_url("https://cdn.example.com/video/manifest.mpd"));
    }

    #[test]
    fn test_compute_format_sizes_from_json() {
        let sample = serde_json::json!({
            "formats": [
                { "height": 360, "vcodec": "avc1", "acodec": "mp4a", "filesize": 10_000_000 },
                { "height": 720, "vcodec": "avc1", "acodec": "none", "filesize": 40_000_000 },
                { "height": 1080, "vcodec": "avc1", "acodec": "none", "filesize": 90_000_000 },
                { "vcodec": "none", "acodec": "opus", "filesize": 5_000_000 }
            ]
        });
        let map = compute_format_sizes_from_json(&sample);
        assert_eq!(map.get(&MediaFormat::Mp4_1080p), Some(&95_000_000));
        assert_eq!(map.get(&MediaFormat::Mp4_720p), Some(&45_000_000));
        assert_eq!(map.get(&MediaFormat::Mp4_360p), Some(&10_000_000));
        assert_eq!(map.get(&MediaFormat::Mp3Audio), Some(&5_000_000));
        // Transcoded lossless formats must NOT show fabricated size guesses
        assert_eq!(map.get(&MediaFormat::FlacAudio), None);
        assert_eq!(map.get(&MediaFormat::WavAudio), None);
    }
}
