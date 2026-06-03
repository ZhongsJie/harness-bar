use crate::notifications::SystemNotification;
use crate::storage::Storage;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::OnceLock;
use tauri::{AppHandle, Wry};

#[derive(Clone)]
struct NotificationClickContext {
    app_handle: AppHandle<Wry>,
    storage: Storage,
}

static CLICK_CONTEXT: OnceLock<NotificationClickContext> = OnceLock::new();

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn harness_notifications_init(callback: extern "C" fn(*const c_char));
    fn harness_notification_show(
        identifier: *const c_char,
        title: *const c_char,
        body: *const c_char,
        session_id: *const c_char,
        event_id: *const c_char,
        kind: *const c_char,
    );
}

pub fn init(app_handle: AppHandle<Wry>, storage: Storage) {
    let _ = CLICK_CONTEXT.set(NotificationClickContext {
        app_handle,
        storage,
    });
    #[cfg(target_os = "macos")]
    unsafe {
        harness_notifications_init(handle_notification_click);
    }
}

pub fn show(notification: &SystemNotification) {
    #[cfg(target_os = "macos")]
    {
        let identifier = c_string(&notification.event_id);
        let title = c_string(&notification.title);
        let body = c_string(&notification.body);
        let session_id = c_string(notification.session_id.as_deref().unwrap_or_default());
        let event_id = c_string(&notification.event_id);
        let kind = c_string(&notification.kind);
        unsafe {
            harness_notification_show(
                identifier.as_ptr(),
                title.as_ptr(),
                body.as_ptr(),
                session_id.as_ptr(),
                event_id.as_ptr(),
                kind.as_ptr(),
            );
        }
    }
}

#[cfg(target_os = "macos")]
extern "C" fn handle_notification_click(session_id: *const c_char) {
    if session_id.is_null() {
        return;
    }
    let session_id = unsafe { CStr::from_ptr(session_id) }
        .to_string_lossy()
        .into_owned();
    let Some(context) = CLICK_CONTEXT.get().cloned() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let _ = crate::session_activation::activate_session(
            &context.storage,
            &context.app_handle,
            &session_id,
        )
        .await;
    });
}

fn c_string(value: &str) -> CString {
    CString::new(value.replace('\0', "")).expect("notification strings do not contain NUL")
}
