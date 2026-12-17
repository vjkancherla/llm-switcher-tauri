pub mod commands;
pub mod config;
pub mod server;
pub mod state;

use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let show = MenuItem::with_id(app, "show", "Open Switcher", true, None::<&str>)?;
            let stop = MenuItem::with_id(app, "stop", "Stop server", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &stop, &quit])?;

            let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-template.png"))
                .expect("a tray icon is bundled");
            let tray = TrayIconBuilder::new()
                .icon_templated(icon)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "stop" => match config::load() {
                        Ok(cfg) => match server::stop(&cfg) {
                            Ok(()) => {
                                let _ = app.emit("server-stopped", ());
                            }
                            Err(e) => {
                                let _ = app.emit("app-error", e);
                            }
                        },
                        Err(e) => {
                            let _ = app.emit("app-error", e);
                        }
                    },
                    "quit" => app.exit(0),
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
                            let _ = w.set_focus();
                        }
                    }
                })
                .build(app)?;
            app.manage(tray);

            Ok(())
        })
        .manage(commands::AppState {
            lock: Mutex::new(()),
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_models,
            commands::status,
            commands::switch_model,
            commands::stop_server,
            commands::app_version,
            commands::hide_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
