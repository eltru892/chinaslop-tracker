use super::{widgets::*, *};

impl TrackerApp {
    pub(super) fn dashboard(&mut self, ui: &mut egui::Ui, weekly: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.heading(if weekly {
                "Weekly progress"
            } else {
                "Daily progress"
            });
            let date = if weekly {
                self.snapshots
                    .first()
                    .map(|s| week_label(&period(s, true)))
                    .unwrap_or_default()
            } else {
                chrono::Local::now().format("%A, %B %-d").to_string()
            };
            ui.label(RichText::new(date).size(13.0).color(MUTED));
        });
        ui.add_space(12.0);
        let columns = columns_for(ui.available_width());
        // Render every game in a stable order, including missing or disconnected games.
        for games in GAMES.chunks(columns) {
            ui.columns(columns, |columns| {
                for (index, game) in games.iter().enumerate() {
                    let missing =
                        Snapshot::failure(game, "Connect this game in Settings, then refresh.");
                    let snapshot = self
                        .snapshots
                        .iter()
                        .find(|s| s.game == *game)
                        .unwrap_or(&missing);
                    self.game_card(&mut columns[index], snapshot, weekly);
                }
            });
            ui.add_space(16.0);
        }
    }

    fn game_card(&self, ui: &mut egui::Ui, s: &Snapshot, weekly: bool) {
        let color = game_color(&s.game);
        let tasks = if weekly { &s.weekly } else { &s.daily };
        let complete = !tasks.is_empty() && tasks.iter().all(Meter::complete);
        panel(color, self.background.is_some()).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(if weekly { 245.0 } else { 340.0 });
            let top = ui.cursor().min;
            ui.painter().line_segment([top, top + Vec2::new(ui.available_width(), 0.0)], egui::Stroke::new(2.0_f32, color.gamma_multiply(0.7)));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(game_image(&s.game).fit_to_exact_size(Vec2::splat(56.0)).corner_radius(12));
                ui.allocate_ui_with_layout(Vec2::new((ui.available_width() - 34.0).max(60.0), 56.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(game_name(&s.game)).size(16.0).strong()).wrap());
                });
                completion_mark(ui, Some(complete), color, false);
            });
            ui.add_space(4.0);
            ui.label(RichText::new(if s.nickname.is_empty() { "Not connected".into() } else { format!("{} · {} Server", s.nickname, server_name(&s.region)) }).size(13.0).color(MUTED));
            if let Some(at) = reset(&s.game, &s.region, weekly, Utc::now()) {
                egui::Frame::new().fill(color.gamma_multiply(0.08)).corner_radius(6).inner_margin(7).show(ui, |ui| {
                    ui.label(RichText::new(format!("{} reset in {}", if weekly { "Weekly" } else { "Daily" }, duration(at - Utc::now()))).size(13.0).color(color));
                });
            }
            ui.add_space(12.0);
            if !s.error.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, &s.error);
                return;
            }
            // Reserve the same daily objective height so all primary resources align.
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), if weekly { 0.0 } else { 90.0 }), egui::Layout::top_down(egui::Align::Min), |ui| {
                for meter in tasks.iter().filter(|m| m.label != "Extra reward") {
                    ui.label(RichText::new(&meter.label).size(15.0).color(MUTED));
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(meter.display()).size(20.0).strong());
                        if !weekly && s.game == "genshin" && let Some(reward) = tasks.iter().find(|m| m.label == "Extra reward") {
                            let claimed = reward.current.map(|v| v >= 1.0);
                            completion_mark(ui, claimed, color, true);
                            ui.label(RichText::new(match claimed { Some(true) => "Claimed", Some(false) => "Unclaimed", None => "Unknown" }).size(12.0).color(color));
                        }
                    });
                    progress_track(ui, meter, color);
                    ui.add_space(10.0);
                }
            });
            if !weekly && !s.resources.is_empty() {
                ui.separator();
                ui.add_space(8.0);
                for (index, resource) in s.resources.iter().enumerate() {
                    egui::Frame::new().fill(Color32::from_black_alpha(if index == 0 { 45 } else { 0 })).corner_radius(10).inner_margin(10).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new(&resource.label).size(13.0).color(MUTED));
                        ui.label(RichText::new(resource.display()).size(if index == 0 { 23.0 } else { 17.0 }).strong().color(color));
                        if index == 0 {
                            ui.label(RichText::new(s.full_text(Utc::now())).size(14.0).color(MUTED))
                                .on_hover_text("Estimated from the last sync. Refresh after spending or restoring resources in-game.");
                        }
                    });
                }
            }
            if let Some(result) = self.checks.iter().find(|r| r.game == s.game) {
                ui.add_space(8.0);
                ui.label(RichText::new(&result.message).size(13.0).color(color));
                if !result.complete && ui.link("Official check-in").clicked() { open_link(&result.link); }
            }
        });
    }
}
