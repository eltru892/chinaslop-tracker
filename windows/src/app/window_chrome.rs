//! Window controls integrated into the existing header margin.
use super::*;

#[cfg(target_os = "windows")]
pub(super) fn round_corners(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const u32, size: u32) -> i32;
    }
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;
    if let Ok(handle) = cc.window_handle()
        && let RawWindowHandle::Win32(window) = handle.as_raw()
    {
        // The borrowed HWND and the four-byte preference live through this call.
        // Older Windows versions can reject the preference and keep square corners.
        unsafe {
            DwmSetWindowAttribute(
                window.hwnd.get(),
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &DWMWCP_ROUND,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

pub(super) fn drag_window(ctx: &egui::Context, response: &egui::Response) {
    if response.double_clicked() {
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if response.drag_started() {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

impl TrackerApp {
    pub(super) fn window_chrome(&self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if !cfg!(target_os = "windows") {
            return;
        }
        let bounds = ui.max_rect();
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        if !maximized {
            let border = if ui.visuals().dark_mode {
                Color32::from_white_alpha(49)
            } else {
                Color32::from_black_alpha(45)
            };
            ui.painter().rect_stroke(
                bounds,
                8,
                egui::Stroke::new(1.0_f32, border),
                egui::StrokeKind::Inside,
            );
        }
        let drag_rect = egui::Rect::from_min_max(
            bounds.min + Vec2::splat(5.0),
            egui::pos2(bounds.right() - 106.0, bounds.top() + 25.0),
        );
        let drag = ui.interact(
            drag_rect,
            ui.id().with("window-drag"),
            egui::Sense::click_and_drag(),
        );
        drag_window(ctx, &drag);
        for (i, label) in [
            "Minimize",
            if maximized { "Restore" } else { "Maximize" },
            "Close",
        ]
        .iter()
        .enumerate()
        {
            let rect = egui::Rect::from_min_size(
                egui::pos2(bounds.right() - 101.0 + i as f32 * 32.0, bounds.top() + 5.0),
                Vec2::new(30.0, 20.0),
            );
            let response = ui
                .interact(
                    rect,
                    ui.id().with(("window-control", i)),
                    egui::Sense::click(),
                )
                .on_hover_text(*label);
            if response.hovered() {
                ui.painter().rect_filled(
                    rect,
                    4.0,
                    if i == 2 {
                        Color32::from_rgb(170, 45, 55)
                    } else {
                        ui.visuals().widgets.hovered.bg_fill
                    },
                );
            }
            let stroke = egui::Stroke::new(1.3_f32, ui.visuals().text_color());
            let icon = egui::Rect::from_center_size(rect.center(), Vec2::splat(9.0));
            match i {
                0 => {
                    ui.painter()
                        .line_segment([icon.left_center(), icon.right_center()], stroke);
                }
                1 => {
                    ui.painter()
                        .rect_stroke(icon, 0.0, stroke, egui::StrokeKind::Inside);
                }
                _ => {
                    ui.painter()
                        .line_segment([icon.left_top(), icon.right_bottom()], stroke);
                    ui.painter()
                        .line_segment([icon.right_top(), icon.left_bottom()], stroke);
                }
            }
            if response.clicked() {
                ctx.send_viewport_cmd(match i {
                    0 => egui::ViewportCommand::Minimized(true),
                    1 => egui::ViewportCommand::Maximized(!maximized),
                    _ => egui::ViewportCommand::Close,
                });
            }
        }
        if maximized {
            return;
        }
        use egui::ResizeDirection::*;
        let w = bounds.width();
        let h = bounds.height();
        for (direction, x, y, width, height, cursor) in [
            (NorthWest, 0.0, 0.0, 5.0, 5.0, egui::CursorIcon::ResizeNwSe),
            (
                NorthEast,
                w - 5.0,
                0.0,
                5.0,
                5.0,
                egui::CursorIcon::ResizeNeSw,
            ),
            (
                SouthWest,
                0.0,
                h - 5.0,
                5.0,
                5.0,
                egui::CursorIcon::ResizeNeSw,
            ),
            (
                SouthEast,
                w - 5.0,
                h - 5.0,
                5.0,
                5.0,
                egui::CursorIcon::ResizeNwSe,
            ),
            (
                North,
                5.0,
                0.0,
                w - 10.0,
                5.0,
                egui::CursorIcon::ResizeVertical,
            ),
            (
                South,
                5.0,
                h - 5.0,
                w - 10.0,
                5.0,
                egui::CursorIcon::ResizeVertical,
            ),
            (
                West,
                0.0,
                5.0,
                5.0,
                h - 10.0,
                egui::CursorIcon::ResizeHorizontal,
            ),
            (
                East,
                w - 5.0,
                5.0,
                5.0,
                h - 10.0,
                egui::CursorIcon::ResizeHorizontal,
            ),
        ] {
            let rect =
                egui::Rect::from_min_size(bounds.min + Vec2::new(x, y), Vec2::new(width, height));
            let edge = ui
                .interact(
                    rect,
                    ui.id().with(("window-edge", format!("{direction:?}"))),
                    egui::Sense::drag(),
                )
                .on_hover_cursor(cursor);
            if edge.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
            }
        }
    }
}
