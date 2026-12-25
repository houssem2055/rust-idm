use crate::models::{DownloadItem, DownloadStatus, SegmentState};
use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::header::{ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use reqwest::Client;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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

#[derive(Clone)]
pub struct DownloadManager {
    pub items: Arc<RwLock<Vec<DownloadItem>>>,
    active_cancels: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    client: Client,
    runtime: Handle,
    state_path: PathBuf,
    pub speed_limit_kbps: Arc<AtomicU64>,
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
            .user_agent("RustIDM/0.1 (Multi-Segment Download Manager)")
            .connect_timeout(Duration::from_secs(20))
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
            client,
            runtime,
            state_path,
            speed_limit_kbps,
            rate_limiter,
        }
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
        let mgr = self.clone();
        let threads = num_threads.clamp(1, 16);
        self.runtime.spawn(async move {
            if let Err(e) = mgr
                .add_download_async(url, save_dir, custom_filename, threads)
                .await
            {
                eprintln!("Failed to add download: {e:#}");
            }
        });
    }

    async fn add_download_async(
        &self,
        url: String,
        save_dir: PathBuf,
        custom_filename: Option<String>,
        num_threads: usize,
    ) -> Result<()> {
        let _ = std::fs::create_dir_all(&save_dir);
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
                    speed_bps: 0.0,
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
        let filename = ensure_unique_filename(&save_dir, &sanitize_filename(&raw_name));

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
            speed_bps: 0.0,
            eta_seconds: None,
        };

        let id = item.id.clone();
        self.items.write().await.insert(0, item);
        self.save_state().await;
        self.start_download(id);
        Ok(())
    }

    async fn probe_url(&self, url: &str) -> Result<ProbeInfo> {
        let mut total_size: Option<u64> = None;
        let mut supports_ranges = false;
        let mut filename: Option<String> = None;

        // 1. Try HEAD request
        if let Ok(resp) = self.client.head(url).send().await {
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
            mgr.run_download(id).await;
        });
    }

    pub fn pause_download(&self, id: &str) {
        let id = id.to_string();
        let mgr = self.clone();
        self.runtime.spawn(async move {
            if let Some(tx) = mgr.active_cancels.lock().await.get(&id) {
                let _ = tx.send(true);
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

    pub fn remove_download(&self, id: &str, delete_file: bool) {
        let id = id.to_string();
        let mgr = self.clone();
        self.runtime.spawn(async move {
            if let Some(tx) = mgr.active_cancels.lock().await.remove(&id) {
                let _ = tx.send(true);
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
                    tokio::time::sleep(Duration::from_millis(250)).await;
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
                    if tick_count % 8 == 0 {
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
            let client = self.client.clone();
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
            let mut guard = self.items.write().await;
            if let Some(it) = guard.iter_mut().find(|i| i.id == id) {
                for (idx, seg) in it.segments.iter_mut().enumerate() {
                    seg.downloaded = seg_downloaded[idx].load(Ordering::Relaxed);
                    seg.done = seg_done[idx].load(Ordering::Relaxed);
                }
                it.status = DownloadStatus::Error(err_msg);
                it.speed_bps = 0.0;
                it.eta_seconds = None;
            }
        } else {
            // Rename .part to final path
            let final_path = item.final_path();
            if let Err(e) = std::fs::rename(&part_path, &final_path) {
                self.finish_with_error(&id, format!("Failed to finalize file: {e}"))
                    .await;
                return;
            }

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
            }
        }

        self.save_state().await;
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
}
