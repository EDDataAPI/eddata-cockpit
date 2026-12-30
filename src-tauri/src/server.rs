use crate::handlers::{dispatch_ws_request, AppState};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};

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

pub async fn start_embedded_server(
    port: u16,
    client_dir: PathBuf,
    state: Arc<AppState>,
) -> Result<(), String> {
    let fallback_404 = client_dir.join("404.html");
    let serve_dir = ServeDir::new(&client_dir)
        .append_index_html_on_directories(true)
        .fallback(ServeFile::new(fallback_404));

    let app = Router::new()
        .route("/", get(ws_or_index_handler))
        .fallback_service(serve_dir)
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("Failed to bind {}: {}", addr, e))?;

    axum::serve(listener, app)
        .await
        .map_err(|e| format!("Embedded server error: {}", e))
}
