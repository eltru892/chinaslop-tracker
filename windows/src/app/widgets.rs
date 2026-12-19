//! Shared native equivalents of the web tracker's cards, fields, and progress rows.
use super::*;

pub(super) const TEXT: Color32 = Color32::from_rgb(237, 240, 250);
pub(super) const MUTED: Color32 = Color32::from_rgb(155, 166, 192);

pub(super) fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .size(21.0)
            .extra_letter_spacing(-0.63)
            .family(fonts::bold()),
    );
}

pub(super) fn game_color(game: &str) -> Color32 {
    match game {
        "genshin" => Color32::from_rgb(232, 190, 113),
        "hsr" => Color32::from_rgb(183, 160, 252),
        "zzz" => Color32::from_rgb(115, 219, 196),
        _ => Color32::from_rgb(245, 165, 109),
    }
}

pub(super) fn panel(ui: &egui::Ui, accent: Color32, transparent: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            ui.visuals().panel_fill.r(),
            ui.visuals().panel_fill.g(),
            ui.visuals().panel_fill.b(),
            if transparent { 218 } else { 255 },
        ))
        .stroke(egui::Stroke::new(1.0_f32, accent.linear_multiply(0.2)))
        .corner_radius(16)
        .inner_margin(24)
}

pub(super) fn primary_button(ui: &mut egui::Ui, label: &str, accent: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .color(Color32::from_rgb(32, 25, 52))
                .family(fonts::semibold())
                .strong(),
        )
        .fill(accent)
        .min_size(Vec2::new(100.0, 38.0)),
    )
}

pub(super) fn columns_for(width: f32) -> usize {
    if width > 986.0 {
        4
    } else if width > 460.0 {
        2
    } else {
        1
    }
}

/// Paint a read-only completion mark. Reward circles and game squares are intentionally distinct.
pub(super) fn completion_mark(
    ui: &mut egui::Ui,
    complete: Option<bool>,
    color: Color32,
    circle: bool,
) {
    let side = if circle { 19.0 } else { 24.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
    ui.painter().rect(
        rect,
        if circle { side / 2.0 } else { 4.0 },
        color.gamma_multiply(0.12),
        egui::Stroke::new(1.5_f32, color.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    if complete == Some(true) {
        ui.painter().line_segment(
            [
                rect.lerp_inside(egui::vec2(0.23, 0.5)),
                rect.lerp_inside(egui::vec2(0.43, 0.7)),
            ],
            egui::Stroke::new(2.0_f32, color),
        );
        ui.painter().line_segment(
            [
                rect.lerp_inside(egui::vec2(0.43, 0.7)),
                rect.lerp_inside(egui::vec2(0.78, 0.28)),
            ],
            egui::Stroke::new(2.0_f32, color),
        );
    } else if complete.is_none() {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "?",
            egui::FontId::proportional(14.0),
            color,
        );
    }
    response.on_hover_text(if circle {
        "Extra commission reward status"
    } else {
        "All objectives complete"
    });
}

pub(super) fn progress_track(ui: &mut egui::Ui, meter: &Meter, color: Color32) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, Color32::from_white_alpha(11));
    if meter.fraction() > 0.0 {
        let fill =
            egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * meter.fraction(), 6.0));
        // A rounded gradient uses native geometry, matching the web progress fill.
        let radius = (fill.width() / 2.0).min(3.0);
        let mut mesh = egui::Mesh::default();
        let shade = |x: f32| color.gamma_multiply(0.55 + 0.45 * ((x - fill.left()) / fill.width()));
        mesh.colored_vertex(fill.center(), shade(fill.center().x));
        for (center, start) in [
            (
                egui::pos2(fill.right() - radius, fill.center().y),
                -std::f32::consts::FRAC_PI_2,
            ),
            (
                egui::pos2(fill.left() + radius, fill.center().y),
                std::f32::consts::FRAC_PI_2,
            ),
        ] {
            for step in 0..=12 {
                let angle = start + std::f32::consts::PI * step as f32 / 12.0;
                let position = center + Vec2::new(angle.cos() * radius, angle.sin() * 3.0);
                mesh.colored_vertex(position, shade(position.x));
            }
        }
        let count = mesh.vertices.len() as u32 - 1;
        for index in 1..=count {
            mesh.add_triangle(0, index, index % count + 1);
        }
        ui.painter().add(egui::Shape::mesh(mesh));
    }
    response.on_hover_text(format!("{}: {}", meter.label, meter.display()));
}

/// Match CSS object-fit: cover without stretching the source artwork.
pub(super) fn cover_uv(image: Vec2, target: Vec2) -> egui::Rect {
    let scale = (target.x / image.x).max(target.y / image.y);
    egui::Rect::from_center_size(egui::pos2(0.5, 0.5), target / (image * scale))
}

