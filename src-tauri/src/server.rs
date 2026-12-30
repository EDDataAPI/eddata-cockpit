use crate::handlers::{dispatch_ws_request, AppState};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

fn is_allowed_ws_origin(headers: &HeaderMap) -> bool {
    let Some(origin_val) = headers.get("origin") else {
        return true;
    };
    let Ok(origin) = origin_val.to_str() else {
        return false;
    };
    if origin.is_empty() {
        return true;
    }
    if let Ok(url) = tauri::Url::parse(origin) {
        matches!(
            url.host_str(),
            Some("localhost") | Some("127.0.0.1") | Some("::1") | Some("tauri.localhost")
        )
    } else {
        false
    }
}

async fn ws_or_index_handler(
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    if let Ok(upgrade) = ws {
        if !is_allowed_ws_origin(&headers) {
            return (StatusCode::FORBIDDEN, "Origin not allowed").into_response();
        }
        return upgrade
            .on_upgrade(move |socket| handle_ws_socket(socket, state))
            .into_response();
    }

    // Regular HTTP GET / -> serve static index.html
    let index_path = state.client_dir.join("index.html");
    match tokio::fs::read(&index_path).await {
        Ok(bytes) => (
            StatusCode::OK,
            [("content-type", "text/html; charset=utf-8")],
            bytes,
        )
            .into_response(),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "EDData Cockpit client assets not found",
        )
            .into_response(),
    }
}

async fn handle_ws_socket(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    let mut bcast_rx = state.journal.broadcaster.subscribe();

    let (reply_tx, mut reply_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    // Writer task: forwards both direct RPC replies and global broadcasts
    let send_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                Some(text) = reply_rx.recv() => {
                    if sender.send(Message::Text(text.into())).await.is_err() {
                        break;
                    }
                }
                Ok(bcast) = bcast_rx.recv() => {
                    let payload = json!({ "name": bcast.name, "message": bcast.message }).to_string();
                    if sender.send(Message::Text(payload.into())).await.is_err() {
                        break;
                    }
                }
                else => break,
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        let text = match msg {
            Message::Text(t) => t.to_string(),
            Message::Close(_) => break,
            _ => continue,
        };

        let Ok(parsed) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let request_id = parsed.get("requestId").cloned();
        let Some(name) = parsed.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()) else {
            continue;
        };
        let payload = parsed.get("message").cloned().unwrap_or_else(|| json!({}));

        let state_clone = Arc::clone(&state);
        let reply_tx_clone = reply_tx.clone();
        tokio::spawn(async move {
            let response = dispatch_ws_request(&state_clone, &name, &payload).await;
            let envelope = json!({
                "requestId": request_id,
                "name": name,
                "message": response
            });
            let _ = reply_tx_clone.send(envelope.to_string());
        });
    }

    send_task.abort();
}

fn sanitize_rel_path(req_path: &str) -> Option<PathBuf> {
    let mut clean = PathBuf::new();
    for comp in Path::new(req_path.trim_start_matches('/')).components() {
        match comp {
            Component::Normal(p) => clean.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(clean)
}

fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("eot") => "application/vnd.ms-fontobject",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("ogg") => "audio/ogg",
        _ => "application/octet-stream",
    }
}

async fn static_file_handler(
    AxumPath(req_path): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let Some(rel) = sanitize_rel_path(&req_path) else {
        return (StatusCode::BAD_REQUEST, "Invalid path").into_response();
    };

    let direct = state.client_dir.join(&rel);
    let html_ext = state.client_dir.join(format!("{}.html", rel.to_string_lossy()));
    let dir_index = direct.join("index.html");

    let target = if direct.is_file() {
        Some(direct)
    } else if html_ext.is_file() {
        Some(html_ext)
    } else if dir_index.is_file() {
        Some(dir_index)
    } else {
        None
    };

    if let Some(file_path) = target {
        if let Ok(bytes) = tokio::fs::read(&file_path).await {
            return (
                StatusCode::OK,
                [("content-type", content_type_for(&file_path))],
                bytes,
            )
                .into_response();
        }
    }

    let fallback = state.client_dir.join("404.html");
    if let Ok(bytes) = tokio::fs::read(&fallback).await {
        return (
            StatusCode::NOT_FOUND,
            [("content-type", "text/html; charset=utf-8")],
            bytes,
        )
            .into_response();
    }

    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

pub async fn start_embedded_server(
    port: u16,
    _client_dir: PathBuf,
    state: Arc<AppState>,
) -> Result<(), String> {
    let app = Router::new()
        .route("/", get(ws_or_index_handler))
        .route("/{*path}", get(static_file_handler))
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("Failed to bind {}: {}", addr, e))?;

    axum::serve(listener, app)
        .await
        .map_err(|e| format!("Embedded server error: {}", e))
}
