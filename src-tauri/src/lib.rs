#![cfg_attr(not(windows), allow(dead_code, unused_variables))]

mod account;
mod clock;
mod commands;
mod config;
mod logging;
mod race;
mod replay;
mod report;
mod server;
mod settings;
mod shortcut;
mod splits;
mod state;
mod storage;
mod stream;
mod training;
mod view;
mod window;

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            window::show(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == ShortcutState::Pressed {
                        shortcut::press(app);
                    }
                })
                .build(),
        )
        .invoke_handler(commands::handler())
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { .. } => window::quit(window.app_handle()),
            WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
                window::minimize(window.app_handle());
            }
            _ => {}
        })
        .setup(|app| {
            window::add_tray(app.handle())?;
            listen_to_links(app.handle());
            start_tasks(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app cannot be built");
    let folders = storage::Folders::of(app.handle()).expect("the app has no folder");
    logging::start(&folders, &app.package_info().version.to_string());
    app.manage(state::Shared::new(settings::first_state(&folders)));
    app.manage(folders);
    app.manage(server::http::Server::new());
    app.manage(stream::Video::default());

    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => window::show(app),
        RunEvent::Exit => window::before_exit(app),
        _ => {}
    });
}

fn listen_to_links(app: &AppHandle) {
    use tauri_plugin_deep_link::DeepLinkExt;

    #[cfg(debug_assertions)]
    if let Err(e) = app.deep_link().register(config::LINK_SCHEME) {
        logging::warn!("login link not registered: {e}");
    }
    let handle = app.clone();
    app.deep_link().on_open_url(move |event| {
        for url in event.urls() {
            tauri::async_runtime::spawn(account::login::finish(handle.clone(), url));
        }
    });
}

fn start_tasks(app: &AppHandle) {
    use tauri::async_runtime::spawn;

    spawn(view::follow(app.clone()));
    spawn(shortcut::follow(app.clone()));
    spawn(stream::follow(app.clone()));
    spawn(stream::encoder::find_working(app.clone()));
    spawn(replay::remove_old(app.clone()));
    clock::measure(app);
    account::restore(app);
}