/// Native line icons remain crisp at every display scale and don't depend on glyph fonts.
pub(super) fn tab_button(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    accent: Color32,
    width: f32,
    compact: bool,
) -> egui::Response {
    let height = if compact { 38.0 } else { 40.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    let visuals = ui.visuals();
    let hovered = response.hovered();
    if selected {
        let fill = ui
            .data(|data| data.get_temp::<Color32>(egui::Id::new("settings-field-button")))
            .unwrap_or(visuals.widgets.hovered.bg_fill);
        ui.painter().rect(
            rect,
            8,
            fill,
            visuals.widgets.inactive.bg_stroke,
            egui::StrokeKind::Inside,
        );
    } else if hovered {
        let ink = if visuals.dark_mode {
            Color32::from_rgba_unmultiplied(245, 248, 255, 10)
        } else {
            Color32::from_rgba_unmultiplied(20, 25, 35, 10)
        };
        ui.painter().rect_filled(rect, 8, ink);
    }
    let color = if selected || hovered {
        visuals.text_color()
    } else {
        visuals.weak_text_color()
    };
    let font = egui::FontId::new(if compact { 12.0 } else { 13.0 }, fonts::bold());
    let text = ui.painter().layout_no_wrap(label.into(), font, color);
    let left = rect.center().x - (text.size().x + 24.0) / 2.0;
    let icon =
        egui::Rect::from_min_size(egui::pos2(left, rect.center().y - 8.0), Vec2::splat(16.0));
    paint_icon(ui, icon, label, accent);
    ui.painter().galley(
        egui::pos2(left + 24.0, rect.center().y - text.size().y / 2.0),
        text,
        color,
    );
    response
}

/// Web navigation uses a compact 41-point row with an underline, not a segmented button.
pub(super) fn navigation_tab(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    accent: Color32,
) -> egui::Response {
    let color = if selected { accent } else { MUTED };
    let galley = ui.painter().layout_no_wrap(
        label.into(),
        egui::FontId::new(13.0, fonts::semibold()),
        color,
    );
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + 24.0, 41.0),
        egui::Sense::click(),
    );
    paint_icon(
        ui,
        egui::Rect::from_center_size(rect.left_center() + Vec2::new(8.0, 0.0), Vec2::splat(16.0)),
        label,
        color,
    );
    ui.painter().galley(
        rect.left_center() + Vec2::new(24.0, -galley.size().y / 2.0),
        galley,
        color,
    );
    if selected || response.hovered() {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            egui::Stroke::new(2.0_f32, color),
        );
    }
    response
}

/// Reserve an actual icon column in the text layout instead of relying on space glyphs.
pub(super) fn action_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: &str,
    accent: Option<Color32>,
) -> egui::Response {
    let ink = if accent.is_some() {
        Color32::from_rgb(32, 25, 52)
    } else {
        Color32::from_rgb(194, 203, 224)
    };
    // The disabled UI already dims both the button and its contents.
    let color = ink;
    let mut job = egui::text::LayoutJob::default();
    job.append(
        label,
        24.0,
        egui::TextFormat {
            font_id: egui::FontId::new(13.0, fonts::bold()),
            color,
            ..Default::default()
        },
    );
    // A wrapped second line would start inside the reserved icon space.
    let mut button = egui::Button::new(job)
        .wrap_mode(egui::TextWrapMode::Extend)
        .min_size(Vec2::new(0.0, 38.0));
    if let Some(accent) = accent {
        button = button.fill(accent);
    }
    let response = ui.add(button);
    let rect = egui::Rect::from_min_size(
        response.rect.left_center() + Vec2::new(16.0, -8.0),
        Vec2::splat(16.0),
    );
    paint_icon(ui, rect, icon, color);
    response
}

