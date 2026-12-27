use rust_idm::engine::DownloadManager;
use rust_idm::i18n::{shape_rtl_for_egui, tr as raw_tr, Lang};

fn tr(lang: Lang, key: &str) -> String {
    let s = raw_tr(lang, key);
    if lang.is_rtl() {
        shape_rtl_for_egui(s)
    } else {
        s.to_string()
    }
}

fn lang_display_label(lang: Lang) -> String {
    if lang.is_rtl() {
        shape_rtl_for_egui(lang.label())
    } else {
        lang.label().to_string()
    }
}
use rust_idm::models::{
    format_bytes, format_eta, format_speed, is_torrent_source, DownloadItem, DownloadStatus,
    MediaFormat,
};
use rust_idm::server::{PendingDownload, LISTEN_PORT};
use rust_idm::updater::{self, UpdateInfo, CURRENT_VERSION};
use crate::TrayHandles;
use eframe::egui;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// Figma Design System Color Tokens
const BG_APP: egui::Color32 = egui::Color32::from_rgb(15, 17, 26);
const BG_SIDEBAR: egui::Color32 = egui::Color32::from_rgb(20, 24, 36);
const BG_SURFACE: egui::Color32 = egui::Color32::from_rgb(26, 31, 46);
const BG_CARD: egui::Color32 = egui::Color32::from_rgb(32, 38, 56);
const BORDER_SUBTLE: egui::Color32 = egui::Color32::from_rgb(48, 56, 80);
const ACCENT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(59, 130, 246);
const ACCENT_CYAN: egui::Color32 = egui::Color32::from_rgb(34, 211, 238);
const ACCENT_TORRENT: egui::Color32 = egui::Color32::from_rgb(139, 92, 246);
const STATUS_SUCCESS: egui::Color32 = egui::Color32::from_rgb(16, 185, 129);
const STATUS_WARNING: egui::Color32 = egui::Color32::from_rgb(245, 158, 11);
const STATUS_ERROR: egui::Color32 = egui::Color32::from_rgb(239, 68, 68);
const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(241, 245, 249);
const TEXT_SECONDARY: egui::Color32 = egui::Color32::from_rgb(148, 163, 184);

const DOWNLOADABLE_EXTS: &[&str] = &[
    ".zip", ".rar", ".7z", ".tar", ".gz", ".xz", ".bz2", ".exe", ".msi", ".iso", ".img", ".dmg",
    ".apk", ".mp4", ".mkv", ".avi", ".mov", ".webm", ".mp3", ".flac", ".wav", ".pdf", ".bin",
    ".torrent",
];

pub fn apply_figma_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_APP;
    visuals.window_fill = BG_SIDEBAR;
    visuals.extreme_bg_color = BG_SURFACE;
    visuals.faint_bg_color = BG_CARD;

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(8.0);

    visuals.widgets.inactive.bg_fill = BG_SURFACE;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);

    visuals.widgets.hovered.bg_fill = BG_CARD;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT_PRIMARY);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.rounding = egui::Rounding::same(8.0);

    visuals.widgets.active.bg_fill = ACCENT_PRIMARY;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
    visuals.widgets.active.rounding = egui::Rounding::same(8.0);

    visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(59, 130, 246, 70);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT_PRIMARY);

    ctx.set_visuals(visuals);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppTheme {
    Dark,
    Oled,
    Light,
}

impl AppTheme {
    fn next(self) -> Self {
        match self {
            AppTheme::Dark => AppTheme::Oled,
            AppTheme::Oled => AppTheme::Light,
            AppTheme::Light => AppTheme::Dark,
        }
    }

    fn label(self) -> &'static str {
        match self {
            AppTheme::Dark => "🌙 Dark",
            AppTheme::Oled => "⬛ OLED",
            AppTheme::Light => "☀ Light",
        }
    }
}

fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    match theme {
        AppTheme::Dark => apply_figma_theme(ctx),
        AppTheme::Oled => {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = egui::Color32::BLACK;
            visuals.window_fill = egui::Color32::from_rgb(8, 8, 12);
            visuals.extreme_bg_color = egui::Color32::from_rgb(14, 14, 20);
            visuals.faint_bg_color = egui::Color32::from_rgb(18, 18, 26);
            visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(14, 14, 20);
            visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);
            ctx.set_visuals(visuals);
        }
        AppTheme::Light => {
            let mut visuals = egui::Visuals::light();
            visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);
            visuals.widgets.hovered.rounding = egui::Rounding::same(8.0);
            visuals.widgets.active.rounding = egui::Rounding::same(8.0);
            ctx.set_visuals(visuals);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortBy {
    Newest,
    Name,
    Size,
    Speed,
    Progress,
}

