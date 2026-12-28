use crate::models::{
    is_torrent_source, DownloadItem, DownloadKind, DownloadStatus, MediaFormat, SegmentState,
};
use crate::notify;
use crate::resolvers::{self, ResolvedSource};
use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use futures_util::StreamExt;
use librqbit::api::TorrentIdOrHash;
use librqbit::{AddTorrent, AddTorrentOptions, ManagedTorrent, Session};
use reqwest::header::{ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use reqwest::Client;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::sync::{watch, Mutex, RwLock};
use url::Url;
use uuid::Uuid;

const MIN_SEGMENT_SIZE: u64 = 256 * 1024; // 256 KB

#[derive(Debug)]
struct ProbeInfo {
    total_size: Option<u64>,
    supports_ranges: bool,
    filename: String,
}

struct RateLimiter {
    limit_kbps: Arc<AtomicU64>,
    state: Mutex<RateState>,
}

struct RateState {
    tokens: f64,
    last_refill: Instant,
}

impl RateLimiter {
    fn new(limit_kbps: Arc<AtomicU64>) -> Self {
        Self {
            limit_kbps,
            state: Mutex::new(RateState {
                tokens: 0.0,
                last_refill: Instant::now(),
            }),
        }
    }

    async fn acquire(&self, bytes: usize) {
        let kbps = self.limit_kbps.load(Ordering::Relaxed);
        if kbps == 0 {
            return;
        }
        let rate_bps = (kbps as f64) * 1024.0;
        let needed = bytes as f64;

        loop {
            let sleep_dur = {
                let mut st = self.state.lock().await;
                let now = Instant::now();
                let elapsed = now.duration_since(st.last_refill).as_secs_f64();
                st.last_refill = now;
                st.tokens = (st.tokens + elapsed * rate_bps).min(rate_bps * 0.5);

                if st.tokens >= needed {
                    st.tokens -= needed;
                    return;
                }
                let deficit = needed - st.tokens;
                Duration::from_secs_f64((deficit / rate_bps).max(0.005))
            };
            tokio::time::sleep(sleep_dur).await;
        }
    }
}

#[derive(Debug, Clone)]
pub struct TorrentFileEntry {
    pub index: usize,
    pub name: String,
    pub size: u64,
    pub selected: bool,
}

#[derive(Clone)]
pub struct DownloadManager {
    pub items: Arc<RwLock<Vec<DownloadItem>>>,
    active_cancels: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    torrent_session: Arc<Mutex<Option<Arc<Session>>>>,
    torrent_handles: Arc<Mutex<HashMap<String, Arc<ManagedTorrent>>>>,
    client: Client,
    runtime: Handle,
    state_path: PathBuf,
    pub speed_limit_kbps: Arc<AtomicU64>,
    pub notifications_enabled: Arc<AtomicBool>,
    pub shutdown_when_done: Arc<AtomicBool>,
    pub auto_categorize: Arc<AtomicBool>,
    pub auto_subtitles: Arc<AtomicBool>,
    pub auto_extract_zip: Arc<AtomicBool>,
    pub embed_metadata: Arc<AtomicBool>,
    pub proxy_url: Arc<std::sync::Mutex<String>>,
    pub cookies_path: Arc<std::sync::Mutex<String>>,
    pub schedule_enabled: Arc<AtomicBool>,
    pub schedule_start_hour: Arc<AtomicUsize>,
    pub schedule_end_hour: Arc<AtomicUsize>,
    pub max_concurrent: Arc<AtomicUsize>,
    rate_limiter: Arc<RateLimiter>,
}

impl DownloadManager {
    pub fn new(runtime: Handle) -> Self {
        let state_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rust-idm");
        let _ = std::fs::create_dir_all(&state_dir);
        let state_path = state_dir.join("downloads_state.json");

        let client = Client::builder()
            .user_agent("RustIDM/0.3 (Multi-Segment Download Manager)")
            .connect_timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(2)
            .pool_idle_timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| Client::new());

        let speed_limit_kbps = Arc::new(AtomicU64::new(0));
        let rate_limiter = Arc::new(RateLimiter::new(speed_limit_kbps.clone()));

        let mut loaded_items: Vec<DownloadItem> = if state_path.exists() {
            std::fs::read_to_string(&state_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        // Any download that was in progress when closed becomes Paused
        for item in &mut loaded_items {
            if item.status == DownloadStatus::Downloading || item.status == DownloadStatus::Queued
            {
                item.status = DownloadStatus::Paused;
            }
        }

        Self {
            items: Arc::new(RwLock::new(loaded_items)),
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
            torrent_session: Arc::new(Mutex::new(None)),
            torrent_handles: Arc::new(Mutex::new(HashMap::new())),
            client,
            runtime,
            state_path,
            speed_limit_kbps,
            notifications_enabled: Arc::new(AtomicBool::new(true)),
            shutdown_when_done: Arc::new(AtomicBool::new(false)),
            auto_categorize: Arc::new(AtomicBool::new(false)),
            auto_subtitles: Arc::new(AtomicBool::new(false)),
            auto_extract_zip: Arc::new(AtomicBool::new(false)),
            embed_metadata: Arc::new(AtomicBool::new(false)),
            proxy_url: Arc::new(std::sync::Mutex::new(String::new())),
            cookies_path: Arc::new(std::sync::Mutex::new(String::new())),
            schedule_enabled: Arc::new(AtomicBool::new(false)),
            schedule_start_hour: Arc::new(AtomicUsize::new(1)),
            schedule_end_hour: Arc::new(AtomicUsize::new(7)),
            max_concurrent: Arc::new(AtomicUsize::new(0)),
            rate_limiter,
        }
    }

    /// Returns a `reqwest::Client` configured with `proxy_url` if set and valid.
    pub fn active_client(&self) -> Client {
        let proxy = self
            .proxy_url
            .lock()
            .ok()
            .map(|p| p.trim().to_string())
            .unwrap_or_default();
        if !proxy.is_empty() {
            if let Ok(p) = reqwest::Proxy::all(&proxy) {
                if let Ok(c) = Client::builder()
                    .user_agent("RustIDM/0.9 (Multi-Segment Download Manager)")
                    .connect_timeout(Duration::from_secs(20))
                    .pool_max_idle_per_host(2)
                    .pool_idle_timeout(Duration::from_secs(15))
                    .proxy(p)
                    .build()
                {
                    return c;
                }
            }
        }
        self.client.clone()
    }

    /// Pure helper: checks whether `hour` (0..=23) falls inside `[start, end)` (supports midnight wrap).
    pub fn is_within_schedule(hour: u32, start: u32, end: u32) -> bool {
        let h = hour % 24;
        let s = start % 24;
        let e = end % 24;
        if s == e {
            true
        } else if s < e {
            h >= s && h < e
        } else {
            h >= s || h < e
        }
    }

    /// Spawns a lightweight background loop (sleeps 30s) that enforces `Night Schedule`.
    /// When inside `[start, end)`, starts queued items (respecting `max_concurrent`).
    /// When transitioning outside the window, pauses active downloads.
    pub fn start_scheduler_loop(&self) {
        let mgr = self.clone();
        self.runtime.spawn(async move {
            use chrono::Timelike;
            let mut was_in_window: Option<bool> = None;
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                if !mgr.schedule_enabled.load(Ordering::Relaxed) {
                    was_in_window = None;
                    continue;
                }
                let hour = chrono::Local::now().hour();
                let start = mgr.schedule_start_hour.load(Ordering::Relaxed) as u32;
                let end = mgr.schedule_end_hour.load(Ordering::Relaxed) as u32;
                let in_window = Self::is_within_schedule(hour, start, end);

                if in_window {
                    let max_c = mgr.max_concurrent.load(Ordering::Relaxed);
                    let to_start: Vec<String> = {
                        let guard = mgr.items.read().await;
                        let active = guard
                            .iter()
                            .filter(|i| i.status == DownloadStatus::Downloading)
                            .count();
                        let slots = if max_c == 0 {
                            usize::MAX
                        } else {
                            max_c.saturating_sub(active)
                        };
                        guard
                            .iter()
                            .filter(|i| i.status == DownloadStatus::Queued)
                            .take(slots)
                            .map(|i| i.id.clone())
                            .collect()
                    };
                    for id in to_start {
                        mgr.start_download(id);
                    }
                } else if was_in_window == Some(true) {
                    let to_pause: Vec<String> = {
                        let guard = mgr.items.read().await;
                        guard
                            .iter()
                            .filter(|i| i.status == DownloadStatus::Downloading)
                            .map(|i| i.id.clone())
                            .collect()
                    };
                    for id in to_pause {
                        mgr.pause_download(&id);
                    }
                }
                was_in_window = Some(in_window);
            }
        });
    }

    pub async fn save_state(&self) {
        let snapshot = {
            let guard = self.items.read().await;
            guard.clone()
        };
        if let Ok(json) = serde_json::to_string_pretty(&snapshot) {
            let path = self.state_path.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let _ = std::fs::write(path, json);
            })
            .await;
        }
    }

    pub fn add_download(
        &self,
        url: String,
        save_dir: PathBuf,
        custom_filename: Option<String>,
        num_threads: usize,
    ) {
        self.add_download_with_format(url, save_dir, custom_filename, num_threads, MediaFormat::Best);
    }

    pub fn add_download_with_format(
        &self,
        url: String,
        save_dir: PathBuf,
        custom_filename: Option<String>,
        num_threads: usize,
        format: MediaFormat,
    ) {
        if is_torrent_source(&url) {
            self.add_torrent(url, save_dir, custom_filename);
            return;
        }
        let mgr = self.clone();
        let threads = num_threads.clamp(1, 16);
        self.runtime.spawn(async move {
            if let Err(e) = mgr
                .add_download_async(url, save_dir, custom_filename, threads, format)
                .await
            {
                eprintln!("Failed to add download: {e:#}");
            }
        });
    }

    pub fn add_torrent(
        &self,
        source: String,
        save_dir: PathBuf,
        custom_filename: Option<String>,
    ) {
        let mgr = self.clone();
        self.runtime.spawn(async move {
            if let Err(e) = mgr
                .add_torrent_async(source, save_dir, custom_filename)
                .await
            {
                eprintln!("Failed to add torrent: {e:#}");
            }
        });
    }

    async fn get_or_init_torrent_session(&self, default_dir: &Path) -> Result<Arc<Session>> {
        let mut guard = self.torrent_session.lock().await;
        if let Some(s) = guard.as_ref() {
            return Ok(s.clone());
        }
        let _ = std::fs::create_dir_all(default_dir);
        let session = Session::new(default_dir.to_path_buf())
            .await
            .context("Failed to initialize BitTorrent session")?;
        *guard = Some(session.clone());
        Ok(session)
    }

    fn build_add_torrent(source: &str) -> Result<AddTorrent<'static>> {
        let trimmed = source.trim();
        let lower = trimmed.to_lowercase();
        if lower.starts_with("magnet:") || lower.starts_with("http://") || lower.starts_with("https://") {
            return Ok(AddTorrent::from_url(trimmed.to_string()));
        }
        let path_str = trimmed.strip_prefix("file:///").unwrap_or(trimmed);
        let path = PathBuf::from(path_str);
        if path.exists() {
            let bytes = std::fs::read(&path)
                .with_context(|| format!("Failed to read .torrent file: {}", path.display()))?;
            Ok(AddTorrent::from_bytes(bytes))
        } else {
            Ok(AddTorrent::from_url(trimmed.to_string()))
        }
    }

    fn extract_torrent_display_name(source: &str, custom: Option<String>) -> String {
        if let Some(name) = custom.filter(|s| !s.trim().is_empty()) {
            return sanitize_filename(&name);
        }
        let trimmed = source.trim();
        if trimmed.to_lowercase().starts_with("magnet:") {
            if let Ok(parsed) = Url::parse(trimmed) {
                for (k, v) in parsed.query_pairs() {
                    if k == "dn" && !v.trim().is_empty() {
                        return sanitize_filename(&v);
                    }
                }
            }
            return format!("torrent_{}", Utc::now().format("%Y%m%d_%H%M%S"));
        }
        let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
        let p = Path::new(base);
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            if !stem.is_empty() {
                return sanitize_filename(stem);
            }
        }
        extract_filename_from_url(trimmed)
    }

    async fn add_torrent_async(
        &self,
        source: String,
        save_dir: PathBuf,
        custom_filename: Option<String>,
    ) -> Result<()> {
        let _ = std::fs::create_dir_all(&save_dir);
        let id = Uuid::new_v4().to_string();
        let initial_name = Self::extract_torrent_display_name(&source, custom_filename);

        let item = DownloadItem {
            id: id.clone(),
            url: source.clone(),
            filename: initial_name,
            save_dir: save_dir.clone(),
            total_size: None,
            supports_ranges: true,
            num_threads: 1,
            segments: vec![],
            status: DownloadStatus::Queued,
            created_at: Utc::now(),
            completed_at: None,
            kind: DownloadKind::Torrent,
            downloaded_override: 0,
            info_hash: None,
            speed_bps: 0.0,
            upload_speed_bps: 0.0,
            peers: 0,
            eta_seconds: None,
        };

        self.items.write().await.insert(0, item);
        self.save_state().await;

        self.start_or_resume_torrent(id, source, save_dir).await
    }

    async fn start_or_resume_torrent(
        &self,
        id: String,
        source: String,
        save_dir: PathBuf,
    ) -> Result<()> {
        let session = match self.get_or_init_torrent_session(&save_dir).await {
            Ok(s) => s,
            Err(e) => {
                self.finish_with_error(&id, format!("Torrent engine init failed: {e}"))
                    .await;
                return Err(e);
            }
        };

        // If already registered in this session, just unpause
        if let Some(handle) = self.torrent_handles.lock().await.get(&id).cloned() {
            if let Err(e) = session.unpause(&handle).await {
                self.finish_with_error(&id, format!("Failed to resume torrent: {e}"))
                    .await;
                return Err(e);
            }
            {
                let mut guard = self.items.write().await;
                if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                    it.status = DownloadStatus::Downloading;
                }
            }
            self.spawn_torrent_monitor(id, handle);
            return Ok(());
        }

        let add = match Self::build_add_torrent(&source) {
            Ok(a) => a,
            Err(e) => {
                self.finish_with_error(&id, format!("{e}")).await;
                return Err(e);
            }
        };

        let opts = AddTorrentOptions {
            overwrite: true,
            output_folder: Some(save_dir.to_string_lossy().to_string()),
            ..Default::default()
        };

        let resp = match session.add_torrent(add, Some(opts)).await {
            Ok(r) => r,
            Err(e) => {
                self.finish_with_error(&id, format!("Failed to add torrent: {e}"))
                    .await;
                return Err(e);
            }
        };

        let handle = match resp.into_handle() {
            Some(h) => h,
            None => {
                self.finish_with_error(&id, "Torrent did not return an active handle".to_string())
                    .await;
                return Err(anyhow!("Torrent did not return an active handle"));
            }
        };

        let info_hash = format!("{:?}", handle.info_hash());
        let resolved_name = handle.name();

        self.torrent_handles
            .lock()
            .await
            .insert(id.clone(), handle.clone());

        {
            let mut guard = self.items.write().await;
            if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                it.status = DownloadStatus::Downloading;
                it.info_hash = Some(info_hash);
                if let Some(n) = resolved_name {
                    if !n.trim().is_empty() {
                        it.filename = n;
                    }
                }
            }
        }
        self.save_state().await;
        self.spawn_torrent_monitor(id, handle);
        Ok(())
    }

    /// Lists individual files inside an active torrent (for selective file picking).
    pub async fn list_torrent_files(&self, id: &str) -> Result<Vec<TorrentFileEntry>> {
        let handle = {
            let guard = self.torrent_handles.lock().await;
            guard
                .get(id)
                .cloned()
                .ok_or_else(|| anyhow!("Torrent handle not active yet"))?
        };
        let selected_set: Option<std::collections::HashSet<usize>> =
            handle.only_files().map(|v| v.into_iter().collect());
        let entries = handle.with_metadata(|meta| {
            meta.file_infos
                .iter()
                .enumerate()
                .map(|(idx, fi)| TorrentFileEntry {
                    index: idx,
                    name: fi.relative_filename.to_string_lossy().to_string(),
                    size: fi.len,
                    selected: selected_set
                        .as_ref()
                        .map(|s| s.contains(&idx))
                        .unwrap_or(true),
                })
                .collect::<Vec<_>>()
        })?;
        Ok(entries)
    }

    /// Synchronous helper for UI dialogs to list torrent files using the manager's runtime.
    pub fn list_torrent_files_sync(&self, id: &str) -> Result<Vec<TorrentFileEntry>> {
        let mgr = self.clone();
        let tid = id.to_string();
        std::thread::spawn(move || mgr.runtime.block_on(mgr.list_torrent_files(&tid)))
            .join()
            .map_err(|_| anyhow!("Failed to query torrent files"))?
    }

    /// Updates which file indices should be downloaded for an active torrent.
    pub fn set_torrent_selected_files(&self, id: String, indices: Vec<usize>) {
        let mgr = self.clone();
        self.runtime.spawn(async move {
            let session = {
                let g = mgr.torrent_session.lock().await;
                g.clone()
            };
            let handle = {
                let g = mgr.torrent_handles.lock().await;
                g.get(&id).cloned()
            };
            if let (Some(sess), Some(h)) = (session, handle) {
                let set: std::collections::HashSet<usize> = indices.into_iter().collect();
                let _ = sess.update_only_files(&h, &set).await;
            }
        });
    }

    fn spawn_torrent_monitor(&self, id: String, handle: Arc<ManagedTorrent>) {
        let mgr = self.clone();
        let (cancel_tx, mut cancel_rx) = watch::channel(false);

        self.runtime.spawn(async move {
            {
                let mut cancels = mgr.active_cancels.lock().await;
                if cancels.contains_key(&id) {
                    return;
                }
                cancels.insert(id.clone(), cancel_tx);
            }

            let mut tick_count: u32 = 0;
            loop {
                tokio::select! {
                    _ = cancel_rx.changed() => {
                        break;
                    }
                    _ = tokio::time::sleep(Duration::from_millis(750)) => {}
                }

                let stats = handle.stats();
                let dl_bytes = stats.progress_bytes;
                let tot_bytes = if stats.total_bytes > 0 {
                    Some(stats.total_bytes)
                } else {
                    None
                };
                let (dl_bps, ul_bps, peers) = if let Some(live) = &stats.live {
                    let dl = live.download_speed.mbps * 1024.0 * 1024.0 / 8.0;
                    let ul = live.upload_speed.mbps * 1024.0 * 1024.0 / 8.0;
                    let p = live.snapshot.peer_stats.live;
                    (dl, ul, p)
                } else {
                    (0.0, 0.0, 0)
                };

                let eta = match tot_bytes {
                    Some(tot) if dl_bps > 10.0 && tot > dl_bytes => {
                        Some(((tot - dl_bytes) as f64 / dl_bps) as u64)
                    }
                    _ => None,
                };

                let name_opt = handle.name();
                let is_finished = stats.finished;

                let mut notify_event: Option<(&'static str, String)> = None;
                {
                    let mut guard = mgr.items.write().await;
                    if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                        it.downloaded_override = dl_bytes;
                        if tot_bytes.is_some() {
                            it.total_size = tot_bytes;
                        }
                        if let Some(n) = name_opt {
                            if !n.trim().is_empty() {
                                it.filename = n;
                            }
                        }
                        it.speed_bps = dl_bps;
                        it.upload_speed_bps = ul_bps;
                        it.peers = peers as usize;
                        it.eta_seconds = eta;

                        if is_finished {
                            it.status = DownloadStatus::Completed;
                            it.completed_at = Some(Utc::now());
                            it.speed_bps = 0.0;
                            it.eta_seconds = Some(0);
                            notify_event = Some(("Torrent Completed", it.filename.clone()));
                        } else if let Some(err) = &stats.error {
                            it.status = DownloadStatus::Error(err.clone());
                            it.speed_bps = 0.0;
                            it.eta_seconds = None;
                            notify_event = Some((
                                "Torrent Error",
                                format!("{}: {}", it.filename, err),
                            ));
                        } else if *cancel_rx.borrow() {
                            it.status = DownloadStatus::Paused;
                            it.speed_bps = 0.0;
                            it.eta_seconds = None;
                        }
                    }
                }
                if let Some((title, body)) = notify_event {
                    if mgr.notifications_enabled.load(Ordering::Relaxed) {
                        notify::send_notification(title, &body);
                    }
                }

                if is_finished || stats.error.is_some() {
                    break;
                }

                tick_count += 1;
                if tick_count % 12 == 0 {
                    mgr.save_state().await;
                }
            }

            mgr.active_cancels.lock().await.remove(&id);
            mgr.save_state().await;
        });
    }

    /// Returns true if the URL uses the `ftp://` or `ftps://` protocol.
    pub fn is_ftp_url(url: &str) -> bool {
        let lower = url.trim().to_ascii_lowercase();
        lower.starts_with("ftp://") || lower.starts_with("ftps://")
    }

    async fn add_ftp_download_async(
        &self,
        url: String,
        save_dir: PathBuf,
        custom_filename: Option<String>,
    ) -> Result<()> {
        let filename = custom_filename
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                Url::parse(&url)
                    .ok()
                    .and_then(|u| {
                        u.path_segments()
                            .and_then(|s| s.last().map(|p| p.to_string()))
                    })
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "ftp_download".to_string())
            });
        let filename = sanitize_filename(&filename);
        let save_dir = if self.auto_categorize.load(Ordering::Relaxed) {
            crate::categories::categorized_dir(&save_dir, &filename)
        } else {
            save_dir
        };
        let _ = std::fs::create_dir_all(&save_dir);
        let dest = save_dir.join(&filename);
        let id = Uuid::new_v4().to_string();

        let item = DownloadItem {
            id: id.clone(),
            url: url.clone(),
            filename: filename.clone(),
            save_dir: save_dir.clone(),
            total_size: None,
            supports_ranges: true,
            num_threads: 1,
            segments: vec![SegmentState {
                id: 0,
                start: 0,
                end: 0,
                downloaded: 0,
                done: false,
            }],
            status: DownloadStatus::Downloading,
            created_at: Utc::now(),
            completed_at: None,
            kind: DownloadKind::Http,
            downloaded_override: 0,
            info_hash: None,
            speed_bps: 0.0,
            upload_speed_bps: 0.0,
            peers: 0,
            eta_seconds: None,
        };
        {
            let mut guard = self.items.write().await;
            guard.insert(0, item);
        }
        self.save_state().await;

        let url_c = url.clone();
        let dest_c = dest.clone();
        let proxy_opt = self
            .proxy_url
            .lock()
            .ok()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());
        let res = tokio::task::spawn_blocking(move || -> Result<()> {
            let mut cmd = std::process::Command::new("curl");
            cmd.args(["-L", "-f", "-s", "-S", "--continue-at", "-"]);
            if let Some(p) = proxy_opt {
                cmd.args(["-x", &p]);
            }
            cmd.arg("-o").arg(&dest_c).arg(&url_c);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            let out = cmd.output().map_err(|e| anyhow!("curl not available: {e}"))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(anyhow!(
                    "FTP/FTPS download failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ))
            }
        })
        .await
        .map_err(|e| anyhow!("Task join error: {e}"))?;

        let final_size = std::fs::metadata(&dest).ok().map(|m| m.len());
        {
            let mut guard = self.items.write().await;
            if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                match res {
                    Ok(()) => {
                        let sz = final_size.unwrap_or(0);
                        it.total_size = final_size;
                        it.segments = vec![SegmentState {
                            id: 0,
                            start: 0,
                            end: sz.saturating_sub(1),
                            downloaded: sz,
                            done: true,
                        }];
                        it.status = DownloadStatus::Completed;
                        it.completed_at = Some(Utc::now());
                        it.speed_bps = 0.0;
                    }
                    Err(e) => {
                        it.status = DownloadStatus::Error(e.to_string());
                        it.speed_bps = 0.0;
                    }
                }
            }
        }
        self.save_state().await;
        Ok(())
    }

    async fn add_download_async(
        &self,
        url: String,
        save_dir: PathBuf,
        custom_filename: Option<String>,
        num_threads: usize,
        format: MediaFormat,
    ) -> Result<()> {
        let _ = std::fs::create_dir_all(&save_dir);

        if Self::is_ftp_url(&url) {
            return self
                .add_ftp_download_async(url, save_dir, custom_filename)
                .await;
        }

        // Resolve share links (Google Drive, Dropbox, OneDrive, MediaFire, GitHub),
        // video sites (yt-dlp), and MEGA links.
        let active = self.active_client();
        let resolved = match resolvers::resolve_url_async(&active, &url).await {
            Ok(r) => r,
            Err(e) => {
                let fallback_name = custom_filename
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| extract_filename_from_url(&url));
                let item = DownloadItem {
                    id: Uuid::new_v4().to_string(),
                    url,
                    filename: sanitize_filename(&fallback_name),
                    save_dir,
                    total_size: None,
                    supports_ranges: false,
                    num_threads: 1,
                    segments: vec![],
                    status: DownloadStatus::Error(format!("Link resolve failed: {e}")),
                    created_at: Utc::now(),
                    completed_at: None,
                    kind: DownloadKind::Http,
                    downloaded_override: 0,
                    info_hash: None,
                    speed_bps: 0.0,
                    upload_speed_bps: 0.0,
                    peers: 0,
                    eta_seconds: None,
                };
                self.items.write().await.insert(0, item);
                self.save_state().await;
                return Err(e);
            }
        };

        let url = match resolved {
            ResolvedSource::DirectHttp(direct) => direct,
            ResolvedSource::VideoYtDlp(video_url) => {
                return self
                    .run_external_downloader(
                        video_url,
                        save_dir,
                        custom_filename,
                        "yt-dlp",
                        &["yt-dlp"],
                        "Install yt-dlp to download videos (e.g. winget install yt-dlp.yt-dlp)",
                        format,
                    )
                    .await;
            }
            ResolvedSource::MegaLink(mega_url) => {
                return self
                    .run_external_downloader(
                        mega_url,
                        save_dir,
                        custom_filename,
                        "MEGA",
                        &["mega-get", "megadl"],
                        "Install MEGAcmd or megatools to download MEGA links",
                        MediaFormat::Best,
                    )
                    .await;
            }
        };

        let probe = match self.probe_url(&url).await {
            Ok(p) => p,
            Err(e) => {
                // Still add an Error item so the user sees what failed
                let fallback_name = custom_filename
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| extract_filename_from_url(&url));
                let item = DownloadItem {
                    id: Uuid::new_v4().to_string(),
                    url,
                    filename: sanitize_filename(&fallback_name),
                    save_dir,
                    total_size: None,
                    supports_ranges: false,
                    num_threads: 1,
                    segments: vec![],
                    status: DownloadStatus::Error(format!("Probe failed: {e}")),
                    created_at: Utc::now(),
                    completed_at: None,
                    kind: DownloadKind::Http,
                    downloaded_override: 0,
                    info_hash: None,
                    speed_bps: 0.0,
                    upload_speed_bps: 0.0,
                    peers: 0,
                    eta_seconds: None,
                };
                self.items.write().await.insert(0, item);
                self.save_state().await;
                return Err(e);
            }
        };

        let raw_name = custom_filename
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(probe.filename);
        let clean_name = sanitize_filename(&raw_name);
        let save_dir = if self.auto_categorize.load(Ordering::Relaxed) {
            crate::categories::categorized_dir(&save_dir, &clean_name)
        } else {
            save_dir
        };
        let filename = ensure_unique_filename(&save_dir, &clean_name);

        let segments = build_segments(probe.total_size, probe.supports_ranges, num_threads);
        let actual_threads = segments.len().max(1);

        let item = DownloadItem {
            id: Uuid::new_v4().to_string(),
            url,
            filename,
            save_dir,
            total_size: probe.total_size,
            supports_ranges: probe.supports_ranges,
            num_threads: actual_threads,
            segments,
            status: DownloadStatus::Queued,
            created_at: Utc::now(),
            completed_at: None,
            kind: DownloadKind::Http,
            downloaded_override: 0,
            info_hash: None,
            speed_bps: 0.0,
            upload_speed_bps: 0.0,
            peers: 0,
            eta_seconds: None,
        };

        let id = item.id.clone();
        self.items.write().await.insert(0, item);
        self.save_state().await;
        self.start_download(id);
        Ok(())
    }

    async fn run_external_downloader(
        &self,
        url: String,
        save_dir: PathBuf,
        custom_filename: Option<String>,
        label: &'static str,
        candidates: &[&'static str],
        install_hint: &'static str,
        format: MediaFormat,
    ) -> Result<()> {
        let id = Uuid::new_v4().to_string();
        let display_name = custom_filename
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("{label} — {}", extract_filename_from_url(&url)));

        let item = DownloadItem {
            id: id.clone(),
            url: url.clone(),
            filename: sanitize_filename(&display_name),
            save_dir: save_dir.clone(),
            total_size: None,
            supports_ranges: false,
            num_threads: 1,
            segments: vec![],
            status: DownloadStatus::Downloading,
            created_at: Utc::now(),
            completed_at: None,
            kind: DownloadKind::Http,
            downloaded_override: 0,
            info_hash: None,
            speed_bps: 0.0,
            upload_speed_bps: 0.0,
            peers: 0,
            eta_seconds: None,
        };

        self.items.write().await.insert(0, item);
        self.save_state().await;

        let url_c = url.clone();
        let dir_c = save_dir.clone();
        let candidates_owned: Vec<String> = candidates.iter().map(|s| s.to_string()).collect();
        let mgr_c = self.clone();
        let id_c = id.clone();

        let result = tokio::task::spawn_blocking(move || -> Result<()> {
            use std::io::{BufRead, BufReader};
            use std::process::Stdio;

            for tool in &candidates_owned {
                let tool_path = resolvers::find_tool_path(tool);
                let mut cmd = std::process::Command::new(&tool_path);
                if tool == "yt-dlp" {
                    cmd.args([
                        "--newline",
                        "--progress",
                        "--no-color",
                        "--concurrent-fragments",
                        "16",
                        "--http-chunk-size",
                        "10M",
                        "--buffer-size",
                        "16K",
                        "--retries",
                        "10",
                        "--fragment-retries",
                        "10",
                        "--windows-filenames",
                        "--trim-filenames",
                        "120",
                    ]);
                    let ffmpeg_path = resolvers::find_tool_path("ffmpeg");
                    if ffmpeg_path.exists() {
                        if let Some(ff_dir) = ffmpeg_path.parent() {
                            cmd.args(["--ffmpeg-location", &ff_dir.to_string_lossy()]);
                        }
                    }
                    let deno_path = resolvers::find_tool_path("deno");
                    if deno_path.exists() {
                        cmd.args([
                            "--js-runtimes",
                            &format!("deno:{}", deno_path.to_string_lossy()),
                        ]);
                    }
                    if mgr_c.auto_subtitles.load(Ordering::Relaxed) {
                        cmd.args([
                            "--write-subs",
                            "--write-auto-subs",
                            "--sub-format",
                            "srt",
                            "--sub-langs",
                            "ar,en,fr",
                        ]);
                    }
                    if mgr_c.embed_metadata.load(Ordering::Relaxed) {
                        cmd.args(["--embed-thumbnail", "--embed-metadata", "--embed-chapters"]);
                    }
                    if let Ok(proxy) = mgr_c.proxy_url.lock() {
                        let p = proxy.trim();
                        if !p.is_empty() {
                            cmd.args(["--proxy", p]);
                        }
                    }
                    if let Ok(cookies) = mgr_c.cookies_path.lock() {
                        let c = cookies.trim();
                        if !c.is_empty() && Path::new(c).exists() {
                            cmd.args(["--cookies", c]);
                        }
                    }
                    cmd.args(format.ytdlp_args());
                    let tmpl = dir_c.join("%(title).80s [%(id)s].%(ext)s");
                    cmd.args(["-o", &tmpl.to_string_lossy(), &url_c]);
                    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
                } else if tool == "megadl" {
                    cmd.args(["--path", &dir_c.to_string_lossy(), &url_c]);
                } else {
                    // mega-get <url> <dir>
                    cmd.arg(&url_c).arg(&dir_c);
                }
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
                }

                if tool == "yt-dlp" {
                    match cmd.spawn() {
                        Ok(mut child) => {
                            if let Some(stdout) = child.stdout.take() {
                                let reader = BufReader::new(stdout);
                                for line in reader.lines().map_while(Result::ok) {
                                    if let Some((pct, total_opt, speed_opt, eta_opt)) =
                                        parse_ytdlp_progress(&line)
                                    {
                                        if let Ok(mut guard) = mgr_c.items.try_write() {
                                            if let Some(it) =
                                                guard.iter_mut().find(|i| i.id == id_c)
                                            {
                                                if let Some(tot) = total_opt {
                                                    it.total_size = Some(tot);
                                                    let dl = ((pct as f64 / 100.0) * tot as f64)
                                                        as u64;
                                                    it.segments = vec![SegmentState {
                                                        id: 0,
                                                        start: 0,
                                                        end: tot.saturating_sub(1),
                                                        downloaded: dl,
                                                        done: pct >= 100.0,
                                                    }];
                                                }
                                                if let Some(spd) = speed_opt {
                                                    it.speed_bps = spd;
                                                }
                                                if eta_opt.is_some() {
                                                    it.eta_seconds = eta_opt;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            let status = child.wait().map_err(|e| anyhow!("yt-dlp wait error: {e}"))?;
                            if status.success() {
                                return Ok(());
                            }
                            let mut err_txt = String::new();
                            if let Some(mut stderr) = child.stderr.take() {
                                use std::io::Read;
                                let _ = stderr.read_to_string(&mut err_txt);
                            }
                            return Err(anyhow!(
                                "yt-dlp exited with {}: {}",
                                status,
                                if err_txt.trim().is_empty() {
                                    "unknown error"
                                } else {
                                    err_txt.trim()
                                }
                            ));
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(anyhow!("yt-dlp failed to start: {e}")),
                    }
                } else {
                    match cmd.output() {
                        Ok(out) if out.status.success() => return Ok(()),
                        Ok(out) => {
                            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                            return Err(anyhow!(
                                "{tool} exited with {}: {}",
                                out.status,
                                if stderr.is_empty() { "unknown error" } else { &stderr }
                            ));
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(anyhow!("{tool} failed to start: {e}")),
                    }
                }
            }
            Err(anyhow!("{install_hint}"))
        })
        .await
        .context("External downloader join error")?;

        match result {
            Ok(()) => {
                let mut guard = self.items.write().await;
                if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                    it.status = DownloadStatus::Completed;
                    it.completed_at = Some(Utc::now());
                    it.speed_bps = 0.0;
                    it.eta_seconds = Some(0);
                    if let Some(tot) = it.total_size {
                        it.segments = vec![SegmentState {
                            id: 0,
                            start: 0,
                            end: tot.saturating_sub(1),
                            downloaded: tot,
                            done: true,
                        }];
                    }
                }
                drop(guard);
                self.save_state().await;
                if self.notifications_enabled.load(Ordering::Relaxed) {
                    notify::send_notification(&format!("{label} Completed"), &display_name);
                }
                self.maybe_shutdown_when_done().await;
                Ok(())
            }
            Err(e) => {
                let msg = format!("{e}");
                self.finish_with_error(&id, msg.clone()).await;
                if self.notifications_enabled.load(Ordering::Relaxed) {
                    notify::send_notification(&format!("{label} Error"), &msg);
                }
                Err(e)
            }
        }
    }

    async fn probe_url(&self, url: &str) -> Result<ProbeInfo> {
        let mut total_size: Option<u64> = None;
        let mut supports_ranges = false;
        let mut filename: Option<String> = None;

        // 1. Try HEAD request
        let client = self.active_client();
        if let Ok(resp) = client.head(url).send().await {
            if resp.status().is_success() {
                if let Some(len) = resp
                    .headers()
                    .get(CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    if len > 0 {
                        total_size = Some(len);
                    }
                }
                if let Some(ar) = resp.headers().get(ACCEPT_RANGES).and_then(|v| v.to_str().ok()) {
                    if ar.eq_ignore_ascii_case("bytes") {
                        supports_ranges = true;
                    }
                }
                if let Some(cd) = resp
                    .headers()
                    .get(CONTENT_DISPOSITION)
                    .and_then(|v| v.to_str().ok())
                {
                    filename = parse_content_disposition(cd);
                }
            }
        }

        // 2. Fallback: GET with Range: bytes=0-0 to verify range support & size
        if !supports_ranges || total_size.is_none() {
            let resp = self
                .client
                .get(url)
                .header(RANGE, "bytes=0-0")
                .send()
                .await
                .context("Failed to connect to URL")?;

            if !resp.status().is_success() && resp.status().as_u16() != 206 {
                return Err(anyhow!("Server returned HTTP {}", resp.status()));
            }

            if filename.is_none() {
                if let Some(cd) = resp
                    .headers()
                    .get(CONTENT_DISPOSITION)
                    .and_then(|v| v.to_str().ok())
                {
                    filename = parse_content_disposition(cd);
                }
            }

            if resp.status().as_u16() == 206 {
                supports_ranges = true;
                if let Some(cr) = resp
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                {
                    // Format: bytes 0-0/12345
                    if let Some(total_str) = cr.rsplit('/').next() {
                        if let Ok(total) = total_str.parse::<u64>() {
                            total_size = Some(total);
                        }
                    }
                }
            } else if total_size.is_none() {
                if let Some(len) = resp
                    .headers()
                    .get(CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    if len > 0 {
                        total_size = Some(len);
                    }
                }
            }
        }

        let final_name = filename.unwrap_or_else(|| extract_filename_from_url(url));
        Ok(ProbeInfo {
            total_size,
            supports_ranges,
            filename: final_name,
        })
    }

    pub fn start_download(&self, id: String) {
        let mgr = self.clone();
        self.runtime.spawn(async move {
            let torrent_info = {
                let guard = mgr.items.read().await;
                guard.iter().find(|i| i.id == id).and_then(|i| {
                    if i.is_torrent() {
                        Some((i.url.clone(), i.save_dir.clone()))
                    } else {
                        None
                    }
                })
            };
            if let Some((source, save_dir)) = torrent_info {
                if let Err(e) = mgr.start_or_resume_torrent(id, source, save_dir).await {
                    eprintln!("Failed to start/resume torrent: {e:#}");
                }
            } else {
                mgr.run_download(id).await;
            }
        });
    }

    pub fn pause_download(&self, id: &str) {
        let id = id.to_string();
        let mgr = self.clone();
        self.runtime.spawn(async move {
            if let Some(tx) = mgr.active_cancels.lock().await.get(&id) {
                let _ = tx.send(true);
            }
            let handle_opt = mgr.torrent_handles.lock().await.get(&id).cloned();
            if let Some(handle) = handle_opt {
                let session_opt = mgr.torrent_session.lock().await.clone();
                if let Some(session) = session_opt {
                    let _ = session.pause(&handle).await;
                }
                let mut guard = mgr.items.write().await;
                if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                    it.status = DownloadStatus::Paused;
                    it.speed_bps = 0.0;
                    it.upload_speed_bps = 0.0;
                    it.eta_seconds = None;
                }
                drop(guard);
                mgr.save_state().await;
            }
        });
    }

    #[allow(dead_code)]
    pub fn pause_all(&self) {
        let mgr = self.clone();
        self.runtime.spawn(async move {
            let cancels = mgr.active_cancels.lock().await;
            for tx in cancels.values() {
                let _ = tx.send(true);
            }
        });
    }

    #[allow(dead_code)]
    pub fn resume_all(&self) {
        let mgr = self.clone();
        self.runtime.spawn(async move {
            let ids: Vec<String> = {
                let guard = mgr.items.read().await;
                guard
                    .iter()
                    .filter(|it| {
                        matches!(
                            it.status,
                            DownloadStatus::Paused | DownloadStatus::Error(_) | DownloadStatus::Queued
                        )
                    })
                    .map(|it| it.id.clone())
                    .collect()
            };
            for id in ids {
                mgr.start_download(id);
            }
        });
    }

    /// Replaces an expired/broken URL on an existing HTTP download while preserving
    /// all downloaded segments and progress, then resumes from the exact offset.
    pub fn replace_download_url(&self, id: &str, new_url: String) {
        let id = id.to_string();
        let trimmed = new_url.trim().to_string();
        if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
            return;
        }
        let mgr = self.clone();
        self.runtime.spawn(async move {
            let mut updated = false;
            {
                let mut guard = mgr.items.write().await;
                if let Some(it) = guard.iter_mut().find(|i| i.id == id && !i.is_torrent()) {
                    it.url = trimmed;
                    it.status = DownloadStatus::Queued;
                    updated = true;
                }
            }
            if updated {
                mgr.save_state().await;
                mgr.start_download(id);
            }
        });
    }

    /// Retries all downloads currently in an Error state.
    pub fn retry_failed_downloads(&self) {
        let mgr = self.clone();
        self.runtime.spawn(async move {
            let ids: Vec<String> = {
                let guard = mgr.items.read().await;
                guard
                    .iter()
                    .filter(|i| matches!(i.status, DownloadStatus::Error(_)))
                    .map(|i| i.id.clone())
                    .collect()
            };
            for id in ids {
                mgr.start_download(id);
            }
        });
    }

    /// Imports previously exported JSON downloads into the current list (skips duplicate IDs).
    pub fn import_downloads_json(&self, json_str: String) -> usize {
        let parsed: Vec<DownloadItem> = match serde_json::from_str(&json_str) {
            Ok(v) => v,
            Err(_) => return 0,
        };
        let count = parsed.len();
        let mgr = self.clone();
        self.runtime.spawn(async move {
            {
                let mut guard = mgr.items.write().await;
                for mut item in parsed {
                    if !guard.iter().any(|existing| existing.id == item.id) {
                        if matches!(
                            item.status,
                            DownloadStatus::Downloading | DownloadStatus::Queued
                        ) {
                            item.status = DownloadStatus::Paused;
                        }
                        guard.push(item);
                    }
                }
            }
            mgr.save_state().await;
        });
        count
    }

    pub fn remove_download(&self, id: &str, delete_file: bool) {
        let id = id.to_string();
        let mgr = self.clone();
        self.runtime.spawn(async move {
            if let Some(tx) = mgr.active_cancels.lock().await.remove(&id) {
                let _ = tx.send(true);
            }
            let handle_opt = mgr.torrent_handles.lock().await.remove(&id);
            if let Some(handle) = handle_opt {
                let session_opt = mgr.torrent_session.lock().await.clone();
                if let Some(session) = session_opt {
                    let _ = session
                        .delete(TorrentIdOrHash::Id(handle.id()), delete_file)
                        .await;
                }
            }
            let removed = {
                let mut guard = mgr.items.write().await;
                if let Some(pos) = guard.iter().position(|it| it.id == id) {
                    Some(guard.remove(pos))
                } else {
                    None
                }
            };
            if let Some(item) = removed {
                let part = item.part_path();
                if part.exists() {
                    let _ = std::fs::remove_file(part);
                }
                if delete_file {
                    let fin = item.final_path();
                    if fin.exists() {
                        let _ = std::fs::remove_file(fin);
                    }
                }
            }
            mgr.save_state().await;
        });
    }

    async fn run_download(&self, id: String) {
        // Respect max_concurrent queue limit (0 = unlimited)
        loop {
            let max_c = self.max_concurrent.load(Ordering::Relaxed);
            if max_c == 0 {
                break;
            }
            let active_count = self.active_cancels.lock().await.len();
            if active_count < max_c {
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        // Prevent duplicate runs for the same ID
        {
            let cancels = self.active_cancels.lock().await;
            if cancels.contains_key(&id) {
                return;
            }
        }

        let item_opt = {
            let mut guard = self.items.write().await;
            if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                if it.status == DownloadStatus::Completed {
                    return;
                }
                // If it previously errored with no segments, rebuild segments
                if it.segments.is_empty() {
                    it.segments = build_segments(it.total_size, it.supports_ranges, it.num_threads);
                }
                it.status = DownloadStatus::Downloading;
                it.speed_bps = 0.0;
                it.eta_seconds = None;
                Some(it.clone())
            } else {
                None
            }
        };

        let item = match item_opt {
            Some(i) => i,
            None => return,
        };

        let (cancel_tx, cancel_rx) = watch::channel(false);
        self.active_cancels
            .lock()
            .await
            .insert(id.clone(), cancel_tx);

        // Prepare .part file
        let part_path = item.part_path();
        if let Some(parent) = part_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let file_res = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&part_path);

        let file = match file_res {
            Ok(f) => {
                if let Some(total) = item.total_size {
                    if let Err(e) = f.set_len(total) {
                        self.finish_with_error(&id, format!("Failed to allocate file: {e}"))
                            .await;
                        return;
                    }
                }
                Arc::new(f)
            }
            Err(e) => {
                self.finish_with_error(&id, format!("Cannot open part file: {e}"))
                    .await;
                return;
            }
        };

        // Shared atomic counters for each segment
        let seg_count = item.segments.len();
        let seg_downloaded: Vec<Arc<AtomicU64>> = item
            .segments
            .iter()
            .map(|s| Arc::new(AtomicU64::new(s.downloaded)))
            .collect();
        let seg_done: Vec<Arc<AtomicBool>> = item
            .segments
            .iter()
            .map(|s| Arc::new(AtomicBool::new(s.done)))
            .collect();

        // Spawn progress/speed/persistence ticker
        let stop_ticker = Arc::new(AtomicBool::new(false));
        let ticker_handle = {
            let mgr = self.clone();
            let id_c = id.clone();
            let seg_dl_c = seg_downloaded.clone();
            let seg_done_c = seg_done.clone();
            let stop_c = stop_ticker.clone();
            let total_size = item.total_size;

            tokio::spawn(async move {
                let mut last_bytes: u64 = seg_dl_c.iter().map(|a| a.load(Ordering::Relaxed)).sum();
                let mut last_time = Instant::now();
                let mut smoothed_speed: f64 = 0.0;
                let mut tick_count: u32 = 0;

                while !stop_c.load(Ordering::Relaxed) {
                    tokio::time::sleep(Duration::from_millis(350)).await;
                    if stop_c.load(Ordering::Relaxed) {
                        break;
                    }

                    let now = Instant::now();
                    let dt = now.duration_since(last_time).as_secs_f64().max(0.05);
                    let cur_bytes: u64 = seg_dl_c.iter().map(|a| a.load(Ordering::Relaxed)).sum();
                    let delta = cur_bytes.saturating_sub(last_bytes);
                    let instant_bps = (delta as f64) / dt;

                    smoothed_speed = if smoothed_speed == 0.0 {
                        instant_bps
                    } else {
                        smoothed_speed * 0.65 + instant_bps * 0.35
                    };

                    last_bytes = cur_bytes;
                    last_time = now;

                    let eta = match total_size {
                        Some(tot) if smoothed_speed > 10.0 && tot > cur_bytes => {
                            Some(((tot - cur_bytes) as f64 / smoothed_speed) as u64)
                        }
                        _ => None,
                    };

                    {
                        let mut guard = mgr.items.write().await;
                        if let Some(it) = guard.iter_mut().find(|i| i.id == id_c) {
                            for (idx, seg) in it.segments.iter_mut().enumerate() {
                                if idx < seg_dl_c.len() {
                                    seg.downloaded = seg_dl_c[idx].load(Ordering::Relaxed);
                                    seg.done = seg_done_c[idx].load(Ordering::Relaxed);
                                }
                            }
                            it.speed_bps = smoothed_speed;
                            it.eta_seconds = eta;
                        }
                    }

                    tick_count += 1;
                    if tick_count % 16 == 0 {
                        mgr.save_state().await;
                    }
                }
            })
        };

        // Spawn segment worker tasks
        let mut handles = Vec::with_capacity(seg_count);
        for (idx, seg) in item.segments.iter().enumerate() {
            if seg.done {
                continue;
            }
            let client = self.active_client();
            let url = item.url.clone();
            let file_c = file.clone();
            let dl_counter = seg_downloaded[idx].clone();
            let done_flag = seg_done[idx].clone();
            let mut rx = cancel_rx.clone();
            let limiter = self.rate_limiter.clone();
            let seg_clone = seg.clone();
            let supports_ranges = item.supports_ranges;

            let handle = tokio::spawn(async move {
                download_segment(
                    client,
                    url,
                    file_c,
                    seg_clone,
                    supports_ranges,
                    dl_counter,
                    done_flag,
                    &mut rx,
                    limiter,
                )
                .await
            });
            handles.push(handle);
        }

        let mut first_error: Option<String> = None;
        for h in handles {
            match h.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    if first_error.is_none() {
                        first_error = Some(format!("{e:#}"));
                    }
                }
                Err(e) => {
                    if first_error.is_none() {
                        first_error = Some(format!("Task panic: {e}"));
                    }
                }
            }
        }

        stop_ticker.store(true, Ordering::Relaxed);
        let _ = ticker_handle.await;

        let was_paused = *cancel_rx.borrow();
        self.active_cancels.lock().await.remove(&id);

        // Sync final segment progress
        let all_done = seg_done.iter().all(|d| d.load(Ordering::Relaxed));
        drop(file); // close file handle before renaming

        if was_paused && !all_done {
            let mut guard = self.items.write().await;
            if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                for (idx, seg) in it.segments.iter_mut().enumerate() {
                    seg.downloaded = seg_downloaded[idx].load(Ordering::Relaxed);
                    seg.done = seg_done[idx].load(Ordering::Relaxed);
                }
                it.status = DownloadStatus::Paused;
                it.speed_bps = 0.0;
                it.eta_seconds = None;
            }
        } else if let Some(err_msg) = first_error {
            let mut failed_name = None;
            let mut guard = self.items.write().await;
            if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                for (idx, seg) in it.segments.iter_mut().enumerate() {
                    seg.downloaded = seg_downloaded[idx].load(Ordering::Relaxed);
                    seg.done = seg_done[idx].load(Ordering::Relaxed);
                }
                it.status = DownloadStatus::Error(err_msg.clone());
                it.speed_bps = 0.0;
                it.eta_seconds = None;
                failed_name = Some(it.filename.clone());
            }
            drop(guard);
            if let Some(name) = failed_name {
                if self.notifications_enabled.load(Ordering::Relaxed) {
                    notify::send_notification("Download Error", &format!("{name}: {err_msg}"));
                }
            }
        } else {
            // Rename .part to final path
            let final_path = item.final_path();
            if let Err(e) = std::fs::rename(&part_path, &final_path) {
                self.finish_with_error(&id, format!("Failed to finalize file: {e}"))
                    .await;
                return;
            }

            let mut completed_name = None;
            let mut guard = self.items.write().await;
            if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                for (idx, seg) in it.segments.iter_mut().enumerate() {
                    seg.downloaded = seg_downloaded[idx].load(Ordering::Relaxed);
                    seg.done = true;
                }
                if it.total_size.is_none() {
                    it.total_size = Some(it.downloaded_bytes());
                }
                it.status = DownloadStatus::Completed;
                it.completed_at = Some(Utc::now());
                it.speed_bps = 0.0;
                it.eta_seconds = Some(0);
                completed_name = Some(it.filename.clone());
            }
            drop(guard);
            if let Some(name) = completed_name {
                if self.notifications_enabled.load(Ordering::Relaxed) {
                    notify::send_notification("Download Completed", &name);
                }
                if self.auto_extract_zip.load(Ordering::Relaxed)
                    && final_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
                {
                    let zip_copy = final_path.clone();
                    tokio::task::spawn_blocking(move || auto_extract_zip_file(&zip_copy));
                }
            }
            self.maybe_shutdown_when_done().await;
        }

        self.save_state().await;
    }

    pub async fn maybe_shutdown_when_done(&self) {
        if !self.shutdown_when_done.load(Ordering::Relaxed) {
            return;
        }
        let still_active = {
            let guard = self.items.read().await;
            guard
                .iter()
                .any(|i| matches!(i.status, DownloadStatus::Downloading | DownloadStatus::Queued))
        };
        if !still_active {
            self.shutdown_when_done.store(false, Ordering::Relaxed);
            notify::send_notification(
                "All Downloads Completed",
                "Shutting down computer in 60 seconds (run 'shutdown /a' to cancel).",
            );
            #[cfg(windows)]
            {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("shutdown")
                        .args(["/s", "/t", "60"])
                        .creation_flags(0x0800_0000)
                        .spawn();
                }
            }
            #[cfg(not(windows))]
            {
                let _ = std::process::Command::new("shutdown")
                    .args(["-h", "+1"])
                    .spawn();
            }
        }
    }

    async fn finish_with_error(&self, id: &str, msg: String) {
        self.active_cancels.lock().await.remove(id);
        {
            let mut guard = self.items.write().await;
            if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                it.status = DownloadStatus::Error(msg);
                it.speed_bps = 0.0;
                it.eta_seconds = None;
            }
        }
        self.save_state().await;
    }
}

