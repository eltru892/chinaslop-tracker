//! Native application chrome with the same navigation and action placement as the web UI.
use super::{widgets::*, *};

impl TrackerApp {
    pub(super) fn render_shell(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(
                self.accent.r() / 24 + 7,
                self.accent.g() / 24 + 9,
                self.accent.b() / 24 + 14,
            )))
            .show(ctx, |ui| {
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
                        Color32::from_black_alpha(self.settings.background_dim),
                    );
                }
                egui::ScrollArea::vertical()
                    .id_salt("main-page")
                    .show(ui, |ui| {
                        let margin = ((ui.available_width() - 1376.0) / 2.0).clamp(24.0, 96.0);
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(margin as i8, 24))
                            .show(ui, |ui| {
                                // Keep the content width bounded even on an ultrawide monitor.
                                ui.set_width(ui.available_width().min(1376.0));
                                self.header(ui, ctx);
                                ui.add_space(16.0);
                                self.navigation(ui, ctx);
                                ui.add_space(26.0);
                                if !self.locked_error.is_empty() {
                                    ui.colored_label(Color32::LIGHT_RED, &self.locked_error);
                                }
                                if self.page == Page::Settings {
                                    panel(self.accent, self.background.is_some())
                                        .show(ui, |ui| self.settings_page(ui, ctx));
                                } else {
                                    match self.page {
                                        Page::Daily => {
                                            self.account_selector(ui, ctx, "home-account");
                                            ui.add_space(20.0);
                                            self.dashboard(ui, false);
                                            ui.add_space(32.0);
                                            self.dashboard(ui, true);
                                        }
                                        Page::Weekly => self.dashboard(ui, true),
                                        Page::History => self.history_page(ui),
                                        Page::Events => self.events_page(ui, ctx),
                                        Page::Settings => unreachable!(),
                                    }
                                }
                                ui.add_space(32.0);
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Image::from_bytes(
                                            "bytes://logo",
                                            include_bytes!("../../assets/logo.png"),
                                        )
                                        .fit_to_exact_size(Vec2::splat(28.0)),
                                    );
                                    ui.label(
                                        RichText::new("Chinaslop Tracker").size(13.0).color(MUTED),
                                    );
                                });
                            });
                    });
            });
    }

    fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.available_width() >= 850.0 {
            ui.horizontal(|ui| {
                self.brand(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(390.0, 108.0),
                        egui::Layout::top_down(egui::Align::Max),
                        |ui| self.header_actions(ui, ctx),
                    );
                });
            });
        } else {
            self.brand(ui);
            self.header_actions(ui, ctx);
        }
    }

    fn brand(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(
                egui::Image::from_bytes("bytes://logo", include_bytes!("../../assets/logo.png"))
                    .fit_to_exact_size(Vec2::new(110.0, 90.0)),
            );
            ui.label(RichText::new("Chinaslop Tracker").size(30.0).strong());
            if self.demo {
                ui.label(RichText::new("SAMPLE").size(11.0).color(self.accent));
            }
        });
    }

    fn header_actions(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 38.0),
            egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
            |ui| {
                ui.add_enabled_ui(!self.busy && self.locked_error.is_empty(), |ui| {
                    if primary_button(
                        ui,
                        if self.busy {
                            "Refreshing…"
                        } else {
                            "Refresh"
                        },
                        self.accent,
                    )
                    .clicked()
                    {
                        self.refresh(ctx);
                    }
                    if ui
                        .add_enabled(
                            !self.demo && self.settings.active().is_some(),
                            egui::Button::new("Check in"),
                        )
                        .clicked()
                    {
                        self.check_in(ctx);
                    }
                });
                if ui.button("⚙ Settings").clicked() {
                    if self.page == Page::Settings {
                        self.page = self.previous_page;
                    } else {
                        self.previous_page = self.page;
                        self.page = Page::Settings;
                    }
                }
            },
        );
        ui.label(RichText::new(&self.status).size(13.0).color(self.accent));
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 16.0),
            egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
            |ui| {
                if let Some(s) = self
                    .snapshots
                    .iter()
                    .filter(|s| s.error.is_empty())
                    .max_by_key(|s| s.observed_at)
                {
                    ui.label(
                        RichText::new(format!(
                            "Synced {}",
                            s.observed_at.with_timezone(&chrono::Local).format("%H:%M")
                        ))
                        .size(12.0)
                        .color(MUTED),
                    );
                }
                if self.settings.active().is_some() || self.demo {
                    ui.label(
                        RichText::new(format!(
                            "Next refresh in {}m",
                            self.next_refresh
                                .saturating_duration_since(Instant::now())
                                .as_secs()
                                .div_ceil(60)
                        ))
                        .size(12.0)
                        .color(MUTED),
                    );
                }
            },
        );
    }

    fn navigation(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let before = self.page;
        ui.horizontal_wrapped(|ui| {
            for (page, name) in [
                (Page::Daily, "Daily"),
                (Page::Weekly, "Weekly"),
                (Page::Events, "Events"),
                (Page::History, "History"),
            ] {
                let selected = self.page == page;
                let button = egui::Button::new(
                    RichText::new(name)
                        .color(if selected { self.accent } else { MUTED })
                        .strong(),
                )
                .fill(if selected {
                    self.accent.gamma_multiply(0.12)
                } else {
                    Color32::TRANSPARENT
                })
                .min_size(Vec2::new(105.0, 40.0));
                if ui.add(button).clicked() {
                    self.page = page;
                }
            }
        });
        ui.separator();
        if before != self.page {
            if self.page == Page::History {
                self.reload_history();
            }
            if self.page == Page::Events && self.events.is_empty() && !self.event_loading {
                self.load_events(ctx);
            }
        }
    }

    pub(super) fn account_selector(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, id: &str) {
        ui.add_enabled_ui(!self.busy && self.locked_error.is_empty(), |ui| {
            let mut selected = self.settings.active_id.clone();
            egui::ComboBox::from_id_salt(id)
                .width(230.0)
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