impl SortBy {
    const ALL: &'static [SortBy] = &[
        SortBy::Newest,
        SortBy::Name,
        SortBy::Size,
        SortBy::Speed,
        SortBy::Progress,
    ];

    fn label(self) -> &'static str {
        match self {
            SortBy::Newest => "Newest",
            SortBy::Name => "Name (A–Z)",
            SortBy::Size => "Size",
            SortBy::Speed => "Speed",
            SortBy::Progress => "Progress",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CategoryFilter {
    All,
    Downloading,
    Torrents,
    Paused,
    Completed,
    Errors,
}

pub struct RustIdmApp {
    manager: DownloadManager,
    auto_capture_enabled: Arc<AtomicBool>,
    server_online: Arc<AtomicBool>,
    is_visible_flag: Arc<AtomicBool>,
    confirm_before_download: Arc<AtomicBool>,
    pending_queue: Arc<Mutex<Vec<PendingDownload>>>,
    api_pin: Arc<Mutex<Option<String>>>,
    api_pin_input: String,
    proxy_input: String,
    has_backup: bool,
    _tray_handles: Option<TrayHandles>,
    minimize_to_tray: bool,
    deep_sleep_trimmed: bool,
    run_on_startup: bool,
    allow_exit: bool,
    selected_id: Option<String>,
    selected_ids: HashSet<String>,
    filter: CategoryFilter,
    sort_by: SortBy,
    search_query: String,

    // Clipboard Monitor
    clipboard: Option<arboard::Clipboard>,
    clipboard_monitor: bool,
    last_clipboard: String,
    last_clip_check: Instant,
    clipboard_banner_url: Option<String>,
    protocol_status: Option<String>,
    cached_mobile_url: String,
    lang: Lang,
    fonts_loaded: bool,
    heavy_fonts_loaded: bool,
    theme: AppTheme,

    // Add URL modal state
    show_add_modal: bool,
    new_url: String,
    new_filename: String,
    new_save_dir: PathBuf,
    new_threads: usize,
    new_media_format: MediaFormat,
    url_error: Option<String>,

    // Delete confirmation
    confirm_delete_id: Option<String>,
    confirm_delete_bulk: Vec<String>,
    delete_disk_file: bool,

    // Incoming download confirmation modal
    pending_modal: Option<PendingDownload>,
    pending_filename_input: String,
    pending_media_format: MediaFormat,

    // Auto-updater
    available_update: Arc<Mutex<Option<UpdateInfo>>>,
    update_status: Arc<Mutex<Option<String>>>,
    update_dismissed: bool,

    // Cached per-format estimated video sizes (from yt-dlp -J)
    format_sizes: Arc<Mutex<HashMap<MediaFormat, u64>>>,
    format_sizes_url: String,
    format_sizes_loading: Arc<AtomicBool>,

    // File verification (SHA-256 / Defender scan) result
    verify_result: Arc<Mutex<Option<(String, String)>>>,
    expected_sha256: String,

    // Live speed graph history (last 60 samples)
    speed_history: VecDeque<f64>,
    last_speed_sample: Instant,
    show_speed_graph: bool,

    // Batch URL modal & Refresh expired link modal
    show_batch_modal: bool,
    show_qr_modal: bool,
    show_shortcuts_modal: bool,
    show_status_modal: bool,
    status_cache: Option<Vec<(&'static str, bool)>>,
    show_settings_modal: bool,
    compact_view: bool,
    sidebar_collapsed: bool,
    torrent_files_search: String,
    ui_scale: f32,
    focus_search: bool,
    toasts: Vec<(String, Instant)>,
    torrent_files_modal: Option<(String, Vec<rust_idm::engine::TorrentFileEntry>)>,
    batch_urls_text: String,
    refresh_link_id: Option<String>,
    refresh_link_url: String,
}

impl RustIdmApp {
    pub fn new(
        manager: DownloadManager,
        auto_capture_enabled: Arc<AtomicBool>,
        server_online: Arc<AtomicBool>,
        is_visible_flag: Arc<AtomicBool>,
        tray_handles: Option<TrayHandles>,
        confirm_before_download: Arc<AtomicBool>,
        pending_queue: Arc<Mutex<Vec<PendingDownload>>>,
        api_pin: Arc<Mutex<Option<String>>>,
    ) -> Self {
        let default_dir = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));
        let mut clipboard = arboard::Clipboard::new().ok();
        let initial_clip = clipboard
            .as_mut()
            .and_then(|cb| cb.get_text().ok())
            .unwrap_or_default();
        let available_update = Arc::new(Mutex::new(None));
        let update_status = Arc::new(Mutex::new(None));
        spawn_update_check(
            available_update.clone(),
            update_status.clone(),
            manager.notifications_enabled.clone(),
            false,
        );

        manager.start_scheduler_loop();
        Self {
            manager,
            auto_capture_enabled,
            server_online,
            is_visible_flag,
            confirm_before_download,
            pending_queue,
            api_pin,
            api_pin_input: String::new(),
            proxy_input: String::new(),
            has_backup: rust_idm::updater::has_backup_exe(),
            _tray_handles: tray_handles,
            minimize_to_tray: true,
            deep_sleep_trimmed: false,
            run_on_startup: is_startup_enabled(),
            allow_exit: false,
            selected_id: None,
            selected_ids: HashSet::new(),
            filter: CategoryFilter::All,
            sort_by: SortBy::Newest,
            search_query: String::new(),
            clipboard,
            clipboard_monitor: true,
            last_clipboard: initial_clip,
            last_clip_check: Instant::now(),
            clipboard_banner_url: None,
            protocol_status: None,
            cached_mobile_url: rust_idm::server::mobile_remote_url(),
            lang: load_saved_lang(),
            fonts_loaded: false,
            heavy_fonts_loaded: false,
            theme: AppTheme::Dark,
            show_add_modal: false,
            new_url: String::new(),
            new_filename: String::new(),
            new_save_dir: default_dir,
            new_threads: 8,
            new_media_format: MediaFormat::Best,
            url_error: None,
            confirm_delete_id: None,
            confirm_delete_bulk: Vec::new(),
            delete_disk_file: false,
            pending_modal: None,
            pending_filename_input: String::new(),
            pending_media_format: MediaFormat::Best,
            available_update,
            update_status,
            update_dismissed: false,
            format_sizes: Arc::new(Mutex::new(HashMap::new())),
            format_sizes_url: String::new(),
            format_sizes_loading: Arc::new(AtomicBool::new(false)),
            verify_result: Arc::new(Mutex::new(None)),
            expected_sha256: String::new(),
            speed_history: VecDeque::with_capacity(60),
            last_speed_sample: Instant::now(),
            show_speed_graph: false,
            show_batch_modal: false,
            show_qr_modal: false,
            show_shortcuts_modal: false,
            show_status_modal: false,
            status_cache: None,
            show_settings_modal: false,
            compact_view: false,
            sidebar_collapsed: false,
            torrent_files_search: String::new(),
            ui_scale: 1.0,
            focus_search: false,
            toasts: Vec::new(),
            torrent_files_modal: None,
            batch_urls_text: String::new(),
            refresh_link_id: None,
            refresh_link_url: String::new(),
        }
    }

    fn handle_tray_and_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_exit && self.minimize_to_tray
        {
            self.is_visible_flag.store(false, Ordering::Relaxed);
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            trim_working_set();
        }
    }

    fn poll_clipboard(&mut self) {
        if !self.clipboard_monitor || !self.is_visible_flag.load(Ordering::Relaxed) {
            return;
        }
        if self.last_clip_check.elapsed() < Duration::from_millis(2500) {
            return;
        }
        self.last_clip_check = Instant::now();

        if let Some(cb) = self.clipboard.as_mut() {
            if let Ok(text) = cb.get_text() {
                let trimmed = text.trim();
                if !trimmed.is_empty() && trimmed != self.last_clipboard {
                    self.last_clipboard = trimmed.to_string();
                    if is_downloadable_url(trimmed) {
                        self.clipboard_banner_url = Some(trimmed.to_string());
                    }
                }
            }
        }
    }

    fn filtered_items<'a>(&self, items: &'a [DownloadItem]) -> Vec<&'a DownloadItem> {
        let q = self.search_query.trim().to_lowercase();
        let mut out: Vec<&'a DownloadItem> = items
            .iter()
            .filter(|it| match self.filter {
                CategoryFilter::All => true,
                CategoryFilter::Downloading => {
                    matches!(it.status, DownloadStatus::Downloading | DownloadStatus::Queued)
                }
                CategoryFilter::Torrents => it.is_torrent(),
                CategoryFilter::Paused => it.status == DownloadStatus::Paused,
                CategoryFilter::Completed => it.status == DownloadStatus::Completed,
                CategoryFilter::Errors => matches!(it.status, DownloadStatus::Error(_)),
            })
            .filter(|it| {
                q.is_empty()
                    || it.filename.to_lowercase().contains(&q)
                    || it.url.to_lowercase().contains(&q)
            })
            .collect();

        match self.sort_by {
            SortBy::Newest => {}
            SortBy::Name => out.sort_by(|a, b| {
                a.filename
                    .to_lowercase()
                    .cmp(&b.filename.to_lowercase())
            }),
            SortBy::Size => out.sort_by(|a, b| {
                b.total_size
                    .unwrap_or(0)
                    .cmp(&a.total_size.unwrap_or(0))
            }),
            SortBy::Speed => out.sort_by(|a, b| {
                b.speed_bps
                    .partial_cmp(&a.speed_bps)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            SortBy::Progress => out.sort_by(|a, b| {
                b.progress()
                    .partial_cmp(&a.progress())
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
        }
        out
    }
}

impl eframe::App for RustIdmApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray_and_close(ctx);

        // Deep Sleep when hidden in tray: skip all egui layout/rendering,
        // trim unused RAM pages once, and yield to the OS scheduler.
        if !self.is_visible_flag.load(Ordering::Relaxed) {
            if !self.deep_sleep_trimmed {
                self.deep_sleep_trimmed = true;
                trim_working_set();
            }
            std::thread::sleep(Duration::from_millis(1000));
            return;
        }
        self.deep_sleep_trimmed = false;

        self.poll_clipboard();

        // Load lightweight core Unicode fallback (Arabic/Urdu/Persian/Latin/Cyrillic) at startup
        // to keep GUI RAM low (~90 MB); load heavy CJK/Indic fonts only when selected.
        let needs_heavy = matches!(
            self.lang,
            Lang::Zh | Lang::Ja | Lang::Ko | Lang::Hi | Lang::Bn
        );
        if !self.fonts_loaded || (needs_heavy && !self.heavy_fonts_loaded) {
            install_unicode_fallback_font(ctx, needs_heavy);
            self.fonts_loaded = true;
            if needs_heavy {
                self.heavy_fonts_loaded = true;
            }
        }
        let lang = self.lang;

        // Pull next incoming download awaiting user approval
        if self.pending_modal.is_none() {
            if let Ok(mut q) = self.pending_queue.lock() {
                if !q.is_empty() {
                    let next = q.remove(0);
                    self.pending_filename_input = next.filename.clone().unwrap_or_default();
                    self.pending_modal = Some(next);
                }
            }
        }

        let items_snapshot = self.manager.items.blocking_read().clone();
        let any_active = items_snapshot
            .iter()
            .any(|i| matches!(i.status, DownloadStatus::Downloading | DownloadStatus::Queued));

        let is_visible = self.is_visible_flag.load(Ordering::Relaxed);
        if is_visible {
            if any_active {
                ctx.request_repaint_after(Duration::from_millis(250));
            } else if self.clipboard_monitor {
                ctx.request_repaint_after(Duration::from_millis(2500));
            }
        }

        // Drag & Drop support: drop .torrent files directly onto the window
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for path in dropped {
            let p_str = path.to_string_lossy().to_string();
            if is_torrent_source(&p_str) {
                self.manager
                    .add_torrent(p_str, self.new_save_dir.clone(), None);
            }
        }

        let selected_item = self
            .selected_id
            .as_ref()
            .and_then(|id| items_snapshot.iter().find(|i| &i.id == id))
            .cloned();

        // Keep selected_ids in sync with existing items
        self.selected_ids
            .retain(|id| items_snapshot.iter().any(|i| &i.id == id));

        let selected_items: Vec<&DownloadItem> = items_snapshot
            .iter()
            .filter(|i| self.selected_ids.contains(&i.id))
            .collect();
        let multi_count = selected_items.len();

        let filtered_ids: Vec<String> = self
            .filtered_items(&items_snapshot)
            .iter()
            .map(|i| i.id.clone())
            .collect();

        // Keyboard shortcuts: Ctrl+N (Add URL), Ctrl+A (Select All), Ctrl+F (Search), Delete, Space, F1 (Help)
        if !ctx.wants_keyboard_input() {
            if ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::N)) {
                self.show_add_modal = true;
                self.url_error = None;
            }
            if ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::F)) {
                self.focus_search = true;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
                self.show_shortcuts_modal = !self.show_shortcuts_modal;
            }
            if ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::A)) {
                for id in &filtered_ids {
                    self.selected_ids.insert(id.clone());
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !self.selected_ids.is_empty() {
                if self.selected_ids.len() > 1 {
                    self.confirm_delete_bulk = self.selected_ids.iter().cloned().collect();
                    self.confirm_delete_id = None;
                } else {
                    self.confirm_delete_id = self.selected_ids.iter().next().cloned();
                    self.confirm_delete_bulk.clear();
                }
                self.delete_disk_file = false;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                if let Some(it) = &selected_item {
                    if it.status == DownloadStatus::Downloading {
                        self.manager.pause_download(&it.id);
                    } else if matches!(
                        it.status,
                        DownloadStatus::Paused | DownloadStatus::Error(_) | DownloadStatus::Queued
                    ) {
                        self.manager.start_download(it.id.clone());
                    }
                }
            }
        }

        // Top Toolbar (Figma Design)
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                    .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [28.0, 32.0],
                            egui::Button::new(if self.sidebar_collapsed { "▶" } else { "◀" }),
                        )
                        .on_hover_text(if self.sidebar_collapsed {
                            "Expand Sidebar"
                        } else {
                            "Collapse Sidebar"
                        })
                        .clicked()
                    {
                        self.sidebar_collapsed = !self.sidebar_collapsed;
                    }
                    ui.add_space(4.0);
                    let add_btn = egui::Button::new(
                        egui::RichText::new(tr(lang, "add_url"))
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(ACCENT_PRIMARY)
                    .rounding(8.0);
                    if ui.add_sized([104.0, 32.0], add_btn).clicked() {
                        self.show_add_modal = true;
                        self.url_error = None;
                    }

                    ui.add_space(4.0);

                    let torrent_btn = egui::Button::new(
                        egui::RichText::new(tr(lang, "add_torrent"))
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(ACCENT_TORRENT)
                    .rounding(8.0);
                    if ui
                        .add_sized([96.0, 32.0], torrent_btn)
                        .on_hover_text("Open a local .torrent file to start downloading")
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Torrent Files", &["torrent"])
                            .pick_file()
                        {
                            self.manager.add_torrent(
                                path.to_string_lossy().to_string(),
                                self.new_save_dir.clone(),
                                None,
                            );
                        }
                    }

                    ui.add_space(4.0);

                    if ui
                        .add_sized([74.0, 32.0], egui::Button::new("📋 Batch"))
                        .on_hover_text("Add multiple URLs at once (or import a .txt list)")
                        .clicked()
                    {
                        self.show_batch_modal = true;
                    }

                    ui.add_space(4.0);

                    let can_resume = selected_items.iter().any(|i| {
                        matches!(
                            i.status,
                            DownloadStatus::Paused | DownloadStatus::Error(_) | DownloadStatus::Queued
                        )
                    });
                    let can_pause = selected_items
                        .iter()
                        .any(|i| i.status == DownloadStatus::Downloading);
                    let has_sel = multi_count > 0;
                    let all_filtered_selected = !filtered_ids.is_empty()
                        && filtered_ids.iter().all(|id| self.selected_ids.contains(id));

                    let select_all_label = if all_filtered_selected {
                        format!("☐ {}", tr(lang, "select_none"))
                    } else {
                        format!("☑ {}", tr(lang, "select_all"))
                    };
                    if ui
                        .add_enabled(
                            !filtered_ids.is_empty(),
                            egui::Button::new(select_all_label).min_size([72.0, 32.0].into()),
                        )
                        .on_hover_text("Select / deselect all visible downloads")
                        .clicked()
                    {
                        if all_filtered_selected {
                            for id in &filtered_ids {
                                self.selected_ids.remove(id);
                            }
                        } else {
                            for id in &filtered_ids {
                                self.selected_ids.insert(id.clone());
                            }
                            if self.selected_id.is_none() {
                                self.selected_id = filtered_ids.first().cloned();
                            }
                        }
                    }

                    let resume_label = if multi_count > 1 {
                        format!("▶ {} ({multi_count})", tr(lang, "resume"))
                    } else {
                        format!("▶ {}", tr(lang, "resume"))
                    };
                    if ui
                        .add_enabled(
                            can_resume,
                            egui::Button::new(resume_label).min_size([84.0, 32.0].into()),
                        )
                        .clicked()
                    {
                        let ids: Vec<String> = selected_items
                            .iter()
                            .filter(|i| {
                                matches!(
                                    i.status,
                                    DownloadStatus::Paused
                                        | DownloadStatus::Error(_)
                                        | DownloadStatus::Queued
                                )
                            })
                            .map(|i| i.id.clone())
                            .collect();
                        for id in ids {
                            self.manager.start_download(id);
                        }
                    }

                    let pause_label = if multi_count > 1 {
                        format!("⏸ {} ({multi_count})", tr(lang, "pause"))
                    } else {
                        format!("⏸ {}", tr(lang, "pause"))
                    };
                    if ui
                        .add_enabled(
                            can_pause,
                            egui::Button::new(pause_label).min_size([80.0, 32.0].into()),
                        )
                        .clicked()
                    {
                        let ids: Vec<String> = selected_items
                            .iter()
                            .filter(|i| i.status == DownloadStatus::Downloading)
                            .map(|i| i.id.clone())
                            .collect();
                        for id in ids {
                            self.manager.pause_download(&id);
                        }
                    }

                    let delete_label = if multi_count > 1 {
                        format!("🗑 {} ({multi_count})", tr(lang, "delete"))
                    } else {
                        format!("🗑 {}", tr(lang, "delete"))
                    };
                    if ui
                        .add_enabled(
                            has_sel,
                            egui::Button::new(delete_label).min_size([80.0, 32.0].into()),
                        )
                        .clicked()
                    {
                        if multi_count > 1 {
                            self.confirm_delete_bulk =
                                selected_items.iter().map(|i| i.id.clone()).collect();
                            self.confirm_delete_id = None;
                        } else if let Some(it) = selected_items.first() {
                            self.confirm_delete_id = Some(it.id.clone());
                            self.confirm_delete_bulk.clear();
                        }
                        self.delete_disk_file = false;
                    }

                    if ui
                        .add_enabled(
                            selected_item.is_some(),
                            egui::Button::new(format!("📂 {}", tr(lang, "folder")))
                                .min_size([80.0, 32.0].into()),
                        )
                        .clicked()
                    {
                        if let Some(it) = &selected_item {
                            open_folder(&it.save_dir);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(self.theme.label())
                            .on_hover_text("Switch theme (Dark / OLED / Light)")
                            .clicked()
                        {
                            self.theme = self.theme.next();
                            apply_theme(ctx, self.theme);
                        }
                        ui.add_space(4.0);
                        egui::ComboBox::from_id_salt("lang_selector")
                            .width(64.0)
                            .selected_text(self.lang.code().to_uppercase())
                            .show_ui(ui, |ui| {
                                for &l in Lang::ALL {
                                    if ui
                                        .selectable_label(self.lang == l, lang_display_label(l))
                                        .clicked()
                                    {
                                        self.lang = l;
                                        save_lang(l);
                                        let needs_heavy = matches!(
                                            l,
                                            Lang::Zh | Lang::Ja | Lang::Ko | Lang::Hi | Lang::Bn
                                        );
                                        if needs_heavy && !self.heavy_fonts_loaded {
                                            install_unicode_fallback_font(ctx, true);
                                            self.heavy_fonts_loaded = true;
                                        }
                                    }
                                }
                            });
                        ui.add_space(6.0);
                        let current_limit = self.manager.speed_limit_kbps.load(Ordering::Relaxed);
                        let label = match current_limit {
                            0 => "Unlimited".to_string(),
                            k if k >= 1024 => format!("{} MB/s", k / 1024),
                            k => format!("{} KB/s", k),
                        };
                        egui::ComboBox::from_id_salt("speed_limit")
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                let presets = [
                                    (0u64, "Unlimited"),
                                    (512, "512 KB/s"),
                                    (1024, "1 MB/s"),
                                    (5120, "5 MB/s"),
                                    (10240, "10 MB/s"),
                                ];
                                for (val, text) in presets {
                                    if ui
                                        .selectable_label(current_limit == val, text)
                                        .clicked()
                                    {
                                        self.manager
                                            .speed_limit_kbps
                                            .store(val, Ordering::Relaxed);
                                    }
                                }
                            });
                        ui.add_space(6.0);
                        let online = self.server_online.load(Ordering::Relaxed);
                        let enabled = self.auto_capture_enabled.load(Ordering::Relaxed);
                        let (pill_text, pill_color) = if !online {
                            (format!("○ {LISTEN_PORT}"), STATUS_ERROR)
                        } else if enabled {
                            (format!("● ON · {LISTEN_PORT}"), STATUS_SUCCESS)
                        } else {
                            (format!("⏸ {LISTEN_PORT}"), STATUS_WARNING)
                        };
                        let pill_btn = egui::Button::new(
                            egui::RichText::new(pill_text).size(11.5).strong().color(pill_color),
                        )
                        .fill(BG_SURFACE)
                        .stroke(egui::Stroke::new(1.0_f32, pill_color))
                        .rounding(999.0);
                        if ui.add_sized([96.0, 26.0], pill_btn).clicked() && online {
                            self.auto_capture_enabled.store(!enabled, Ordering::Relaxed);
                        }
                    });
                });
            });

        // Left Sidebar (Figma Design)
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(220.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .inner_margin(egui::Margin::same(16.0))
                    .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show_animated(ctx, !self.sidebar_collapsed, |ui| {
                ui.horizontal(|ui| {
                    draw_brand_logo(ui, 34.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("RustIDM Pro")
                                .size(18.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            egui::RichText::new("Multi-Segment Engine")
                                .size(10.5)
                                .color(ACCENT_CYAN),
                        );
                    });
                });
                ui.add_space(14.0);

                let total_cnt = items_snapshot.len();
                let dl_cnt = items_snapshot
                    .iter()
                    .filter(|i| matches!(i.status, DownloadStatus::Downloading | DownloadStatus::Queued))
                    .count();
                let torrent_cnt = items_snapshot.iter().filter(|i| i.is_torrent()).count();
                let paused_cnt = items_snapshot
                    .iter()
                    .filter(|i| i.status == DownloadStatus::Paused)
                    .count();
                let done_cnt = items_snapshot
                    .iter()
                    .filter(|i| i.status == DownloadStatus::Completed)
                    .count();
                let err_cnt = items_snapshot
                    .iter()
                    .filter(|i| matches!(i.status, DownloadStatus::Error(_)))
                    .count();

                let cats = [
                    (CategoryFilter::All, format!("{} ({total_cnt})", tr(lang, "cat_all"))),
                    (CategoryFilter::Downloading, format!("{} ({dl_cnt})", tr(lang, "cat_active"))),
                    (CategoryFilter::Torrents, format!("{} ({torrent_cnt})", tr(lang, "cat_torrents"))),
                    (CategoryFilter::Paused, format!("{} ({paused_cnt})", tr(lang, "cat_paused"))),
                    (CategoryFilter::Completed, format!("{} ({done_cnt})", tr(lang, "cat_completed"))),
                    (CategoryFilter::Errors, format!("{} ({err_cnt})", tr(lang, "cat_errors"))),
                ];

                for (cat, label) in cats {
                    let active = self.filter == cat;
                    let btn = egui::Button::new(
                        egui::RichText::new(label)
                            .size(13.0)
                            .color(if active { egui::Color32::WHITE } else { TEXT_PRIMARY }),
                    )
                    .fill(if active { ACCENT_PRIMARY } else { BG_SURFACE })
                    .stroke(egui::Stroke::new(1.0_f32, if active { ACCENT_PRIMARY } else { BORDER_SUBTLE }))
                    .rounding(8.0);
                    if ui.add_sized([ui.available_width(), 34.0], btn).clicked() {
                        self.filter = cat;
                    }
                    ui.add_space(4.0);
                }

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        egui::Button::new("Mobile PWA / QR").rounding(8.0),
                    )
                    .on_hover_text("Open offline QR code to pair your phone")
                    .clicked()
                {
                    self.show_qr_modal = true;
                }
                ui.add_space(6.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        egui::Button::new("System Status").rounding(8.0),
                    )
                    .on_hover_text("Check yt-dlp, ffmpeg, curl, deno & LAN status")
                    .clicked()
                {
                    self.show_status_modal = true;
                }
                ui.add_space(6.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 32.0],
                        egui::Button::new(
                            egui::RichText::new("⚙ Settings")
                                .strong()
                                .color(ACCENT_CYAN),
                        )
                        .fill(BG_SURFACE)
                        .stroke(egui::Stroke::new(1.0_f32, ACCENT_PRIMARY))
                        .rounding(8.0),
                    )
                    .on_hover_text("Open all settings (Startup, Proxy, Cookies, Schedule, Backup, UI Scale)")
                    .clicked()
                {
                    self.show_settings_modal = true;
                }
                if let Some(st) = &self.protocol_status {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(st).size(10.5).color(ACCENT_CYAN));
                }

                // Move crowded settings card cleanly into its own spacious modal!
                if self.show_settings_modal {
                    let mut open_settings = true;
                    egui::Window::new("⚙ Settings & Preferences")
                        .open(&mut open_settings)
                        .collapsible(false)
                        .resizable(true)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.set_width(520.0);
                            egui::ScrollArea::vertical()
                                .max_height(520.0)
                                .show(ui, |ui| {
                // Browser, Background & Startup Card
                egui::Frame::none()
                    .fill(BG_SURFACE)
                    .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(tr(lang, "bg_startup"))
                                .size(12.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        let startup_label = if cfg!(target_os = "macos") {
                            "Run on macOS Login"
                        } else if cfg!(windows) {
                            "Run on Windows Startup"
                        } else {
                            "Run on Startup"
                        };
                        if toggle_row(
                            ui,
                            startup_label,
                            "Launch silently in background Deep Sleep mode",
                            &mut self.run_on_startup,
                        ) {
                            match set_startup_enabled(self.run_on_startup) {
                                Ok(()) => {
                                    self.protocol_status = Some(if self.run_on_startup {
                                        "✓ Added to Startup".to_string()
                                    } else {
                                        "Removed from Startup".to_string()
                                    });
                                }
                                Err(e) => {
                                    self.run_on_startup = !self.run_on_startup;
                                    self.protocol_status = Some(e);
                                }
                            }
                        }
                        toggle_row(
                            ui,
                            &tr(lang, "keep_tray"),
                            "Minimize to system tray instead of exiting",
                            &mut self.minimize_to_tray,
                        );
                        toggle_row(
                            ui,
                            &tr(lang, "clipboard_mon"),
                            "Detect copied download & video URLs automatically",
                            &mut self.clipboard_monitor,
                        );
                        let mut notif_on = self
                            .manager
                            .notifications_enabled
                            .load(Ordering::Relaxed);
                        if toggle_row(
                            ui,
                            &tr(lang, "notifications"),
                            "Show native toast alerts when downloads finish",
                            &mut notif_on,
                        ) {
                            self.manager
                                .notifications_enabled
                                .store(notif_on, Ordering::Relaxed);
                        }
                        let mut confirm_on =
                            self.confirm_before_download.load(Ordering::Relaxed);
                        if toggle_row(
                            ui,
                            &tr(lang, "confirm_dl"),
                            "Show confirmation dialog before starting captured URLs",
                            &mut confirm_on,
                        ) {
                            self.confirm_before_download
                                .store(confirm_on, Ordering::Relaxed);
                        }
                        let mut auto_cat = self
                            .manager
                            .auto_categorize
                            .load(Ordering::Relaxed);
                        if toggle_row(
                            ui,
                            "Auto-Sort Folders",
                            "Save into Videos/, Music/, Programs/, Archives/",
                            &mut auto_cat,
                        ) {
                            self.manager
                                .auto_categorize
                                .store(auto_cat, Ordering::Relaxed);
                        }
                        let mut auto_zip = self
                            .manager
                            .auto_extract_zip
                            .load(Ordering::Relaxed);
                        if toggle_row(
                            ui,
                            "Auto-Extract .zip",
                            "Automatically extract completed .zip archives",
                            &mut auto_zip,
                        ) {
                            self.manager
                                .auto_extract_zip
                                .store(auto_zip, Ordering::Relaxed);
                        }
                        let mut embed_meta = self
                            .manager
                            .embed_metadata
                            .load(Ordering::Relaxed);
                        if toggle_row(
                            ui,
                            "Embed Video Metadata & Thumbnail",
                            "Pass --embed-thumbnail --embed-metadata to yt-dlp",
                            &mut embed_meta,
                        ) {
                            self.manager
                                .embed_metadata
                                .store(embed_meta, Ordering::Relaxed);
                        }
                        let mut shutdown_on = self
                            .manager
                            .shutdown_when_done
                            .load(Ordering::Relaxed);
                        if toggle_row(
                            ui,
                            "Shutdown When Done",
                            "Shut down PC (60s grace) once all downloads complete",
                            &mut shutdown_on,
                        ) {
                            self.manager
                                .shutdown_when_done
                                .store(shutdown_on, Ordering::Relaxed);
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Phone PIN:").size(11.0).color(TEXT_SECONDARY));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.api_pin_input)
                                        .hint_text("Optional")
                                        .password(true)
                                        .desired_width(82.0),
                                )
                                .changed()
                            {
                                let trimmed = self.api_pin_input.trim().to_string();
                                if let Ok(mut p) = self.api_pin.lock() {
                                    *p = if trimmed.is_empty() { None } else { Some(trimmed) };
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Proxy:").size(11.0).color(TEXT_SECONDARY));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.proxy_input)
                                        .hint_text("http/socks5://...")
                                        .desired_width(108.0),
                                )
                                .on_hover_text("HTTP/HTTPS proxy for downloads & HTTP/SOCKS5 for yt-dlp")
                                .changed()
                            {
                                if let Ok(mut p) = self.manager.proxy_url.lock() {
                                    *p = self.proxy_input.trim().to_string();
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            let has_cookies = self
                                .manager
                                .cookies_path
                                .lock()
                                .map(|c| !c.is_empty())
                                .unwrap_or(false);
                            if ui
                                .button(if has_cookies { "🍪 Cookies ✓" } else { "🍪 Cookies..." })
                                .on_hover_text("Pick Netscape cookies.txt for yt-dlp logins")
                                .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Cookies", &["txt"])
                                    .pick_file()
                                {
                                    if let Ok(mut c) = self.manager.cookies_path.lock() {
                                        *c = path.to_string_lossy().to_string();
                                    }
                                    self.protocol_status = Some("✓ Cookies loaded".to_string());
                                }
                            }
                            if has_cookies && ui.button("✕").on_hover_text("Clear cookies.txt").clicked() {
                                if let Ok(mut c) = self.manager.cookies_path.lock() {
                                    c.clear();
                                }
                            }
                        });
                        let mut sched_on = self
                            .manager
                            .schedule_enabled
                            .load(Ordering::Relaxed);
                        if ui
                            .checkbox(&mut sched_on, "Night Schedule")
                            .on_hover_text("Restrict auto-schedule window (hours 0-23)")
                            .changed()
                        {
                            self.manager
                                .schedule_enabled
                                .store(sched_on, Ordering::Relaxed);
                        }
                        if sched_on {
                            ui.horizontal(|ui| {
                                let mut s_hr = self.manager.schedule_start_hour.load(Ordering::Relaxed);
                                let mut e_hr = self.manager.schedule_end_hour.load(Ordering::Relaxed);
                                ui.label(egui::RichText::new("From").size(10.0).color(TEXT_SECONDARY));
                                if ui.add(egui::DragValue::new(&mut s_hr).range(0..=23).suffix("h")).changed() {
                                    self.manager.schedule_start_hour.store(s_hr, Ordering::Relaxed);
                                }
                                ui.label(egui::RichText::new("to").size(10.0).color(TEXT_SECONDARY));
                                if ui.add(egui::DragValue::new(&mut e_hr).range(0..=23).suffix("h")).changed() {
                                    self.manager.schedule_end_hour.store(e_hr, Ordering::Relaxed);
                                }
                            });
                        }
                        if self.has_backup {
                            if ui
                                .add_sized(
                                    [ui.available_width(), 24.0],
                                    egui::Button::new("↩ Rollback Update"),
                                )
                                .on_hover_text("Restore previous .bak executable and restart")
                                .clicked()
                            {
                                if let Err(e) = rust_idm::updater::rollback_from_backup() {
                                    self.protocol_status = Some(format!("✗ {e}"));
                                }
                            }
                        }
                        ui.horizontal(|ui| {
                            let cur_max = self.manager.max_concurrent.load(Ordering::Relaxed);
                            let label = if cur_max == 0 {
                                "Max Queue: ∞".to_string()
                            } else {
                                format!("Max Queue: {cur_max}")
                            };
                            egui::ComboBox::from_id_salt("max_concurrent")
                                .width(156.0)
                                .selected_text(label)
                                .show_ui(ui, |ui| {
                                    for (val, text) in [
                                        (0usize, "Unlimited"),
                                        (1, "1 at a time"),
                                        (2, "2 at a time"),
                                        (3, "3 at a time"),
                                        (5, "5 at a time"),
                                    ] {
                                        if ui.selectable_label(cur_max == val, text).clicked() {
                                            self.manager
                                                .max_concurrent
                                                .store(val, Ordering::Relaxed);
                                        }
                                    }
                                });
                        });
                        ui.add_space(4.0);
                        if ui
                            .add_sized(
                                [ui.available_width(), 26.0],
                                egui::Button::new("🧩 Extension Folder"),
                            )
                            .on_hover_text(
                                "Load this folder in Chrome/Edge (chrome://extensions -> Developer mode -> Load unpacked)",
                            )
                            .clicked()
                        {
                            let ext_dir = extension_folder_path();
                            open_folder(&ext_dir);
                        }
                        ui.add_space(4.0);
                        if ui
                            .add_sized(
                                [ui.available_width(), 26.0],
                                egui::Button::new("🔗 Register rustidm://"),
                            )
                            .clicked()
                        {
                            self.protocol_status = Some(register_rustidm_protocol());
                        }
                        ui.add_space(4.0);
                        let mobile_url = &self.cached_mobile_url;
                        ui.horizontal(|ui| {
                            if ui
                                .add_sized(
                                    [(ui.available_width() - 44.0).max(80.0), 26.0],
                                    egui::Button::new("📱 Copy Phone URL"),
                                )
                                .on_hover_text(format!(
                                    "Open on your phone (same Wi-Fi): {mobile_url}"
                                ))
                                .clicked()
                            {
                                if let Some(cb) = self.clipboard.as_mut() {
                                    let _ = cb.set_text(mobile_url.clone());
                                }
                                self.protocol_status = Some(format!("📱 {mobile_url}"));
                            }
                            if ui
                                .add_sized([38.0, 26.0], egui::Button::new("QR"))
                                .on_hover_text("Show offline QR code to scan with your phone")
                                .clicked()
                            {
                                self.show_qr_modal = true;
                            }
                        });
                        if ui
                            .add_sized(
                                [ui.available_width(), 26.0],
                                egui::Button::new("🔄 Check for Updates"),
                            )
                            .on_hover_text(format!("Current version: v{CURRENT_VERSION}"))
                            .clicked()
                        {
                            self.update_dismissed = false;
                            if let Ok(mut st) = self.update_status.lock() {
                                *st = Some("Checking GitHub...".to_string());
                            }
                            spawn_update_check(
                                self.available_update.clone(),
                                self.update_status.clone(),
                                self.manager.notifications_enabled.clone(),
                                true,
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .add_sized(
                                    [(ui.available_width() - 6.0) * 0.5, 24.0],
                                    egui::Button::new("🩺 Status"),
                                )
                                .on_hover_text("Check yt-dlp, ffmpeg, curl, deno & LAN status")
                                .clicked()
                            {
                                self.show_status_modal = true;
                            }
                            if ui
                                .add_sized(
                                    [ui.available_width(), 24.0],
                                    egui::Button::new("⌨ Keys (F1)"),
                                )
                                .on_hover_text("View keyboard shortcuts")
                                .clicked()
                            {
                                self.show_shortcuts_modal = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Scale:").size(11.0).color(TEXT_SECONDARY));
                            for (lbl, sc) in [("90%", 0.9_f32), ("100%", 1.0), ("115%", 1.15), ("125%", 1.25)] {
                                let active = (self.ui_scale - sc).abs() < 0.01;
                                if ui.selectable_label(active, lbl).clicked() {
                                    self.ui_scale = sc;
                                    ctx.set_zoom_factor(sc);
                                    self.toasts.push((format!("UI Scale: {lbl}"), Instant::now()));
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .button("Export JSON")
                                .on_hover_text("Back up download history to JSON")
                                .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name("rustidm_downloads.json")
                                    .save_file()
                                {
                                    if let Ok(json) = serde_json::to_string_pretty(&items_snapshot) {
                                        let _ = std::fs::write(path, json);
                                        self.protocol_status = Some("✓ Exported JSON".to_string());
                                    }
                                }
                            }
                            if ui
                                .button("Import JSON")
                                .on_hover_text("Restore downloads from a JSON backup")
                                .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("JSON", &["json"])
                                    .pick_file()
                                {
                                    if let Ok(content) = std::fs::read_to_string(path) {
                                        let n = self.manager.import_downloads_json(content);
                                        self.protocol_status = Some(format!("✓ Imported {n} items"));
                                    }
                                }
                            }
                            if ui
                                .button("Export CSV")
                                .on_hover_text("Export download list to CSV")
                                .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name("rustidm_downloads.csv")
                                    .save_file()
                                {
                                    let mut csv = String::from("id,filename,url,total_size,status\n");
                                    for it in &items_snapshot {
                                        csv.push_str(&format!(
                                            "{},\"{}\",\"{}\",{:?},{:?}\n",
                                            it.id,
                                            it.filename.replace('"', "\"\""),
                                            it.url.replace('"', "\"\""),
                                            it.total_size.unwrap_or(0),
                                            it.status
                                        ));
                                    }
                                    let _ = std::fs::write(path, csv);
                                    self.protocol_status = Some("✓ Exported CSV".to_string());
                                }
                            }
                        });
                        if let Ok(st_guard) = self.update_status.lock() {
                            if let Some(st) = st_guard.as_ref() {
                                ui.add_space(2.0);
                                ui.label(egui::RichText::new(st).size(10.0).color(STATUS_SUCCESS));
                            }
                        }
                        if let Some(st) = &self.protocol_status {
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new(st).size(10.0).color(ACCENT_CYAN));
                        }
                    });
                                });
                        });
                    if !open_settings {
                        self.show_settings_modal = false;
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    if ui
                        .add_sized(
                            [ui.available_width(), 26.0],
                            egui::Button::new(
                                egui::RichText::new(tr(lang, "quit_all"))
                                    .size(11.5)
                                    .color(STATUS_ERROR),
                            ),
                        )
                        .clicked()
                    {
                        self.allow_exit = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    ui.add_space(6.0);
                    let total_speed: f64 = items_snapshot
                        .iter()
                        .filter(|i| i.status == DownloadStatus::Downloading)
                        .map(|i| i.speed_bps)
                        .sum();
                    if self.last_speed_sample.elapsed() >= Duration::from_millis(500) {
                        self.last_speed_sample = Instant::now();
                        if self.speed_history.len() >= 60 {
                            self.speed_history.pop_front();
                        }
                        self.speed_history.push_back(total_speed);
                    }
                    if self.show_speed_graph {
                        draw_speed_graph(ui, &self.speed_history);
                        ui.add_space(4.0);
                    }
                    let speed_btn_text = format!(
                        "{} Speed: {}",
                        if self.show_speed_graph { "📉" } else { "📈" },
                        format_speed(total_speed)
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(speed_btn_text)
                                    .size(12.5)
                                    .strong()
                                    .color(ACCENT_CYAN),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Click to show / hide live speed graph")
                        .clicked()
                    {
                        self.show_speed_graph = !self.show_speed_graph;
                    }
                    let total_dl_bytes: u64 = items_snapshot
                        .iter()
                        .map(|i| i.downloaded_bytes())
                        .sum();
                    ui.label(
                        egui::RichText::new(format!("Total Data: {}", format_bytes(total_dl_bytes)))
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                    ui.label(
                        egui::RichText::new(format!("Active Tasks: {dl_cnt}"))
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                });
            });

        // Bottom Segments Inspector Panel
        if let Some(sel) = &selected_item {
            egui::TopBottomPanel::bottom("details_panel")
                .resizable(true)
                .default_height(155.0)
                .frame(
                    egui::Frame::none()
                        .fill(BG_SIDEBAR)
                        .inner_margin(egui::Margin::symmetric(20.0, 12.0))
                        .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&sel.filename).strong().color(TEXT_PRIMARY));
                        ui.separator();
                        if sel.is_torrent() {
                            ui.label(
                                egui::RichText::new(format!(
                                    "BitTorrent P2P • Peers: {} • ↑ {}",
                                    sel.peers,
                                    format_speed(sel.upload_speed_bps)
                                ))
                                .size(12.0)
                                .color(ACCENT_TORRENT),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Parallel Segments ({} Connections) • Resumable: {}",
                                    sel.segments.len(),
                                    if sel.supports_ranges { "Yes" } else { "No" }
                                ))
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                            );
                        }
                        if sel.status == DownloadStatus::Completed {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Open File").clicked() {
                                        open_file(&sel.final_path());
                                    }
                                    if ui
                                        .button("🛡 Scan")
                                        .on_hover_text("Scan file with Windows Defender")
                                        .clicked()
                                    {
                                        let p = sel.final_path();
                                        let id_c = sel.id.clone();
                                        let res_arc = self.verify_result.clone();
                                        if let Ok(mut g) = res_arc.lock() {
                                            *g = Some((id_c.clone(), "Scanning...".to_string()));
                                        }
                                        std::thread::spawn(move || {
                                            let msg = match rust_idm::verify::scan_with_defender(&p) {
                                                Ok(ok) => ok,
                                                Err(e) => e,
                                            };
                                            if let Ok(mut g) = res_arc.lock() {
                                                *g = Some((id_c, msg));
                                            }
                                        });
                                    }
                                    if ui
                                        .button("SHA-256")
                                        .on_hover_text("Compute SHA-256 checksum to verify file integrity")
                                        .clicked()
                                    {
                                        let p = sel.final_path();
                                        let id_c = sel.id.clone();
                                        let res_arc = self.verify_result.clone();
                                        if let Ok(mut g) = res_arc.lock() {
                                            *g = Some((id_c.clone(), "Hashing SHA-256...".to_string()));
                                        }
                                        std::thread::spawn(move || {
                                            let msg = match rust_idm::verify::compute_sha256(&p) {
                                                Ok(h) => format!("SHA-256: {h}"),
                                                Err(e) => format!("Hash error: {e}"),
                                            };
                                            if let Ok(mut g) = res_arc.lock() {
                                                *g = Some((id_c, msg));
                                            }
                                        });
                                    }
                                },
                            );
                        }
                    });
                    if let Ok(g) = self.verify_result.lock() {
                        if let Some((vid, msg)) = g.as_ref() {
                            if vid == &sel.id {
                                let col = if msg.contains("Mismatch") || msg.contains("Threat") {
                                    STATUS_ERROR
                                } else {
                                    STATUS_SUCCESS
                                };
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(msg).size(11.0).color(col));
                                    if let Some(actual) = msg.strip_prefix("SHA-256: ") {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.expected_sha256)
                                                .hint_text("Paste expected SHA-256...")
                                                .desired_width(180.0),
                                        );
                                        if !self.expected_sha256.trim().is_empty() {
                                            if rust_idm::verify::hashes_match(
                                                actual,
                                                &self.expected_sha256,
                                            ) {
                                                ui.label(
                                                    egui::RichText::new("✓ Match")
                                                        .size(11.0)
                                                        .strong()
                                                        .color(STATUS_SUCCESS),
                                                );
                                            } else {
                                                ui.label(
                                                    egui::RichText::new("✗ Mismatch!")
                                                        .size(11.0)
                                                        .strong()
                                                        .color(STATUS_ERROR),
                                                );
                                            }
                                        }
                                    }
                                });
                            }
                        }
                    }
                    ui.label(egui::RichText::new(&sel.url).size(11.0).color(TEXT_SECONDARY));
                    if let DownloadStatus::Error(err) = &sel.status {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("Error: {err}"))
                                    .size(12.0)
                                    .color(STATUS_ERROR),
                            );
                            if !sel.is_torrent()
                                && ui
                                    .button("🔄 Refresh Link")
                                    .on_hover_text(
                                        "Replace expired URL and resume from existing progress",
                                    )
                                    .clicked()
                            {
                                self.refresh_link_id = Some(sel.id.clone());
                                self.refresh_link_url = sel.url.clone();
                            }
                            if ui
                                .button("↻ Retry All Failed")
                                .clicked()
                            {
                                self.manager.retry_failed_downloads();
                            }
                        });
                    } else if !sel.is_torrent() && sel.status == DownloadStatus::Paused {
                        if ui
                            .button("🔄 Refresh Link")
                            .on_hover_text("Replace expired URL and resume from existing progress")
                            .clicked()
                        {
                            self.refresh_link_id = Some(sel.id.clone());
                            self.refresh_link_url = sel.url.clone();
                        }
                    }

                    ui.add_space(8.0);
                    if sel.is_torrent() {
                        ui.horizontal(|ui| {
                            if let Some(hash) = &sel.info_hash {
                                ui.label(
                                    egui::RichText::new(format!("Info Hash: {hash}"))
                                        .size(11.5)
                                        .color(TEXT_SECONDARY),
                                );
                                ui.separator();
                            }
                            ui.label(
                                egui::RichText::new(format!("Save Folder: {}", sel.save_dir.display()))
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            );
                            if ui
                                .button("📂 Files")
                                .on_hover_text("Select which files inside this torrent to download")
                                .clicked()
                            {
                                let tid = sel.id.clone();
                                match self.manager.list_torrent_files_sync(&tid) {
                                    Ok(files) => {
                                        self.torrent_files_modal = Some((tid, files));
                                    }
                                    Err(e) => {
                                        self.protocol_status = Some(format!("✗ {e}"));
                                    }
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("↓ Download: {}", format_speed(sel.speed_bps)))
                                    .size(12.0)
                                    .color(ACCENT_CYAN),
                            );
                            ui.separator();
                            ui.label(
                                egui::RichText::new(format!("↑ Upload: {}", format_speed(sel.upload_speed_bps)))
                                    .size(12.0)
                                    .color(STATUS_SUCCESS),
                            );
                            ui.separator();
                            ui.label(
                                egui::RichText::new(format!("Connected Peers: {}", sel.peers))
                                    .size(12.0)
                                    .color(TEXT_PRIMARY),
                            );
                        });
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("segments_scroll")
                            .show(ui, |ui| {
                                let cols = 8usize.min(sel.segments.len().max(1));
                                egui::Grid::new("segments_grid")
                                    .num_columns(cols)
                                    .spacing([10.0, 8.0])
                                    .show(ui, |ui| {
                                        for (idx, seg) in sel.segments.iter().enumerate() {
                                            let p = seg.progress();
                                            ui.vertical(|ui| {
                                                ui.set_width(92.0);
                                                ui.label(
                                                    egui::RichText::new(format!("#{}  {:.0}%", idx + 1, p * 100.0))
                                                        .size(11.0)
                                                        .color(TEXT_SECONDARY),
                                                );
                                                let bar = egui::ProgressBar::new(p)
                                                    .desired_height(6.0)
                                                    .fill(if seg.done { STATUS_SUCCESS } else { ACCENT_CYAN });
                                                ui.add(bar);
                                            });
                                            if (idx + 1) % cols == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            });
                    }
                });
        }

        // Main Central Panel (Search + Clipboard Banner + Cards)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG_APP)
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                // Top Live Summary Bar
                let active_n = items_snapshot
                    .iter()
                    .filter(|i| i.status == DownloadStatus::Downloading)
                    .count();
                let done_n = items_snapshot
                    .iter()
                    .filter(|i| i.status == DownloadStatus::Completed)
                    .count();
                let err_n = items_snapshot
                    .iter()
                    .filter(|i| matches!(i.status, DownloadStatus::Error(_)))
                    .count();
                let total_bps: f64 = items_snapshot
                    .iter()
                    .filter(|i| i.status == DownloadStatus::Downloading)
                    .map(|i| i.speed_bps)
                    .sum();
                // 4 Spacious KPI Summary Cards (Figma v2 Design)
                let avail_w = ui.available_width();
                let gap = 12.0_f32;
                let card_w = ((avail_w - gap * 3.0) / 4.0).max(120.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (lbl, val, col) in [
                        ("TOTAL SPEED", format_speed(total_bps), ACCENT_CYAN),
                        (
                            "ACTIVE",
                            format!("{active_n} downloads"),
                            ACCENT_PRIMARY,
                        ),
                        ("COMPLETED", format!("{done_n} files"), STATUS_SUCCESS),
                        (
                            "FAILED",
                            format!("{err_n} errors"),
                            if err_n > 0 { STATUS_ERROR } else { TEXT_SECONDARY },
                        ),
                    ] {
                        egui::Frame::none()
                            .fill(BG_CARD)
                            .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .rounding(10.0)
                            .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                            .show(ui, |ui| {
                                ui.set_width((card_w - 28.0).max(80.0));
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(lbl)
                                            .size(10.0)
                                            .strong()
                                            .color(TEXT_SECONDARY),
                                    );
                                    ui.add_space(2.0);
                                    ui.label(
                                        egui::RichText::new(val)
                                            .size(17.5)
                                            .strong()
                                            .color(col),
                                    );
                                });
                            });
                    }
                });
                ui.add_space(10.0);

                // Auto-Update Available Banner
                let upd_opt = self
                    .available_update
                    .lock()
                    .ok()
                    .and_then(|g| g.clone());
                if !self.update_dismissed {
                    if let Some(upd) = upd_opt {
                        egui::Frame::none()
                            .fill(BG_SURFACE)
                            .stroke(egui::Stroke::new(1.5_f32, STATUS_SUCCESS))
                            .rounding(8.0)
                            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "🚀 Update available: RustIDM Pro v{} (current v{CURRENT_VERSION})",
                                            upd.version
                                        ))
                                        .strong()
                                        .color(STATUS_SUCCESS),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button("✕").clicked() {
                                                self.update_dismissed = true;
                                            }
                                            if ui.button("Release Page").clicked() {
                                                open_url(&upd.html_url);
                                            }
                                            if let Some(asset_url) = &upd.asset_url {
                                                let dl_btn = egui::Button::new(
                                                    egui::RichText::new("🚀 Auto-Update Now")
                                                        .strong()
                                                        .color(egui::Color32::WHITE),
                                                )
                                                .fill(STATUS_SUCCESS);
                                                if ui.add(dl_btn).clicked() {
                                                    if let Ok(mut st) = self.update_status.lock() {
                                                        *st = Some("Downloading & installing update...".to_string());
                                                    }
                                                    spawn_auto_install(
                                                        asset_url.clone(),
                                                        self.update_status.clone(),
                                                    );
                                                    self.update_dismissed = true;
                                                }
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(10.0);
                    }
                }

                // Clipboard URL Detected Banner
                if let Some(clip_url) = self.clipboard_banner_url.clone() {
                    egui::Frame::none()
                        .fill(BG_SURFACE)
                        .stroke(egui::Stroke::new(1.0_f32, ACCENT_CYAN))
                        .rounding(8.0)
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("📋 Link detected in clipboard:")
                                        .strong()
                                        .color(ACCENT_CYAN),
                                );
                                let short = if clip_url.len() > 55 {
                                    format!("{}...", &clip_url[..55])
                                } else {
                                    clip_url.clone()
                                };
                                ui.label(egui::RichText::new(short).size(12.0).color(TEXT_PRIMARY));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("✕").clicked() {
                                            self.clipboard_banner_url = None;
                                        }
                                        let dl_btn = egui::Button::new(
                                            egui::RichText::new("Download Now").color(egui::Color32::WHITE),
                                        )
                                        .fill(ACCENT_PRIMARY);
                                        if ui.add(dl_btn).clicked() {
                                            self.manager.add_download(
                                                clip_url,
                                                self.new_save_dir.clone(),
                                                None,
                                                self.new_threads,
                                            );
                                            self.clipboard_banner_url = None;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(10.0);
                }

                // Search Bar + Sort selector
                egui::Frame::none()
                    .fill(BG_SURFACE)
                    .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::symmetric(12.0, 6.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("🔍").color(TEXT_SECONDARY));
                            let te_resp = ui.add(
                                egui::TextEdit::singleline(&mut self.search_query)
                                    .hint_text(format!("{} (Ctrl+F)", tr(lang, "search_hint")))
                                    .frame(false)
                                    .desired_width((ui.available_width() - 210.0).max(110.0)),
                            );
                            if self.focus_search {
                                te_resp.request_focus();
                                self.focus_search = false;
                            }
                            if !self.search_query.is_empty() && ui.button("✕").clicked() {
                                self.search_query.clear();
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .button(if self.compact_view { "▦" } else { "▤" })
                                        .on_hover_text(if self.compact_view {
                                            "Switch to Card View"
                                        } else {
                                            "Switch to Compact Table View"
                                        })
                                        .clicked()
                                    {
                                        self.compact_view = !self.compact_view;
                                        let msg = if self.compact_view {
                                            "Switched to Compact Table View"
                                        } else {
                                            "Switched to Card View"
                                        };
                                        self.toasts.push((msg.to_string(), Instant::now()));
                                    }
                                    egui::ComboBox::from_id_salt("sort_by")
                                        .width(105.0)
                                        .selected_text(self.sort_by.label())
                                        .show_ui(ui, |ui| {
                                            for &s in SortBy::ALL {
                                                ui.selectable_value(
                                                    &mut self.sort_by,
                                                    s,
                                                    s.label(),
                                                );
                                            }
                                        });
                                },
                            );
                        });
                    });
                ui.add_space(12.0);

                let filtered = self.filtered_items(&items_snapshot);
                if filtered.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(30.0);
                            ui.label(
                                egui::RichText::new("⬇")
                                    .size(36.0)
                                    .color(ACCENT_PRIMARY),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(tr(lang, "empty_list"))
                                    .size(15.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "Paste a link (Ctrl+N), drop a .torrent file, or send from your browser / phone.",
                                )
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                            );
                            ui.add_space(12.0);
                            if ui
                                .add_sized(
                                    [150.0, 32.0],
                                    egui::Button::new(tr(lang, "add_url")).fill(ACCENT_PRIMARY),
                                )
                                .clicked()
                            {
                                self.show_add_modal = true;
                                self.url_error = None;
                            }
                        });
                    });
                } else if self.compact_view {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for item in filtered {
                            let is_selected = self.selected_ids.contains(&item.id);
                            let pct = (item.progress() * 100.0).clamp(0.0, 100.0);
                            let row_resp = egui::Frame::none()
                                .fill(if is_selected { BG_SURFACE } else { BG_CARD })
                                .stroke(egui::Stroke::new(
                                    if is_selected { 1.2_f32 } else { 0.5_f32 },
                                    if is_selected { ACCENT_PRIMARY } else { BORDER_SUBTLE },
                                ))
                                .rounding(5.0)
                                .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let mut checked = is_selected;
                                        if ui.checkbox(&mut checked, "").changed() {
                                            if checked {
                                                self.selected_ids.insert(item.id.clone());
                                                self.selected_id = Some(item.id.clone());
                                            } else {
                                                self.selected_ids.remove(&item.id);
                                            }
                                        }
                                        ui.add_sized(
                                            [260.0, 18.0],
                                            egui::Label::new(
                                                egui::RichText::new(&item.filename)
                                                    .size(12.0)
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .truncate(),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!("{pct:.0}%"))
                                                .size(11.5)
                                                .color(ACCENT_CYAN),
                                        );
                                        ui.label(
                                            egui::RichText::new(
                                                item.total_size
                                                    .map(format_bytes)
                                                    .unwrap_or_else(|| "—".into()),
                                            )
                                            .size(11.5)
                                            .color(TEXT_SECONDARY),
                                        );
                                        if item.status == DownloadStatus::Downloading {
                                            ui.label(
                                                egui::RichText::new(format_speed(item.speed_bps))
                                                    .size(11.5)
                                                    .color(ACCENT_CYAN),
                                            );
                                        } else {
                                            status_label(
                                                ui,
                                                &item.status,
                                                item.segments.len(),
                                                item.is_torrent(),
                                                item.peers,
                                            );
                                        }
                                    });
                                })
                                .response
                                .interact(egui::Sense::click());
                            if row_resp.clicked() {
                                self.selected_ids.clear();
                                self.selected_ids.insert(item.id.clone());
                                self.selected_id = Some(item.id.clone());
                            }
                            if row_resp.double_clicked()
                                && item.status == DownloadStatus::Completed
                            {
                                let path = item.save_dir.join(&item.filename);
                                if path.exists() {
                                    open_file(&path);
                                } else {
                                    open_folder(&item.save_dir);
                                }
                            }
                            row_resp.context_menu(|ui| {
                                if ui.button("Open File").clicked() {
                                    open_file(&item.save_dir.join(&item.filename));
                                    ui.close_menu();
                                }
                                if ui.button("Open Folder").clicked() {
                                    open_folder(&item.save_dir);
                                    ui.close_menu();
                                }
                                if item.status == DownloadStatus::Downloading {
                                    if ui.button("Pause").clicked() {
                                        self.manager.pause_download(&item.id);
                                        ui.close_menu();
                                    }
                                } else if ui.button("Resume").clicked() {
                                    self.manager.start_download(item.id.clone());
                                    ui.close_menu();
                                }
                                if !item.is_torrent() && ui.button("Refresh Link").clicked() {
                                    self.refresh_link_id = Some(item.id.clone());
                                    self.refresh_link_url = item.url.clone();
                                    ui.close_menu();
                                }
                                if ui.button("Delete").clicked() {
                                    self.confirm_delete_id = Some(item.id.clone());
                                    self.confirm_delete_bulk.clear();
                                    self.delete_disk_file = false;
                                    ui.close_menu();
                                }
                            });
                            ui.add_space(3.0);
                        }
                    });
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for item in filtered {
                            let is_selected = self.selected_ids.contains(&item.id);
                            let border_col = if is_selected { ACCENT_PRIMARY } else { BORDER_SUBTLE };

                            let resp = egui::Frame::none()
                                .fill(BG_CARD)
                                .stroke(egui::Stroke::new(if is_selected { 1.5_f32 } else { 1.0_f32 }, border_col))
                                .rounding(10.0)
                                .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                                .show(ui, |ui| {
                                    // RowTop: Checkbox + Extension Badge + Filename + Status
                                    ui.horizontal(|ui| {
                                        let mut checked = is_selected;
                                        if ui.checkbox(&mut checked, "").changed() {
                                            if checked {
                                                self.selected_ids.insert(item.id.clone());
                                                self.selected_id = Some(item.id.clone());
                                            } else {
                                                self.selected_ids.remove(&item.id);
                                                if self.selected_id.as_deref() == Some(&item.id) {
                                                    self.selected_id =
                                                        self.selected_ids.iter().next().cloned();
                                                }
                                            }
                                        }
                                        let (ext, badge_color) = if item.is_torrent() {
                                            ("TORR".to_string(), ACCENT_TORRENT)
                                        } else {
                                            (file_ext_badge(&item.filename), ACCENT_PRIMARY)
                                        };
                                        egui::Frame::none()
                                            .fill(badge_color)
                                            .rounding(6.0)
                                            .inner_margin(egui::Margin::symmetric(7.0, 2.0))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(ext)
                                                        .size(10.0)
                                                        .strong()
                                                        .color(egui::Color32::WHITE),
                                                );
                                            });
                                        ui.add_space(4.0);
                                        ui.label(
                                            egui::RichText::new(&item.filename)
                                                .size(14.0)
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        );
                                        ui.add_space(8.0);
                                        if item.status != DownloadStatus::Completed {
                                            status_label(ui, &item.status, item.segments.len(), item.is_torrent(), item.peers);
                                        }
                                        // Right-aligned inline action buttons (Figma v2 Design)
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new("🗑")
                                                            .fill(BG_SURFACE)
                                                            .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
                                                            .rounding(7.0),
                                                    )
                                                    .on_hover_text("Delete")
                                                    .clicked()
                                                {
                                                    self.confirm_delete_id = Some(item.id.clone());
                                                    self.confirm_delete_bulk.clear();
                                                    self.delete_disk_file = false;
                                                }
                                                if ui
                                                    .add(
                                                        egui::Button::new("Folder")
                                                            .fill(BG_SURFACE)
                                                            .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
                                                            .rounding(7.0),
                                                    )
                                                    .on_hover_text("Open Folder")
                                                    .clicked()
                                                {
                                                    open_folder(&item.save_dir);
                                                }
                                                if item.status == DownloadStatus::Completed {
                                                    if ui
                                                        .add(
                                                            egui::Button::new("↗ Open")
                                                                .fill(BG_SURFACE)
                                                                .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
                                                                .rounding(7.0),
                                                        )
                                                        .on_hover_text("Open File")
                                                        .clicked()
                                                    {
                                                        open_file(&item.final_path());
                                                    }
                                                    egui::Frame::none()
                                                        .fill(egui::Color32::from_rgb(14, 56, 45))
                                                        .rounding(6.0)
                                                        .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                egui::RichText::new("Completed")
                                                                    .size(10.5)
                                                                    .strong()
                                                                    .color(STATUS_SUCCESS),
                                                            );
                                                        });
                                                } else if item.status == DownloadStatus::Downloading {
                                                    if ui
                                                        .add(
                                                            egui::Button::new("⏸")
                                                                .fill(BG_SURFACE)
                                                                .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
                                                                .rounding(7.0),
                                                        )
                                                        .on_hover_text("Pause")
                                                        .clicked()
                                                    {
                                                        self.manager.pause_download(&item.id);
                                                    }
                                                } else if ui
                                                    .add(
                                                        egui::Button::new("▶")
                                                            .fill(BG_SURFACE)
                                                            .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
                                                            .rounding(7.0),
                                                    )
                                                    .on_hover_text("Resume")
                                                    .clicked()
                                                {
                                                    self.manager.start_download(item.id.clone());
                                                }
                                            },
                                        );
                                    });

                                    let prog = item.progress();
                                    // Slim 6px progress bar ONLY on incomplete downloads (Figma v2 Design)
                                    if item.status != DownloadStatus::Completed {
                                        ui.add_space(8.0);
                                        let bar_color = match item.status {
                                            DownloadStatus::Paused => STATUS_WARNING,
                                            DownloadStatus::Error(_) => STATUS_ERROR,
                                            _ if item.is_torrent() => ACCENT_TORRENT,
                                            _ => ACCENT_PRIMARY,
                                        };
                                        ui.add(
                                            egui::ProgressBar::new(prog)
                                                .desired_height(6.0)
                                                .fill(bar_color),
                                        );
                                    }

                                    ui.add_space(6.0);

                                    // RowMeta: Size + Percentage + Speed + ETA
                                    ui.horizontal(|ui| {
                                        let dl = format_bytes(item.downloaded_bytes());
                                        let tot = item
                                            .total_size
                                            .map(format_bytes)
                                            .unwrap_or_else(|| "Unknown".to_string());
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{dl} / {tot} ({:.1}%)",
                                                prog * 100.0
                                            ))
                                            .size(12.0)
                                            .color(TEXT_SECONDARY),
                                        );
                                        ui.add_space(14.0);
                                        if item.status == DownloadStatus::Downloading {
                                            let meta_text = if item.is_torrent() {
                                                format!(
                                                    "↓ {}  ↑ {}  •  {} peers  •  ETA {}",
                                                    format_speed(item.speed_bps),
                                                    format_speed(item.upload_speed_bps),
                                                    item.peers,
                                                    format_eta(item.eta_seconds)
                                                )
                                            } else {
                                                format!(
                                                    "{}  •  ETA {}",
                                                    format_speed(item.speed_bps),
                                                    format_eta(item.eta_seconds)
                                                )
                                            };
                                            ui.label(
                                                egui::RichText::new(meta_text)
                                                    .size(12.0)
                                                    .strong()
                                                    .color(if item.is_torrent() { ACCENT_TORRENT } else { ACCENT_CYAN }),
                                            );
                                        } else if item.status == DownloadStatus::Completed {
                                            let done_text = if item.is_torrent() {
                                                "Finished • Torrent".to_string()
                                            } else {
                                                format!("Finished • {} threads", item.segments.len())
                                            };
                                            ui.label(
                                                egui::RichText::new(done_text)
                                                    .size(12.0)
                                                    .color(STATUS_SUCCESS),
                                            );
                                        }
                                    });
                                })
                                .response;

                            let click_resp = resp.interact(egui::Sense::click());
                            if click_resp.clicked() {
                                let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
                                if ctrl {
                                    if self.selected_ids.contains(&item.id) {
                                        self.selected_ids.remove(&item.id);
                                        if self.selected_id.as_deref() == Some(&item.id) {
                                            self.selected_id =
                                                self.selected_ids.iter().next().cloned();
                                        }
                                    } else {
                                        self.selected_ids.insert(item.id.clone());
                                        self.selected_id = Some(item.id.clone());
                                    }
                                } else {
                                    self.selected_ids.clear();
                                    self.selected_ids.insert(item.id.clone());
                                    self.selected_id = Some(item.id.clone());
                                }
                            }
                            if click_resp.double_clicked()
                                && item.status == DownloadStatus::Completed
                            {
                                open_file(&item.final_path());
                            }
                            click_resp.context_menu(|ui| {
                                if ui.button("Open File").clicked() {
                                    open_file(&item.final_path());
                                    ui.close_menu();
                                }
                                if ui.button("Open Folder").clicked() {
                                    open_folder(&item.save_dir);
                                    ui.close_menu();
                                }
                                if item.status == DownloadStatus::Downloading {
                                    if ui.button("Pause").clicked() {
                                        self.manager.pause_download(&item.id);
                                        ui.close_menu();
                                    }
                                } else if ui.button("Resume").clicked() {
                                    self.manager.start_download(item.id.clone());
                                    ui.close_menu();
                                }
                                if !item.is_torrent() && ui.button("Refresh Link").clicked() {
                                    self.refresh_link_id = Some(item.id.clone());
                                    self.refresh_link_url = item.url.clone();
                                    ui.close_menu();
                                }
                                if ui.button("Delete").clicked() {
                                    self.confirm_delete_id = Some(item.id.clone());
                                    self.confirm_delete_bulk.clear();
                                    self.delete_disk_file = false;
                                    ui.close_menu();
                                }
                            });
                            ui.add_space(10.0);
                        }
                    });
                }
            });

        // Add URL Modal
        if self.show_add_modal {
            egui::Window::new("Add New Download")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(540.0);
                    let trimmed_preview = self.new_url.trim();
                    let (kind_lbl, kind_bg, kind_fg) = if trimmed_preview.is_empty() {
                        ("HTTP / Video / Torrent / FTP", BG_SURFACE, TEXT_SECONDARY)
                    } else if rust_idm::resolvers::is_video_url(trimmed_preview) {
                        ("Video / Audio (yt-dlp)", egui::Color32::from_rgb(72, 26, 31), STATUS_ERROR)
                    } else if is_torrent_source(trimmed_preview) {
                        ("BitTorrent", egui::Color32::from_rgb(51, 36, 88), ACCENT_TORRENT)
                    } else if DownloadManager::is_ftp_url(trimmed_preview) {
                        ("FTP / FTPS", egui::Color32::from_rgb(27, 50, 94), ACCENT_CYAN)
                    } else {
                        ("Direct HTTP", egui::Color32::from_rgb(27, 50, 94), ACCENT_PRIMARY)
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Download URL").strong().size(12.0).color(TEXT_SECONDARY));
                        egui::Frame::none()
                            .fill(kind_bg)
                            .rounding(6.0)
                            .inner_margin(egui::Margin::symmetric(8.0, 2.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(kind_lbl).size(10.0).strong().color(kind_fg));
                            });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_url)
                                .hint_text("https://..., magnet:?..., ftp://..., youtube.com/...")
                                .desired_width(355.0),
                        );
                        if ui.button("Paste").on_hover_text("Paste URL from clipboard").clicked() {
                            if let Some(cb) = self.clipboard.as_mut() {
                                if let Ok(txt) = cb.get_text() {
                                    self.new_url = txt.trim().to_string();
                                    self.url_error = None;
                                }
                            }
                        }
                        if ui.button("Browse .torrent").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Torrent Files", &["torrent"])
                                .pick_file()
                            {
                                self.new_url = path.to_string_lossy().to_string();
                                self.url_error = None;
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Custom Filename (optional)").strong().size(12.0).color(TEXT_SECONDARY));
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_filename)
                            .hint_text("Leave empty to auto-detect")
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Save Directory").strong().size(12.0).color(TEXT_SECONDARY));
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        let mut dir_str = self.new_save_dir.to_string_lossy().to_string();
                        ui.add_enabled(
                            false,
                            egui::TextEdit::singleline(&mut dir_str).desired_width(452.0),
                        );
                        if ui.button("Browse...").clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.new_save_dir = folder;
                            }
                        }
                    });

                    if rust_idm::resolvers::is_video_url(&self.new_url) {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Format & Quality").strong().size(12.0).color(TEXT_SECONDARY));
                        ui.add_space(4.0);
                        let sizes_snap = self
                            .format_sizes
                            .lock()
                            .ok()
                            .filter(|_| self.format_sizes_url == self.new_url.trim())
                            .map(|g| g.clone())
                            .unwrap_or_default();
                        ui.horizontal(|ui| {
                            for (lbl, preset) in [
                                ("Best", MediaFormat::Best),
                                ("4K", MediaFormat::Mp4_4k),
                                ("1080p", MediaFormat::Mp4_1080p),
                                ("720p", MediaFormat::Mp4_720p),
                                ("MP3", MediaFormat::Mp3Audio),
                                ("FLAC", MediaFormat::FlacAudio),
                            ] {
                                let active = self.new_media_format == preset;
                                let btn = egui::Button::new(
                                    egui::RichText::new(lbl)
                                        .size(11.5)
                                        .strong()
                                        .color(if active { ACCENT_CYAN } else { TEXT_PRIMARY }),
                                )
                                .fill(if active { egui::Color32::from_rgb(27, 50, 94) } else { BG_CARD })
                                .stroke(egui::Stroke::new(
                                    if active { 1.2_f32 } else { 1.0_f32 },
                                    if active { ACCENT_PRIMARY } else { BORDER_SUBTLE },
                                ))
                                .rounding(7.0);
                                if ui.add_sized([78.0, 28.0], btn).clicked() {
                                    self.new_media_format = preset;
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("new_media_format")
                                .width(360.0)
                                .selected_text(format_with_size(self.new_media_format, &sizes_snap))
                                .show_ui(ui, |ui| {
                                    for &fmt in MediaFormat::ALL {
                                        ui.selectable_value(
                                            &mut self.new_media_format,
                                            fmt,
                                            format_with_size(fmt, &sizes_snap),
                                        );
                                    }
                                });
                            let loading = self.format_sizes_loading.load(Ordering::Relaxed);
                            if ui
                                .add_enabled(
                                    !loading,
                                    egui::Button::new(if loading { "Loading..." } else { "Fetch Sizes" }),
                                )
                                .on_hover_text("Fetch exact download sizes for each format via yt-dlp")
                                .clicked()
                            {
                                let u = self.new_url.trim().to_string();
                                self.format_sizes_url = u.clone();
                                spawn_fetch_sizes(
                                    u,
                                    self.format_sizes.clone(),
                                    self.format_sizes_loading.clone(),
                                );
                            }
                        });
                        ui.add_space(4.0);
                        let mut subs_on = self.manager.auto_subtitles.load(Ordering::Relaxed);
                        if ui
                            .checkbox(&mut subs_on, "Download Subtitles (.srt — ar, en, fr)")
                            .changed()
                        {
                            self.manager
                                .auto_subtitles
                                .store(subs_on, Ordering::Relaxed);
                        }
                    } else {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Connections (Threads):").color(TEXT_SECONDARY));
                            ui.add(egui::Slider::new(&mut self.new_threads, 1..=16));
                        });
                    }

                    if let Some(err) = &self.url_error {
                        ui.add_space(4.0);
                        ui.colored_label(STATUS_ERROR, err);
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let start_btn = egui::Button::new(
                            egui::RichText::new("Start Download")
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(ACCENT_PRIMARY)
                        .rounding(8.0);
                        if ui.add_sized([132.0, 32.0], start_btn).clicked() {
                            let trimmed = self.new_url.trim().to_string();
                            let valid = trimmed.starts_with("http://")
                                || trimmed.starts_with("https://")
                                || DownloadManager::is_ftp_url(&trimmed)
                                || is_torrent_source(&trimmed);
                            if valid {
                                let custom = if self.new_filename.trim().is_empty() {
                                    None
                                } else {
                                    Some(self.new_filename.trim().to_string())
                                };
                                self.manager.add_download_with_format(
                                    trimmed,
                                    self.new_save_dir.clone(),
                                    custom,
                                    self.new_threads,
                                    self.new_media_format,
                                );
                                self.new_url.clear();
                                self.new_filename.clear();
                                self.url_error = None;
                                self.show_add_modal = false;
                            } else {
                                self.url_error = Some(
                                    "Please enter a valid http://, https://, ftp://, magnet: link, or .torrent path.".to_string(),
                                );
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_add_modal = false;
                            self.url_error = None;
                        }
                    });
                });
        }

        // Incoming Download Confirmation Modal (IDM-style approval dialog)
        if self.pending_modal.is_some() {
            let mut approve = false;
            let mut cancel = false;
            let mut pick_dir = false;
            if let Some(pending) = self.pending_modal.as_mut() {
                let is_torr = is_torrent_source(&pending.url);
                egui::Window::new(if is_torr {
                    "Confirm New Torrent"
                } else {
                    "Confirm New Download"
                })
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(480.0);
                    ui.label(
                        egui::RichText::new("Do you want to start this download?")
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("URL:").size(12.0).color(TEXT_SECONDARY));
                    ui.add_enabled(
                        false,
                        egui::TextEdit::singleline(&mut pending.url)
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(6.0);
                    ui.label("Filename (optional):");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.pending_filename_input)
                            .hint_text("Auto-detect")
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(6.0);
                    ui.label("Save Directory:");
                    ui.horizontal(|ui| {
                        let mut dir_str = pending.save_dir.to_string_lossy().to_string();
                        ui.add_enabled(
                            false,
                            egui::TextEdit::singleline(&mut dir_str).desired_width(350.0),
                        );
                        if ui.button("Browse...").clicked() {
                            pick_dir = true;
                        }
                    });

                    if rust_idm::resolvers::is_video_url(&pending.url) {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Format / Quality:");
                            let sizes_snap = self
                                .format_sizes
                                .lock()
                                .ok()
                                .filter(|_| self.format_sizes_url == pending.url.trim())
                                .map(|g| g.clone())
                                .unwrap_or_default();
                            egui::ComboBox::from_id_salt("pending_media_format")
                                .width(265.0)
                                .selected_text(format_with_size(
                                    self.pending_media_format,
                                    &sizes_snap,
                                ))
                                .show_ui(ui, |ui| {
                                    for &fmt in MediaFormat::ALL {
                                        ui.selectable_value(
                                            &mut self.pending_media_format,
                                            fmt,
                                            format_with_size(fmt, &sizes_snap),
                                        );
                                    }
                                });
                            let loading = self.format_sizes_loading.load(Ordering::Relaxed);
                            if ui
                                .add_enabled(
                                    !loading,
                                    egui::Button::new(if loading { "Loading..." } else { "Sizes" }),
                                )
                                .on_hover_text("Fetch estimated download sizes for each format")
                                .clicked()
                            {
                                let u = pending.url.trim().to_string();
                                self.format_sizes_url = u.clone();
                                spawn_fetch_sizes(
                                    u,
                                    self.format_sizes.clone(),
                                    self.format_sizes_loading.clone(),
                                );
                            }
                        });
                    } else if !is_torr {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Connections (Threads):");
                            ui.add(egui::Slider::new(&mut pending.threads, 1..=16));
                        });
                    }

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let start_btn = egui::Button::new(
                            egui::RichText::new("▶ Start Download")
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(STATUS_SUCCESS)
                        .rounding(8.0);
                        if ui.add_sized([150.0, 32.0], start_btn).clicked() {
                            approve = true;
                        }
                        if ui.add_sized([90.0, 32.0], egui::Button::new("Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });

                if pick_dir {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        pending.save_dir = folder;
                    }
                }
            }

            if approve {
                if let Some(pending) = self.pending_modal.take() {
                    let custom = {
                        let t = self.pending_filename_input.trim();
                        if t.is_empty() {
                            None
                        } else {
                            Some(t.to_string())
                        }
                    };
                    self.manager.add_download_with_format(
                        pending.url,
                        pending.save_dir,
                        custom,
                        pending.threads,
                        self.pending_media_format,
                    );
                    self.pending_filename_input.clear();
                }
            } else if cancel {
                self.pending_modal = None;
                self.pending_filename_input.clear();
            }
        }

        // Batch URL Download Modal
        if self.show_batch_modal {
            egui::Window::new("Batch Download (Multiple URLs)")
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(500.0);
                    ui.label("Paste one URL per line (HTTP, HTTPS, magnet:, .torrent, video):");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.batch_urls_text)
                            .desired_rows(8)
                            .desired_width(f32::INFINITY)
                            .hint_text("https://example.com/file1.zip\nhttps://example.com/file2.iso"),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Start All").clicked() {
                            let lines: Vec<String> = self
                                .batch_urls_text
                                .lines()
                                .map(|l| l.trim().to_string())
                                .filter(|l| {
                                    l.starts_with("http://")
                                        || l.starts_with("https://")
                                        || is_torrent_source(l)
                                })
                                .collect();
                            for u in lines {
                                self.manager.add_download(
                                    u,
                                    self.new_save_dir.clone(),
                                    None,
                                    self.new_threads,
                                );
                            }
                            self.batch_urls_text.clear();
                            self.show_batch_modal = false;
                        }
                        if ui.button("Import .txt...").clicked() {
                            if let Some(file) = rfd::FileDialog::new()
                                .add_filter("Text files", &["txt"])
                                .pick_file()
                            {
                                if let Ok(content) = std::fs::read_to_string(file) {
                                    self.batch_urls_text = content;
                                }
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_batch_modal = false;
                        }
                    });
                });
        }

        // Keyboard Shortcuts Help Modal (F1)
        if self.show_shortcuts_modal {
            egui::Window::new("Keyboard Shortcuts (F1)")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(340.0);
                    egui::Grid::new("shortcuts_grid")
                        .num_columns(2)
                        .spacing([24.0, 6.0])
                        .show(ui, |ui| {
                            for (key, desc) in [
                                ("Ctrl + N", "Add new download URL"),
                                ("Ctrl + F", "Focus search bar"),
                                ("Ctrl + A", "Select all visible items"),
                                ("Space", "Pause / Resume selected"),
                                ("Delete", "Delete selected item(s)"),
                                ("Double-Click", "Open completed file"),
                                ("Right-Click", "Open context menu"),
                                ("F1", "Toggle this shortcuts help"),
                            ] {
                                ui.label(egui::RichText::new(key).strong().color(ACCENT_CYAN));
                                ui.label(desc);
                                ui.end_row();
                            }
                        });
                    ui.add_space(8.0);
                    if ui.button("Close").clicked() {
                        self.show_shortcuts_modal = false;
                    }
                });
        }

        // System Status / Diagnostics Modal (cached + hidden CREATE_NO_WINDOW so CMD never flashes!)
        if self.show_status_modal {
            if self.status_cache.is_none() {
                let has_tool = |name: &str| -> bool {
                    let tool_path = rust_idm::resolvers::find_tool_path(name);
                    let mut cmd = std::process::Command::new(&tool_path);
                    cmd.arg("--version")
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null());
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
                    }
                    cmd.status().map(|s| s.success()).unwrap_or(false)
                };
                self.status_cache = Some(vec![
                    ("yt-dlp (video/audio)", has_tool("yt-dlp")),
                    ("ffmpeg (merge/convert)", has_tool("ffmpeg")),
                    ("curl (FTP/FTPS)", has_tool("curl")),
                    ("deno (JS runtime)", has_tool("deno")),
                ]);
            }
            egui::Window::new("System Status & Diagnostics")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(380.0);
                    if let Some(tools) = &self.status_cache {
                        for &(label, ok) in tools {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(if ok { "●" } else { "○" })
                                        .color(if ok { STATUS_SUCCESS } else { TEXT_SECONDARY }),
                                );
                                ui.label(format!("{label}: {}", if ok { "Installed" } else { "Not found" }));
                            });
                        }
                    }
                    ui.separator();
                    ui.label(format!("Version: v{CURRENT_VERSION}"));
                    ui.label(format!("Mobile LAN URL: {}", self.cached_mobile_url));
                    ui.label(format!(
                        "Capture Server (45678): {}",
                        if self.server_online.load(Ordering::Relaxed) {
                            "Online"
                        } else {
                            "Offline"
                        }
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Re-check").clicked() {
                            self.status_cache = None;
                        }
                        if ui.button("Close").clicked() {
                            self.show_status_modal = false;
                        }
                    });
                });
        }

        // Auto-expiring floating Toast Notifications (bottom-right)
        self.toasts.retain(|(_, ts)| ts.elapsed() < Duration::from_secs(4));
        if !self.toasts.is_empty() {
            egui::Area::new(egui::Id::new("toast_area"))
                .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
                .show(ctx, |ui| {
                    for (msg, _) in &self.toasts {
                        egui::Frame::none()
                            .fill(BG_SURFACE)
                            .stroke(egui::Stroke::new(1.0_f32, ACCENT_PRIMARY))
                            .rounding(8.0)
                            .inner_margin(egui::Margin::symmetric(12.0, 7.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(msg).size(12.0).color(TEXT_PRIMARY));
                            });
                        ui.add_space(4.0);
                    }
                });
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        // Offline Phone QR Code Modal
        if self.show_qr_modal {
            let url = self.cached_mobile_url.clone();
            egui::Window::new("Scan to Open Mobile PWA (Offline QR)")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new(&url).small().color(TEXT_SECONDARY));
                        ui.add_space(8.0);
                        match qrcode::QrCode::new(url.as_bytes()) {
                            Ok(code) => {
                                let width = code.width();
                                let quiet = 2usize;
                                let scale = 6.0_f32;
                                let total = (width + quiet * 2) as f32 * scale;
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(total, total),
                                    egui::Sense::hover(),
                                );
                                let painter = ui.painter();
                                painter.rect_filled(rect, 6.0, egui::Color32::WHITE);
                                let colors = code.to_colors();
                                for y in 0..width {
                                    for x in 0..width {
                                        if colors[y * width + x] == qrcode::Color::Dark {
                                            let px = rect.left() + (x + quiet) as f32 * scale;
                                            let py = rect.top() + (y + quiet) as f32 * scale;
                                            let cell = egui::Rect::from_min_size(
                                                egui::pos2(px, py),
                                                egui::vec2(scale, scale),
                                            );
                                            painter.rect_filled(cell, 0.0, egui::Color32::BLACK);
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                ui.label(format!("QR error: {e}"));
                            }
                        }
                        ui.add_space(8.0);
                        if ui.button("Close").clicked() {
                            self.show_qr_modal = false;
                        }
                    });
                });
        }

        // Selective Torrent File Picker Modal
        let mut close_torrent_files = false;
        let mut apply_torrent_files: Option<(String, Vec<usize>)> = None;
        if let Some((tid, files)) = &mut self.torrent_files_modal {
            egui::Window::new("Select Torrent Files")
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(500.0);
                    ui.horizontal(|ui| {
                        if ui.button("Select All").clicked() {
                            for f in files.iter_mut() {
                                f.selected = true;
                            }
                        }
                        if ui.button("Select None").clicked() {
                            for f in files.iter_mut() {
                                f.selected = false;
                            }
                        }
                        let total_sel: u64 = files
                            .iter()
                            .filter(|f| f.selected)
                            .map(|f| f.size)
                            .sum();
                        ui.label(
                            egui::RichText::new(format!(
                                "Selected: {}",
                                format_bytes(total_sel)
                            ))
                            .small()
                            .color(TEXT_SECONDARY),
                        );
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.torrent_files_search)
                            .hint_text("Filter files...")
                            .desired_width(f32::INFINITY),
                    );
                    let tf_query = self.torrent_files_search.trim().to_lowercase();
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(ui, |ui| {
                            for f in files.iter_mut() {
                                if !tf_query.is_empty()
                                    && !f.name.to_lowercase().contains(&tf_query)
                                {
                                    continue;
                                }
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut f.selected, &f.name);
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new(format_bytes(f.size))
                                                    .small()
                                                    .color(TEXT_SECONDARY),
                                            );
                                        },
                                    );
                                });
                            }
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Apply Selection").clicked() {
                            let idxs: Vec<usize> = files
                                .iter()
                                .filter(|f| f.selected)
                                .map(|f| f.index)
                                .collect();
                            apply_torrent_files = Some((tid.clone(), idxs));
                            close_torrent_files = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_torrent_files = true;
                        }
                    });
                });
        }
        if let Some((tid, idxs)) = apply_torrent_files {
            let count = idxs.len();
            self.manager.set_torrent_selected_files(tid, idxs);
            self.protocol_status = Some(format!("✓ Torrent files updated ({count} selected)"));
        }
        if close_torrent_files {
            self.torrent_files_modal = None;
        }

        // Refresh Expired Link Modal
        if let Some(ref_id) = self.refresh_link_id.clone() {
            egui::Window::new("Refresh Expired Download Link")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(480.0);
                    ui.label("Paste the new URL — RustIDM will resume from existing progress:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.refresh_link_url)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Update & Resume").clicked() {
                            self.manager
                                .replace_download_url(&ref_id, self.refresh_link_url.clone());
                            self.refresh_link_id = None;
                            self.refresh_link_url.clear();
                        }
                        if ui.button("Cancel").clicked() {
                            self.refresh_link_id = None;
                            self.refresh_link_url.clear();
                        }
                    });
                });
        }

        // Delete Confirmation Modal (Single or Multi-Select)
        if !self.confirm_delete_bulk.is_empty() {
            let count = self.confirm_delete_bulk.len();
            egui::Window::new("Confirm Delete")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("Remove {count} selected downloads from the list?"));
                    ui.checkbox(&mut self.delete_disk_file, "Also delete downloaded files from disk");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(format!("Delete ({count})")).clicked() {
                            for id in self.confirm_delete_bulk.drain(..) {
                                self.manager.remove_download(&id, self.delete_disk_file);
                                self.selected_ids.remove(&id);
                                if self.selected_id.as_deref() == Some(&id) {
                                    self.selected_id = None;
                                }
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_delete_bulk.clear();
                        }
                    });
                });
        } else if let Some(del_id) = self.confirm_delete_id.clone() {
            egui::Window::new("Confirm Delete")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Remove this download from the list?");
                    ui.checkbox(&mut self.delete_disk_file, "Also delete downloaded file from disk");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            self.manager.remove_download(&del_id, self.delete_disk_file);
                            self.selected_ids.remove(&del_id);
                            if self.selected_id.as_deref() == Some(&del_id) {
                                self.selected_id = None;
                            }
                            self.confirm_delete_id = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_delete_id = None;
                        }
                    });
                });
        }
    }
}