#[allow(clippy::too_many_arguments)]
async fn download_segment(
    client: Client,
    url: String,
    file: Arc<File>,
    seg: SegmentState,
    supports_ranges: bool,
    dl_counter: Arc<AtomicU64>,
    done_flag: Arc<AtomicBool>,
    cancel_rx: &mut watch::Receiver<bool>,
    limiter: Arc<RateLimiter>,
) -> Result<()> {
    const MAX_RETRIES: u32 = 3;
    let mut attempt = 0;

    loop {
        if *cancel_rx.borrow() {
            return Ok(());
        }

        let current_dl = dl_counter.load(Ordering::Relaxed);
        let start_offset = seg.start + current_dl;

        if supports_ranges && seg.end != u64::MAX && start_offset > seg.end {
            done_flag.store(true, Ordering::Relaxed);
            return Ok(());
        }

        let mut req = client.get(&url);
        if supports_ranges {
            if seg.end == u64::MAX {
                req = req.header(RANGE, format!("bytes={}-", start_offset));
            } else {
                req = req.header(RANGE, format!("bytes={}-{}", start_offset, seg.end));
            }
        } else {
            // Non-resumable single stream: restart from 0
            dl_counter.store(0, Ordering::Relaxed);
        }

        let res = tokio::select! {
            r = req.send() => r,
            _ = cancel_rx.changed() => {
                return Ok(());
            }
        };

        let resp = match res {
            Ok(r) if r.status().is_success() || r.status().as_u16() == 206 => r,
            Ok(r) => {
                attempt += 1;
                if attempt > MAX_RETRIES {
                    return Err(anyhow!("HTTP {}", r.status()));
                }
                tokio::time::sleep(Duration::from_millis(500 * attempt as u64)).await;
                continue;
            }
            Err(e) => {
                attempt += 1;
                if attempt > MAX_RETRIES {
                    return Err(anyhow!("Network error: {e}"));
                }
                tokio::time::sleep(Duration::from_millis(500 * attempt as u64)).await;
                continue;
            }
        };

        let mut write_offset = if supports_ranges { start_offset } else { 0 };
        let mut stream = resp.bytes_stream();

        loop {
            let chunk_opt = tokio::select! {
                c = stream.next() => c,
                _ = cancel_rx.changed() => {
                    return Ok(());
                }
            };

            match chunk_opt {
                Some(Ok(bytes)) => {
                    if bytes.is_empty() {
                        continue;
                    }
                    limiter.acquire(bytes.len()).await;

                    let f_clone = file.clone();
                    let off = write_offset;
                    let len = bytes.len() as u64;

                    let write_res = tokio::task::spawn_blocking(move || write_all_at(&f_clone, &bytes, off))
                        .await
                        .context("Join write task")?;

                    write_res?;
                    write_offset += len;
                    dl_counter.fetch_add(len, Ordering::Relaxed);
                }
                Some(Err(e)) => {
                    attempt += 1;
                    if attempt > MAX_RETRIES {
                        return Err(anyhow!("Stream error: {e}"));
                    }
                    tokio::time::sleep(Duration::from_millis(500 * attempt as u64)).await;
                    break; // retry outer loop from updated dl_counter
                }
                None => {
                    done_flag.store(true, Ordering::Relaxed);
                    return Ok(());
                }
            }
        }
    }
}