fn paint_icon(ui: &egui::Ui, rect: egui::Rect, label: &str, color: Color32) {
    let point = |x, y| rect.lerp_inside(egui::vec2(x, y));
    let painter = ui.painter();
    let stroke = egui::Stroke::new(1.5_f32, color);
    let line = |a, b| painter.line_segment([a, b], stroke);
    match label {
        "Daily" | "Weekly" | "Check in" => {
            painter.rect_stroke(
                egui::Rect::from_min_max(point(0.1, 0.2), point(0.9, 0.95)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            line(point(0.1, 0.42), point(0.9, 0.42));
            for x in [0.3, 0.7] {
                line(point(x, 0.05), point(x, 0.3));
            }
            if label != "Weekly" {
                line(point(0.3, 0.65), point(0.45, 0.8));
                line(point(0.45, 0.8), point(0.73, 0.53));
            } else {
                for x in [0.3, 0.5, 0.7] {
                    line(point(x, 0.57), point(x, 0.78));
                }
            }
        }
        "Refresh" => {
            for offset in [0.0_f32, std::f32::consts::PI] {
                let points = (0..=16)
                    .map(|i| {
                        let angle = offset - 2.5 + i as f32 * 2.3 / 16.0;
                        rect.center() + Vec2::angled(angle) * 6.0
                    })
                    .collect();
                painter.add(egui::Shape::line(points, stroke));
            }
            line(point(0.88, 0.12), point(0.88, 0.42));
            line(point(0.88, 0.42), point(0.58, 0.42));
            line(point(0.12, 0.88), point(0.12, 0.58));
            line(point(0.12, 0.58), point(0.42, 0.58));
        }
        "Settings" => {
            let points = (0..32)
                .map(|i| {
                    let radius = if i % 4 < 2 { 7.5 } else { 5.7 };
                    rect.center() + Vec2::angled(i as f32 * std::f32::consts::TAU / 32.0) * radius
                })
                .collect();
            painter.add(egui::Shape::closed_line(points, stroke));
            painter.circle_stroke(rect.center(), 2.5, stroke);
        }
        "Events" => {
            let points = [
                (0.5, 0.02),
                (0.63, 0.36),
                (0.98, 0.5),
                (0.63, 0.64),
                (0.5, 0.98),
                (0.37, 0.64),
                (0.02, 0.5),
                (0.37, 0.36),
            ]
            .map(|(x, y)| point(x, y))
            .to_vec();
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        "History" => {
            painter.circle_stroke(rect.center(), 6.5, stroke);
            line(point(0.5, 0.25), point(0.5, 0.5));
            line(point(0.5, 0.5), point(0.72, 0.65));
        }
        "Accounts" => {
            painter.circle_stroke(point(0.5, 0.28), 3.0, stroke);
            painter.add(egui::Shape::line(
                vec![
                    point(0.12, 0.93),
                    point(0.2, 0.7),
                    point(0.5, 0.6),
                    point(0.8, 0.7),
                    point(0.88, 0.93),
                ],
                stroke,
            ));
        }
        "Appearance" => {
            painter.circle_stroke(rect.center(), 6.5, stroke);
            for (x, y) in [(0.3, 0.32), (0.6, 0.25), (0.76, 0.5)] {
                painter.circle_filled(point(x, y), 1.2, color);
            }
            painter.circle_stroke(point(0.43, 0.72), 1.8, stroke);
        }
        "Security" => {
            painter.add(egui::Shape::closed_line(
                vec![
                    point(0.5, 0.05),
                    point(0.88, 0.2),
                    point(0.82, 0.63),
                    point(0.5, 0.95),
                    point(0.18, 0.63),
                    point(0.12, 0.2),
                ],
                stroke,
            ));
            line(point(0.32, 0.45), point(0.46, 0.6));
            line(point(0.46, 0.6), point(0.69, 0.35));
        }
        _ => {}
    }
}

/// Use the OS link-select pointer without overriding text, drag or resize cursors.
pub(super) fn system_click_cursor(ctx: &egui::Context) {
    if ctx.output(|o| o.cursor_icon != egui::CursorIcon::Default) {
        return;
    }
    let hovered = ctx.interaction_snapshot(|i| i.hovered.clone());
    if hovered.iter().any(|id| {
        ctx.read_response(*id).is_some_and(|r| {
            r.enabled() && r.hovered() && r.sense.senses_click() && !r.sense.senses_drag()
        })
    }) {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointer_respects_enabled_buttons_and_resize_edges() {
        for (enabled, resize, expected) in [
            (true, false, egui::CursorIcon::PointingHand),
            (false, false, egui::CursorIcon::Default),
            (true, true, egui::CursorIcon::ResizeHorizontal),
        ] {
            let ctx = egui::Context::default();
            let mut pos = egui::Pos2::ZERO;
            let mut cursor = egui::CursorIcon::Default;
            for _ in 0..3 {
                let input = egui::RawInput {
                    events: vec![egui::Event::PointerMoved(pos)],
                    ..Default::default()
                };
                cursor = ctx
                    .run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            pos = ui
                                .add_enabled(enabled, egui::Button::new("Save"))
                                .rect
                                .center();
                            if resize {
                                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                            }
                        });
                        system_click_cursor(ctx);
                    })
                    .platform_output
                    .cursor_icon;
            }
            assert_eq!(cursor, expected);
        }
    }

    #[test]
    fn cards_collapse_without_horizontal_overflow() {
        assert_eq!(columns_for(1360.0), 4);
        assert_eq!(columns_for(900.0), 2);
        assert_eq!(columns_for(450.0), 1);
    }
    #[test]
    fn cover_crops_symmetrically_instead_of_stretching() {
        let uv = cover_uv(Vec2::new(1600.0, 900.0), Vec2::splat(100.0));
        assert_eq!(uv.center(), egui::pos2(0.5, 0.5));
        assert!((uv.width() - 0.5625).abs() < 0.001);
        assert_eq!(uv.height(), 1.0);
    }
}