fn status_label(
    ui: &mut egui::Ui,
    status: &DownloadStatus,
    threads: usize,
    is_torrent: bool,
    peers: usize,
) {
    let (text, color) = match status {
        DownloadStatus::Queued => ("Queued".to_string(), TEXT_SECONDARY),
        DownloadStatus::Downloading if is_torrent => {
            (format!("Torrenting • {peers} peers"), ACCENT_TORRENT)
        }
        DownloadStatus::Downloading => (format!("Downloading • {threads} threads"), ACCENT_CYAN),
        DownloadStatus::Paused => ("Paused • Resumable".to_string(), STATUS_WARNING),
        DownloadStatus::Completed => ("Completed".to_string(), STATUS_SUCCESS),
        DownloadStatus::Error(_) => ("Error".to_string(), STATUS_ERROR),
    };
    ui.label(egui::RichText::new(text).size(12.0).color(color));
}

fn file_ext_badge(filename: &str) -> String {
    Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_uppercase())
        .filter(|e| !e.is_empty() && e.len() <= 4)
        .unwrap_or_else(|| "FILE".to_string())
}

fn is_downloadable_url(s: &str) -> bool {
    if is_torrent_source(s) {
        return true;
    }
    if rust_idm::resolvers::is_mega_url(s) || rust_idm::resolvers::is_video_url(s) {
        return true;
    }
    if !s.starts_with("http://") && !s.starts_with("https://") {
        return false;
    }
    let lower = s.split('?').next().unwrap_or(s).to_lowercase();
    DOWNLOADABLE_EXTS.iter().any(|ext| lower.ends_with(ext))
        || lower.contains("drive.google.com/file/")
        || lower.contains("mediafire.com/file/")
        || lower.contains("dropbox.com/")
        || lower.contains("1drv.ms/")
}

