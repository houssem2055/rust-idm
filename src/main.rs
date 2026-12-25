#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use rust_idm::{engine::DownloadManager, icon, server};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tray_icon::menu::{Menu, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon as TrayIconImage, TrayIconBuilder};
use ui::RustIdmApp;

pub struct TrayHandles {
    pub _tray: tray_icon::TrayIcon,
    pub show_id: MenuId,
    pub toggle_capture_id: MenuId,
    pub quit_id: MenuId,
}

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
    let toggle_item = MenuItem::new("Toggle Auto-Capture", true, None);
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

    let tray_handles = tray.map(|t| TrayHandles {
        _tray: t,
        show_id: show_item.id().clone(),
        toggle_capture_id: toggle_item.id().clone(),
        quit_id: quit_item.id().clone(),
    });

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 730.0])
            .with_min_inner_size([800.0, 540.0])
            .with_title("RustIDM Pro — Multi-Threaded Download Manager")
            .with_icon(Arc::new(window_icon))
            .with_visible(!start_in_background),
        ..Default::default()
    };

    eframe::run_native(
        "RustIDM Pro",
        native_options,
        Box::new(move |cc| {
            ui::apply_figma_theme(&cc.egui_ctx);

            // Lightweight background waker: wakes egui ONLY when a tray/show event occurs
            let ctx_waker = cc.egui_ctx.clone();
            let show_waker = show_window_flag.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if show_waker.load(std::sync::atomic::Ordering::Relaxed)
                    || !tray_icon::menu::MenuEvent::receiver().is_empty()
                    || !tray_icon::TrayIconEvent::receiver().is_empty()
                {
                    ctx_waker.request_repaint();
                }
            });

            Ok(Box::new(RustIdmApp::new(
                manager,
                auto_capture_enabled,
                server_online,
                show_window_flag,
                tray_handles,
                !start_in_background,
            )))
        }),
    )
}
