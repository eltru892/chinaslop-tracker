use super::{widgets::*, *};

pub(super) struct Table {
    rows: Vec<(String, Snapshot)>,
    pub page: usize,
    pub size: usize,
    pub total: usize,
    layout: RowLayout,
}
// Measured heights keep the scrollbar accurate for wrapped labels and multiple
// objectives. Keep just the current page and discard measurements on resize.
#[derive(Default)]
struct RowLayout {
    key: (u32, u32, bool),
    heights: Vec<f32>,
}

impl RowLayout {
    fn prepare(&mut self, ui: &egui::Ui, width: f32, compact: bool) {
        let key = (
            width.to_bits(),
            ui.ctx().pixels_per_point().to_bits(),
            compact,
        );
        if self.key != key {
            self.key = key;
            self.heights.clear();
        }
    }
    fn skip(&self, ui: &mut egui::Ui, index: usize, width: f32) -> bool {
        let Some(&height) = self.heights.get(index) else {
            return false;
        };
        let size = Vec2::new(width, height);
        if ui.is_rect_visible(egui::Rect::from_min_size(ui.cursor().min, size)) {
            return false;
        }
        ui.allocate_space(size);
        true
    }
    fn record(&mut self, index: usize, height: f32) {
        if index == self.heights.len() {
            self.heights.push(height);
        } else {
            self.heights[index] = height;
        }
    }
}

impl Table {
    pub(super) fn set_rows(&mut self, rows: Vec<(String, Snapshot)>) {
        self.rows = rows;
        self.layout.heights.clear();
    }

    pub fn new(size: usize) -> Self {
        Self {
            rows: vec![],
            page: 0,
            size,
            total: 0,
            layout: RowLayout::default(),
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
            .width(ui.available_width())
            .truncate()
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
                self.history_views[1].size = 1;
                self.history_views[1].page = 0;
                self.reload_history();
            }
            ui.ctx()
                .data_mut(|data| data.insert_temp(defaults_id, true));
        }
        ui.spacing_mut().item_spacing.y = 9.0;
        section_heading(ui, "History");
        for index in 0..2 {
            ui.add_space(14.0);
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
            if ui.ctx().content_rect().width() <= 700.0 {
                history_cards(ui, table, weekly);
            } else {
                egui::ScrollArea::horizontal()
                    .id_salt(("history-table", index))
                    .show_fading(ui, |ui| {
                        history_table(ui, table, weekly);
                    });
            }
            let old_size = table.size;
            let show_pager = table.total > table.size;
            let stack = ui.available_width() < 410.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 9.0;
                ui.label(RichText::new("Entries per page").size(12.0));
                ui.spacing_mut().combo_width = 72.0;
                egui::ComboBox::from_id_salt(("entries", index))
                    .width(72.0)
                    .selected_text(if table.size == usize::MAX {
                        "All".into()
                    } else {
                        table.size.to_string()
                    })
                    .show_ui(ui, |ui| {
                        for size in [1, 3, 5, 10, 25] {
                            ui.selectable_value(&mut table.size, size, size.to_string());
                        }
                        ui.selectable_value(&mut table.size, usize::MAX, "All");
                    });
                if show_pager && !stack {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        changed |= history_pager(ui, table);
                    });
                }
            });
            if show_pager && stack {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed |= history_pager(ui, table);
                });
            }
            if old_size != table.size {
                table.page = 0;
                changed = true;
            }
            if changed {
                self.reload_history_table(index);
            }
        }
    }
}
fn history_date(date: &str, weekly: bool) -> String {
    if weekly {
        week_label(date).trim_start_matches("Week of ").to_owned()
    } else {
        date.to_owned()
    }
}

const EMPTY: &str =
    "No history for this profile. Refresh its connections to link existing game history.";

