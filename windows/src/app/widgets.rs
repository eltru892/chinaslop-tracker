//! Shared native equivalents of the web tracker's cards, fields, and progress rows.
use super::*;

pub(super) const TEXT: Color32 = Color32::from_rgb(237, 240, 250);
pub(super) const MUTED: Color32 = Color32::from_rgb(155, 166, 192);

pub(super) fn game_color(game: &str) -> Color32 {
    match game {
        "genshin" => Color32::from_rgb(232, 190, 113),
        "hsr" => Color32::from_rgb(183, 160, 252),
        "zzz" => Color32::from_rgb(115, 219, 196),
        _ => Color32::from_rgb(245, 165, 109),
    }
}

pub(super) fn panel(accent: Color32, transparent: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            accent.r() / 18 + 16,
            accent.g() / 18 + 20,
            accent.b() / 18 + 29,
            if transparent { 218 } else { 255 },
        ))
        .stroke(egui::Stroke::new(1.0_f32, accent.gamma_multiply(0.22)))
        .corner_radius(16)
        .inner_margin(20)
}

pub(super) fn primary_button(ui: &mut egui::Ui, label: &str, accent: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .color(Color32::from_rgb(25, 25, 38))
                .strong(),
        )
        .fill(accent)
        .min_size(Vec2::new(100.0, 38.0)),
    )
}

pub(super) fn columns_for(width: f32) -> usize {
    if width >= 1180.0 {
        4
    } else if width >= 600.0 {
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

pub(super) fn show_meter(ui: &mut egui::Ui, meter: &Meter, color: Color32) {
    ui.label(RichText::new(&meter.label).size(15.0).color(MUTED));
    ui.label(
        RichText::new(meter.display())
            .size(20.0)
            .strong()
            .color(TEXT),
    );
    progress_track(ui, meter, color);
}

pub(super) fn progress_track(ui: &mut egui::Ui, meter: &Meter, color: Color32) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 7.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, Color32::from_white_alpha(15));
    if meter.fraction() > 0.0 {
        let fill =
            egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * meter.fraction(), 7.0));
        ui.painter().rect_filled(fill, 4.0, color);
    }
    response.on_hover_text(format!("{}: {}", meter.label, meter.display()));
}

/// Match CSS object-fit: cover without stretching the source artwork.
pub(super) fn cover_uv(image: Vec2, target: Vec2) -> egui::Rect {
    let scale = (target.x / image.x).max(target.y / image.y);
    egui::Rect::from_center_size(egui::pos2(0.5, 0.5), target / (image * scale))
}

#[cfg(test)]
mod tests {
    use super::*;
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
