#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use openbud_server::start_server;
use std::path::PathBuf;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager,
};
use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    tauri::Builder::default()
        .setup(|app| {
            // Same data home as the web binary (OPENBUD_DATA_DIR or
            // ./.openbud): the desktop app must never silently fork the
            // user's database/memory into a second, confusing location.
            let app_data = std::env::var("OPENBUD_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    std::env::current_dir()
                        .unwrap_or_else(|_| PathBuf::from("."))
                        .join(".openbud")
                });
            let workspace_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

            let (addr, engine) = tauri::async_runtime::block_on(async move {
                start_server(app_data, workspace_dir, 4098, 4096).await
            })?;

            if let Some(window) = app.get_webview_window("main") {
                let url = format!("http://{}", addr);
                let _ = window.navigate(url.parse()?);
            }

            let show_i = MenuItem::with_id(app, "show", "Show OpenBud", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let engine_for_tray = engine.clone();
            TrayIconBuilder::new()
                .menu(&menu)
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