fn extension_folder_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // Check next to exe or project root (target/release/../..)
            let candidate1 = dir.join("browser-extension");
            if candidate1.exists() {
                return candidate1;
            }
            if let Some(root) = dir.parent().and_then(|p| p.parent()) {
                let candidate2 = root.join("browser-extension");
                if candidate2.exists() {
                    return candidate2;
                }
            }
        }
    }
    PathBuf::from(r"C:\Users\djall\.gemini\antigravity\scratch\rust-idm\browser-extension")
}

fn register_rustidm_protocol() -> String {
    #[cfg(windows)]
    {
        let Ok(exe) = std::env::current_exe() else {
            return "Cannot locate exe".to_string();
        };
        let exe_str = exe.to_string_lossy();
        let cmd_val = format!("\"{exe_str}\" \"%1\"");
        let cmds = [
            vec!["add", r"HKCU\Software\Classes\rustidm", "/ve", "/d", "URL:RustIDM Protocol", "/f"],
            vec!["add", r"HKCU\Software\Classes\rustidm", "/v", "URL Protocol", "/d", "", "/f"],
            vec!["add", r"HKCU\Software\Classes\rustidm\shell\open\command", "/ve", "/d", &cmd_val, "/f"],
        ];
        for args in cmds {
            let res = std::process::Command::new("reg").args(args).output();
            if res.is_err() || !res.unwrap().status.success() {
                return "Failed to register protocol".to_string();
            }
        }
        "✓ rustidm:// registered".to_string()
    }
    #[cfg(not(windows))]
    {
        "Windows only".to_string()
    }
}

