//! Noctorium Tauri: a front-end of Noctorium, opened from its Settings › Front end. It shows the player's page
//! Noctorium serves on this computer (see engine.rs); Noctorium itself plays, and waits in the tray until this closes.
//! Opened on its own, it is a remote control for another computer's Noctorium, from the address that one shows.
//! Links out go to the browser.

// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

use std::sync::Mutex;
use std::time::Duration;
use tauri::webview::NewWindowResponse;
use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};

/// Opens [url] in the system's browser.
fn open_in_browser(url: &str) {
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    let _ = command.spawn();
}

/// Where and how big the window was before the mini player, to go back to.
static FULL_PLACE: Mutex<Option<(tauri::PhysicalPosition<i32>, tauri::PhysicalSize<u32>)>> = Mutex::new(None);

/// The mini player: small and above every window, or back to where and how big the window was.
fn mini(window: &tauri::WebviewWindow, on: bool) {
    let mut full = FULL_PLACE.lock().unwrap();
    if on == full.is_some() {
        return;
    }
    if on {
        if let (Ok(at), Ok(size)) = (window.outer_position(), window.inner_size()) {
            *full = Some((at, size));
        }
        let _ = window.set_min_size(Some(tauri::LogicalSize::new(300.0, 150.0)));
        let _ = window.set_size(tauri::LogicalSize::new(380.0, 190.0));
        let _ = window.set_always_on_top(true);
    } else if let Some((at, size)) = full.take() {
        let _ = window.set_always_on_top(false);
        let _ = window.set_min_size(Some(tauri::LogicalSize::new(720.0, 520.0)));
        let _ = window.set_size(size);
        let _ = window.set_position(at);
    }
}

/// The App icon setting's picture on the window: CLASSIC, the winged one, or the new drawing.
fn set_icon(window: &tauri::WebviewWindow, style: &str) {
    let bytes: &[u8] = if style == "CLASSIC" { include_bytes!("../icons/icon-classic.png") } else { include_bytes!("../icons/icon.png") };
    if let Ok(image) = tauri::image::Image::from_bytes(bytes) {
        let _ = window.set_icon(image);
    }
}

/// The loading page's words, as a script for it.
fn say(window: &tauri::WebviewWindow, problem: &str) {
    let words = serde_json_string(problem);
    let _ = window.eval(format!("window.problem && window.problem({words})"));
}

/// A JavaScript string literal for [text]; no crate for one function.
fn serde_json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The other computer this window is the remote control of, as host:port: its page may stay in the window.
static REMOTE: Mutex<Option<String>> = Mutex::new(None);

/// Shows Noctorium's page; opened on its own, asks for another computer's (see engine::remote); or says why not.
fn start(app: tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return };
    let given = std::env::var("NOCTORIUM_ADDRESS").ok().filter(|it| !it.trim().is_empty());
    if given.is_none() {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            let _ = window.eval("window.ask && window.ask()");
        });
        return;
    }
    match engine::address(given) {
        Ok(address) => {
            if let Ok(url) = Url::parse(&address) {
                let _ = window.navigate(url);
            }
        }
        // A moment for the loading page to be ready to say it.
        Err(why) => {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(800));
                say(&window, &why);
            });
        }
    }
}

fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            let icon_window = app.handle().clone();
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Noctorium")
                .inner_size(1280.0, 820.0)
                .min_inner_size(720.0, 520.0)
                .background_color(tauri::window::Color(0, 0, 0, 255))
                // Tells the page it is in an app's window, so it offers the mini player; and gives it a way to change the
                // window's icon, through an address on_navigation answers and never opens.
                .initialization_script(
                    "window.__noctoriumShell = true; window.noctoriumShell = { setIcon: (style) => { location.href = 'noctorium-shell://icon/' + encodeURIComponent(style); } };",
                )
                // The page's title starts with "Mini · " while its mini player is on: the window goes small and on top.
                .on_document_title_changed(|window, title| mini(&window, title.starts_with("Mini · ")))
                // Noctorium's page and this app's own loading page stay in the window; every other page opens in the browser.
                .on_navigation(move |url| {
                    if url.scheme() == "noctorium-shell" {
                        if let Some(window) = icon_window.get_webview_window("main") {
                            set_icon(&window, url.path().trim_start_matches('/'));
                        }
                        return false;
                    }
                    let remote = REMOTE.lock().unwrap().clone();
                    let place = url.host_str().map(|host| format!("{host}:{}", url.port_or_known_default().unwrap_or(80)));
                    let ours = url.host_str() == Some("127.0.0.1")
                        || (remote.is_some() && place == remote && url.scheme() == "http")
                        || matches!(url.scheme(), "tauri" | "about" | "data")
                        || url.host_str() == Some("tauri.localhost");
                    if !ours && matches!(url.scheme(), "http" | "https") {
                        open_in_browser(url.as_str());
                    }
                    ours
                })
                .on_new_window(|url, _| {
                    if matches!(url.scheme(), "http" | "https") {
                        open_in_browser(url.as_str());
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            start(handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![retry, connect])
        .build(tauri::generate_context!())
        .expect("Noctorium Tauri could not start");

    app.run(|_, _| {});
}

/// The loading page's "Try again".
#[tauri::command]
fn retry(app: tauri::AppHandle) {
    start(app);
}

/// The remote's entry screen: the address another computer's Noctorium shows, opened in this window.
/// Async, so it runs off the main thread: navigating from there waits on the main thread itself.
#[tauri::command]
async fn connect(app: tauri::AppHandle, address: String) -> Result<(), String> {
    let (url, place) = engine::remote(&address)?;
    let window = app.get_webview_window("main").ok_or("The window is gone.")?;
    *REMOTE.lock().unwrap() = Some(place);
    window.navigate(url).map_err(|it| it.to_string())
}