fn history_table(ui: &mut egui::Ui, table: &mut Table, weekly: bool) {
    let width = ui.available_width().max(700.0) - 2.0;
    let col = (width - 36.0 - 110.0 - 4.0 * 14.0) / 4.0;
    let faint = if ui.visuals().dark_mode {
        Color32::from_white_alpha
    } else {
        Color32::from_black_alpha
    };
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .stroke(egui::Stroke::new(1.0_f32, faint(16)))
        .corner_radius(12)
        .show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let muted = ui.visuals().weak_text_color();
            let text = ui.visuals().text_color();
            let left = ui.cursor().left() + 18.0;
            let x = |i: usize| left + 124.0 + i as f32 * (col + 14.0);
            let (head, _) = ui.allocate_exact_size(Vec2::new(width, 45.0), egui::Sense::hover());
            ui.painter().rect_filled(head, 10, faint(3));
            for (i, label) in [
                if weekly { "Week of" } else { "Date" },
                "Genshin",
                "Star Rail",
                "ZZZ",
                "Endfield",
            ]
            .iter()
            .enumerate()
            {
                let (start, color) = if i == 0 {
                    (left, text)
                } else {
                    (x(i - 1), game_color(GAMES[i - 1]))
                };
                ui.painter().text(
                    egui::pos2(start, head.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::new(12.0, fonts::semibold()),
                    color,
                );
            }
            if table.rows.is_empty() {
                egui::Frame::new().inner_margin(18).show(ui, |ui| {
                    ui.colored_label(muted, EMPTY);
                });
            }
            table.layout.prepare(ui, width, false);
            for (index, rows) in table.rows.chunk_by(|a, b| a.0 == b.0).enumerate() {
                if table.layout.skip(ui, index, width) {
                    continue;
                }
                let date = history_date(&rows[0].0, weekly);
                let cells = GAMES.map(|game| metrics(rows, game, weekly));
                let count = cells.iter().map(Vec::len).max().unwrap_or(1);
                let top = ui.cursor().top();
                let mut y = top + 16.0;
                let date = ui.painter().layout(
                    date,
                    egui::FontId::proportional(if weekly { 12.0 } else { 13.0 }),
                    muted,
                    110.0,
                );
                let date_bottom = y + date.size().y;
                ui.painter().galley(egui::pos2(left, y), date, muted);
                // Each label/value track takes the tallest wrapped cell across all four games.
                for row in 0..count {
                    for value in [false, true] {
                        let (font, color, mut height) = if value {
                            (egui::FontId::new(13.0, fonts::semibold()), text, 18.85_f32)
                        } else {
                            (egui::FontId::proportional(12.0), muted, 17.4_f32)
                        };
                        for (i, cell) in cells.iter().enumerate() {
                            if let Some((label, amount)) = cell.get(row) {
                                let content = if value { amount } else { label };
                                let galley =
                                    ui.painter()
                                        .layout(content.clone(), font.clone(), color, col);
                                height = height.max(galley.size().y);
                                ui.painter().galley(egui::pos2(x(i), y), galley, color);
                            }
                        }
                        y += height + 6.0;
                    }
                }
                let height = (y - 6.0).max(date_bottom) + 16.0 - top;
                table.layout.record(index, height);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
                ui.painter()
                    .hline(rect.x_range(), top, egui::Stroke::new(1.0_f32, faint(6)));
                if response.hovered() {
                    ui.painter().rect_filled(rect, 0, faint(2));
                }
            }
        });
}