fn open_folder(path: &PathBuf) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

fn open_file(path: &PathBuf) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

fn draw_brand_logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let rounding = size * 0.22;
    p.rect(
        rect,
        rounding,
        egui::Color32::from_rgb(18, 22, 36),
        egui::Stroke::new(1.5_f32, ACCENT_PRIMARY),
    );

    let c = rect.center();
    let s = size;
    // Vertical cyan shaft
    p.line_segment(
        [egui::pos2(c.x, c.y - s * 0.28), egui::pos2(c.x, c.y + s * 0.12)],
        egui::Stroke::new(3.0_f32, ACCENT_CYAN),
    );
    // Electric blue chevron
    p.line_segment(
        [egui::pos2(c.x - s * 0.19, c.y - s * 0.04), egui::pos2(c.x, c.y + s * 0.16)],
        egui::Stroke::new(3.0_f32, ACCENT_PRIMARY),
    );
    p.line_segment(
        [egui::pos2(c.x + s * 0.19, c.y - s * 0.04), egui::pos2(c.x, c.y + s * 0.16)],
        egui::Stroke::new(3.0_f32, ACCENT_PRIMARY),
    );
    // Emerald base bar
    p.line_segment(
        [egui::pos2(c.x - s * 0.24, c.y + s * 0.28), egui::pos2(c.x + s * 0.24, c.y + s * 0.28)],
        egui::Stroke::new(2.8_f32, STATUS_SUCCESS),
    );
}

