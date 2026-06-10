use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Position, Size, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};

const MAIN_WINDOW_LABEL: &str = "main";
pub const OVERLAY_WINDOW_LABEL: &str = "overflow-overlay";
const OVERLAY_OVERLAP: i32 = 8;
const OVERLAY_WIDTH: u32 = 292;
const OVERLAY_VERTICAL_CHROME: u32 = 10;
const SESSION_OVERLAY_ROW_HEIGHT: u32 = 38;
const ACTIVITY_OVERLAY_ROW_HEIGHT: u32 = 48;
const MAX_VISIBLE_OVERLAY_ITEMS: u32 = 10;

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

    fn row_height(self) -> u32 {
        match self {
            Self::Sessions => SESSION_OVERLAY_ROW_HEIGHT,
            Self::Activity => ACTIVITY_OVERLAY_ROW_HEIGHT,
        }
    }
}

pub fn show_overlay(
    app: &AppHandle<Wry>,
    kind: OverlayKind,
    anchor_y: Option<f64>,
    item_count: u32,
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
    let overlay_logical_size = kind.logical_size(item_count);
    let overlay_physical_size = kind.physical_size(item_count, scale_factor);
    let position = overlay_position(
        main_position,
        main_size,
        overlay_physical_size,
        anchor_offset_y,
        monitor.as_ref(),
    );

    overlay.set_size(Size::Logical(overlay_logical_size))?;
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
    .inner_size(OVERLAY_WIDTH as f64, kind.height(1) as f64)
    .parent(main_window)?
    .build()?;

    Ok(window)
}

impl OverlayKind {
    fn height(self, item_count: u32) -> u32 {
        let visible_count = item_count.clamp(1, MAX_VISIBLE_OVERLAY_ITEMS);
        OVERLAY_VERTICAL_CHROME + (visible_count * self.row_height())
    }

    fn logical_size(self, item_count: u32) -> LogicalSize<f64> {
        LogicalSize::new(OVERLAY_WIDTH as f64, self.height(item_count) as f64)
    }

    fn physical_size(self, item_count: u32, scale_factor: f64) -> PhysicalSize<u32> {
        self.logical_size(item_count).to_physical(scale_factor)
    }
}

pub fn overlay_position(
    main_position: PhysicalPosition<i32>,
    main_size: PhysicalSize<u32>,
    overlay_size: PhysicalSize<u32>,
    anchor_offset_y: Option<i32>,
    monitor: Option<&tauri::Monitor>,
) -> PhysicalPosition<i32> {
    let right_x = main_position.x + main_size.width as i32 - OVERLAY_OVERLAP;
    let left_x = main_position.x - overlay_size.width as i32 + OVERLAY_OVERLAP;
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

        assert_eq!(position, PhysicalPosition::new(492, 40));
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

        assert_eq!(position, PhysicalPosition::new(492, 260));
    }

    #[test]
    fn sizes_session_overlay_to_visible_items_with_ten_item_cap() {
        assert_eq!(
            OverlayKind::Sessions.logical_size(1),
            LogicalSize::new(
                OVERLAY_WIDTH as f64,
                (OVERLAY_VERTICAL_CHROME + SESSION_OVERLAY_ROW_HEIGHT) as f64
            )
        );
        assert_eq!(
            OverlayKind::Sessions.logical_size(12),
            LogicalSize::new(
                OVERLAY_WIDTH as f64,
                (OVERLAY_VERTICAL_CHROME + (MAX_VISIBLE_OVERLAY_ITEMS * SESSION_OVERLAY_ROW_HEIGHT))
                    as f64
            )
        );
    }

    #[test]
    fn converts_overlay_size_to_physical_for_positioning() {
        assert_eq!(
            OverlayKind::Sessions.physical_size(1, 2.0),
            PhysicalSize::new(
                OVERLAY_WIDTH * 2,
                (OVERLAY_VERTICAL_CHROME + SESSION_OVERLAY_ROW_HEIGHT) * 2
            )
        );
    }
}
