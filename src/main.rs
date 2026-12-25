#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use rust_idm::{engine::DownloadManager, icon, server};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon as TrayIconImage, MouseButton, TrayIconBuilder, TrayIconEvent};
use ui::RustIdmApp;

const WINDOW_TITLE: &str = "RustIDM Pro — Multi-Threaded Download Manager";

#[allow(dead_code)]
pub struct TrayHandles {
    pub _tray: tray_icon::TrayIcon,
    pub show_id: MenuId,
    pub toggle_capture_id: MenuId,
    pub quit_id: MenuId,
}

#[cfg(windows)]
fn show_native_window_by_title(title: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> isize;
        fn ShowWindow(hWnd: isize, nCmdShow: i32) -> i32;
        fn SetForegroundWindow(hWnd: isize) -> i32;
    }

    const SW_RESTORE: i32 = 9;
    const SW_SHOW: i32 = 5;

    let wide: Vec<u16> = OsStr::new(title).encode_wide().chain(Some(0)).collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
        if hwnd != 0 {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(not(windows))]
fn show_native_window_by_title(_title: &str) {}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let start_in_background = args.iter().any(|a| a == "--background");

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    let manager = DownloadManager::new(runtime.handle().clone());
    let default_dir = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));

    // Handle CLI URL arguments (e.g. from rustidm:// protocol or shortcut)
    for arg in &args {
        let cleaned = arg.strip_prefix("rustidm://").unwrap_or(arg).trim();
        if cleaned.starts_with("http://") || cleaned.starts_with("https://") {
            manager.add_download(cleaned.to_string(), default_dir.clone(), None, 8);
        }
    }

    let auto_capture_enabled = Arc::new(AtomicBool::new(true));
    let server_online = Arc::new(AtomicBool::new(false));
    let show_window_flag = Arc::new(AtomicBool::new(false));
    let is_visible_flag = Arc::new(AtomicBool::new(!start_in_background));

    {
        let _guard = runtime.enter();
        server::spawn_capture_server(
            manager.clone(),
            default_dir,
            auto_capture_enabled.clone(),
            server_online.clone(),
            show_window_flag.clone(),
        );
    }

    // Build Brand Icon (64x64 for window, 32x32 for System Tray)
    let window_icon = eframe::egui::IconData {
        rgba: icon::generate_icon_rgba(64),
        width: 64,
        height: 64,
    };

    let tray_menu = Menu::new();
    let show_item = MenuItem::new("Show RustIDM Pro", true, None);
    let toggle_item = MenuItem::new("Auto-Capture: ON (Click to Toggle)", true, None);
    let quit_item = MenuItem::new("Quit RustIDM Pro", true, None);
    let _ = tray_menu.append_items(&[
        &show_item,
        &toggle_item,
        &PredefinedMenuItem::separator(),
        &quit_item,
    ]);

    let tray_img = TrayIconImage::from_rgba(icon::generate_icon_rgba(32), 32, 32)
        .expect("Failed to create tray icon");
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip("RustIDM Pro — Running in Background")
        .with_icon(tray_img)
        .build()
        .ok();

    let show_id = show_item.id().clone();
    let toggle_capture_id = toggle_item.id().clone();
    let quit_id = quit_item.id().clone();

    let tray_handles = tray.map(|t| TrayHandles {
        _tray: t,
        show_id: show_id.clone(),
        toggle_capture_id: toggle_capture_id.clone(),
        quit_id: quit_id.clone(),
    });

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 730.0])
            .with_min_inner_size([800.0, 540.0])
            .with_title(WINDOW_TITLE)
            .with_icon(Arc::new(window_icon))
            .with_visible(!start_in_background),
        ..Default::default()
    };

    eframe::run_native(
        "RustIDM Pro",
        native_options,
        Box::new(move |cc| {
            ui::apply_figma_theme(&cc.egui_ctx);

            // Handle tray events reliably even when the window is hidden in the tray
            let ctx_waker = cc.egui_ctx.clone();
            let show_waker = show_window_flag.clone();
            let vis_waker = is_visible_flag.clone();
            let cap_waker = auto_capture_enabled.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(120));

                let mut need_show = show_waker.swap(false, Ordering::Relaxed);
                while let Ok(ev) = MenuEvent::receiver().try_recv() {
                    if ev.id == show_id {
                        need_show = true;
                    } else if ev.id == toggle_capture_id {
                        let next = !cap_waker.load(Ordering::Relaxed);
                        cap_waker.store(next, Ordering::Relaxed);
                        ctx_waker.request_repaint();
                    } else if ev.id == quit_id {
                        std::process::exit(0);
                    }
                }

                while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } = ev
                    {
                        need_show = true;
                    }
                }

                if need_show {
                    vis_waker.store(true, Ordering::Relaxed);
                    show_native_window_by_title(WINDOW_TITLE);
                    ctx_waker.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                    ctx_waker.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                    ctx_waker.request_repaint();
                }
            });

            Ok(Box::new(RustIdmApp::new(
                manager,
                auto_capture_enabled,
                server_online,
                is_visible_flag,
                tray_handles,
            )))
        }),
    )
}
