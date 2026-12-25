use crate::engine::DownloadManager;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const LISTEN_PORT: u16 = 45678;

#[derive(Debug, Deserialize)]
struct AddPayload {
    url: String,
    filename: Option<String>,
    save_dir: Option<String>,
    threads: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct IdPayload {
    id: String,
    delete_file: Option<bool>,
}

pub fn spawn_capture_server(
    manager: DownloadManager,
    default_dir: PathBuf,
    enabled: Arc<AtomicBool>,
    server_online: Arc<AtomicBool>,
    show_window_flag: Arc<AtomicBool>,
) {
    tokio::spawn(async move {
        let addr = format!("127.0.0.1:{LISTEN_PORT}");
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => {
                server_online.store(true, Ordering::Relaxed);
                l
            }
            Err(e) => {
                eprintln!("Auto-capture server failed to bind {addr}: {e}");
                server_online.store(false, Ordering::Relaxed);
                return;
            }
        };

        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                continue;
            };
            let mgr = manager.clone();
            let dir = default_dir.clone();
            let en = enabled.clone();
            let show_flag = show_window_flag.clone();

            tokio::spawn(async move {
                let mut buf = vec![0u8; 16384];
                let n = match socket.read(&mut buf).await {
                    Ok(n) if n > 0 => n,
                    _ => return,
                };
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("");
                let path = parts.next().unwrap_or("/");

                if method == "OPTIONS" {
                    let resp = http_response(204, "No Content", "");
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if method == "GET" && path == "/health" {
                    let body = format!(
                        "{{\"status\":\"ok\",\"app\":\"RustIDM\",\"enabled\":{}}}",
                        en.load(Ordering::Relaxed)
                    );
                    let resp = http_response(200, "OK", &body);
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if method == "GET" && path == "/show" {
                    show_flag.store(true, Ordering::Relaxed);
                    let resp = http_response(200, "OK", "{\"shown\":true}");
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if method == "GET" && path == "/list" {
                    let items = mgr.items.read().await.clone();
                    let body = serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string());
                    let resp = http_response(200, "OK", &body);
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if method == "POST" && path == "/pause" {
                    let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                    if let Ok(p) = serde_json::from_str::<IdPayload>(body_str) {
                        mgr.pause_download(&p.id);
                        let resp = http_response(200, "OK", "{\"paused\":true}");
                        let _ = socket.write_all(resp.as_bytes()).await;
                    } else {
                        let resp = http_response(400, "Bad Request", "{\"error\":\"Invalid JSON\"}");
                        let _ = socket.write_all(resp.as_bytes()).await;
                    }
                    return;
                }

                if method == "POST" && path == "/resume" {
                    let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                    if let Ok(p) = serde_json::from_str::<IdPayload>(body_str) {
                        mgr.start_download(p.id);
                        let resp = http_response(200, "OK", "{\"resumed\":true}");
                        let _ = socket.write_all(resp.as_bytes()).await;
                    } else {
                        let resp = http_response(400, "Bad Request", "{\"error\":\"Invalid JSON\"}");
                        let _ = socket.write_all(resp.as_bytes()).await;
                    }
                    return;
                }

                if method == "POST" && path == "/remove" {
                    let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                    if let Ok(p) = serde_json::from_str::<IdPayload>(body_str) {
                        mgr.remove_download(&p.id, p.delete_file.unwrap_or(false));
                        let resp = http_response(200, "OK", "{\"removed\":true}");
                        let _ = socket.write_all(resp.as_bytes()).await;
                    } else {
                        let resp = http_response(400, "Bad Request", "{\"error\":\"Invalid JSON\"}");
                        let _ = socket.write_all(resp.as_bytes()).await;
                    }
                    return;
                }

                if method == "POST" && path == "/add" {
                    if !en.load(Ordering::Relaxed) {
                        let resp = http_response(
                            403,
                            "Forbidden",
                            "{\"error\":\"Auto-capture is paused in RustIDM\"}",
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                        return;
                    }

                    let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
                    match serde_json::from_str::<AddPayload>(body_str) {
                        Ok(payload)
                            if payload.url.starts_with("http://")
                                || payload.url.starts_with("https://") =>
                        {
                            let threads = payload.threads.unwrap_or(8).clamp(1, 16);
                            let custom = payload.filename.filter(|s| !s.trim().is_empty());
                            let target_dir = payload
                                .save_dir
                                .filter(|s| !s.trim().is_empty())
                                .map(PathBuf::from)
                                .unwrap_or(dir);
                            mgr.add_download(payload.url, target_dir, custom, threads);
                            let resp = http_response(200, "OK", "{\"queued\":true}");
                            let _ = socket.write_all(resp.as_bytes()).await;
                        }
                        _ => {
                            let resp = http_response(
                                400,
                                "Bad Request",
                                "{\"error\":\"Invalid JSON or URL\"}",
                            );
                            let _ = socket.write_all(resp.as_bytes()).await;
                        }
                    }
                    return;
                }

                let resp = http_response(404, "Not Found", "{\"error\":\"Not found\"}");
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });
}

fn http_response(status: u16, reason: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: application/json\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n\
         {body}",
        body.len()
    )
}
