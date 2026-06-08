use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Position, Size, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent, Wry,
};

const MAIN_WINDOW_LABEL: &str = "main";
pub const OVERLAY_WINDOW_LABEL: &str = "overflow-overlay";
const OVERLAY_GAP: i32 = 8;
const OVERLAY_WIDTH: u32 = 360;
const SESSION_OVERLAY_HEIGHT: u32 = 280;
const ACTIVITY_OVERLAY_HEIGHT: u32 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Sessions,
    Activity,
}

impl OverlayKind {
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "sessions" => Some(Self::Sessions),
            "activity" => Some(Self::Activity),
            _ => None,
        }
    }

    fn query_value(self) -> &'static str {
        match self {
            Self::Sessions => "sessions",
            Self::Activity => "activity",
        }
    }

    fn height(self) -> u32 {
        match self {
            Self::Sessions => SESSION_OVERLAY_HEIGHT,
            Self::Activity => ACTIVITY_OVERLAY_HEIGHT,
        }
    }
}

pub fn show_overlay(
    app: &AppHandle<Wry>,
    kind: OverlayKind,
    anchor_y: Option<f64>,
) -> tauri::Result<()> {
    let Some(main_window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return Ok(());
    };
    let overlay = overlay_window(app, &main_window, kind)?;
    let main_position = main_window.outer_position()?;
    let main_size = main_window.outer_size()?;
    let monitor = main_window.current_monitor()?;
    let scale_factor = main_window.scale_factor().unwrap_or(1.0);
    let anchor_offset_y = anchor_y.map(|value| (value * scale_factor).round() as i32);
    let position = overlay_position(
        main_position,
        main_size,
        kind.size(),
        anchor_offset_y,
        monitor.as_ref(),
    );

    overlay.set_size(Size::Physical(kind.size()))?;
    overlay.set_position(Position::Physical(position))?;
    overlay.show()?;
    Ok(())
}

pub fn hide_overlay(app: &AppHandle<Wry>) {
    if let Some(window) = app.get_webview_window(OVERLAY_WINDOW_LABEL) {
        let _ = window.hide();
    }
}

pub fn is_overlay_visible(app: &AppHandle<Wry>) -> bool {
    app.get_webview_window(OVERLAY_WINDOW_LABEL)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false)
}

pub fn handle_window_event(app: &AppHandle<Wry>, label: &str, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } if label == OVERLAY_WINDOW_LABEL => {
            api.prevent_close();
            hide_overlay(app);
        }
        WindowEvent::Focused(false) if label == OVERLAY_WINDOW_LABEL => {
            hide_overlay(app);
        }
        _ => {}
    }
}

fn overlay_window(
    app: &AppHandle<Wry>,
    main_window: &WebviewWindow<Wry>,
    kind: OverlayKind,
) -> tauri::Result<WebviewWindow<Wry>> {
    if let Some(window) = app.get_webview_window(OVERLAY_WINDOW_LABEL) {
        let script = format!(
            "window.dispatchEvent(new CustomEvent('harness-bar-overlay-kind', {{ detail: '{}' }}));",
            kind.query_value()
        );
        let _ = window.eval(script);
        return Ok(window);
    }

    let window = WebviewWindowBuilder::new(
        app,
        OVERLAY_WINDOW_LABEL,
        WebviewUrl::App(format!("index.html?overlay={}", kind.query_value()).into()),
    )
    .title("Harness Bar Overlay")
    .decorations(false)
    .always_on_top(true)
    .visible_on_all_workspaces(true)
    .skip_taskbar(true)
    .resizable(false)
    .transparent(true)
    .focused(false)
    .inner_size(OVERLAY_WIDTH as f64, kind.height() as f64)
    .parent(main_window)?
    .build()?;

    Ok(window)
}

impl OverlayKind {
    fn size(self) -> PhysicalSize<u32> {
        PhysicalSize::new(OVERLAY_WIDTH, self.height())
    }
}

pub fn overlay_position(
    main_position: PhysicalPosition<i32>,
    main_size: PhysicalSize<u32>,
    overlay_size: PhysicalSize<u32>,
    anchor_offset_y: Option<i32>,
    monitor: Option<&tauri::Monitor>,
) -> PhysicalPosition<i32> {
    let right_x = main_position.x + main_size.width as i32 + OVERLAY_GAP;
    let left_x = main_position.x - overlay_size.width as i32 - OVERLAY_GAP;
    let x = if let Some(monitor) = monitor {
        let work_area = monitor.work_area();
        let work_right = work_area.position.x + work_area.size.width as i32;
        if right_x + overlay_size.width as i32 <= work_right {
            right_x
        } else {
            left_x.max(work_area.position.x)
        }
    } else {
        right_x
    };

    let preferred_y = main_position.y + anchor_offset_y.unwrap_or(0);
    let y = if let Some(monitor) = monitor {
        let work_area = monitor.work_area();
        let work_bottom = work_area.position.y + work_area.size.height as i32;
        preferred_y
            .min(work_bottom - overlay_size.height as i32)
            .max(work_area.position.y)
    } else {
        preferred_y
    };

    PhysicalPosition::new(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_overlay_next_to_main_window_on_the_right() {
        let position = overlay_position(
            PhysicalPosition::new(100, 40),
            PhysicalSize::new(400, 620),
            PhysicalSize::new(300, 286),
            None,
            None,
        );

        assert_eq!(position, PhysicalPosition::new(508, 40));
    }

    #[test]
    fn positions_overlay_at_anchor_y() {
        let position = overlay_position(
            PhysicalPosition::new(100, 40),
            PhysicalSize::new(400, 620),
            PhysicalSize::new(300, 286),
            Some(220),
            None,
        );

        assert_eq!(position, PhysicalPosition::new(508, 260));
    }
}
