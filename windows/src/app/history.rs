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
        // Choose the initial page size once, without overriding later user choices.
        let defaults_id = egui::Id::new("history-responsive-defaults");
        if !ui
            .ctx()
            .data(|data| data.get_temp::<bool>(defaults_id).unwrap_or(false))
        {
            if ui.ctx().content_rect().width() <= 700.0 {
                for table in &mut self.history_views {
                    table.size = 1;
                    table.page = 0;
                }
                self.reload_history();
            }
            ui.ctx()
                .data_mut(|data| data.insert_temp(defaults_id, true));
        }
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
                        RichText::new(if weekly { "Weekly" } else { "Daily" })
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
                    .selected_text(if table.size == usize::MAX {
                        "All".into()
                    } else {
                        format!("{} entries", table.size)
                    })
                    .show_ui(ui, |ui| {
                        for size in [1, 3, 5, 10, 25] {
                            ui.selectable_value(&mut table.size, size, format!("{size} entries"));
                        }
                        ui.selectable_value(&mut table.size, usize::MAX, "All");
                    });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed |= history_pager(ui, table);
                });
            });
            if old.1 != table.size {
                table.page = 0;
                changed = true;
            }
            if ui.ctx().content_rect().width() <= 700.0 {
                history_cards(ui, table, weekly);
            } else {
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
                                                history_metrics(
                                                    ui,
                                                    &table.rows[start..end],
                                                    game,
                                                    weekly,
                                                );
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
            }
            ui.horizontal_wrapped(|ui| {
                let offset = table.page * table.size;
                let range = if table.total == 0 {
                    "No entries".into()
                } else {
                    format!(
                        "{}–{} of {} {}",
                        offset + 1,
                        offset.saturating_add(table.size).min(table.total),
                        table.total,
                        if weekly { "weeks" } else { "days" }
                    )
                };
                ui.label(
                    RichText::new(range)
                        .size(12.0)
                        .color(ui.visuals().weak_text_color()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed |= history_pager(ui, table);
                });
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
        .add_enabled_ui((table.page + 1) * table.size < table.total, |ui| {
            history_arrow(ui, true)
        })
        .inner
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
        .add_enabled_ui(table.page > 0, |ui| history_arrow(ui, false))
        .inner
        .clicked()
    {
        table.page -= 1;
        changed = true;
    }
    changed
}

/// Share the same labels and values between the desktop table and narrow cards.
fn history_metrics(ui: &mut egui::Ui, rows: &[(String, Snapshot)], game: &str, weekly: bool) {
    let snapshots: Vec<_> = rows
        .iter()
        .map(|(_, snapshot)| snapshot)
        .filter(|snapshot| snapshot.game == game)
        .collect();
    if snapshots.is_empty() {
        ui.label("No record");
    }
    for snapshot in snapshots {
        if !snapshot.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &snapshot.error);
        }
        let tasks = if weekly {
            &snapshot.weekly
        } else {
            &snapshot.daily
        };
        for meter in tasks.iter().filter(|meter| meter.label != "Extra reward") {
            ui.label(
                RichText::new(&meter.label)
                    .size(12.0)
                    .color(ui.visuals().weak_text_color()),
            );
            let mut value = meter.display();
            if !weekly
                && game == "genshin"
                && let Some(reward) = tasks.iter().find(|meter| meter.label == "Extra reward")
            {
                value.push_str(match reward.current {
                    Some(v) if v >= 1.0 => " · ✓ Claimed",
                    Some(_) => " · Unclaimed",
                    None => " · Reward unknown",
                });
            }
            ui.label(RichText::new(value).size(13.0).family(fonts::bold()));
        }
    }
}

fn history_cards(ui: &mut egui::Ui, table: &Table, weekly: bool) {
    if table.rows.is_empty() {
        ui.label("No history for this selection.");
    }
    let mut start = 0;
    while start < table.rows.len() {
        let period = &table.rows[start].0;
        let end = table.rows[start..]
            .iter()
            .position(|row| row.0 != *period)
            .map_or(table.rows.len(), |offset| start + offset);
        egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_white_alpha(24)))
            .corner_radius(12)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(if weekly {
                        week_label(period)
                    } else {
                        period.clone()
                    })
                    .strong(),
                );
                ui.separator();
                for game in GAMES {
                    egui::Frame::new()
                        .fill(ui.visuals().extreme_bg_color)
                        .corner_radius(7)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(game_name(game))
                                    .size(14.0)
                                    .color(game_color(game))
                                    .strong(),
                            );
                            history_metrics(ui, &table.rows[start..end], game, weekly);
                        });
                }
            });
        ui.add_space(16.0);
        start = end;
    }
}

/// Draw arrows instead of relying on symbols missing from some system fonts.
fn history_arrow(ui: &mut egui::Ui, next: bool) -> egui::Response {
    let response = ui.add(egui::Button::new("").min_size(Vec2::new(36.0, 34.0)));
    let center = response.rect.center();
    let direction = if next { 1.0 } else { -1.0 };
    let tip = center + Vec2::new(6.0 * direction, 0.0);
    let stroke = egui::Stroke::new(1.5_f32, ui.style().interact(&response).fg_stroke.color);
    ui.painter()
        .line_segment([center - Vec2::new(6.0 * direction, 0.0), tip], stroke);
    ui.painter().add(egui::Shape::line(
        vec![
            tip + Vec2::new(-5.0 * direction, -5.0),
            tip,
            tip + Vec2::new(-5.0 * direction, 5.0),
        ],
        stroke,
    ));
    let label = if next {
        "Next history page"
    } else {
        "Previous history page"
    };
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response.on_hover_text(label)
}
