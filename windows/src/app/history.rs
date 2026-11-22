use super::{widgets::*, *};

pub(super) struct Table {
    pub rows: Vec<(String, Snapshot)>,
    pub page: usize,
    pub size: usize,
    pub total: usize,
}
impl Table {
    pub fn new(size: usize) -> Self {
        Self {
            rows: vec![],
            page: 0,
            size,
            total: 0,
        }
    }
}
impl TrackerApp {
    pub(super) fn history_selector(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().button_padding.y = 14.0;
        let before = self.history_profile.clone();
        let selected = self
            .settings
            .accounts
            .iter()
            .find(|account| account.id == self.history_profile)
            .map(|account| account.name.as_str())
            .unwrap_or("No saved profiles");
        egui::ComboBox::from_id_salt("history-profile")
            .width(ui.available_width().min(320.0))
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for account in &self.settings.accounts {
                    ui.selectable_value(
                        &mut self.history_profile,
                        account.id.clone(),
                        &account.name,
                    );
                }
            });
        if before != self.history_profile {
            for view in &mut self.history_views {
                view.page = 0;
            }
            self.reload_history();
        }
    }
    pub(super) fn history_page(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 9.0;
        ui.heading("History");
        ui.add_space(9.0);
        ui.add_space(9.0);
        ui.label(
            RichText::new(
                "Daily and weekly history show all games linked to this profile. Refresh a profile to link its existing game history.",
            )
            .size(12.0)
            .color(ui.visuals().weak_text_color()),
        );
        for index in 0..2 {
            ui.add_space(18.0);
            let weekly = index == 1;
            let mut changed = false;
            let table = &mut self.history_views[index];
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 18.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(if weekly {
                            "Weekly history"
                        } else {
                            "Daily history"
                        })
                        .size(12.0)
                        .color(ui.visuals().weak_text_color()),
                    );
                    ui.painter().hline(
                        ui.cursor().left()..=ui.max_rect().right(),
                        ui.cursor().center().y,
                        egui::Stroke::new(1.0_f32, Color32::from_white_alpha(20)),
                    );
                },
            );
            let old = (table.page, table.size);
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(("entries", index))
                    .selected_text(format!("{} entries", table.size))
                    .show_ui(ui, |ui| {
                        for size in [1, 3, 5, 10, 20, 50] {
                            ui.selectable_value(&mut table.size, size, format!("{size} entries"));
                        }
                    });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed |= history_pager(ui, table);
                });
            });
            if old.1 != table.size {
                table.page = 0;
                changed = true;
            }
            egui::ScrollArea::horizontal()
                .id_salt(("history-table", index))
                .show(ui, |ui| {
                    let width = ui.available_width().max(900.0);
                    let date_width = 124.0;
                    let cell_width = (width - date_width) / 4.0;
                    let fill = ui.visuals().panel_fill;
                    egui::Frame::new()
                        .fill(fill)
                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_white_alpha(24)))
                        .corner_radius(12)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            ui.horizontal(|ui| {
                                history_cell(ui, date_width, 44.0, |ui| {
                                    ui.label(
                                        RichText::new(if weekly { "Week" } else { "Date" })
                                            .size(12.0)
                                            .color(ui.visuals().weak_text_color()),
                                    );
                                });
                                for game in GAMES {
                                    history_cell(ui, cell_width, 44.0, |ui| {
                                        ui.label(
                                            RichText::new(game_name(game))
                                                .size(12.0)
                                                .family(fonts::semibold())
                                                .color(game_color(game)),
                                        );
                                    });
                                }
                            });
                            let mut start = 0;
                            while start < table.rows.len() {
                                let period = &table.rows[start].0;
                                let end = table.rows[start..]
                                    .iter()
                                    .position(|row| row.0 != *period)
                                    .map_or(table.rows.len(), |offset| start + offset);
                                ui.painter().hline(
                                    ui.cursor().left()..=ui.cursor().left() + width,
                                    ui.cursor().top(),
                                    egui::Stroke::new(1.0_f32, Color32::from_white_alpha(18)),
                                );
                                let height = if weekly { 88.0 } else { 116.0 };
                                ui.horizontal(|ui| {
                                    history_cell(ui, date_width, height, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(if weekly {
                                                    week_label(period)
                                                } else {
                                                    period.clone()
                                                })
                                                .size(12.0),
                                            )
                                            .wrap(),
                                        );
                                    });
                                    for game in GAMES {
                                        history_cell(ui, cell_width, height, |ui| {
                                            let snapshots: Vec<_> = table.rows[start..end]
                                                .iter()
                                                .map(|(_, s)| s)
                                                .filter(|s| s.game == game)
                                                .collect();
                                            if snapshots.is_empty() {
                                                ui.label(
                                                    RichText::new("No record")
                                                        .size(12.0)
                                                        .color(ui.visuals().weak_text_color()),
                                                );
                                            }
                                            for snapshot in snapshots {
                                                for meter in if weekly {
                                                    &snapshot.weekly
                                                } else {
                                                    &snapshot.daily
                                                } {
                                                    if meter.label == "Extra reward" {
                                                        ui.label(
                                                            RichText::new(if meter.complete() {
                                                                "Reward claimed"
                                                            } else {
                                                                "Reward unclaimed"
                                                            })
                                                            .size(12.0)
                                                            .color(ui.visuals().weak_text_color()),
                                                        );
                                                    } else {
                                                        ui.label(
                                                            RichText::new(&meter.label)
                                                                .size(12.0)
                                                                .color(
                                                                    ui.visuals().weak_text_color(),
                                                                ),
                                                        );
                                                        ui.label(
                                                            RichText::new(meter.display())
                                                                .size(13.0)
                                                                .family(fonts::bold()),
                                                        );
                                                    }
                                                }
                                            }
                                        });
                                    }
                                });
                                start = end;
                            }
                            if table.rows.is_empty() {
                                ui.add_space(16.0);
                                ui.label("No history for this selection.");
                                ui.add_space(16.0);
                            }
                        });
                });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                changed |= history_pager(ui, table);
            });
            if changed {
                self.reload_history();
            }
        }
    }
}
fn history_cell(ui: &mut egui::Ui, width: f32, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    add(ui);
                });
        },
    );
}
fn history_pager(ui: &mut egui::Ui, table: &mut Table) -> bool {
    let mut changed = false;
    if ui
        .add_enabled(
            (table.page + 1) * table.size < table.total,
            egui::Button::new("→"),
        )
        .clicked()
    {
        table.page += 1;
        changed = true;
    }
    ui.label(
        RichText::new(format!(
            "Page {} of {}",
            table.page + 1,
            table.total.div_ceil(table.size).max(1)
        ))
        .size(12.0)
        .color(ui.visuals().weak_text_color()),
    );
    if ui
        .add_enabled(table.page > 0, egui::Button::new("←"))
        .clicked()
    {
        table.page -= 1;
        changed = true;
    }
    changed
}