fn format_with_size(fmt: MediaFormat, sizes: &HashMap<MediaFormat, u64>) -> String {
    match sizes.get(&fmt) {
        Some(&bytes) if bytes > 0 => format!("{}  —  {}", fmt.label(), format_bytes(bytes)),
        _ => fmt.label().to_string(),
    }
}

fn draw_speed_graph(ui: &mut egui::Ui, history: &VecDeque<f64>) {
    let desired = egui::vec2(ui.available_width(), 42.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        6.0,
        BG_SURFACE,
        egui::Stroke::new(1.0_f32, BORDER_SUBTLE),
    );
    if history.len() < 2 {
        return;
    }
    let max_val = history
        .iter()
        .copied()
        .fold(1024.0_f64, |a, b| a.max(b));
    let n = (history.len() - 1) as f32;
    let pts: Vec<egui::Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = rect.left() + 4.0 + (i as f32 / n) * (rect.width() - 8.0);
            let frac = (v / max_val).clamp(0.0, 1.0) as f32;
            let y = rect.bottom() - 4.0 - frac * (rect.height() - 8.0);
            egui::pos2(x, y)
        })
        .collect();
    for pair in pts.windows(2) {
        p.line_segment([pair[0], pair[1]], egui::Stroke::new(1.8_f32, ACCENT_CYAN));
    }
}

