use crate::notifications::SystemNotification;
use crate::storage::Storage;
use serde::Serialize;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::{path::BaseDirectory, AppHandle, Manager, Wry};

#[derive(Clone)]
struct NotificationClickContext {
    app_handle: AppHandle<Wry>,
    storage: Storage,
    icon_path: Option<PathBuf>,
}

static CLICK_CONTEXT: OnceLock<NotificationClickContext> = OnceLock::new();

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn harness_notifications_init(callback: extern "C" fn(*const c_char));
    fn harness_notifications_authorization_status() -> i32;
    fn harness_notifications_alert_setting() -> i32;
    fn harness_notifications_notification_center_setting() -> i32;
    fn harness_notifications_request_authorization() -> bool;
    fn harness_notification_show(
        identifier: *const c_char,
        title: *const c_char,
        body: *const c_char,
        session_id: *const c_char,
        event_id: *const c_char,
        kind: *const c_char,
        icon_path: *const c_char,
    ) -> i32;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationDeliveryStatus {
    Queued,
    NotAppBundle,
    PermissionNotGranted,
    SettingsUnavailable,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSystemStatus {
    pub authorization_status: String,
    pub alert_setting: String,
    pub notification_center_setting: String,
}

pub fn init(app_handle: AppHandle<Wry>, storage: Storage) {
    let icon_path = notification_icon_path(&app_handle);
    let _ = CLICK_CONTEXT.set(NotificationClickContext {
        app_handle,
        storage,
        icon_path,
    });
    #[cfg(target_os = "macos")]
    unsafe {
        harness_notifications_init(handle_notification_click);
    }
}

pub fn system_status() -> NotificationSystemStatus {
    #[cfg(target_os = "macos")]
    {
        let authorization_status = unsafe { harness_notifications_authorization_status() };
        let alert_setting = unsafe { harness_notifications_alert_setting() };
        let notification_center_setting =
            unsafe { harness_notifications_notification_center_setting() };
        NotificationSystemStatus {
            authorization_status: authorization_status_label(authorization_status).to_owned(),
            alert_setting: notification_setting_label(alert_setting).to_owned(),
            notification_center_setting: notification_setting_label(notification_center_setting)
                .to_owned(),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        NotificationSystemStatus {
            authorization_status: "unsupported".to_owned(),
            alert_setting: "unsupported".to_owned(),
            notification_center_setting: "unsupported".to_owned(),
        }
    }
}

pub fn request_authorization() -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe { harness_notifications_request_authorization() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

pub fn system_status_is_usable(status: &NotificationSystemStatus) -> bool {
    matches!(
        status.authorization_status.as_str(),
        "authorized" | "provisional"
    )
}

pub fn delivery_status_keeps_notifications_enabled(status: NotificationDeliveryStatus) -> bool {
    matches!(status, NotificationDeliveryStatus::Queued)
}

pub fn show(notification: &SystemNotification) -> NotificationDeliveryStatus {
    #[cfg(target_os = "macos")]
    {
        let icon_path = CLICK_CONTEXT
            .get()
            .and_then(|context| context.icon_path.as_ref())
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        let identifier = c_string(&notification.event_id);
        let title = c_string(&notification.title);
        let body = c_string(&notification.body);
        let session_id = c_string(notification.session_id.as_deref().unwrap_or_default());
        let event_id = c_string(&notification.event_id);
        let kind = c_string(&notification.kind);
        let icon_path = c_string(&icon_path);
        let delivery_code = unsafe {
            harness_notification_show(
                identifier.as_ptr(),
                title.as_ptr(),
                body.as_ptr(),
                session_id.as_ptr(),
                event_id.as_ptr(),
                kind.as_ptr(),
                icon_path.as_ptr(),
            )
        };
        match delivery_code {
            0 => NotificationDeliveryStatus::Queued,
            1 => NotificationDeliveryStatus::NotAppBundle,
            2 => NotificationDeliveryStatus::PermissionNotGranted,
            3 => NotificationDeliveryStatus::SettingsUnavailable,
            _ => NotificationDeliveryStatus::SettingsUnavailable,
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = notification;
        NotificationDeliveryStatus::Unsupported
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

fn notification_icon_path(app_handle: &AppHandle<Wry>) -> Option<PathBuf> {
    app_handle
        .path()
        .resolve("icons/icon.png", BaseDirectory::Resource)
        .ok()
        .filter(|path| path.is_file())
        .or_else(|| {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("icons/icon.png");
            path.is_file().then_some(path)
        })
}

fn authorization_status_label(status: i32) -> &'static str {
    match status {
        -2 => "not_app_bundle",
        -1 => "unknown",
        0 => "not_determined",
        1 => "denied",
        2 => "authorized",
        3 => "provisional",
        4 => "ephemeral",
        _ => "unknown",
    }
}

fn notification_setting_label(setting: i32) -> &'static str {
    match setting {
        -2 => "not_app_bundle",
        -1 => "unknown",
        0 => "not_supported",
        1 => "disabled",
        2 => "enabled",
        _ => "unknown",
    }
}
