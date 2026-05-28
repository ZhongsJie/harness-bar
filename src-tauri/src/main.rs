#[cfg(not(test))]
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![])
        .run(tauri::generate_context!())
        .expect("failed to run Harness Bar");
}

#[cfg(test)]
fn main() {}
