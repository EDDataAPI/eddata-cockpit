use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

struct ServiceState {
    child: Mutex<Option<Child>>,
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

fn find_service_executable(app: &AppHandle) -> Option<PathBuf> {
    let exe_name = "EDData-Cockpit Service.exe";

    if let Ok(res_dir) = app.path().resource_dir() {
        let candidate = res_dir.join(exe_name);
        if candidate.exists() {
            return Some(candidate);
        }
    }

    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(dir) = current_exe.parent() {
            let candidate = dir.join(exe_name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    None
}

fn spawn_companion_service(app: &AppHandle, port: u16) -> Option<Child> {
    let port_str = port.to_string();

    if let Some(service_exe) = find_service_executable(app) {
        let mut cmd = Command::new(&service_exe);
        cmd.args(["--port", &port_str]);
        if let Some(dir) = service_exe.parent() {
            cmd.current_dir(dir);
        }
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        return cmd.spawn().ok();
    }

    // Development fallback: spawn local Node.js companion service
    let mut cmd = Command::new("node");
    cmd.args(["src/service/main.js", "--port", &port_str]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().ok()
}

fn wait_for_service(port: u16, timeout: Duration) -> bool {
    let addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    false
}

fn kill_service_tree(state: &ServiceState) {
    if let Ok(mut guard) = state.child.lock() {
        if let Some(mut child) = guard.take() {
            let pid = child.id();
            #[cfg(target_os = "windows")]
            {
                let mut kill = Command::new("taskkill");
                kill.args(["/PID", &pid.to_string(), "/T", "/F"]);
                kill.creation_flags(CREATE_NO_WINDOW);
                let _ = kill.status();
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[tauri::command]
fn get_service_url(state: tauri::State<'_, ServiceState>) -> String {
    format!("http://127.0.0.1:{}", state.port)
}

#[tauri::command]
fn open_external(url: String) {
    open_in_default_browser(&url);
}

#[tauri::command]
fn toggle_always_on_top(window: tauri::WebviewWindow) -> bool {
    let current = window.is_always_on_top().unwrap_or(false);
    let next = !current;
    let _ = window.set_always_on_top(next);
    next
}

#[tauri::command]
fn toggle_fullscreen(window: tauri::WebviewWindow) -> bool {
    let current = window.is_fullscreen().unwrap_or(false);
    let next = !current;
    let _ = window.set_fullscreen(next);
    next
}

pub fn run() {
    let port = pick_available_port(3300);

    let app = tauri::Builder::default()
        .manage(ServiceState {
            child: Mutex::new(None),
            port,
        })
        .invoke_handler(tauri::generate_handler![
            get_service_url,
            open_external,
            toggle_always_on_top,
            toggle_fullscreen
        ])
        .setup(move |app| {
            let handle = app.handle();
            let child = spawn_companion_service(handle, port);
            if let Ok(mut guard) = app.state::<ServiceState>().child.lock() {
                *guard = child;
            }

            // Wait briefly for the local companion HTTP/WebSocket service to listen
            let _ = wait_for_service(port, Duration::from_secs(12));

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
            let show_item = MenuItem::with_id(app, "show", "Show EDData Cockpit", true, None::<&str>)?;
            let pin_item = MenuItem::with_id(app, "pin", "Toggle Always on Top", true, None::<&str>)?;
            let browser_item = MenuItem::with_id(app, "browser", "Open in Web Browser", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit EDData Cockpit", true, None::<&str>)?;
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

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            kill_service_tree(&app_handle.state::<ServiceState>());
        }
    });
}
