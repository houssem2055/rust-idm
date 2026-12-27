use crate::engine::DownloadManager;
use crate::mobile_ui;
use crate::models::is_torrent_source;
use serde::Deserialize;
use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Duration;

#[derive(Debug, Clone)]
pub struct PendingDownload {
    pub url: String,
    pub filename: Option<String>,
    pub save_dir: PathBuf,
    pub threads: usize,
}

pub const LISTEN_PORT: u16 = 45678;

pub fn local_lan_ip() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    let addr = sock.local_addr().ok()?;
    let ip = addr.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        None
    } else {
        Some(ip.to_string())
    }
}

pub fn mobile_remote_url() -> String {
    match local_lan_ip() {
        Some(ip) => format!("http://{ip}:{LISTEN_PORT}"),
        None => format!("http://127.0.0.1:{LISTEN_PORT}"),
    }
}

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
    confirm_before_download: Arc<AtomicBool>,
    pending_queue: Arc<Mutex<Vec<PendingDownload>>>,
    api_pin: Arc<Mutex<Option<String>>>,
) {
    tokio::spawn(async move {
        let addr = format!("0.0.0.0:{LISTEN_PORT}");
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
            let Ok((mut socket, peer_addr)) = listener.accept().await else {
                continue;
            };
            let is_loopback = peer_addr.ip().is_loopback();
            let mgr = manager.clone();
            let dir = default_dir.clone();
            let en = enabled.clone();
            let show_flag = show_window_flag.clone();
            let confirm_flag = confirm_before_download.clone();
            let pending = pending_queue.clone();
            let pin_arc = api_pin.clone();

            tokio::spawn(async move {
                let Some((method, path, pin_hdr, body_str)) = read_http_request(&mut socket).await else {
                    return;
                };

                if method == "OPTIONS" {
                    let resp = http_response(204, "No Content", "");
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                // Enforce optional PIN for non-loopback (LAN phone) API requests
                let is_api = matches!(path.as_str(), "/list" | "/events" | "/add" | "/pause" | "/resume" | "/remove");
                if is_api && !is_loopback {
                    let required_pin = pin_arc.lock().ok().and_then(|g| g.clone());
                    if let Some(expected) = required_pin.filter(|p| !p.trim().is_empty()) {
                        if pin_hdr.as_deref() != Some(expected.trim()) {
                            let resp = http_response(
                                401,
                                "Unauthorized",
                                "{\"error\":\"PIN required\"}",
                            );
                            let _ = socket.write_all(resp.as_bytes()).await;
                            return;
                        }
                    }
                }

                if method == "GET" && (path == "/" || path == "/mobile" || path == "/index.html") {
                    let resp = typed_http_response(
                        200,
                        "OK",
                        "text/html; charset=utf-8",
                        mobile_ui::MOBILE_HTML,
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if method == "GET" && path == "/manifest.json" {
                    let resp = typed_http_response(
                        200,
                        "OK",
                        "application/manifest+json; charset=utf-8",
                        mobile_ui::MANIFEST_JSON,
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if method == "GET" && path == "/sw.js" {
                    let resp = typed_http_response(
                        200,
                        "OK",
                        "application/javascript; charset=utf-8",
                        mobile_ui::SERVICE_WORKER_JS,
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if method == "GET" && path == "/icon.svg" {
                    let resp = typed_http_response(
                        200,
                        "OK",
                        "image/svg+xml; charset=utf-8",
                        mobile_ui::ICON_SVG,
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if method == "GET" && path == "/health" {
                    let body = format!(
                        "{{\"status\":\"ok\",\"app\":\"RustIDM\",\"version\":\"{}\",\"ext_version\":\"{}\",\"enabled\":{},\"mobile_url\":\"{}\"}}",
                        crate::updater::CURRENT_VERSION,
                        crate::updater::CURRENT_EXT_VERSION,
                        en.load(Ordering::Relaxed),
                        mobile_remote_url()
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

                // Real-time Server-Sent Events push stream (replaces polling for Mobile PWA)
                if method == "GET" && path == "/events" {
                    let hdr = "HTTP/1.1 200 OK\r\n\
                               Content-Type: text/event-stream; charset=utf-8\r\n\
                               Cache-Control: no-cache\r\n\
                               Connection: keep-alive\r\n\
                               Access-Control-Allow-Origin: *\r\n\
                               Access-Control-Allow-Private-Network: true\r\n\r\n";
                    if socket.write_all(hdr.as_bytes()).await.is_err() {
                        return;
                    }
                    let mut last_payload = String::new();
                    loop {
                        let items = mgr.items.read().await.clone();
                        let payload =
                            serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string());
                        if payload != last_payload {
                            let event = format!("data: {payload}\n\n");
                            if socket.write_all(event.as_bytes()).await.is_err() {
                                break;
                            }
                            last_payload = payload;
                        } else if socket.write_all(b": keepalive\n\n").await.is_err() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                    return;
                }

                if method == "POST" && path == "/pause" {
                    if let Ok(p) = serde_json::from_str::<IdPayload>(body_str.trim()) {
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
                    if let Ok(p) = serde_json::from_str::<IdPayload>(body_str.trim()) {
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
                    if let Ok(p) = serde_json::from_str::<IdPayload>(body_str.trim()) {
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

                    match serde_json::from_str::<AddPayload>(body_str.trim()) {
                        Ok(payload)
                            if payload.url.starts_with("http://")
                                || payload.url.starts_with("https://")
                                || is_torrent_source(&payload.url) =>
                        {
                            let threads = payload.threads.unwrap_or(8).clamp(1, 16);
                            let custom = payload.filename.filter(|s| !s.trim().is_empty());
                            let target_dir = payload
                                .save_dir
                                .filter(|s| !s.trim().is_empty())
                                .map(PathBuf::from)
                                .unwrap_or(dir);
                            if confirm_flag.load(Ordering::Relaxed) {
                                if let Ok(mut q) = pending.lock() {
                                    q.push(PendingDownload {
                                        url: payload.url,
                                        filename: custom,
                                        save_dir: target_dir,
                                        threads,
                                    });
                                }
                                show_flag.store(true, Ordering::Relaxed);
                                let resp = http_response(
                                    200,
                                    "OK",
                                    "{\"queued\":true,\"awaiting_confirmation\":true}",
                                );
                                let _ = socket.write_all(resp.as_bytes()).await;
                            } else {
                                mgr.add_download(payload.url, target_dir, custom, threads);
                                let resp = http_response(200, "OK", "{\"queued\":true}");
                                let _ = socket.write_all(resp.as_bytes()).await;
                            }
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

async fn read_http_request(
    socket: &mut TcpStream,
) -> Option<(String, String, Option<String>, String)> {
    const MAX_REQ_BYTES: usize = 1024 * 1024;
    let mut data = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut content_length: usize = 0;
    let mut pin_header: Option<String> = None;

    loop {
        let n = match tokio::time::timeout(Duration::from_secs(5), socket.read(&mut chunk)).await {
            Ok(Ok(n)) if n > 0 => n,
            _ => break,
        };
        data.extend_from_slice(&chunk[..n]);
        if data.len() > MAX_REQ_BYTES {
            return None;
        }

        if header_end.is_none() {
            if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                let end = pos + 4;
                let headers = String::from_utf8_lossy(&data[..pos]);
                for line in headers.lines().skip(1) {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_length = v.trim().parse::<usize>().unwrap_or(0);
                        } else if k.trim().eq_ignore_ascii_case("x-rustidm-pin") {
                            pin_header = Some(v.trim().to_string());
                        }
                    }
                }
                header_end = Some(end);
            }
        }

        if let Some(end) = header_end {
            if data.len() >= end + content_length {
                break;
            }
        }
    }

    let end = header_end?;
    let header_str = String::from_utf8_lossy(&data[..end]);
    let first_line = header_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let body_end = (end + content_length).min(data.len());
    let body_str = String::from_utf8_lossy(&data[end..body_end]).to_string();
    Some((method, path, pin_header, body_str))
}

fn http_response(status: u16, reason: &str, body: &str) -> String {
    typed_http_response(status, reason, "application/json", body)
}

fn typed_http_response(status: u16, reason: &str, content_type: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type, X-RustIDM-Pin\r\n\
         Access-Control-Allow-Private-Network: true\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n\
         {body}",
        body.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_http_response_headers() {
        let resp = http_response(200, "OK", "{\"ok\":true}");
        assert!(resp.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(resp.contains("Content-Type: application/json\r\n"));
        assert!(resp.contains("Access-Control-Allow-Private-Network: true\r\n"));
        assert!(resp.contains("Access-Control-Allow-Origin: *\r\n"));
        assert!(resp.contains("Content-Length: 11\r\n"));
        assert!(resp.ends_with("\r\n\r\n{\"ok\":true}"));
    }

    #[test]
    fn test_mobile_remote_url_format() {
        let url = mobile_remote_url();
        assert!(url.starts_with("http://"));
        assert!(url.ends_with(&format!(":{LISTEN_PORT}")));
    }
}