/// Parses a `yt-dlp --newline --progress` line like:
/// `[download]  42.3% of  120.50MiB at   4.21MiB/s ETA 00:18`
pub fn parse_ytdlp_progress(line: &str) -> Option<(f32, Option<u64>, Option<f64>, Option<u64>)> {
    let rest = line.trim().strip_prefix("[download]")?.trim();
    let pct_pos = rest.find('%')?;
    let pct_str = rest[..pct_pos].trim().split_whitespace().last()?;
    let pct = pct_str.parse::<f32>().ok()?.clamp(0.0, 100.0);

    let parse_size_token = |tok: &str| -> Option<u64> {
        let t = tok.trim().trim_start_matches('~');
        let split_idx = t
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(t.len());
        let num = t[..split_idx].parse::<f64>().ok()?;
        let unit = t[split_idx..].trim().to_ascii_lowercase();
        let mult = match unit.as_str() {
            "b" | "" => 1.0,
            "kib" | "kb" => 1024.0,
            "mib" | "mb" => 1024.0 * 1024.0,
            "gib" | "gb" => 1024.0 * 1024.0 * 1024.0,
            "tib" | "tb" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
            _ => return None,
        };
        Some((num * mult) as u64)
    };

    let total_opt = rest
        .split(" of ")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .and_then(parse_size_token);

    let speed_opt = rest
        .split(" at ")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .and_then(|s| s.strip_suffix("/s"))
        .and_then(parse_size_token)
        .map(|b| b as f64);

    let eta_opt = rest
        .split(" ETA ")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .and_then(|t| {
            let parts: Vec<u64> = t.split(':').filter_map(|p| p.parse::<u64>().ok()).collect();
            match parts.as_slice() {
                [m, s] => Some(m * 60 + s),
                [h, m, s] => Some(h * 3600 + m * 60 + s),
                _ => None,
            }
        });

    Some((pct, total_opt, speed_opt, eta_opt))
}

