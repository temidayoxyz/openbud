#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use openbud_server::start_server;
use std::path::PathBuf;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager,
};
use tauri_plugin_notification::NotificationExt;
use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            // Prefer explicit paths and existing desktop databases before the platform default.
            let legacy = std::env::current_dir()?.join(".openbud");
            let home = app.path().app_data_dir()?;
            let app_data = std::env::var("OPENBUD_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    if legacy.join("openbud.db").is_file() {
                        legacy
                    } else {
                        home.clone()
                    }
                });
            let workspace_dir = if app_data == home {
                let path = home.join("workspace");
                std::fs::create_dir_all(&path)?;
                path
            } else {
                std::env::current_dir()?
            };

            let (addr, engine) = tauri::async_runtime::block_on(async move {
                start_server(app_data, workspace_dir, 4098, 4096).await
            })?;

            let handle = app.handle().clone();
            app.notification().on_action(move |action| {
                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                    let body = action
                        .notification()
                        .and_then(|n| n.body())
                        .unwrap_or_default();
                    let target = if body.contains("failed") {
                        "runs"
                    } else if body.contains("Tasks") {
                        "tasks"
                    } else {
                        "attention"
                    };
                    let _ = window.eval(format!(
                        "window.dispatchEvent(new Event('openbud-{target}'))"
                    ));
                }
            })?;
            let mut events = engine.events.subscribe();
            let receiver = engine.clone();
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    match events.recv().await {
                        Ok(event) => {
                            if let Some(body) = receiver.notification(&event) {
                                if let Err(error) = handle
                                    .notification()
                                    .builder()
                                    .title("OpenBud")
                                    .body(body)
                                    .show()
                                {
                                    eprintln!("Notification unavailable: {error}");
                                }
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => break,
                    }
                }
            });
            if let Some(window) = app.get_webview_window("main") {
                let url = format!("http://{}", addr);
                window.navigate(url.parse()?)?;
                let main = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if main.hide().is_ok() {
                            api.prevent_close();
                        }
                    }
                });
            }

            let show_i = MenuItem::with_id(app, "show", "Show OpenBud", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let engine_for_tray = engine.clone();
            let mut tray = TrayIconBuilder::new();
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.menu(&menu)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        engine_for_tray.shutdown();
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running OpenBud desktop");
}
