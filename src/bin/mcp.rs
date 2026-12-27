use reqwest::Client;
use rust_idm::engine::DownloadManager;
use rust_idm::models::DownloadItem;
use rust_idm::server::LISTEN_PORT;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::runtime::Handle;

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Value>,
}

#[tokio::main]
async fn main() {
    let stdin = tokio::io::stdin();
    let mut reader = BufReader::new(stdin).lines();
    let mut stdout = tokio::io::stdout();

    let client = Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap_or_else(|_| Client::new());
    let local_mgr = DownloadManager::new(Handle::current());

    while let Ok(Some(line)) = reader.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                let err_resp = JsonRpcResponse {
                    jsonrpc: "2.0",
                    id: Value::Null,
                    result: None,
                    error: Some(json!({ "code": -32700, "message": format!("Parse error: {e}") })),
                };
                let _ = write_resp(&mut stdout, &err_resp).await;
                continue;
            }
        };

        // Notifications have no id and require no response
        let Some(id) = req.id.clone() else {
            continue;
        };

        let resp = match req.method.as_str() {
            "initialize" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "rust-idm-mcp", "version": "0.1.0" }
                })),
                error: None,
            },
            "ping" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({})),
                error: None,
            },
            "tools/list" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({ "tools": tool_definitions() })),
                error: None,
            },
            "tools/call" => {
                let name = req.params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = req
                    .params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let result = call_tool(name, args, &client, &local_mgr).await;
                JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(result),
                    error: None,
                }
            }
            other => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(json!({ "code": -32601, "message": format!("Method not found: {other}") })),
            },
        };

        let _ = write_resp(&mut stdout, &resp).await;
    }
}

async fn write_resp(stdout: &mut tokio::io::Stdout, resp: &JsonRpcResponse) -> std::io::Result<()> {
    let mut line = serde_json::to_string(resp).unwrap_or_else(|_| "{}".to_string());
    line.push('\n');
    stdout.write_all(line.as_bytes()).await?;
    stdout.flush().await
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "add_download",
            "description": "Start a new multi-threaded HTTP/HTTPS download or BitTorrent (magnet link / .torrent file) download in RustIDM Pro",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "HTTP/HTTPS URL, magnet:? link, or local/remote .torrent path to download" },
                    "save_dir": { "type": "string", "description": "Optional destination folder path" },
                    "filename": { "type": "string", "description": "Optional custom filename (for HTTP downloads)" },
                    "threads": { "type": "integer", "minimum": 1, "maximum": 16, "description": "Number of parallel connections for HTTP downloads (default 8)" }
                },
                "required": ["url"]
            }
        },
        {
            "name": "list_downloads",
            "description": "List all downloads tracked by RustIDM Pro with progress, speed, and status",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "get_download_status",
            "description": "Get detailed status and segment progress for a specific download by ID or prefix",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Download ID or ID prefix" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "pause_download",
            "description": "Pause an active download",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Download ID or ID prefix" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "resume_download",
            "description": "Resume a paused or failed download",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Download ID or ID prefix" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "remove_download",
            "description": "Remove a download from RustIDM Pro",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Download ID or ID prefix" },
                    "delete_file": { "type": "boolean", "description": "Also delete the file from disk" }
                },
                "required": ["id"]
            }
        }
    ])
}

async fn call_tool(
    name: &str,
    args: Value,
    client: &Client,
    local_mgr: &DownloadManager,
) -> Value {
    let base = format!("http://127.0.0.1:{LISTEN_PORT}");
    let daemon_online = client
        .get(format!("{base}/health"))
        .send()
        .await
        .is_ok_and(|r| r.status().is_success());

    let text_out = match name {
        "add_download" => {
            let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let filename = args
                .get("filename")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let save_dir = args
                .get("save_dir")
                .and_then(|v| v.as_str())
                .map(PathBuf::from)
                .unwrap_or_else(|| dirs::download_dir().unwrap_or_else(|| PathBuf::from(".")));
            let threads = args.get("threads").and_then(|v| v.as_u64()).unwrap_or(8) as usize;

            if daemon_online {
                let payload = json!({
                    "url": url,
                    "filename": filename,
                    "save_dir": save_dir.to_string_lossy(),
                    "threads": threads.clamp(1, 16)
                });
                match client.post(format!("{base}/add")).json(&payload).send().await {
                    Ok(r) if r.status().is_success() => {
                        format!("Queued download in RustIDM Pro daemon: {url}")
                    }
                    Ok(r) => format!("Daemon error: HTTP {}", r.status()),
                    Err(e) => format!("Request failed: {e}"),
                }
            } else {
                local_mgr.add_download(url.clone(), save_dir, filename, threads);
                format!("Started download in standalone MCP manager: {url}")
            }
        }
        "list_downloads" => {
            let items = fetch_items(daemon_online, &base, client, local_mgr).await;
            serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
        }
        "get_download_status" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let items = fetch_items(daemon_online, &base, client, local_mgr).await;
            if let Some(it) = items.into_iter().find(|i| i.id.starts_with(id)) {
                serde_json::to_string_pretty(&it).unwrap_or_default()
            } else {
                format!("Download not found for id '{id}'")
            }
        }
        "pause_download" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if !daemon_online {
                "RustIDM Pro daemon is not running.".to_string()
            } else {
                let items = fetch_items(true, &base, client, local_mgr).await;
                if let Some(it) = items.into_iter().find(|i| i.id.starts_with(id)) {
                    let _ = client
                        .post(format!("{base}/pause"))
                        .json(&json!({ "id": it.id }))
                        .send()
                        .await;
                    format!("Paused download {}", it.filename)
                } else {
                    format!("Download not found for id '{id}'")
                }
            }
        }
        "resume_download" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if !daemon_online {
                "RustIDM Pro daemon is not running.".to_string()
            } else {
                let items = fetch_items(true, &base, client, local_mgr).await;
                if let Some(it) = items.into_iter().find(|i| i.id.starts_with(id)) {
                    let _ = client
                        .post(format!("{base}/resume"))
                        .json(&json!({ "id": it.id }))
                        .send()
                        .await;
                    format!("Resumed download {}", it.filename)
                } else {
                    format!("Download not found for id '{id}'")
                }
            }
        }
        "remove_download" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let delete_file = args
                .get("delete_file")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let items = fetch_items(daemon_online, &base, client, local_mgr).await;
            if let Some(it) = items.into_iter().find(|i| i.id.starts_with(id)) {
                if daemon_online {
                    let _ = client
                        .post(format!("{base}/remove"))
                        .json(&json!({ "id": it.id, "delete_file": delete_file }))
                        .send()
                        .await;
                } else {
                    local_mgr.remove_download(&it.id, delete_file);
                }
                format!("Removed download {}", it.filename)
            } else {
                format!("Download not found for id '{id}'")
            }
        }
        other => format!("Unknown tool: {other}"),
    };

    json!({
        "content": [{ "type": "text", "text": text_out }]
    })
}

async fn fetch_items(
    daemon_online: bool,
    base: &str,
    client: &Client,
    local_mgr: &DownloadManager,
) -> Vec<DownloadItem> {
    if daemon_online {
        if let Ok(resp) = client.get(format!("{base}/list")).send().await {
            if let Ok(items) = resp.json::<Vec<DownloadItem>>().await {
                return items;
            }
        }
    }
    local_mgr.items.read().await.clone()
}
