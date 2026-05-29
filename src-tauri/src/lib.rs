pub mod commands;
pub mod hook_server;
pub mod menubar;
pub mod models;
pub mod notifications;
pub mod providers;
pub mod storage;
pub mod usage;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let storage = tauri::async_runtime::block_on(storage::Storage::open_file(
                app_data_dir.join("harness-bar.sqlite"),
            ))?;
            app.manage(commands::AppState { storage });
            menubar::configure(app)?;
            Ok(())
        })
        .on_window_event(menubar::handle_window_event)
        .invoke_handler(tauri::generate_handler![commands::get_app_summary])
        .run(tauri::generate_context!())
        .expect("failed to run Harness Bar");
}
