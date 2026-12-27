use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DownloadKind {
    #[default]
    Http,
    Torrent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum MediaFormat {
    #[default]
    Best,
    Mp4_12k,
    Mp4_8k,
    Mp4_4k,
    Mp4_2k,
    Mp4_1080p,
    Mp4_720p,
    Mp4_480p,
    Mp4_360p,
    Mp4_240p,
    Mp4_144p,
    MkvBest,
    WebmBest,
    Mp3Audio,
    M4aAudio,
    FlacAudio,
    WavAudio,
    OpusAudio,
}

impl MediaFormat {
    pub const ALL: &'static [MediaFormat] = &[
        MediaFormat::Best,
        MediaFormat::Mp4_12k,
        MediaFormat::Mp4_8k,
        MediaFormat::Mp4_4k,
        MediaFormat::Mp4_2k,
        MediaFormat::Mp4_1080p,
        MediaFormat::Mp4_720p,
        MediaFormat::Mp4_480p,
        MediaFormat::Mp4_360p,
        MediaFormat::Mp4_240p,
        MediaFormat::Mp4_144p,
        MediaFormat::MkvBest,
        MediaFormat::WebmBest,
        MediaFormat::Mp3Audio,
        MediaFormat::M4aAudio,
        MediaFormat::FlacAudio,
        MediaFormat::WavAudio,
        MediaFormat::OpusAudio,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MediaFormat::Best => "Best Quality (Auto)",
            MediaFormat::Mp4_12k => "MP4 • 12K (6480p)",
            MediaFormat::Mp4_8k => "MP4 • 8K (4320p)",
            MediaFormat::Mp4_4k => "MP4 • 4K (2160p)",
            MediaFormat::Mp4_2k => "MP4 • 2K (1440p)",
            MediaFormat::Mp4_1080p => "MP4 • 1080p (Full HD)",
            MediaFormat::Mp4_720p => "MP4 • 720p (HD)",
            MediaFormat::Mp4_480p => "MP4 • 480p (SD)",
            MediaFormat::Mp4_360p => "MP4 • 360p",
            MediaFormat::Mp4_240p => "MP4 • 240p",
            MediaFormat::Mp4_144p => "MP4 • 144p (Smallest)",
            MediaFormat::MkvBest => "MKV • Best Quality",
            MediaFormat::WebmBest => "WebM • Best Quality",
            MediaFormat::Mp3Audio => "MP3 • Audio Only",
            MediaFormat::M4aAudio => "M4A • Audio Only",
            MediaFormat::FlacAudio => "FLAC • Lossless Audio",
            MediaFormat::WavAudio => "WAV • Uncompressed Audio",
            MediaFormat::OpusAudio => "OPUS • Audio Only",
        }
    }

    pub fn ytdlp_args(self) -> &'static [&'static str] {
        match self {
            MediaFormat::Best => &[],
            MediaFormat::Mp4_12k => &[
                "-f",
                "bestvideo[height<=6480]+bestaudio/best[height<=6480]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_8k => &[
                "-f",
                "bestvideo[height<=4320]+bestaudio/best[height<=4320]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_4k => &[
                "-f",
                "bestvideo[height<=2160]+bestaudio/best[height<=2160]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_2k => &[
                "-f",
                "bestvideo[height<=1440]+bestaudio/best[height<=1440]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_1080p => &[
                "-f",
                "bestvideo[height<=1080]+bestaudio/best[height<=1080]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_720p => &[
                "-f",
                "bestvideo[height<=720]+bestaudio/best[height<=720]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_480p => &[
                "-f",
                "bestvideo[height<=480]+bestaudio/best[height<=480]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_360p => &[
                "-f",
                "bestvideo[height<=360]+bestaudio/best[height<=360]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_240p => &[
                "-f",
                "bestvideo[height<=240]+bestaudio/best[height<=240]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::Mp4_144p => &[
                "-f",
                "bestvideo[height<=144]+bestaudio/best[height<=144]",
                "--merge-output-format",
                "mp4",
            ],
            MediaFormat::MkvBest => &["--merge-output-format", "mkv"],
            MediaFormat::WebmBest => &["--merge-output-format", "webm"],
            MediaFormat::Mp3Audio => &["-x", "--audio-format", "mp3", "--audio-quality", "0"],
            MediaFormat::M4aAudio => &["-x", "--audio-format", "m4a", "--audio-quality", "0"],
            MediaFormat::FlacAudio => &["-x", "--audio-format", "flac", "--audio-quality", "0"],
            MediaFormat::WavAudio => &["-x", "--audio-format", "wav", "--audio-quality", "0"],
            MediaFormat::OpusAudio => &["-x", "--audio-format", "opus", "--audio-quality", "0"],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Paused,
    Completed,
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentState {
    pub id: usize,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
    pub done: bool,
}

impl SegmentState {
    pub fn total_len(&self) -> u64 {
        if self.end >= self.start {
            self.end - self.start + 1
        } else {
            0
        }
    }

    pub fn progress(&self) -> f32 {
        let total = self.total_len();
        if total == 0 {
            if self.done { 1.0 } else { 0.0 }
        } else {
            (self.downloaded as f32 / total as f32).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub save_dir: PathBuf,
    pub total_size: Option<u64>,
    pub supports_ranges: bool,
    pub num_threads: usize,
    pub segments: Vec<SegmentState>,
    pub status: DownloadStatus,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,

    #[serde(default)]
    pub kind: DownloadKind,
    #[serde(default)]
    pub downloaded_override: u64,
    #[serde(default)]
    pub info_hash: Option<String>,

    #[serde(skip)]
    pub speed_bps: f64,
    #[serde(skip)]
    pub upload_speed_bps: f64,
    #[serde(skip)]
    pub peers: usize,
    #[serde(skip)]
    pub eta_seconds: Option<u64>,
}

impl DownloadItem {
    pub fn downloaded_bytes(&self) -> u64 {
        match self.kind {
            DownloadKind::Http => self.segments.iter().map(|s| s.downloaded).sum(),
            DownloadKind::Torrent => self.downloaded_override,
        }
    }

    pub fn is_torrent(&self) -> bool {
        self.kind == DownloadKind::Torrent
    }

    pub fn progress(&self) -> f32 {
        match self.total_size {
            Some(total) if total > 0 => {
                (self.downloaded_bytes() as f32 / total as f32).clamp(0.0, 1.0)
            }
            _ => {
                if self.status == DownloadStatus::Completed {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn final_path(&self) -> PathBuf {
        self.save_dir.join(&self.filename)
    }

    pub fn part_path(&self) -> PathBuf {
        self.save_dir.join(format!("{}.rustidm.part", self.filename))
    }
}

pub fn is_torrent_source(s: &str) -> bool {
    let trimmed = s.trim();
    let lower = trimmed.to_lowercase();
    if lower.starts_with("magnet:") {
        return true;
    }
    let without_query = lower.split('?').next().unwrap_or(&lower);
    without_query.ends_with(".torrent")
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.2} {}", size, UNITS[unit])
    }
}

pub fn format_speed(bps: f64) -> String {
    if bps <= 0.5 {
        return "0 B/s".to_string();
    }
    format!("{}/s", format_bytes(bps as u64))
}

pub fn format_eta(seconds: Option<u64>) -> String {
    match seconds {
        None => "--".to_string(),
        Some(s) => {
            let h = s / 3600;
            let m = (s % 3600) / 60;
            let sec = s % 60;
            if h > 0 {
                format!("{:02}:{:02}:{:02}", h, m, sec)
            } else {
                format!("{:02}:{:02}", m, sec)
            }
        }
    }
}
