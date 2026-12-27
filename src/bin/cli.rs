use reqwest::Client;
use rust_idm::engine::DownloadManager;
use rust_idm::models::{format_bytes, format_eta, format_speed, DownloadItem, DownloadStatus};
use rust_idm::server::LISTEN_PORT;
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use tokio::runtime::Handle;

fn print_help() {
    println!(
        "RustIDM Pro CLI (v0.1.0)
Usage:
  rust-idm-cli add <URL|MAGNET|.TORRENT> [--dir <DIR>] [--name <FILENAME>] [--threads <1-16>] [--wait]
  rust-idm-cli list
  rust-idm-cli status <ID>
  rust-idm-cli pause <ID>
  rust-idm-cli resume <ID>
  rust-idm-cli remove <ID> [--delete-file]
  rust-idm-cli --help"
    );
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print_help();
        return;
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap_or_else(|_| Client::new());
    let base = format!("http://127.0.0.1:{LISTEN_PORT}");
    let daemon_online = client
        .get(format!("{base}/health"))
        .send()
        .await
        .is_ok_and(|r| r.status().is_success());

    match args[0].as_str() {
        "add" => {
            if args.len() < 2 {
                eprintln!("Error: missing URL. Run `rust-idm-cli --help`.");
                std::process::exit(1);
            }
            let url = args[1].clone();
            let mut save_dir = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));
            let mut filename: Option<String> = None;
            let mut threads: usize = 8;
            let mut wait = false;

            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--dir" if i + 1 < args.len() => {
                        save_dir = PathBuf::from(&args[i + 1]);
                        i += 2;
                    }
                    "--name" if i + 1 < args.len() => {
                        filename = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--threads" if i + 1 < args.len() => {
                        threads = args[i + 1].parse().unwrap_or(8).clamp(1, 16);
                        i += 2;
                    }
                    "--wait" => {
                        wait = true;
                        i += 1;
                    }
                    _ => i += 1,
                }
            }

            if daemon_online && !wait {
                let payload = json!({
                    "url": url,
                    "filename": filename,
                    "save_dir": save_dir.to_string_lossy(),
                    "threads": threads
                });
                match client.post(format!("{base}/add")).json(&payload).send().await {
                    Ok(r) if r.status().is_success() => {
                        println!("✓ Queued in running RustIDM Pro daemon: {url}");
                    }
                    Ok(r) => {
                        eprintln!("Daemon rejected request: HTTP {}", r.status());
                        std::process::exit(1);
                    }
                    Err(e) => {
                        eprintln!("Failed to reach daemon: {e}");
                        std::process::exit(1);
                    }
                }
            } else {
                println!("Downloading directly ({threads} threads): {url}");
                let mgr = DownloadManager::new(Handle::current());
                let before_ids: Vec<String> =
                    mgr.items.read().await.iter().map(|it| it.id.clone()).collect();
                mgr.add_download(url, save_dir, filename, threads);

                // Wait for item to appear and complete
                loop {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    let guard = mgr.items.read().await;
                    if let Some(it) = guard.iter().find(|it| !before_ids.contains(&it.id)) {
                        let pct = it.progress() * 100.0;
                        let dl = format_bytes(it.downloaded_bytes());
                        let tot = it
                            .total_size
                            .map(format_bytes)
                            .unwrap_or_else(|| "?".to_string());
                        print!(
                            "\r[{}] {:.1}% ({dl}/{tot}) {} ETA {}   ",
                            it.filename,
                            pct,
                            format_speed(it.speed_bps),
                            format_eta(it.eta_seconds)
                        );
                        let _ = std::io::stdout().flush();

                        match &it.status {
                            DownloadStatus::Completed => {
                                println!("\n✓ Completed: {}", it.final_path().display());
                                break;
                            }
                            DownloadStatus::Error(e) => {
                                println!("\n✗ Error: {e}");
                                std::process::exit(1);
                            }
                            DownloadStatus::Paused => {
                                println!("\n⏸ Paused.");
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        "list" => {
            let items: Vec<DownloadItem> = if daemon_online {
                match client.get(format!("{base}/list")).send().await {
                    Ok(r) => r.json().await.unwrap_or_default(),
                    Err(_) => vec![],
                }
            } else {
                let mgr = DownloadManager::new(Handle::current());
                let x = mgr.items.read().await.clone();
                x
            };

            if items.is_empty() {
                println!("No downloads found.");
                return;
            }
            for it in items {
                let tot = it
                    .total_size
                    .map(format_bytes)
                    .unwrap_or_else(|| "?".to_string());
                println!(
                    "{} | {:<32} | {:>5.1}% | {}/{} | {:?}",
                    &it.id[..8.min(it.id.len())],
                    it.filename,
                    it.progress() * 100.0,
                    format_bytes(it.downloaded_bytes()),
                    tot,
                    it.status
                );
            }
        }
        "status" => {
            if args.len() < 2 {
                eprintln!("Usage: rust-idm-cli status <ID_OR_PREFIX>");
                std::process::exit(1);
            }
            let prefix = &args[1];
            let items: Vec<DownloadItem> = if daemon_online {
                match client.get(format!("{base}/list")).send().await {
                    Ok(r) => r.json().await.unwrap_or_default(),
                    Err(_) => vec![],
                }
            } else {
                let mgr = DownloadManager::new(Handle::current());
                let x = mgr.items.read().await.clone();
                x
            };

            if let Some(it) = items.into_iter().find(|i| i.id.starts_with(prefix)) {
                println!("{}", serde_json::to_string_pretty(&it).unwrap());
            } else {
                eprintln!("Download not found matching '{prefix}'");
                std::process::exit(1);
            }
        }
        "pause" => {
            if args.len() < 2 {
                eprintln!("Usage: rust-idm-cli pause <ID_OR_PREFIX>");
                std::process::exit(1);
            }
            if !daemon_online {
                eprintln!("RustIDM daemon is not running.");
                std::process::exit(1);
            }
            let items: Vec<DownloadItem> = client
                .get(format!("{base}/list"))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap_or_default();
            if let Some(it) = items.into_iter().find(|i| i.id.starts_with(&args[1])) {
                let _ = client
                    .post(format!("{base}/pause"))
                    .json(&json!({ "id": it.id }))
                    .send()
                    .await;
                println!("⏸ Paused {}", it.filename);
            } else {
                eprintln!("Download not found.");
            }
        }
        "resume" => {
            if args.len() < 2 {
                eprintln!("Usage: rust-idm-cli resume <ID_OR_PREFIX>");
                std::process::exit(1);
            }
            if !daemon_online {
                eprintln!("RustIDM daemon is not running.");
                std::process::exit(1);
            }
            let items: Vec<DownloadItem> = client
                .get(format!("{base}/list"))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap_or_default();
            if let Some(it) = items.into_iter().find(|i| i.id.starts_with(&args[1])) {
                let _ = client
                    .post(format!("{base}/resume"))
                    .json(&json!({ "id": it.id }))
                    .send()
                    .await;
                println!("▶ Resumed {}", it.filename);
            } else {
                eprintln!("Download not found.");
            }
        }
        "remove" => {
            if args.len() < 2 {
                eprintln!("Usage: rust-idm-cli remove <ID_OR_PREFIX> [--delete-file]");
                std::process::exit(1);
            }
            let delete_file = args.iter().any(|a| a == "--delete-file");
            if daemon_online {
                let items: Vec<DownloadItem> = client
                    .get(format!("{base}/list"))
                    .send()
                    .await
                    .unwrap()
                    .json()
                    .await
                    .unwrap_or_default();
                if let Some(it) = items.into_iter().find(|i| i.id.starts_with(&args[1])) {
                    let _ = client
                        .post(format!("{base}/remove"))
                        .json(&json!({ "id": it.id, "delete_file": delete_file }))
                        .send()
                        .await;
                    println!("🗑 Removed {}", it.filename);
                } else {
                    eprintln!("Download not found.");
                }
            } else {
                let mgr = DownloadManager::new(Handle::current());
                let id_opt = mgr
                    .items
                    .read()
                    .await
                    .iter()
                    .find(|i| i.id.starts_with(&args[1]))
                    .map(|i| i.id.clone());
                if let Some(id) = id_opt {
                    mgr.remove_download(&id, delete_file);
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    println!("🗑 Removed {id}");
                } else {
                    eprintln!("Download not found.");
                }
            }
        }
        other => {
            eprintln!("Unknown command: {other}");
            print_help();
            std::process::exit(1);
        }
    }
}