fn history_pager(ui: &mut egui::Ui, table: &mut Table) -> bool {
    let mut changed = false;
    if ui
        .add_enabled_ui(table.page + 1 < table.total.div_ceil(table.size), |ui| {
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
fn metrics(rows: &[(String, Snapshot)], game: &str, weekly: bool) -> Vec<(String, String)> {
    let Some((_, snapshot)) = rows.iter().find(|(_, s)| s.game == game) else {
        return vec![("Progress".into(), "No record".into())];
    };
    if !snapshot.error.is_empty() {
        return vec![("Progress".into(), "Error".into())];
    }
    let tasks = if weekly {
        &snapshot.weekly
    } else {
        &snapshot.daily
    };
    let mut items = Vec::new();
    for meter in tasks.iter().filter(|m| m.label != "Extra reward") {
        let label = match (game, meter.label.as_str()) {
            ("zzz", "Weekly bounty") => "Bounty Commissions",
            ("zzz", "Weekly activity") => "Ridu Weekly",
            (_, label) => label,
        };
        let mut value = match (meter.current, meter.maximum) {
            (Some(c), Some(m)) => format!("{c:.0}/{m:.0}"),
            _ => "Not exposed".into(),
        };
        if !weekly
            && game == "genshin"
            && label == "Daily commissions"
            && let Some(reward) = tasks.iter().find(|m| m.label == "Extra reward")
        {
            value.push_str(match reward.current {
                Some(v) if v >= 1.0 => " · ✓ Claimed",
                Some(_) => " · Unclaimed",
                None => " · Reward unknown",
            });
        }
        items.push((label.into(), value));
    }
    if items.is_empty() {
        items.push(("Progress".into(), "Not exposed".into()));
    }
    items
}

fn history_cards(ui: &mut egui::Ui, table: &mut Table, weekly: bool) {
    if table.rows.is_empty() {
        ui.label(EMPTY);
    }
    let width = ui.available_width();
    table.layout.prepare(ui, width, true);
    for (index, rows) in table.rows.chunk_by(|a, b| a.0 == b.0).enumerate() {
        if table.layout.skip(ui, index, width) {
            ui.add_space(16.0);
            continue;
        }
        let period = &rows[0].0;
        let card = egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_white_alpha(24)))
            .corner_radius(12)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(if weekly {
                        history_date(period, true)
                    } else {
                        period.clone()
                    })
                    .strong(),
                );
                ui.separator();
                ui.spacing_mut().item_spacing.y = 14.0;
                for game in GAMES {
                    let inset = if ui.visuals().dark_mode {
                        Color32::from_rgba_unmultiplied(4, 8, 14, 128)
                    } else {
                        Color32::from_rgba_unmultiplied(222, 226, 233, 128)
                    };
                    let card = egui::Frame::new()
                        .fill(inset)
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
                            ui.spacing_mut().item_spacing.y = 5.0;
                            ui.add_space(3.0);
                            for (label, value) in metrics(rows, game, weekly) {
                                ui.label(
                                    RichText::new(label)
                                        .size(13.0)
                                        .color(ui.visuals().weak_text_color()),
                                );
                                ui.label(RichText::new(value).size(14.0).family(fonts::semibold()));
                            }
                        })
                        .response
                        .rect;
                    ui.painter().vline(
                        card.left() + 1.5,
                        card.y_range().shrink(3.0),
                        egui::Stroke::new(3.0_f32, game_color(game)),
                    );
                }
            });
        table.layout.record(index, card.response.rect.height());
        ui.add_space(16.0);
    }
}

/// Draw arrows instead of relying on symbols missing from some system fonts.
fn history_arrow(ui: &mut egui::Ui, next: bool) -> egui::Response {
    let side = if ui.ctx().content_rect().width() <= 700.0 {
        44.0
    } else {
        38.0
    };
    let response = ui.add(egui::Button::new("").min_size(Vec2::splat(side)));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_rows_preserve_scroll_extent_and_reveal_the_last_date() {
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_context(&ctx, true);
        let table = &mut app.history_views[0];
        table.set_rows(
            (1..=24)
                .flat_map(|day| {
                    sample_snapshots()
                        .into_iter()
                        .map(move |s| (format!("2026-11-{day:02}"), s))
                })
                .collect(),
        );
        for width in [1200.0, 480.0, 780.0] {
            let mut heights = vec![];
            for frame in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(width, 700.0),
                    )),
                    ..Default::default()
                };
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let scroll = egui::ScrollArea::vertical()
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .vertical_scroll_offset(if frame < 3 {
                                0.0
                            } else {
                                *heights.last().unwrap_or(&0.0) - 600.0
                            })
                            .show(ui, |ui| {
                                if width <= 700.0 {
                                    history_cards(ui, table, false);
                                } else {
                                    history_table(ui, table, false);
                                }
                            });
                        heights.push(scroll.content_size.y);
                    });
                });
                assert_eq!(table.layout.heights.len(), 24);
                if frame == 4 {
                    assert!(out.shapes.iter().any(
                        |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="2026-11-24")
                    ));
                }
            }
            for height in &heights[1..] {
                assert!(
                    (height - heights[0]).abs() < 1.0,
                    "width {width}: {heights:?}"
                );
            }
        }
        table.set_rows(vec![]);
        assert!(table.layout.heights.is_empty());
    }

    #[test]
    fn web_history_labels_include_missing_records_and_rewards() {
        let rows = sample_snapshots()
            .into_iter()
            .map(|s| (String::new(), s))
            .collect::<Vec<_>>();
        assert_eq!(metrics(&rows, "genshin", false)[0].1, "2/4 · Unclaimed");
        assert_eq!(metrics(&[], "hsr", true)[0].1, "No record");
        assert_eq!(history_date("2026-12-14", true), "Dec 14 – Dec 21");
        assert_eq!(history_date("2026-12-15", false), "2026-12-15");
    }
}
