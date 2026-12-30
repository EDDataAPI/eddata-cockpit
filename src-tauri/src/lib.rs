#![recursion_limit = "256"]

mod api;
mod data;
mod eddn;
mod handlers;
mod journal;
mod regions;
mod server;
mod speech;

use api::GalaxyClient;
use data::{resolve_client_dir, resolve_data_dir, StaticData};
use eddn::EddnSender;
use handlers::AppState;
use journal::{resolve_elite_log_dir, BroadcastMessage, JournalStore};
use speech::{read_preferences, SpeechEngine};
use std::net::TcpListener;
use std::process::Command;
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::broadcast;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

struct RuntimeState {
    port: u16,
}

fn open_in_default_browser(url: &str) {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("rundll32");
        cmd.args(["url.dll,FileProtocolHandler", url]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn is_local_url(url: &tauri::Url) -> bool {
    matches!(
        url.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("tauri.localhost")
    )
}

fn pick_available_port(preferred: u16) -> u16 {
    if TcpListener::bind(("127.0.0.1", preferred)).is_ok() {
        return preferred;
    }
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(preferred)
}

#[tauri::command]
fn get_service_url(state: tauri::State<'_, RuntimeState>) -> String {
    format!("http://127.0.0.1:{}", state.port)
}

#[tauri::command]
fn open_external(url: String) {
    open_in_default_browser(&url);
}

#[tauri::command]
fn toggle_always_on_top(window: tauri::WebviewWindow) -> bool {
    let next = !window.is_always_on_top().unwrap_or(false);
    let _ = window.set_always_on_top(next);
    next
}

#[tauri::command]
fn toggle_fullscreen(window: tauri::WebviewWindow) -> bool {
    let next = !window.is_fullscreen().unwrap_or(false);
    let _ = window.set_fullscreen(next);
    next
}

pub fn run() {
    let port = pick_available_port(3300);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(RuntimeState { port })
        .invoke_handler(tauri::generate_handler![
            get_service_url,
            open_external,
            toggle_always_on_top,
            toggle_fullscreen
        ])
        .setup(move |app| {
            let res_dir = app.path().resource_dir().ok();
            let client_dir = resolve_client_dir(res_dir.clone());
            let data_dir = resolve_data_dir(res_dir);
            let log_dir = resolve_elite_log_dir();

            let (bcast_tx, _) = broadcast::channel::<BroadcastMessage>(256);
            let journal = JournalStore::new(log_dir, bcast_tx);
            let static_data = Arc::new(StaticData::load(&data_dir));
            let galaxy = GalaxyClient::new();
            let speech = SpeechEngine::new();
            let eddn_enabled = read_preferences()
                .get("eddnEnabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let eddn = EddnSender::new(eddn_enabled);

            let state = Arc::new(AppState {
                port,
                client_dir: client_dir.clone(),
                journal: Arc::clone(&journal),
                data: static_data,
                galaxy,
                speech: speech.clone(),
                eddn: eddn.clone(),
                last_known_ship: Mutex::new(None),
            });

            // Start embedded Pure-Rust Axum HTTP + WebSocket server immediately
            let server_state = Arc::clone(&state);
            tauri::async_runtime::spawn(async move {
                let _ = server::start_embedded_server(port, client_dir, server_state).await;
            });

            // Load Elite Dangerous journals in background and start native OS file watcher
            let loader_state = Arc::clone(&state);
            std::thread::spawn(move || {
                loader_state.journal.initial_load(7);
                if let Some(cmdr) = loader_state
                    .journal
                    .latest_event("Commander")
                    .and_then(|e| e.get("Name").and_then(|v| v.as_str()).map(|s| s.to_string()))
                {
                    let fh = loader_state.journal.latest_event("Fileheader");
                    let gv = fh.as_ref().and_then(|e| e.get("gameversion").and_then(|v| v.as_str()));
                    let gb = fh.as_ref().and_then(|e| e.get("build").and_then(|v| v.as_str()));
                    loader_state.eddn.update_header_context(Some(&cmdr), gv, gb);
                }
                let speech_for_log = loader_state.speech.clone();
                let eddn_for_log = loader_state.eddn.clone();
                let state_for_json = Arc::clone(&loader_state);
                loader_state.journal.start_watcher(
                    Arc::new(move |ev| {
                        speech_for_log.handle_log_event(ev);
                        eddn_for_log.submit_journal_event(ev);
                    }),
                    Arc::new(move |stem| {
                        if stem == "Status" {
                            if let Some(status) = state_for_json.journal.get_json("Status") {
                                let flags = handlers::decode_status_flags(&status);
                                let on_board = flags
                                    .get("inMainShip")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false);
                                state_for_json.speech.handle_flag_changes(&flags, on_board);
                            }
                        }
                    }),
                );
            });

            // Tiny pause so Axum TcpListener binds before WebView2 opens
            std::thread::sleep(std::time::Duration::from_millis(80));

            let target_url: tauri::Url = format!("http://127.0.0.1:{}/", port).parse()?;
            let _window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(target_url))
                .title("EDData Cockpit")
                .inner_size(1280.0, 860.0)
                .min_inner_size(900.0, 600.0)
                .resizable(true)
                .on_navigation(|url| {
                    if is_local_url(url) {
                        true
                    } else {
                        open_in_default_browser(url.as_str());
                        false
                    }
                })
                .on_new_window(|url, _features| {
                    open_in_default_browser(url.as_str());
                    tauri::webview::NewWindowResponse::Deny
                })
                .build()?;

            // System Tray with quick controls
            let show_item =
                MenuItem::with_id(app, "show", "Show EDData Cockpit", true, None::<&str>)?;
            let pin_item =
                MenuItem::with_id(app, "pin", "Toggle Always on Top", true, None::<&str>)?;
            let browser_item =
                MenuItem::with_id(app, "browser", "Open in Web Browser", true, None::<&str>)?;
            let quit_item =
                MenuItem::with_id(app, "quit", "Quit EDData Cockpit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &pin_item, &browser_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("EDData Cockpit")
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                    "pin" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let next = !w.is_always_on_top().unwrap_or(false);
                            let _ = w.set_always_on_top(next);
                        }
                    }
                    "browser" => {
                        open_in_default_browser(&format!("http://127.0.0.1:{}/", port));
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(w) = tray.app_handle().get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder.build(app)?;

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building EDData Cockpit");

    app.run(|_app_handle, event| {
        if let RunEvent::Exit = event {
            // Pure-Rust in-process server stops cleanly with the process (zero orphaned child processes)
        }
    });
}
