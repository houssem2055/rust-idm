use anyhow::{anyhow, Result};
use reqwest::Client;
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

pub fn is_video_url(s: &str) -> bool {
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
    }
}
