use super::{widgets::*, *};

impl TrackerApp {
    pub(super) fn history_page(&mut self, ui: &mut egui::Ui) {
        ui.heading("History");
        ui.add_space(12.0);
        let before = (
            self.history_account.clone(),
            self.history_weekly,
            self.history_size,
        );
        ui.horizontal_wrapped(|ui| {
            let selected = self
                .history_accounts
                .iter()
                .find(|a| a.0 == self.history_account)
                .map(|a| a.1.as_str())
                .unwrap_or("All previous accounts");
            egui::ComboBox::from_id_salt("history-account")
                .selected_text(selected)
                .width(ui.available_width().min(350.0))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.history_account,
                        String::new(),
                        "All previous accounts",
                    );
                    for (id, label) in &self.history_accounts {
                        ui.selectable_value(&mut self.history_account, id.clone(), label);
                    }
                });
            ui.selectable_value(&mut self.history_weekly, false, "Daily");
            ui.selectable_value(&mut self.history_weekly, true, "Weekly");
            egui::ComboBox::from_id_salt("history-size")
                .selected_text(format!("{} entries", self.history_size))
                .show_ui(ui, |ui| {
                    for size in [1, 3, 5, 10, 20, 50] {
                        ui.selectable_value(&mut self.history_size, size, size.to_string());
                    }
                });
        });
        if before.1 != self.history_weekly {
            self.history_size = if self.history_weekly { 3 } else { 10 };
        }
        if before
            != (
                self.history_account.clone(),
                self.history_weekly,
                self.history_size,
            )
        {
            self.history_page = 0;
            self.reload_history();
        }
        ui.add_space(16.0);
        if self.history_rows.is_empty() {
            panel(self.accent, self.background.is_some()).show(ui, |ui| {
                ui.label("No history for this selection.");
                ui.label(RichText::new("Successful refreshes save progress here. Deleted profiles keep their history.").color(MUTED));
            });
        }
        // Each date contains all its games, like the web history table. Narrow windows stack them.
        let mut start = 0;
        while start < self.history_rows.len() {
            let period = &self.history_rows[start].0;
            let end = self.history_rows[start..]
                .iter()
                .position(|row| &row.0 != period)
                .map_or(self.history_rows.len(), |offset| start + offset);
            panel(self.accent, self.background.is_some()).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(if self.history_weekly {
                        week_label(period)
                    } else {
                        period.clone()
                    })
                    .size(20.0)
                    .strong(),
                );
                ui.add_space(12.0);
                let count = columns_for(ui.available_width());
                for games in GAMES.chunks(count) {
                    ui.columns(count, |columns| {
                        for (index, game) in games.iter().enumerate() {
                            let ui = &mut columns[index];
                            ui.horizontal(|ui| {
                                ui.add(
                                    game_image(game)
                                        .fit_to_exact_size(Vec2::splat(32.0))
                                        .corner_radius(7),
                                );
                                ui.label(RichText::new(game_name(game)).size(14.0).strong());
                            });
                            let snapshots: Vec<_> = self.history_rows[start..end]
                                .iter()
                                .map(|(_, s)| s)
                                .filter(|s| s.game == *game)
                                .collect();
                            if snapshots.is_empty() {
                                ui.label(RichText::new("No record").color(MUTED));
                            }
                            for s in snapshots {
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {} Server",
                                        s.nickname,
                                        server_name(&s.region)
                                    ))
                                    .size(12.0)
                                    .color(MUTED),
                                );
                                let tasks = if self.history_weekly {
                                    &s.weekly
                                } else {
                                    &s.daily
                                };
                                for meter in tasks.iter().filter(|m| m.label != "Extra reward") {
                                    show_meter(ui, meter, game_color(game));
                                }
                                if let Some(reward) =
                                    tasks.iter().find(|m| m.label == "Extra reward")
                                {
                                    ui.horizontal(|ui| {
                                        completion_mark(
                                            ui,
                                            reward.current.map(|v| v >= 1.0),
                                            game_color(game),
                                            true,
                                        );
                                        ui.label(if reward.current.is_none() {
                                            "Unknown"
                                        } else if reward.complete() {
                                            "Claimed"
                                        } else {
                                            "Unclaimed"
                                        });
                                    });
                                }
                            }
                        }
                    });
                    ui.add_space(12.0);
                }
            });
            ui.add_space(12.0);
            start = end;
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.history_page > 0, egui::Button::new("Previous"))
                .clicked()
            {
                self.history_page -= 1;
                self.reload_history();
            }
            ui.label(format!(
                "Page {} of {}",
                self.history_page + 1,
                self.history_total.div_ceil(self.history_size).max(1)
            ));
            if ui
                .add_enabled(
                    (self.history_page + 1) * self.history_size < self.history_total,
                    egui::Button::new("Next"),
                )
                .clicked()
            {
                self.history_page += 1;
                self.reload_history();
            }
        });
    }
}
