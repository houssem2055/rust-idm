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
fn show_main_window_by_pid() {
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(lpEnumFunc: unsafe extern "system" fn(isize, isize) -> i32, lParam: isize) -> i32;
        fn GetWindowThreadProcessId(hWnd: isize, lpdwProcessId: *mut u32) -> u32;
        fn GetWindowTextW(hWnd: isize, lpString: *mut u16, nMaxCount: i32) -> i32;
        fn ShowWindow(hWnd: isize, nCmdShow: i32) -> i32;
        fn SetForegroundWindow(hWnd: isize) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> u32;
    }

    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    unsafe extern "system" fn enum_cb(hwnd: isize, target_pid: isize) -> i32 {
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == target_pid as u32 {
            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if title.contains("RustIDM Pro") {
                    ShowWindow(hwnd, SW_SHOW);
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                    return 0;
                }
            }
        }
        1
    }

    unsafe {
        let pid = GetCurrentProcessId();
        EnumWindows(enum_cb, pid as isize);
    }
}

#[cfg(not(windows))]
fn show_main_window_by_pid() {}

fn try_activate_existing_instance(args: &[String], start_in_background: bool) -> bool {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let addr: SocketAddr = format!("127.0.0.1:{}", server::LISTEN_PORT)
        .parse()
        .expect("valid loopback addr");

    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(300)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

    let req = "GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    if !resp.contains("\"app\":\"RustIDM\"") {
        return false;
    }

    // Forward any URL / magnet / .torrent arguments to the running instance
    for arg in args {
        let cleaned = arg.strip_prefix("rustidm://").unwrap_or(arg).trim();
        if cleaned.starts_with("http://")
            || cleaned.starts_with("https://")
            || rust_idm::models::is_torrent_source(cleaned)
        {
            if let Ok(mut add_stream) =
                TcpStream::connect_timeout(&addr, Duration::from_millis(300))
            {
                let body = serde_json::json!({ "url": cleaned, "threads": 8 }).to_string();
                let post = format!(
                    "POST /add HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = add_stream.write_all(post.as_bytes());
            }
        }
    }

    // Bring existing window to foreground unless launched with --background
    if !start_in_background {
        if let Ok(mut show_stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(300)) {
            let show_req = "GET /show HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
            let _ = show_stream.write_all(show_req.as_bytes());
        }
    }

    true
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let start_in_background = args.iter().any(|a| a == "--background");

    // Single-instance guard: if RustIDM Pro is already running, forward URLs & show it
    if try_activate_existing_instance(&args, start_in_background) {
        return Ok(());
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .max_blocking_threads(4)
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    let manager = DownloadManager::new(runtime.handle().clone());
    let default_dir = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));

    // Handle CLI URL arguments (e.g. from rustidm:// protocol, magnet:, .torrent, or shortcut)
    for arg in &args {
        let cleaned = arg.strip_prefix("rustidm://").unwrap_or(arg).trim();
        if cleaned.starts_with("http://")
            || cleaned.starts_with("https://")
            || rust_idm::models::is_torrent_source(cleaned)
        {
            manager.add_download(cleaned.to_string(), default_dir.clone(), None, 8);
        }
    }

    let auto_capture_enabled = Arc::new(AtomicBool::new(true));
    let server_online = Arc::new(AtomicBool::new(false));
    let show_window_flag = Arc::new(AtomicBool::new(false));
    let is_visible_flag = Arc::new(AtomicBool::new(!start_in_background));
    let confirm_before_download = Arc::new(AtomicBool::new(true));
    let pending_queue = Arc::new(std::sync::Mutex::new(Vec::<server::PendingDownload>::new()));
    let api_pin = Arc::new(std::sync::Mutex::new(None::<String>));

    {
        let _guard = runtime.enter();
        server::spawn_capture_server(
            manager.clone(),
            default_dir,
            auto_capture_enabled.clone(),
            server_online.clone(),
            show_window_flag.clone(),
            confirm_before_download.clone(),
            pending_queue.clone(),
            api_pin.clone(),
        );
    }

    // Build Brand Icon (64x64 for window, 32x32 for System Tray)
    let window_icon = eframe::egui::IconData {
        rgba: icon::generate_icon_rgba(64),
        width: 64,
        height: 64,
    };

    let native_options = eframe::NativeOptions {
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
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

            // Create TrayIcon inside eframe's main UI thread so Win32 message loop pumps its events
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

            let show_id = show_item.id().clone();
            let toggle_capture_id = toggle_item.id().clone();
            let quit_id = quit_item.id().clone();

            let tray_handles = tray.map(|t| TrayHandles {
                _tray: t,
                show_id: show_id.clone(),
                toggle_capture_id: toggle_capture_id.clone(),
                quit_id: quit_id.clone(),
            });

            // Synchronous Win32 event handlers: work immediately even when window is hidden!
            let ctx_menu = cc.egui_ctx.clone();
            let vis_menu = is_visible_flag.clone();
            let cap_menu = auto_capture_enabled.clone();
            MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
                if ev.id == show_id {
                    vis_menu.store(true, Ordering::Relaxed);
                    show_main_window_by_pid();
                    ctx_menu.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                    ctx_menu.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                    ctx_menu.request_repaint();
                } else if ev.id == toggle_capture_id {
                    let next = !cap_menu.load(Ordering::Relaxed);
                    cap_menu.store(next, Ordering::Relaxed);
                    ctx_menu.request_repaint();
                } else if ev.id == quit_id {
                    std::process::exit(0);
                }
            }));

            let ctx_tray = cc.egui_ctx.clone();
            let vis_tray = is_visible_flag.clone();
            TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } = ev
                {
                    vis_tray.store(true, Ordering::Relaxed);
                    show_main_window_by_pid();
                    ctx_tray.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                    ctx_tray.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                    ctx_tray.request_repaint();
                }
            }));

            // Watch /show HTTP endpoint flag
            let ctx_show = cc.egui_ctx.clone();
            let vis_show = is_visible_flag.clone();
            let show_flag = show_window_flag.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(800));
                if show_flag.swap(false, Ordering::Relaxed) {
                    vis_show.store(true, Ordering::Relaxed);
                    show_main_window_by_pid();
                    ctx_show.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                    ctx_show.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                    ctx_show.request_repaint();
                }
            });

            Ok(Box::new(RustIdmApp::new(
                manager,
                auto_capture_enabled,
                server_online,
                is_visible_flag,
                tray_handles,
                confirm_before_download,
                pending_queue,
                api_pin,
            )))
        }),
    )
}