fn spawn_fetch_sizes(
    url: String,
    target: Arc<Mutex<HashMap<MediaFormat, u64>>>,
    loading: Arc<AtomicBool>,
) {
    loading.store(true, Ordering::Relaxed);
    if let Ok(mut g) = target.lock() {
        g.clear();
    }
    std::thread::spawn(move || {
        if let Ok(map) = rust_idm::resolvers::fetch_video_format_sizes(&url) {
            if let Ok(mut g) = target.lock() {
                *g = map;
            }
        }
        loading.store(false, Ordering::Relaxed);
    });
}

fn spawn_auto_install(asset_url: String, update_status: Arc<Mutex<Option<String>>>) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(r) => r,
            Err(_) => return,
        };
        if let Err(e) = rt.block_on(updater::download_and_install_update(&asset_url)) {
            if let Ok(mut s) = update_status.lock() {
                *s = Some(format!("Update failed: {e}"));
            }
        }
    });
}

fn spawn_update_check(
    available_update: Arc<Mutex<Option<UpdateInfo>>>,
    update_status: Arc<Mutex<Option<String>>>,
    notifications_enabled: Arc<AtomicBool>,
    manual: bool,
) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(r) => r,
            Err(_) => return,
        };
        match rt.block_on(updater::check_for_update()) {
            Ok(Some(info)) => {
                let ver = info.version.clone();
                if let Ok(mut g) = available_update.lock() {
                    *g = Some(info);
                }
                if let Ok(mut s) = update_status.lock() {
                    *s = Some(format!("✓ Update v{ver} available"));
                }
                if notifications_enabled.load(Ordering::Relaxed) {
                    rust_idm::notify::send_notification(
                        "RustIDM Pro Update Available",
                        &format!("Version v{ver} is ready to download!"),
                    );
                }
            }
            Ok(None) => {
                if manual {
                    if let Ok(mut s) = update_status.lock() {
                        *s = Some(format!("✓ Up to date (v{CURRENT_VERSION})"));
                    }
                }
            }
            Err(e) => {
                if manual {
                    if let Ok(mut s) = update_status.lock() {
                        *s = Some(format!("Check failed: {e}"));
                    }
                }
            }
        }
    });
}

fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn lang_state_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("rust-idm")
        .join("lang.txt")
}

fn load_saved_lang() -> Lang {
    let code = std::fs::read_to_string(lang_state_path()).unwrap_or_default();
    let c = code.trim().to_lowercase();
    Lang::ALL
        .iter()
        .copied()
        .find(|l| l.code() == c)
        .unwrap_or(Lang::En)
}

fn save_lang(lang: Lang) {
    let p = lang_state_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(p, lang.code());
}

fn install_unicode_fallback_font(ctx: &egui::Context, include_heavy_cjk_indic: bool) {
    let candidates: &[&str] = if cfg!(windows) {
        if include_heavy_cjk_indic {
            &[
                r"C:\Windows\Fonts\segoeui.ttf",
                r"C:\Windows\Fonts\Nirmala.ttf",
                r"C:\Windows\Fonts\msyh.ttc",
                r"C:\Windows\Fonts\msgothic.ttc",
                r"C:\Windows\Fonts\malgun.ttf",
            ]
        } else {
            &[r"C:\Windows\Fonts\segoeui.ttf"]
        }
    } else if cfg!(target_os = "macos") {
        if include_heavy_cjk_indic {
            &[
                "/System/Library/Fonts/SFNS.ttf",
                "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
                "/System/Library/Fonts/Hiragino Sans GB.ttc",
                "/System/Library/Fonts/AppleSDGothicNeo.ttc",
            ]
        } else {
            &["/System/Library/Fonts/SFNS.ttf"]
        }
    } else if include_heavy_cjk_indic {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansBengali-Regular.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ]
    } else {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        ]
    };

    let mut fonts = egui::FontDefinitions::default();
    let mut added = Vec::new();
    for (idx, path) in candidates.iter().enumerate() {
        if let Ok(bytes) = std::fs::read(path) {
            let name = format!("sys_unicode_{idx}");
            fonts
                .font_data
                .insert(name.clone(), egui::FontData::from_owned(bytes));
            added.push(name);
        }
    }
    if !added.is_empty() {
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            for name in &added {
                fam.push(name.clone());
            }
        }
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            for name in &added {
                fam.push(name.clone());
            }
        }
        ctx.set_fonts(fonts);
    }
}

/// Draws a Figma v2 styled settings row with title, description, and sliding pill toggle switch.
fn toggle_row(ui: &mut egui::Ui, title: &str, desc: &str, on: &mut bool) -> bool {
    let mut changed = false;
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(10.0)
        .inner_margin(egui::Margin::symmetric(14.0, 9.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .size(13.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        egui::RichText::new(desc)
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                });
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        let desired_size = egui::vec2(36.0, 20.0);
                        let (rect, resp) =
                            ui.allocate_exact_size(desired_size, egui::Sense::click());
                        if resp.clicked() {
                            *on = !*on;
                            changed = true;
                        }
                        let bg = if *on { ACCENT_PRIMARY } else { BG_SURFACE };
                        ui.painter().rect_filled(rect, 10.0, bg);
                        let knob_x = if *on {
                            rect.right() - 10.0
                        } else {
                            rect.left() + 10.0
                        };
                        ui.painter().circle_filled(
                            egui::pos2(knob_x, rect.center().y),
                            7.0,
                            egui::Color32::WHITE,
                        );
                    },
                );
            });
        });
    ui.add_space(6.0);
    changed
}

fn trim_working_set() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> isize;
            fn SetProcessWorkingSetSize(hProcess: isize, dwMin: usize, dwMax: usize) -> i32;
        }
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

fn is_startup_enabled() -> bool {
    #[cfg(windows)]
    {
        std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "RustIDMPro",
            ])
            .output()
            .is_ok_and(|o| o.status.success())
    }
    #[cfg(target_os = "macos")]
    {
        dirs::home_dir()
            .map(|h| h.join("Library/LaunchAgents/com.rustidm.pro.plist").exists())
            .unwrap_or(false)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        false
    }
}

fn set_startup_enabled(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        if enable {
            let exe = std::env::current_exe().map_err(|e| format!("Exe error: {e}"))?;
            let val = format!("\"{}\" --background", exe.to_string_lossy());
            let out = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "RustIDMPro",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &val,
                    "/f",
                ])
                .output()
                .map_err(|e| format!("Registry error: {e}"))?;
            if !out.status.success() {
                return Err("Failed to add startup entry".to_string());
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "RustIDMPro",
                    "/f",
                ])
                .output();
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir().ok_or_else(|| "Home directory not found".to_string())?;
        let agents_dir = home.join("Library/LaunchAgents");
        let plist_path = agents_dir.join("com.rustidm.pro.plist");
        if enable {
            let exe = std::env::current_exe().map_err(|e| format!("Exe error: {e}"))?;
            std::fs::create_dir_all(&agents_dir).map_err(|e| format!("Dir error: {e}"))?;
            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.rustidm.pro</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>--background</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#,
                exe.to_string_lossy()
            );
            std::fs::write(&plist_path, plist).map_err(|e| format!("Plist write error: {e}"))?;
        } else if plist_path.exists() {
            let _ = std::fs::remove_file(&plist_path);
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = enable;
        Err("Not supported on this OS".to_string())
    }
}
