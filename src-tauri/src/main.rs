//! Noctorium Tauri: the full Noctorium player in a window of its own, on Noctorium's Kotlin engine.
//!
//! The window shows a loading page while the engine starts, then the player's page the engine serves. Links out go
//! to the browser; closing the window stops the engine.

// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

use engine::Engine;
use std::sync::Mutex;
use std::time::Duration;
use tauri::webview::NewWindowResponse;
use tauri::{Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder};

/// The engine while it runs, for stopping it when the app ends.
struct Running(Mutex<Option<Engine>>);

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

/// Starts the engine, off the window's thread, and shows its page, or why not.
fn start(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        // The bundle's resources, or beside the program in a folder install (the archive the installers unpack),
        // where a Linux build's resource folder would be /usr/lib.
        let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
        let resources = app.path().resource_dir().ok().filter(|folder| folder.join("engine").exists()).or(beside);
        let launcher = engine::find(resources.as_deref(), std::env::var_os("NOCTORIUM_CLI").map(Into::into));
        let Some(window) = app.get_webview_window("main") else { return };
        match Engine::start(&launcher, Duration::from_secs(180)) {
            Ok(running) => {
                let address = running.address.clone();
                *app.state::<Running>().0.lock().unwrap() = Some(running);
                if let Ok(url) = Url::parse(&address) {
                    let _ = window.navigate(url);
                }
                watch(app.clone());
            }
            Err(why) => say(&window, &why),
        }
    });
}

/// Says so on the loading page if the engine stops by itself.
fn watch(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(2));
        let state = app.state::<Running>();
        let mut running = state.0.lock().unwrap();
        let Some(engine) = running.as_mut() else { return };
        if engine.stopped() {
            running.take();
            drop(running);
            if let Some(window) = app.get_webview_window("main") {
                // The app's own pages are at tauri.localhost on Windows, and tauri://localhost elsewhere.
                let home = if cfg!(windows) { "http://tauri.localhost/index.html" } else { "tauri://localhost/index.html" };
                if let Ok(url) = Url::parse(home) {
                    let _ = window.navigate(url);
                }
                std::thread::sleep(Duration::from_millis(800));
                say(&window, "Noctorium's engine stopped.");
            }
            return;
        }
    });
}

fn main() {
    let app = tauri::Builder::default()
        .manage(Running(Mutex::new(None)))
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
                // The engine's page and this app's own loading page stay in the window; every other page opens in the browser.
                .on_navigation(move |url| {
                    if url.scheme() == "noctorium-shell" {
                        if let Some(window) = icon_window.get_webview_window("main") {
                            set_icon(&window, url.path().trim_start_matches('/'));
                        }
                        return false;
                    }
                    let ours = url.host_str() == Some("127.0.0.1") || matches!(url.scheme(), "tauri" | "about" | "data") || url.host_str() == Some("tauri.localhost");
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
        .invoke_handler(tauri::generate_handler![retry])
        .build(tauri::generate_context!())
        .expect("Noctorium Tauri could not start");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            if let Some(engine) = app.state::<Running>().0.lock().unwrap().take() {
                engine.stop(Duration::from_secs(5));
            }
        }
    });
}

/// The loading page's "Try again".
#[tauri::command]
fn retry(app: tauri::AppHandle) {
    if let Some(engine) = app.state::<Running>().0.lock().unwrap().take() {
        engine.stop(Duration::from_secs(5));
    }
    start(app);
}
