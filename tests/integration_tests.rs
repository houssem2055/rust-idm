use rust_idm::engine::DownloadManager;
use rust_idm::models::DownloadStatus;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::runtime::Handle;

#[tokio::test]
async fn test_multi_segment_http_download_end_to_end() {
    // 1 MB deterministic payload
    let payload: Arc<Vec<u8>> = Arc::new((0..(1024 * 1024)).map(|i| (i % 251) as u8).collect());
    let total_len = payload.len();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let payload_srv = payload.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let data = payload_srv.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let method = first.split_whitespace().next().unwrap_or("GET");

                let range_hdr = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                    .and_then(|l| l.split_once(':').map(|x| x.1.trim().to_string()));

                if method == "HEAD" {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {total_len}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    return;
                }

                if let Some(rh) = range_hdr {
                    if let Some(spec) = rh.strip_prefix("bytes=") {
                        if let Some((s_str, e_str)) = spec.split_once('-') {
                            let start: usize = s_str.parse().unwrap_or(0);
                            let end: usize = e_str
                                .parse::<usize>()
                                .unwrap_or(total_len - 1)
                                .min(total_len - 1);
                            let slice = &data[start..=end];
                            let hdr = format!(
                                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total_len}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                                slice.len()
                            );
                            let _ = sock.write_all(hdr.as_bytes()).await;
                            let _ = sock.write_all(slice).await;
                            return;
                        }
                    }
                }

                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {total_len}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
                );
                let _ = sock.write_all(hdr.as_bytes()).await;
                let _ = sock.write_all(&data).await;
            });
        }
    });

    let tmp_dir = std::env::temp_dir().join(format!("rustidm_test_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let mgr = DownloadManager::new(Handle::current());
    let url = format!("http://127.0.0.1:{port}/test_file.bin");
    mgr.add_download(url.clone(), tmp_dir.clone(), Some("out.bin".into()), 4);

    // Wait up to 10s for completion
    let mut completed = false;
    let mut item_id = None;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let guard = mgr.items.read().await;
        if let Some(it) = guard.iter().find(|i| i.url == url) {
            item_id = Some(it.id.clone());
            if it.status == DownloadStatus::Completed {
                assert_eq!(it.segments.len(), 4);
                completed = true;
                break;
            }
            if let DownloadStatus::Error(e) = &it.status {
                panic!("Download failed: {e}");
            }
        }
    }
    assert!(completed, "Download did not complete in time");

    let downloaded = std::fs::read(tmp_dir.join("out.bin")).unwrap();
    assert_eq!(downloaded.len(), payload.len());
    assert_eq!(downloaded, *payload);

    if let Some(id) = item_id {
        mgr.remove_download(&id, true);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
