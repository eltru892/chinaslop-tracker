use super::*;

// Reserve the same gutter even when the handle is invisible.
const HOLD: f64 = 0.7;
const FADE: f64 = 0.3;

#[derive(Clone, Copy, Default)]
struct Activity {
    offset: Vec2,
    last_used: Option<f64>,
}

pub(super) trait FadingScroll {
    fn show_fading<R>(
        self,
        ui: &mut egui::Ui,
        content: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R>;
}

impl FadingScroll for egui::ScrollArea {
    fn show_fading<R>(
        self,
        ui: &mut egui::Ui,
        content: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R> {
        let key = ui.next_auto_id().with("scroll-activity");
        let mut activity = ui.data(|d| d.get_temp::<Activity>(key)).unwrap_or_default();
        let now = ui.input(|i| i.time);
        let elapsed = activity.last_used.map_or(f64::INFINITY, |t| now - t);
        let opacity = ((HOLD + FADE - elapsed) / FADE).clamp(0.0, 1.0) as f32;
        let original = ui.style().clone();
        let style = ui.style_mut();
        let solid = egui::style::ScrollStyle::solid();
        style.spacing.scroll = egui::style::ScrollStyle {
            floating: true,
            floating_width: solid.bar_width,
            floating_allocated_width: solid.allocated_width(),
            dormant_handle_opacity: opacity,
            active_handle_opacity: opacity,
            interact_handle_opacity: 1.0,
            dormant_background_opacity: 0.0,
            active_background_opacity: 0.0,
            interact_background_opacity: 0.0,
            foreground_color: true,
            ..solid
        };
        let widgets = &mut style.visuals.widgets;
        widgets.inactive.fg_stroke.color = widgets.noninteractive.fg_stroke.color.to_opaque();
        widgets.hovered.fg_stroke.color = widgets.hovered.fg_stroke.color.to_opaque();
        widgets.active.fg_stroke.color = widgets.active.fg_stroke.color.to_opaque();

        let output = self.show(ui, |inner| {
            inner.set_style(original.clone());
            content(inner)
        });
        ui.set_style(original);
        let interacting = (0..2usize).any(|axis| {
            ui.ctx()
                .read_response(output.id.with(axis))
                .is_some_and(|r| r.hovered() || r.dragged())
        });
        if interacting || output.state.offset != activity.offset {
            activity.offset = output.state.offset;
            activity.last_used = Some(now);
            ui.data_mut(|d| d.insert_temp(key, activity));
            if opacity < 1.0 {
                ui.ctx().request_repaint();
            }
            ui.ctx()
                .request_repaint_after(StdDuration::from_secs_f64(HOLD));
        } else if elapsed < HOLD {
            ui.ctx()
                .request_repaint_after(StdDuration::from_secs_f64(HOLD - elapsed));
        } else if elapsed < HOLD + FADE {
            ui.ctx().request_repaint();
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_fades_without_moving_content_and_returns_on_hover() {
        let ctx = egui::Context::default();
        let frame = |time: f64, offset: f32, x: f32| {
            let mut right = 0.0;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(480.0, 400.0),
                )),
                time: Some(time),
                events: vec![egui::Event::PointerMoved(egui::pos2(x, 70.0))],
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let area = egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .vertical_scroll_offset(offset)
                            .show_fading(ui, |ui| ui.set_min_height(1600.0));
                        right = area.inner_rect.right();
                    });
            });
            let alpha = output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Rect(r) = &shape.shape
                        && r.rect.right() >= 479.0
                        && r.rect.width() <= 7.0
                        && r.rect.height() < 150.0
                    {
                        return Some(r.fill.a());
                    }
                    None
                })
                .max()
                .unwrap_or(0);
            (right, alpha)
        };
        for i in 0..20 {
            frame(i as f64 * 0.03, 0.0, 100.0);
        }
        let (edge, idle) = frame(0.9, 0.0, 100.0);
        assert_eq!(idle, 0);
        assert!(edge <= 474.0);
        frame(1.0, 100.0, 100.0);
        assert_eq!(frame(1.05, 100.0, 100.0), (edge, 255));
        assert_eq!(frame(1.65, 100.0, 100.0), (edge, 255));
        let (_, fading) = frame(1.85, 100.0, 100.0);
        assert!((120..=135).contains(&fading), "alpha = {fading}");
        assert_eq!(frame(2.1, 100.0, 100.0), (edge, 0));
        assert_eq!(frame(2.2, 100.0, 477.0), (edge, 255));
        assert_eq!(frame(2.3, 100.0, 100.0), (edge, 255));
    }
}
