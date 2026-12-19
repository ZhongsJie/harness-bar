pub mod agent_hooks;
pub mod codex_hook_installer;
pub mod codex_tokens;
pub mod commands;
pub mod hook_server;
pub mod macos_notifications;
pub mod menubar;
pub mod models;
pub mod notifications;
pub mod overlay_window;
pub mod providers;
pub mod session_activation;
pub mod storage;
pub mod usage;

use tauri::Manager;

const RETENTION_CLEANUP_INTERVAL: std::time::Duration =
    std::time::Duration::from_secs(24 * 60 * 60);

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let storage = tauri::async_runtime::block_on(storage::Storage::open_file(
                app_data_dir.join("harness-bar.sqlite"),
            ))?;
            tauri::async_runtime::block_on(storage.prune_expired_data(chrono::Utc::now()))?;
            let hook_storage = storage.clone();
            let notification_storage = storage.clone();
            let retention_storage = storage.clone();
            let hook_app = app.handle().clone();
            let hook_listener = match tauri::async_runtime::block_on(
                hook_server::bind_hook_listener(hook_server::default_hook_addr()),
            ) {
                Ok(listener) => listener,
                Err(error) if hook_server::is_address_in_use_error(&error) => {
                    eprintln!(
                        "Harness Bar hook server already owns {}; exiting this instance",
                        hook_server::default_hook_addr()
                    );
                    app.handle().exit(0);
                    return Ok(());
                }
                Err(error) => return Err(error.into()),
            };
            tauri::async_runtime::spawn(async move {
                if let Err(error) = hook_server::serve_hooks_with_listener(
                    hook_storage,
                    hook_listener,
                    Some(hook_app),
                )
                .await
                {
                    eprintln!("Codex hook server stopped: {error}");
                }
            });
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(RETENTION_CLEANUP_INTERVAL).await;
                    if let Err(error) = retention_storage
                        .prune_expired_data(chrono::Utc::now())
                        .await
                    {
                        eprintln!("Harness Bar data retention cleanup failed: {error}");
                    }
                }
            });
            app.manage(commands::AppState::new(storage));
            macos_notifications::init(app.handle().clone(), notification_storage);
            menubar::configure(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            menubar::handle_window_event(window, event);
            overlay_window::handle_window_event(window.app_handle(), window.label(), event);
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_summary,
            commands::get_recent_activity_page,
            commands::get_setup_status,
            commands::get_notification_preferences,
            commands::install_codex_hooks,
            commands::uninstall_codex_hooks,
            commands::hide_popover,
            commands::hide_overflow_overlay,
            commands::quit_harness_bar,
            commands::resize_popover_height,
            commands::show_overflow_overlay,
            commands::activate_agent_session,
            commands::set_notifications_enabled
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Harness Bar");
}
