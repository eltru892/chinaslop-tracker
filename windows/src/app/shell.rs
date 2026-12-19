//! Native application chrome with the same navigation and action placement as the web UI.
use super::{widgets::*, *};

impl TrackerApp {
    pub(super) fn render_shell(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(ctx.style().visuals.window_fill))
            .show(ctx, |ui| {
                if self.background.is_none() {
                    let rect = ui.max_rect();
                    let mut mesh = egui::Mesh::default();
                    for (pos, color) in [
                        (
                            rect.left_top(),
                            ctx.style()
                                .visuals
                                .window_fill
                                .lerp_to_gamma(self.accent, 0.06),
                        ),
                        (rect.right_top(), ctx.style().visuals.window_fill),
                        (rect.right_bottom(), ctx.style().visuals.window_fill),
                        (rect.left_bottom(), ctx.style().visuals.window_fill),
                    ] {
                        mesh.colored_vertex(pos, color);
                    }
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(0, 2, 3);
                    ui.painter().add(egui::Shape::mesh(mesh));
                    for y in (15..390).step_by(30) {
                        for x in (15..rect.width() as usize).step_by(30) {
                            ui.painter().circle_filled(
                                rect.min + Vec2::new(x as f32, y as f32),
                                0.7,
                                self.accent.gamma_multiply(0.06 * (1.0 - y as f32 / 390.0)),
                            );
                        }
                    }
                }
                if let Some(texture) = &self.background {
                    let rect = ui.max_rect();
                    ui.painter().image(
                        texture.id(),
                        rect,
                        cover_uv(texture.size_vec2(), rect.size()),
                        Color32::WHITE,
                    );
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        Color32::from_black_alpha(self.appearance_draft.dim),
                    );
                }
                let scroll = egui::ScrollArea::vertical()
                    .id_salt("main-page")
                    .auto_shrink([false, false]);
                let scroll = if let Some(offset) = self
                    .capture
                    .as_ref()
                    .and_then(|capture| capture.scroll_offset())
                {
                    scroll.vertical_scroll_offset(offset)
                } else {
                    scroll
                };
                scroll.show_fading(ui, |ui| {
                    let page_width = ui.available_width();
                    // Float positioning avoids egui's i8 margin limit on ultrawide displays.
                    let margin = ((page_width - 1376.0) / 2.0).max(if page_width <= 500.0 {
                        20.0
                    } else {
                        32.0
                    });
                    let content = egui::Rect::from_min_size(
                        ui.cursor().min + Vec2::new(margin, 0.0),
                        Vec2::new((page_width - margin * 2.0).max(1.0), 0.0),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(
                                0,
                                if page_width <= 500.0 { 26 } else { 42 },
                            ))
                            .show(ui, |ui| {
                                // Keep the content width bounded even on an ultrawide monitor.
                                ui.set_width(ui.available_width().min(1376.0));
                                ui.spacing_mut().item_spacing.y = 0.0;
                                self.header(ui, ctx);

                                // Balance the visible gap above the tabs with the space below
                                // their underline, accounting for the heading row's padding.
                                let wide_header = ui.available_width() > 986.0;
                                ui.add_space(5.0);
                                self.navigation(ui, ctx);
                                ui.add_space(if wide_header { 18.0 } else { 9.0 });
                                if !self.locked_error.is_empty() {
                                    ui.colored_label(Color32::LIGHT_RED, &self.locked_error);
                                }
                                if self.page == Page::Settings {
                                    panel(ui, self.accent, self.background.is_some())
                                        .fill(
                                            ctx.data(|data| {
                                                data.get_temp::<Color32>(egui::Id::new(
                                                    "settings-panel-color",
                                                ))
                                            })
                                            .unwrap_or(ui.visuals().panel_fill),
                                        )
                                        .inner_margin(if page_width <= 500.0 { 20 } else { 24 })
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing.y = 9.0;
                                            self.settings_page(ui, ctx)
                                        });
                                    ui.add_space(28.0);
                                    match self.previous_page {
                                        Page::History => self.history_page(ui),
                                        Page::Events => self.events_page(ui, ctx),
                                        _ => {
                                            self.dashboard(ui, false);
                                            ui.add_space(35.0);
                                            self.dashboard(ui, true);
                                        }
                                    }
                                } else {
                                    match self.page {
                                        Page::Daily | Page::Weekly => {
                                            self.dashboard(ui, false);
                                            ui.add_space(35.0);
                                            self.dashboard(ui, true);
                                        }
                                        Page::History => self.history_page(ui),
                                        Page::Events => self.events_page(ui, ctx),
                                        Page::Settings => unreachable!(),
                                    }
                                }
                                ui.add_space(20.0);
                                self.footer(ui);
                            });
                    });
                });
                self.window_chrome(ui, ctx);
            });
    }

    fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.available_width() > 986.0 {
            let rect = ui
                .allocate_exact_size(Vec2::new(ui.available_width(), 114.0), egui::Sense::hover())
                .0;
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_size(rect.min, Vec2::new(700.0, 108.0))),
                |ui| self.brand(ui),
            );
            // Leave room for the longer busy label alongside Check in and Settings.
            let action_width = 400.0;
            let actions = egui::Rect::from_min_size(
                egui::pos2(rect.right() - action_width, rect.top()),
                Vec2::new(action_width, 114.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(actions), |ui| {
                self.header_actions(ui, ctx)
            });
            ui.advance_cursor_after_rect(rect);
        } else {
            self.brand(ui);
            ui.add_space(12.0);
            self.header_actions(ui, ctx);
        }
    }

    fn brand(&self, ui: &mut egui::Ui) {
        let brand = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = if ui.ctx().content_rect().width() <= 500.0 {
                12.0
            } else {
                16.0
            };
            ui.add(crate::artwork::ui_image(
                ui,
                "header-logo",
                include_bytes!("../../assets/logo.png"),
                if ui.available_width() <= 460.0 {
                    Vec2::new(80.0, 72.0)
                } else {
                    Vec2::new(132.0, 108.0)
                },
            ));
            ui.label(
                RichText::new("Chinaslop Tracker")
                    .extra_letter_spacing(if ui.ctx().content_rect().width() <= 500.0 {
                        -1.3
                    } else {
                        -1.8
                    })
                    .family(fonts::bold())
                    .size(if ui.ctx().content_rect().width() <= 500.0 {
                        26.0
                    } else {
                        36.0
                    })
                    .strong(),
            );
            if self.demo && self.capture.is_none() {
                ui.label(RichText::new("SAMPLE").size(11.0).color(self.accent));
            }
        });
        if cfg!(target_os = "windows") {
            let drag = ui.interact(
                brand.response.rect,
                ui.id().with("brand-drag"),
                egui::Sense::click_and_drag(),
            );
            window_chrome::drag_window(ui.ctx(), &drag);
        }
    }

    fn header_actions(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let align_right = ctx.content_rect().width() > 1050.0;
        let alignment = if align_right {
            egui::Align::Max
        } else {
            egui::Align::Min
        };
        ui.with_layout(egui::Layout::top_down(alignment), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let row = if align_right {
                egui::Layout::right_to_left(egui::Align::Center)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            let buttons = ui
                .allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 41.0),
                    row.with_main_wrap(true),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 9.0;
                        // Reverse insertion in RTL layout, keeping the visible action order unchanged.
                        for action in if align_right { [2, 1, 0] } else { [0, 1, 2] } {
                            match action {
                                0 => {
                                    ui.add_enabled_ui(
                                        !self.busy && self.locked_error.is_empty(),
                                        |ui| {
                                            if action_button(
                                                ui,
                                                if self.busy {
                                                    "Refreshing…"
                                                } else {
                                                    "Refresh"
                                                },
                                                "Refresh",
                                                Some(self.accent),
                                            )
                                            .clicked()
                                            {
                                                self.refresh(ctx);
                                            }
                                        },
                                    );
                                }
                                1 => {
                                    if ui
                                        .add_enabled_ui(
                                            !self.busy
                                                && self.locked_error.is_empty()
                                                && !self.demo
                                                && self.settings.active().is_some(),
                                            |ui| action_button(ui, "Check in", "Check in", None),
                                        )
                                        .inner
                                        .clicked()
                                    {
                                        self.check_in(ctx, true);
                                    }
                                }
                                _ => {
                                    let settings_button =
                                        action_button(ui, "Settings", "Settings", None);
                                    if settings_button.clicked() {
                                        if self.page == Page::Settings {
                                            self.page = self.previous_page;
                                        } else {
                                            self.previous_page = self.page;
                                            self.page = Page::Settings;
                                        }
                                    }
                                }
                            }
                        }
                        ui.min_rect()
                    },
                )
                .inner;
            let selector_rect = egui::Rect::from_min_size(
                egui::pos2(buttons.left(), ui.cursor().top()),
                Vec2::new(buttons.width(), 0.0),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(selector_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    if self.page == Page::History
                        || self.page == Page::Settings && self.previous_page == Page::History
                    {
                        self.history_selector(ui);
                    } else {
                        self.account_selector(ui, ctx, "header-account", buttons.width());
                    }
                },
            );
            ui.add(
                egui::Label::new(
                    RichText::new(&self.status)
                        .size(13.0)
                        .color(Color32::from_rgb(194, 203, 224)),
                )
                .wrap(),
            );
        });
    }

    fn footer(&self, ui: &mut egui::Ui) {
        let compact = ui.available_width() < 460.0;
        ui.horizontal(|ui| {
            ui.add(crate::artwork::ui_image(
                ui,
                "footer-logo",
                include_bytes!("../../assets/logo.png"),
                Vec2::splat(28.0),
            ));
            ui.label(
                RichText::new("Chinaslop Tracker")
                    .size(13.0)
                    .color(ui.visuals().weak_text_color()),
            );

            if !compact {
                self.footer_timers(ui);
            }
        });
        if compact {
            self.footer_timers(ui);
        }
    }

    fn footer_timers(&self, ui: &mut egui::Ui) {
        let synced = self
            .snapshots
            .iter()
            .filter(|s| s.error.is_empty())
            .max_by_key(|s| s.observed_at)
            .map(|s| {
                format!(
                    "Synced {}",
                    s.observed_at.with_timezone(&chrono::Local).format("%H:%M")
                )
            })
            .unwrap_or_else(|| "No sync yet".into());
        let remaining = self.next_refresh.saturating_duration_since(Instant::now());
        let minutes = remaining.as_millis().div_ceil(60_000) as u32;
        let countdown = if minutes == 0 {
            "Auto refresh due…".into()
        } else {
            format!("Next auto refresh in {}", refresh_interval(minutes))
        };

        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 16.0),
            egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
            |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let has_timer = self.settings.active().is_some() || self.demo;
                if has_timer {
                    ui.label(
                        RichText::new(&countdown)
                            .size(12.0)
                            .color(Color32::from_rgb(184, 173, 207)),
                    );
                }
                ui.label(
                    RichText::new(synced)
                        .size(12.0)
                        .color(Color32::from_rgb(121, 135, 167)),
                );
            },
        );
    }
    fn navigation(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let before = self.page;
        ui.horizontal_wrapped(|ui| {
            let text_width: f32 = ["Daily", "Weekly", "Events", "History"]
                .iter()
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(
                            (*label).into(),
                            egui::FontId::new(13.0, fonts::semibold()),
                            MUTED,
                        )
                        .size()
                        .x
                        + 24.0
                })
                .sum();
            ui.spacing_mut().item_spacing.x = if ui.available_width() <= 460.0 {
                ((ui.available_width() - text_width - 2.0) / 3.0).max(8.0)
            } else {
                24.0
            };
            for (page, name) in [
                (Page::Daily, "Daily"),
                (Page::Weekly, "Weekly"),
                (Page::Events, "Events"),
                (Page::History, "History"),
            ] {
                let selected =
                    self.page == page || self.page == Page::Settings && self.previous_page == page;
                if navigation_tab(ui, name, selected, self.accent).clicked() {
                    self.page = page;
                    self.scroll_to_weekly = page == Page::Weekly;
                }
            }
        });
        let y = ui.cursor().top();
        ui.painter().hline(
            ui.max_rect().x_range(),
            y,
            egui::Stroke::new(1.0_f32, Color32::from_white_alpha(24)),
        );
        if before != self.page {
            if self.page == Page::History {
                self.reload_history();
            }
            if self.page == Page::Events && self.events.is_empty() && !self.event_loading {
                self.load_events(ctx);
            }
        }
    }

    pub(super) fn account_selector(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        id: &str,
        width: f32,
    ) {
        ui.add_enabled_ui(!self.busy && self.locked_error.is_empty(), |ui| {
            ui.spacing_mut().button_padding.y = 14.0;
            let mut selected = self.settings.active_id.clone();
            egui::ComboBox::from_id_salt(id)
                .width(width)
                .truncate()
                .height(46.0)
                .selected_text(self.settings.active().map(|a| a.name.as_str()).unwrap_or(
                    if self.demo {
                        "Sample account"
                    } else {
                        "No saved accounts"
                    },
                ))
                .show_ui(ui, |ui| {
                    for account in &self.settings.accounts {
                        ui.selectable_value(&mut selected, account.id.clone(), &account.name);
                    }
                });
            if selected != self.settings.active_id {
                self.change_account(selected, ctx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_intervals_show_hours_and_minutes() {
        for (minutes, expected) in [
            (5, "0h 05m"),
            (60, "1h 00m"),
            (90, "1h 30m"),
            (1440, "24h 00m"),
        ] {
            assert_eq!(refresh_interval(minutes), expected);
        }
    }

    #[test]
    fn refresh_label_stays_beside_the_icon_in_both_header_layouts() {
        for width in [480.0, 1064.0, 1440.0] {
            let ctx = egui::Context::default();
            let mut app = TrackerApp::with_context(&ctx, true);
            for busy in [false, true] {
                app.busy = busy;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(width, 900.0),
                    )),
                    ..Default::default()
                };
                let output = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.header(ui, ctx));
                });
                let mut baseline = None;
                let mut bounds = egui::Rect::NOTHING;
                for label in [
                    if busy { "Refreshing…" } else { "Refresh" },
                    "Check in",
                    "Settings",
                ] {
                    let text = output
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            egui::Shape::Text(t) if t.galley.text() == label => Some(t),
                            _ => None,
                        })
                        .expect("header action label");
                    assert_eq!(text.galley.rows.len(), 1, "{label} wrapped at {width}");
                    let row = &text.galley.rows[0];
                    let start = text.pos.x + row.rect_without_leading_space().left();
                    let button = output
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            egui::Shape::Rect(r)
                                if r.rect.height() < 50.0
                                    && r.rect.contains(egui::pos2(start, text.pos.y + 5.0)) =>
                            {
                                Some(r.rect)
                            }
                            _ => None,
                        })
                        .expect("header button background");
                    assert!(
                        start >= button.left() + 39.0,
                        "{label} overlaps the icon at {width}"
                    );
                    bounds = bounds.union(button);
                    let y = *baseline.get_or_insert(button.center().y);
                    assert!(
                        (button.center().y - y).abs() < 1.0,
                        "action row wrapped at {width}"
                    );
                }
                let selector = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Rect(r)
                            if r.rect.top() > bounds.bottom()
                                && r.rect.width() > 200.0
                                && r.rect.height() < 60.0 =>
                        {
                            Some(r.rect)
                        }
                        _ => None,
                    })
                    .expect("selector");
                assert!(
                    (bounds.left() - selector.left()).abs() < 1.0
                        && (bounds.right() - selector.right()).abs() < 1.0,
                    "{bounds:?} vs {selector:?}"
                );
            }
        }
    }
}
