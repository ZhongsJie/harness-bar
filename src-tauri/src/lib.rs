pub mod commands;
pub mod hook_server;
pub mod models;
pub mod notifications;
pub mod providers;
pub mod storage;
pub mod usage;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![commands::get_app_summary])
        .run(tauri::generate_context!())
        .expect("failed to run Harness Bar");
}
