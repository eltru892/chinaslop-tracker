use super::*;

impl TrackerApp {
    pub(super) fn show_check_dialog(&mut self, ctx: &egui::Context) {
        if !self.check_dialog_open {
            return;
        }
        let mut close = false;
        let response = egui::Modal::new(egui::Id::new("daily-check-in")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 64.0).clamp(200.0, 520.0));
            ui.spacing_mut().item_spacing.y = 14.0;
            ui.horizontal(|ui| {
                ui.heading("Daily check-in");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = ui.button("Close").clicked();
                });
            });
            egui::ScrollArea::vertical()
                .min_scrolled_height((ctx.content_rect().height() - 160.0).clamp(100.0, 440.0))
                .max_height((ctx.content_rect().height() - 160.0).max(100.0))
                .show(ui, |ui| {
                    for game in GAMES {
                        let result = self.checks.iter().find(|result| result.game == game);
                        ui.separator();
                        ui.horizontal_top(|ui| {
                            let (mark, color) = match result {
                                None => ("…", self.accent),
                                Some(result) if result.complete => {
                                    ("✓", Color32::from_rgb(115, 219, 196))
                                }
                                Some(result) if result.message == "Not connected" => {
                                    ("—", ui.visuals().weak_text_color())
                                }
                                _ => ("!", Color32::from_rgb(245, 165, 109)),
                            };
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                            if mark == "✓" {
                                ui.painter().add(egui::Shape::line(
                                    vec![
                                        rect.min + Vec2::new(4.0, 12.0),
                                        rect.min + Vec2::new(10.0, 18.0),
                                        rect.min + Vec2::new(21.0, 5.0),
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
                            ui.vertical(|ui| {
                                ui.label(RichText::new(game_name(game)).strong());
                                ui.label(
                                    result.map(|r| r.message.as_str()).unwrap_or("Checking in…"),
                                );
                                if let Some(result) = result
                                    && !result.complete
                                    && result.message != "Not connected"
                                    && !result.link.is_empty()
                                {
                                    ui.hyperlink_to("Open official check-in", &result.link);
                                }
                            });
                        });
                    }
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
