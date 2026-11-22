use super::{widgets::*, *};

impl TrackerApp {
    pub(super) fn dashboard(&mut self, ui: &mut egui::Ui, weekly: bool) {
        if weekly && self.scroll_to_weekly {
            ui.scroll_to_cursor(Some(egui::Align::Min));
            self.scroll_to_weekly = false;
        }
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 37.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    RichText::new(if weekly {
                        "Weekly progress"
                    } else {
                        "Daily progress"
                    })
                    .size(21.0)
                    .extra_letter_spacing(-0.63)
                    .family(fonts::bold()),
                );
                let date = if weekly {
                    self.snapshots
                        .first()
                        .map(|s| week_label(&period(s, true)))
                        .unwrap_or_default()
                } else {
                    chrono::Local::now().format("%A, %B %-d").to_string()
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(date)
                            .size(12.0)
                            .color(ui.visuals().weak_text_color()),
                    );
                });
            },
        );
        ui.add_space(16.0);
        let columns = columns_for(ui.available_width());
        // Render every game in a stable order, including missing or disconnected games.
        for (row, games) in GAMES.chunks(columns).enumerate() {
            if row > 0 {
                ui.add_space(16.0);
            }
            let card_width = (ui.available_width() - 16.0 * (columns - 1) as f32) / columns as f32;
            let base_height = if weekly { 245.0_f32 } else { 360.0_f32 };
            let mut row_height = base_height;
            // Measure real wrapped content first, then stretch every card to the row maximum.
            for game in games {
                let missing =
                    Snapshot::failure(game, "Connect this game in Settings, then refresh.");
                let snapshot = self
                    .snapshots
                    .iter()
                    .find(|s| s.game == *game)
                    .unwrap_or(&missing);
                let mut measure = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("card-measure", weekly, game))
                        .max_rect(egui::Rect::from_min_size(
                            ui.cursor().min,
                            Vec2::new(card_width, 0.0),
                        ))
                        .layout(egui::Layout::top_down_justified(egui::Align::Min))
                        .invisible(),
                );
                row_height = row_height.max(
                    self.game_card(&mut measure, snapshot, weekly, base_height)
                        .height(),
                );
            }
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.columns(columns, |columns| {
                    for (index, game) in games.iter().enumerate() {
                        let missing =
                            Snapshot::failure(game, "Connect this game in Settings, then refresh.");
                        let snapshot = self
                            .snapshots
                            .iter()
                            .find(|s| s.game == *game)
                            .unwrap_or(&missing);
                        self.game_card(&mut columns[index], snapshot, weekly, row_height);
                    }
                });
            });
        }
    }

    fn game_card(&self, ui: &mut egui::Ui, s: &Snapshot, weekly: bool, height: f32) -> egui::Rect {
        let color = game_color(&s.game);
        let tasks = if weekly { &s.weekly } else { &s.daily };
        let complete = !tasks.is_empty() && tasks.iter().all(Meter::complete);
        let padding = if ui.ctx().content_rect().width() >= 1250.0 {
            24
        } else {
            22
        };
        panel(ui, color, self.background.is_some()).inner_margin(padding).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0,9.0);
            ui.spacing_mut().interact_size.y = 18.0;
            ui.set_min_width(ui.available_width());
            // CSS card heights include the padding and border.
            ui.set_min_height(height - 2.0 * f32::from(padding) - 2.0);
            let top = ui.cursor().min - Vec2::new(0.0, f32::from(padding));
            ui.painter().line_segment([top, top + Vec2::new(ui.available_width(), 0.0)], egui::Stroke::new(2.0_f32, color.gamma_multiply(0.7)));
            let title_width = (ui.available_width() - 56.0 - 24.0 - 2.0 * ui.spacing().item_spacing.x).max(40.0);
            ui.horizontal(|ui| {
                ui.add(game_image(ui, &s.game, 56.0).fit_to_exact_size(Vec2::splat(56.0)).corner_radius(12));
                ui.allocate_ui_with_layout(Vec2::new(title_width, 56.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(title_width);
                    ui.add(egui::Label::new(RichText::new(game_name(&s.game)).extra_letter_spacing(-0.3).size(15.0).family(fonts::bold()).strong()).wrap());
                });
                completion_mark(ui, Some(complete), color, false);
            });
            ui.add_space(5.0);
            ui.label(RichText::new(if s.nickname.is_empty() { "Not connected".into() } else { format!("{} · {} Server", s.nickname, server_name(&s.region)) }).size(12.0).color(ui.visuals().weak_text_color()));
            if let Some(at) = reset(&s.game, &s.region, weekly, Utc::now()) {
                ui.horizontal(|ui| {
                egui::Frame::new().fill(color.linear_multiply(0.065)).stroke(egui::Stroke::new(1.0_f32, color.linear_multiply(0.1))).corner_radius(6).inner_margin(egui::Margin::symmetric(9, 7)).show(ui, |ui| {
                    ui.label(RichText::new(format!("{} reset in {}", if weekly { "Weekly" } else { "Daily" }, duration(at - Utc::now()))).size(12.0).color(color));
                });
                });
            }
            ui.add_space(20.0);
            if !s.error.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, &s.error);
                return;
            }
            // Reserve the same daily objective height so all primary resources align.
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), if weekly { 0.0 } else { 52.0 }), egui::Layout::top_down(egui::Align::Min), |ui| {
                for meter in tasks.iter().filter(|m| m.label != "Extra reward") {
                    let reward = (!weekly && s.game == "genshin").then(|| tasks.iter().find(|m| m.label == "Extra reward")).flatten();
                    ui.horizontal(|ui| {
                        let value = meter.display().replace(" / ","/");
                        let value_width = ui.fonts_mut(|fonts| fonts.layout_no_wrap(value.clone(), egui::FontId::new(13.0, fonts::semibold()), TEXT)).size().x;
                        let reward_label = reward.map(|reward| match reward.current.map(|v| v >= 1.0) { Some(true) => "Claimed", Some(false) => "Unclaimed", None => "Unknown" });
                        let reward_width = reward_label.map(|label| ui.fonts_mut(|fonts| fonts.layout_no_wrap(label.into(), egui::FontId::proportional(11.0), color)).size().x + 19.0 + 2.0 * ui.spacing().item_spacing.x).unwrap_or(0.0);
                        let label_width = (ui.available_width() - value_width - reward_width - ui.spacing().item_spacing.x).max(20.0);
                        ui.allocate_ui_with_layout(Vec2::new(label_width, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(label_width);
                            ui.add(egui::Label::new(RichText::new(&meter.label).size(13.0).color(Color32::from_rgb(194, 203, 224))).wrap());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let (Some(reward), Some(label)) = (reward, reward_label) {
                                ui.label(RichText::new(label).size(11.0).color(color));
                                completion_mark(ui, reward.current.map(|v| v >= 1.0), color, true);
                            }
                            ui.label(RichText::new(value).size(13.0).family(fonts::semibold()).strong());
                        });
                    });
                    progress_track(ui, meter, color);
                    ui.add_space(10.0);
                }
            });
            if !weekly && !s.resources.is_empty() {
                ui.separator();
                ui.add_space(8.0);
                for (index, resource) in s.resources.iter().enumerate() {
                    egui::Frame::new().fill(Color32::from_black_alpha(if index == 0 { 45 } else { 0 })).corner_radius(10).inner_margin(if index == 0 {egui::Margin::same(10)} else {egui::Margin::symmetric(3,0)}).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&resource.label).size(12.0).color(ui.visuals().weak_text_color()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(resource.display().replace(" / ","/")).size(if index == 0 { 15.0 } else { 13.0 }).family(fonts::semibold()).strong().color(color));
                            });
                        });
                        if index == 0 {
                            ui.label(RichText::new(s.full_text(Utc::now())).size(12.0).color(ui.visuals().weak_text_color()))
                                .on_hover_text("Estimated from the last sync. Refresh after spending or restoring resources in-game.");
                        }
                    });
                }
            }
            if let Some(result) = self.checks.iter().find(|r| r.game == s.game) {
                ui.add_space(8.0);
                ui.label(RichText::new(&result.message).size(12.0).color(color));
                if !result.complete && ui.link("Official check-in").clicked() { open_link(&result.link); }
            }
        }).response.rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserve_power_keeps_neighboring_cards_the_same_height() {
        for width in [1440.0, 900.0] {
            let ctx = egui::Context::default();
            let mut app = TrackerApp::with_context(&ctx, true);
            app.snapshots
                .iter_mut()
                .find(|s| s.game == "hsr")
                .unwrap()
                .resources
                .push(Meter {
                    label: "Reserved Trailblaze Power".into(),
                    current: Some(1200.0),
                    maximum: Some(2400.0),
                });
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(width, 1200.0),
                )),
                ..Default::default()
            };
            let mut output = None;
            for _ in 0..3 {
                output = Some(ctx.run(input.clone(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.dashboard(ui, false));
                }));
            }
            let output = output.unwrap();
            let cards: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Rect(r) = &shape.shape {
                        (r.corner_radius.nw == 16
                            && r.rect.height() > 300.0
                            && r.rect.width() > 200.0)
                            .then_some(r.rect)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(cards.len(), 4, "Only visible cards should be painted");
            for row in cards.chunks(if width > 1000.0 { 4 } else { 2 }) {
                for card in row {
                    assert!(
                        (card.bottom() - row[0].bottom()).abs() < 1.0,
                        "Mismatched cards: {row:?}"
                    );
                }
            }
            assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text=="Reserved Trailblaze Power")));
        }
    }
}
