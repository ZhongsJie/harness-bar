fn main() {
    #[cfg(target_os = "macos")]
    {
        cc::Build::new()
            .file("macos/HarnessNotifications.m")
            .flag("-fobjc-arc")
            .flag("-mmacosx-version-min=11.0")
            .compile("harness_notifications");
        println!("cargo:rustc-link-lib=framework=UserNotifications");
    }
    tauri_build::build();
}
