use super::*;

impl TrackerApp {
    pub(super) fn show_check_dialog(&mut self, ctx: &egui::Context) {
        if !self.check_dialog_open {
            return;
        }
        let mut close = false;
        let compact = ctx.content_rect().width() <= 600.0;
        let padding = if compact { 18 } else { 24 };
        let width =
            (ctx.content_rect().width() - 32.0).clamp(240.0, 520.0) - 2.0 * padding as f32 - 2.0;
        let frame = egui::Frame::popup(&ctx.style())
            .inner_margin(padding)
            .corner_radius(16)
            .fill(ctx.style().visuals.panel_fill);
        let response = egui::Modal::new(egui::Id::new("daily-check-in"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal_top(|ui| {
                        ui.heading("Daily check-in");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            close = ui.button("Close").clicked();
                        });
                    });
                    ui.add_space(20.0);
                    let max_height =
                        (ctx.content_rect().height() * 0.85 - 2.0 * padding as f32 - 62.0)
                            .max(100.0);
                    egui::ScrollArea::vertical()
                        .min_scrolled_height(max_height.min(440.0))
                        .max_height(max_height)
                        .show_fading(ui, |ui| {
                            ui.set_width(width);
                            for (index, game) in GAMES.iter().enumerate() {
                                let result = self.checks.iter().find(|result| result.game == *game);
                                ui.add_space(18.0);
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 14.0;
                                    let (mark, color) = match result {
                                        None => ("…", self.accent),
                                        Some(result) if result.complete => {
                                            ("✓", Color32::from_rgb(133, 231, 178))
                                        }
                                        Some(result) if result.message == "Not connected" => {
                                            ("—", ui.visuals().weak_text_color())
                                        }
                                        _ => ("!", Color32::from_rgb(255, 193, 125)),
                                    };
                                    let (rect, _) = ui.allocate_exact_size(
                                        Vec2::splat(32.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        10.0,
                                        color.gamma_multiply(0.13),
                                    );
                                    if mark == "✓" {
                                        ui.painter().add(egui::Shape::line(
                                            vec![
                                                rect.min + Vec2::new(8.0, 16.0),
                                                rect.min + Vec2::new(14.0, 22.0),
                                                rect.min + Vec2::new(25.0, 9.0),
                                            ],
                                            egui::Stroke::new(2.0_f32, color),
                                        ));
                                    } else {
                                        ui.painter().text(
                                            rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            mark,
                                            egui::FontId::proportional(22.0),
                                            color,
                                        );
                                    }
                                    // A fixed icon column and left-aligned text column match the web dialog.
                                    ui.allocate_ui_with_layout(
                                        Vec2::new((ui.available_width()).max(1.0), 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.y = 0.0;
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(game_name(game))
                                                        .family(fonts::bold())
                                                        .size(if compact { 17.0 } else { 18.0 }),
                                                )
                                                .wrap(),
                                            );
                                            ui.add_space(5.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(
                                                        result
                                                            .map(|r| r.message.as_str())
                                                            .unwrap_or("Checking in…"),
                                                    )
                                                    .size(14.0)
                                                    .line_height(Some(21.0)),
                                                )
                                                .wrap(),
                                            );
                                            if let Some(result) = result
                                                && !result.complete
                                                && result.message != "Not connected"
                                                && !result.link.is_empty()
                                            {
                                                ui.add_space(5.0);
                                                ui.hyperlink_to(
                                                    "Open official check-in",
                                                    &result.link,
                                                );
                                            }
                                        },
                                    );
                                });
                                ui.add_space(18.0);
                                if index + 1 < GAMES.len() {
                                    ui.painter().hline(
                                        ui.max_rect().x_range(),
                                        ui.cursor().top(),
                                        egui::Stroke::new(
                                            1.0_f32,
                                            ui.visuals().widgets.noninteractive.bg_stroke.color,
                                        ),
                                    );
                                    ui.add_space(1.0);
                                }
                            }
                        });
                });
            });
        if close || response.should_close() {
            self.check_dialog_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_in_dialog_shows_all_results_and_closes_on_escape() {
        for width in [480.0, 1440.0] {
            let ctx = egui::Context::default();
            let mut app = TrackerApp::with_context(&ctx, true);
            app.check_dialog_open = true;
            app.checks = GAMES
                .iter()
                .map(|game| CheckResult {
                    game: (*game).into(),
                    complete: true,
                    message: format!("Result for {game}"),
                    link: String::new(),
                })
                .collect();
            for frame in 0..3 {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            Vec2::new(width, 1000.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| app.show_check_dialog(ctx),
                );
                if frame < 2 {
                    continue;
                }
                for game in GAMES {
                    assert!(
                        output.shapes.iter().any(|shape| {
                            if let egui::Shape::Text(text) = &shape.shape {
                                text.galley.job.text == format!("Result for {game}")
                                    && shape.clip_rect.contains_rect(egui::Rect::from_min_size(
                                        text.pos,
                                        text.galley.size(),
                                    ))
                            } else {
                                false
                            }
                        }),
                        "Missing or clipped result: {game}, width {width}"
                    );
                }
            }
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Default::default(),
                    }],
                    ..Default::default()
                },
                |ctx| app.show_check_dialog(ctx),
            );
            assert!(!app.check_dialog_open);
        }
    }
}
