use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    image::Image, ActivationPolicy, App, AppHandle, Emitter, Manager, PhysicalPosition,
    PhysicalSize, Rect, WebviewWindow, Window, WindowEvent, Wry,
};
use tokio::time::{sleep, Duration};

const MAIN_WINDOW_LABEL: &str = "main";
const MENU_SHOW: &str = "show";
const MENU_QUIT: &str = "quit";
const POPOVER_TOP_GAP: f64 = 6.0;
const POPOVER_VISIBILITY_EVENT: &str = "harness-bar://popover-visibility";

pub fn configure(app: &mut App) -> tauri::Result<()> {
    app.set_activation_policy(ActivationPolicy::Accessory);

    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        configure_popover_window(&window)?;
    }

    let show_item = MenuItem::with_id(app, MENU_SHOW, "Show Harness Bar", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT, "Quit Harness Bar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &separator, &quit_item])?;

    let mut tray = TrayIconBuilder::with_id("harness-bar")
        .tooltip("Harness Bar")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_SHOW => show_popover(app, None),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                rect,
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_popover(tray.app_handle(), rect);
            }
        });

    if let Ok(icon) = Image::from_bytes(include_bytes!("../icons/menubar-icon-normalized.png")) {
        tray = tray.icon(icon).icon_as_template(true);
    }

    tray.build(app)?;
    Ok(())
}

pub fn handle_window_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } if window.label() == MAIN_WINDOW_LABEL => {
            api.prevent_close();
            hide_window(window);
        }
        WindowEvent::Focused(false) if window.label() == MAIN_WINDOW_LABEL => {
            if should_hide_main_on_focus_loss(crate::overlay_window::is_overlay_visible(
                window.app_handle(),
            )) {
                hide_window(window);
            } else {
                schedule_main_hide_after_overlay_focus_loss(window.app_handle().clone());
            }
        }
        _ => {}
    }
}

fn should_hide_main_on_focus_loss(is_overlay_visible: bool) -> bool {
    !is_overlay_visible
}

fn schedule_main_hide_after_overlay_focus_loss(app: AppHandle<Wry>) {
    tauri::async_runtime::spawn(async move {
        sleep(Duration::from_millis(80)).await;
        if crate::overlay_window::is_overlay_visible(&app) {
            return;
        }
        if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
            if !window.is_focused().unwrap_or(false) {
                hide_webview_window(&window);
            }
        }
    });
}

fn configure_popover_window(window: &WebviewWindow) -> tauri::Result<()> {
    window.set_decorations(false)?;
    window.set_resizable(false)?;
    window.set_always_on_top(true)?;
    window.set_skip_taskbar(true)?;
    window.hide()?;
    Ok(())
}

fn toggle_popover(app: &AppHandle<Wry>, tray_rect: Rect) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        hide_webview_window(&window);
    } else {
        show_window_at_tray_rect(&window, tray_rect);
    }
}

pub fn show_popover(app: &AppHandle<Wry>, tray_rect: Option<Rect>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };

    if let Some(rect) = tray_rect {
        show_window_at_tray_rect(&window, rect);
    } else {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit(POPOVER_VISIBILITY_EVENT, true);
    }
}

pub fn hide_popover(app: &AppHandle<Wry>) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        hide_webview_window(&window);
    }
}

fn show_window_at_tray_rect(window: &WebviewWindow, tray_rect: Rect) {
    let window_size = window
        .outer_size()
        .unwrap_or_else(|_| PhysicalSize::new(360, 560));
    let position = popover_position_for_tray_rect(tray_rect, window_size);

    let _ = window.set_position(position);
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit(POPOVER_VISIBILITY_EVENT, true);
}

fn hide_window(window: &Window) {
    crate::overlay_window::hide_overlay(window.app_handle());
    let _ = window.hide();
    let _ = window.emit(POPOVER_VISIBILITY_EVENT, false);
}

fn hide_webview_window(window: &WebviewWindow) {
    crate::overlay_window::hide_overlay(window.app_handle());
    let _ = window.hide();
    let _ = window.emit(POPOVER_VISIBILITY_EVENT, false);
}

pub fn popover_position_for_tray_rect(
    tray_rect: Rect,
    window_size: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    let tray_position = tray_rect.position.to_physical::<f64>(1.0);
    let tray_size = tray_rect.size.to_physical::<f64>(1.0);
    let x = tray_position.x + (tray_size.width / 2.0) - (window_size.width as f64 / 2.0);
    let y = tray_position.y + tray_size.height + POPOVER_TOP_GAP;

    PhysicalPosition::new(x.round() as i32, y.round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::PhysicalSize;

    #[test]
    fn centers_popover_under_tray_icon() {
        let tray_rect = Rect {
            position: PhysicalPosition::new(900.0, 0.0).into(),
            size: PhysicalSize::new(28.0, 22.0).into(),
        };

        let position = popover_position_for_tray_rect(tray_rect, PhysicalSize::new(420, 620));

        assert_eq!(position, PhysicalPosition::new(704, 28));
    }

    #[test]
    fn rounds_fractional_tray_coordinates() {
        let tray_rect = Rect {
            position: PhysicalPosition::new(100.4, 0.0).into(),
            size: PhysicalSize::new(25.0, 21.5).into(),
        };

        let position = popover_position_for_tray_rect(tray_rect, PhysicalSize::new(401, 620));

        assert_eq!(position, PhysicalPosition::new(-88, 28));
    }

    #[test]
    fn keeps_main_visible_when_overlay_is_visible() {
        assert!(!should_hide_main_on_focus_loss(true));
        assert!(should_hide_main_on_focus_loss(false));
    }
}