fn auto_extract_zip_file(zip_path: &Path) {
    let stem = zip_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("extracted");
    let dest = zip_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(stem);
    let _ = std::fs::create_dir_all(&dest);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let cmd = format!(
            "Expand-Archive -Force -Path '{}' -DestinationPath '{}'",
            zip_path.to_string_lossy().replace('\'', "''"),
            dest.to_string_lossy().replace('\'', "''")
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("unzip")
            .args(["-o"])
            .arg(zip_path)
            .arg("-d")
            .arg(&dest)
            .output();
    }
}

fn write_all_at(file: &File, mut buf: &[u8], mut offset: u64) -> Result<()> {
    #[cfg(windows)]
    use std::os::windows::fs::FileExt;
    #[cfg(unix)]
    use std::os::unix::fs::FileExt;

    while !buf.is_empty() {
        #[cfg(windows)]
        let n = file.seek_write(buf, offset)?;
        #[cfg(unix)]
        let n = file.write_at(buf, offset)?;

        if n == 0 {
            return Err(anyhow!("Failed to write bytes to disk"));
        }
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

fn build_segments(
    total_size: Option<u64>,
    supports_ranges: bool,
    num_threads: usize,
) -> Vec<SegmentState> {
    match total_size {
        Some(total) if supports_ranges && total >= MIN_SEGMENT_SIZE && num_threads > 1 => {
            let count = (num_threads as u64).min(total / MIN_SEGMENT_SIZE).max(1) as usize;
            let chunk = total / count as u64;
            let mut segments = Vec::with_capacity(count);
            for i in 0..count {
                let start = i as u64 * chunk;
                let end = if i == count - 1 {
                    total - 1
                } else {
                    (i as u64 + 1) * chunk - 1
                };
                segments.push(SegmentState {
                    id: i,
                    start,
                    end,
                    downloaded: 0,
                    done: false,
                });
            }
            segments
        }
        Some(total) if total > 0 => vec![SegmentState {
            id: 0,
            start: 0,
            end: total - 1,
            downloaded: 0,
            done: false,
        }],
        _ => vec![SegmentState {
            id: 0,
            start: 0,
            end: u64::MAX,
            downloaded: 0,
            done: false,
        }],
    }
}

fn parse_content_disposition(header: &str) -> Option<String> {
    for part in header.split(';') {
        let trimmed = part.trim();
        if let Some(rest) = trimmed.strip_prefix("filename*=") {
            if let Some((_, val)) = rest.split_once("''") {
                let decoded = val.trim_matches('"').replace("%20", " ");
                if !decoded.is_empty() {
                    return Some(decoded);
                }
            }
        }
        if let Some(rest) = trimmed.strip_prefix("filename=") {
            let cleaned = rest.trim_matches('"').trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

fn extract_filename_from_url(raw_url: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        if let Some(segments) = parsed.path_segments() {
            if let Some(last) = segments.filter(|s| !s.is_empty()).last() {
                return last.to_string();
            }
        }
    }
    format!("download_{}", Utc::now().format("%Y%m%d_%H%M%S"))
}

fn sanitize_filename(name: &str) -> String {
    let invalid = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let cleaned: String = name
        .chars()
        .map(|c| if invalid.contains(&c) || c.is_control() { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "download.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

fn ensure_unique_filename(dir: &Path, filename: &str) -> String {
    let candidate = dir.join(filename);
    let part = dir.join(format!("{filename}.rustidm.part"));
    if !candidate.exists() && !part.exists() {
        return filename.to_string();
    }

    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);
    let ext = path.extension().and_then(|e| e.to_str());

    for idx in 1..1000 {
        let new_name = match ext {
            Some(e) => format!("{stem} ({idx}).{e}"),
            None => format!("{stem} ({idx})"),
        };
        let cand = dir.join(&new_name);
        let cand_part = dir.join(format!("{new_name}.rustidm.part"));
        if !cand.exists() && !cand_part.exists() {
            return new_name;
        }
    }
    format!("{}_{}", Utc::now().timestamp(), filename)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_segments_multi() {
        let segs = build_segments(Some(10 * 1024 * 1024), true, 8);
        assert_eq!(segs.len(), 8);
        assert_eq!(segs[0].start, 0);
        assert_eq!(segs[7].end, 10 * 1024 * 1024 - 1);
        let total: u64 = segs.iter().map(|s| s.total_len()).sum();
        assert_eq!(total, 10 * 1024 * 1024);
    }

    #[test]
    fn test_build_segments_no_range() {
        let segs = build_segments(Some(5 * 1024 * 1024), false, 8);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].start, 0);
        assert_eq!(segs[0].end, 5 * 1024 * 1024 - 1);
    }

    #[test]
    fn test_parse_content_disposition() {
        assert_eq!(
            parse_content_disposition("attachment; filename=\"ubuntu-24.04.iso\""),
            Some("ubuntu-24.04.iso".to_string())
        );
        assert_eq!(
            parse_content_disposition("attachment; filename*=UTF-8''my%20file.zip"),
            Some("my file.zip".to_string())
        );
    }

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("my:file*name?.zip"), "my_file_name_.zip");
    }

    #[test]
    fn test_is_torrent_source() {
        assert!(is_torrent_source("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567"));
        assert!(is_torrent_source("https://example.com/ubuntu.torrent"));
        assert!(is_torrent_source("https://example.com/ubuntu.torrent?token=abc"));
        assert!(is_torrent_source(r"C:\Users\me\Downloads\file.torrent"));
        assert!(!is_torrent_source("https://example.com/file.zip"));
        assert!(!is_torrent_source("https://example.com/torrent-guide.html"));
    }

    #[test]
    fn test_extract_torrent_display_name() {
        let magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=Ubuntu+24.04";
        assert_eq!(
            DownloadManager::extract_torrent_display_name(magnet, None),
            "Ubuntu 24.04"
        );
        assert_eq!(
            DownloadManager::extract_torrent_display_name(r"C:\tmp\my_archive.torrent", None),
            "my_archive"
        );
        assert_eq!(
            DownloadManager::extract_torrent_display_name(magnet, Some("Custom Name".to_string())),
            "Custom Name"
        );
    }

    #[test]
    fn test_torrent_downloaded_bytes_override() {
        let item = DownloadItem {
            id: "t1".into(),
            url: "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567".into(),
            filename: "sample".into(),
            save_dir: PathBuf::from("."),
            total_size: Some(1000),
            supports_ranges: true,
            num_threads: 1,
            segments: vec![],
            status: DownloadStatus::Downloading,
            created_at: Utc::now(),
            completed_at: None,
            kind: DownloadKind::Torrent,
            downloaded_override: 250,
            info_hash: None,
            speed_bps: 0.0,
            upload_speed_bps: 0.0,
            peers: 3,
            eta_seconds: None,
        };
        assert!(item.is_torrent());
        assert_eq!(item.downloaded_bytes(), 250);
        assert!((item.progress() - 0.25).abs() < 1e-6);
    }

    #[test]
    fn test_media_format_ytdlp_args() {
        assert_eq!(MediaFormat::ALL.len(), 18);
        assert!(MediaFormat::Best.ytdlp_args().is_empty());
        assert!(MediaFormat::Mp4_12k.ytdlp_args().contains(&"bestvideo[height<=6480]+bestaudio/best[height<=6480]"));
        assert!(MediaFormat::Mp4_8k.ytdlp_args().contains(&"bestvideo[height<=4320]+bestaudio/best[height<=4320]"));
        assert!(MediaFormat::Mp4_4k.ytdlp_args().contains(&"bestvideo[height<=2160]+bestaudio/best[height<=2160]"));
        assert!(MediaFormat::Mp4_144p.ytdlp_args().contains(&"bestvideo[height<=144]+bestaudio/best[height<=144]"));
        assert!(MediaFormat::MkvBest.ytdlp_args().contains(&"mkv"));
        assert!(MediaFormat::WebmBest.ytdlp_args().contains(&"webm"));
        assert!(MediaFormat::Mp3Audio.ytdlp_args().contains(&"mp3"));
        assert!(MediaFormat::FlacAudio.ytdlp_args().contains(&"flac"));
        assert!(MediaFormat::WavAudio.ytdlp_args().contains(&"wav"));
        assert!(MediaFormat::OpusAudio.ytdlp_args().contains(&"opus"));
    }

    #[test]
    fn test_parse_ytdlp_progress() {
        let line = "[download]  42.3% of  100.00MiB at   4.00MiB/s ETA 00:18";
        let (pct, tot, spd, eta) = parse_ytdlp_progress(line).unwrap();
        assert!((pct - 42.3).abs() < 0.01);
        assert_eq!(tot, Some(100 * 1024 * 1024));
        assert_eq!(spd, Some((4 * 1024 * 1024) as f64));
        assert_eq!(eta, Some(18));
        assert!(parse_ytdlp_progress("some random log line").is_none());
    }

    #[test]
    fn test_is_within_schedule() {
        assert!(DownloadManager::is_within_schedule(10, 8, 18));
        assert!(!DownloadManager::is_within_schedule(18, 8, 18));
        assert!(!DownloadManager::is_within_schedule(7, 8, 18));
        // Overnight wrap: 23:00 -> 06:00
        assert!(DownloadManager::is_within_schedule(23, 23, 6));
        assert!(DownloadManager::is_within_schedule(2, 23, 6));
        assert!(!DownloadManager::is_within_schedule(12, 23, 6));
        // Same start/end means always allowed
        assert!(DownloadManager::is_within_schedule(14, 0, 0));
    }

    #[test]
    fn test_is_ftp_url() {
        assert!(DownloadManager::is_ftp_url("ftp://ftp.example.com/file.iso"));
        assert!(DownloadManager::is_ftp_url("FTPS://secure.example.com/a.zip"));
        assert!(!DownloadManager::is_ftp_url("https://example.com/file.iso"));
        assert!(!DownloadManager::is_ftp_url("magnet:?xt=urn:btih:abc"));
    }

    #[test]
    fn test_import_downloads_json_invalid_and_empty() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mgr = DownloadManager::new(rt.handle().clone());
        assert_eq!(mgr.import_downloads_json("not valid json".into()), 0);
        assert_eq!(mgr.import_downloads_json("[]".into()), 0);
    }
}
