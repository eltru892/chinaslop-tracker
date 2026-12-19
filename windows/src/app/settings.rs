use super::{widgets::*, *};

impl TrackerApp {
    pub(super) fn settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Settings")
                    .size(21.0)
                    .extra_letter_spacing(-0.63)
                    .family(fonts::bold()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("Close").color(self.accent)).frame(false))
                    .clicked()
                {
                    self.page = self.previous_page;
                }
            });
        });
        let compact = ctx.content_rect().width() <= 700.0;
        let gap = if compact { 2.0 } else { 6.0 };
        let spacing = ui.spacing().item_spacing.y;
        ui.add_space(18.0 - spacing);
        let surface = ui.visuals().widgets.inactive;
        egui::Frame::new()
            .fill(surface.bg_fill)
            .stroke(surface.bg_stroke)
            .corner_radius(12)
            .inner_margin(5)
            .show(ui, |ui| {
                if !compact {
                    ui.set_width(ui.available_width().min(498.0));
                }
                let width = (ui.available_width() - 2.0 * gap) / 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (index, label) in ["Accounts", "Appearance", "Security"].iter().enumerate()
                    {
                        if tab_button(
                            ui,
                            label,
                            self.settings_tab == index,
                            self.accent,
                            width,
                            compact,
                        )
                        .clicked()
                        {
                            self.settings_tab = index;
                        }
                    }
                });
            });
        ui.add_space(24.0 - spacing);
        if !self.locked_error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.locked_error);
            ui.label("Existing data has not been overwritten. Restore access to your OS credential store and restart.");
            return;
        }
        ui.add_enabled_ui(!self.busy, |ui| match self.settings_tab {
            1 => self.appearance(ui, ctx),
            2 => self.security_settings(ui),
            _ => self.account_settings(ui, ctx),
        });
    }

    fn account_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            self.account_selector(ui, ctx, "settings-account", ui.available_width().min(320.0));
            if ui.button("Add account").clicked() {
                let account = Account::default();
                self.settings.active_id = account.id.clone();
                self.settings.accounts.push(account);
                self.save();
                self.snapshots.clear();
                self.checks.clear();
                self.clear_drafts();
                self.next_check = Instant::now();
            }
            if ui
                .add_enabled(
                    self.settings.active().is_some(),
                    egui::Button::new("Delete saved account"),
                )
                .clicked()
            {
                self.delete_confirmation = true;
            }
        });
        if self.delete_confirmation {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    Color32::LIGHT_RED,
                    "Delete this saved account? Its history will be kept.",
                );
                if ui.button("Confirm delete").clicked() {
                    let id = self.settings.active_id.clone();
                    self.settings.accounts.retain(|a| a.id != id);
                    let next = self
                        .settings
                        .accounts
                        .first()
                        .map(|a| a.id.clone())
                        .unwrap_or_default();
                    self.change_account(next, ctx);
                }
                if ui.button("Cancel").clicked() {
                    self.delete_confirmation = false;
                }
            });
        }
        ui.add_space(16.0);
        if let Some(account) = self.settings.active().cloned() {
            if ui.available_width() >= 700.0 {
                ui.columns(2, |columns| {
                    self.connection_panel(&mut columns[0], &account, true);
                    self.connection_panel(&mut columns[1], &account, false);
                });
            } else {
                self.connection_panel(ui, &account, true);
                ui.add_space(12.0);
                self.connection_panel(ui, &account, false);
            }
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Save and sync", self.accent).clicked() {
                    self.save_connections(ctx);
                }
                ui.checkbox(&mut self.show_tokens, "Show entered tokens");
            });
        } else {
            ui.label("Add an account to connect HoYoLAB and SKPORT.");
        }
        ui.add_space(24.0);
        fieldset(ui, "Automatic refresh", |ui| {
            ui.label(
                RichText::new("Refresh interval")
                    .size(12.0)
                    .family(fonts::semibold()),
            );
            let presets = [5, 10, 30, 60, 120, 240, 480];
            let mut selected =
                if self.custom_interval || !presets.contains(&self.settings.refresh_minutes) {
                    0
                } else {
                    self.settings.refresh_minutes
                };
            egui::ComboBox::from_id_salt("interval")
                .width(ui.available_width().min(350.0))
                .selected_text(if selected == 0 {
                    "Custom".into()
                } else {
                    refresh_interval(selected)
                })
                .show_ui(ui, |ui| {
                    for minutes in presets {
                        ui.selectable_value(&mut selected, minutes, refresh_interval(minutes));
                    }
                    ui.selectable_value(&mut selected, 0, "Custom");
                });
            self.custom_interval = selected == 0;
            if self.custom_interval {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.settings.refresh_minutes)
                            .range(1..=1440)
                            .suffix(" min"),
                    );
                    ui.label(refresh_interval(self.settings.refresh_minutes));
                });
            } else {
                self.settings.refresh_minutes = selected;
            }
            ui.add_space(12.0);
            ui.checkbox(
                &mut self.settings.automatic_check_in,
                "Automatically check in every day",
            );
            ui.label(
                RichText::new("For the selected account while the tracker is running.")
                    .size(13.0)
                    .color(ui.visuals().weak_text_color()),
            );
            if ui.button("Save schedule").clicked() && self.save() {
                self.next_refresh = Instant::now()
                    + StdDuration::from_secs(
                        self.settings.refresh_minutes.clamp(1, 1440) as u64 * 60,
                    );
                self.next_check = Instant::now();
                self.status = "Schedule saved".into();
            }
        });
    }

    fn connection_panel(&mut self, ui: &mut egui::Ui, account: &Account, hoyo: bool) {
        fieldset(ui, if hoyo { "HoYoLAB" } else { "SKPORT" }, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(if hoyo {
                    "Genshin Impact, Honkai: Star Rail & Zenless Zone Zero"
                } else {
                    "Arknights: Endfield"
                })
                .size(12.0)
                .color(ui.visuals().weak_text_color()),
            );
            ui.add_space(12.0);
            let connected = if hoyo {
                !account.hoyo_token.is_empty()
            } else {
                !account.skport_token.is_empty()
            };
            if hoyo {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("HoYoLAB token value")
                        .size(12.0)
                        .family(fonts::semibold()),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.credential_token)
                        .password(!self.show_tokens)
                        .margin(egui::Margin::symmetric(12, 12))
                        .desired_width(f32::INFINITY)
                        .hint_text("Paste the ltoken_v2 value only"),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("HoYoLAB account ID value")
                        .size(12.0)
                        .family(fonts::semibold()),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.credential_id)
                        .margin(egui::Margin::symmetric(12, 12))
                        .desired_width(f32::INFINITY)
                        .hint_text("Paste the ltuid_v2 value only"),
                );
            } else {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("SKPORT account token")
                        .size(12.0)
                        .family(fonts::semibold()),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.skport_token)
                        .password(!self.show_tokens)
                        .margin(egui::Margin::symmetric(12, 12))
                        .desired_width(f32::INFINITY)
                        .hint_text("Paste token or account-token JSON"),
                );
            }
            ui.label(
                RichText::new(if connected {
                    "Connected · leave fields blank to keep saved values"
                } else {
                    "Not connected"
                })
                .size(12.0)
                .color(if connected { self.accent } else { MUTED }),
            );
            ui.add_space(8.0);
            ui.push_id(if hoyo { "hoyo-guide" } else { "skport-guide" }, |ui| {
                ui.collapsing(if hoyo { "How to get your HoYoLAB cookie" } else { "How to get your SKPORT account token" }, |ui| {
                    if hoyo {
                        ui.label("1. Sign in to HoYoLAB in Chrome or Edge.");
                        ui.label("2. Open Developer Tools (F12 on Windows).");
                        ui.label("3. Open Application → Storage → Cookies → https://www.hoyolab.com.");
                        ui.label("4. Copy only the values of ltoken_v2 and ltuid_v2 into the matching fields.");
                        ui.label("5. Select Save and sync. ltuid_v2 is not your in-game UID.");
                        if ui.link("Open HoYoLAB Account Center").clicked() { open_link("https://www.hoyolab.com/accountCenter"); }
                    } else {
                        ui.label("1. Sign in to skport.com in your browser.");
                        ui.label("2. Open the account-token page in that same browser.");
                        ui.label("3. Copy data.content or the whole JSON response, then select Save and sync.");
                        ui.label("A 401 response means that browser session is not signed in.");
                        if ui.link("Open SKPORT").clicked() { open_link("https://www.skport.com/"); }
                        if ui.link("Open account-token page").clicked() { open_link("https://web-api.skport.com/cookie_store/account_token"); }
                    }
                });
            });
            if ui
                .add_enabled(
                    connected,
                    egui::Button::new(
                        RichText::new(if hoyo {
                            "Disconnect HoYoLAB"
                        } else {
                            "Disconnect SKPORT"
                        })
                        .color(Color32::from_rgb(243, 164, 173)),
                    )
                    .frame(false),
                )
                .on_hover_text(format!(
                    "Remove only this connection from {}. History is kept.",
                    account.name
                ))
                .clicked()
            {
                if let Some(a) = self
                    .settings
                    .accounts
                    .iter_mut()
                    .find(|a| a.id == account.id)
                {
                    if hoyo {
                        a.hoyo_id.clear();
                        a.hoyo_token.clear();
                    } else {
                        a.skport_token.clear();
                    }
                }
                self.save();
                self.snapshots.clear();
                self.checks.clear();
                self.clear_drafts();
            }
        });
    }

    fn security_settings(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Automatic unlocking is enabled through Windows Credential Manager.")
                .size(12.0)
                .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(16.0);
        ui.label(
            RichText::new("Saved account protection")
                .size(18.0)
                .family(fonts::bold()),
        );
        ui.add_space(7.0);
        ui.label(RichText::new("Your account credentials are encrypted locally. Windows unlocks them for your signed-in user.").size(12.0).color(ui.visuals().weak_text_color()));
        ui.add_space(18.0);
        fieldset(ui, "Credential storage", |ui| {
            ui.label(
                RichText::new("Encryption")
                    .size(12.0)
                    .family(fonts::semibold()),
            );
            ui.label("AES-256-GCM · key protected by Windows");
            ui.add_space(12.0);
            ui.label(
                RichText::new("Data folder")
                    .size(12.0)
                    .family(fonts::semibold()),
            );
            if let Some(vault) = &self.vault {
                ui.label(vault.root.display().to_string());
            } else {
                ui.label("Sample mode · no saved accounts are accessed");
            }
        });
    }
    pub(super) fn save_connections(&mut self, ctx: &egui::Context) {
        let Some(mut account) = self.settings.active().cloned() else {
            return;
        };
        let id = self.credential_id.trim();
        let token = self.credential_token.trim();
        if !id.is_empty() && !id.chars().all(|c| c.is_ascii_digit()) {
            self.status = "Paste only the numeric ltuid_v2 value.".into();
            return;
        }
        if token.contains(['\r', '\n', ';']) {
            self.status = "Paste only the ltoken_v2 value.".into();
            return;
        }
        if !id.is_empty() {
            account.hoyo_id = id.into();
        }
        if !token.is_empty() {
            account.hoyo_token = token.into();
        }
        if account.hoyo_id.is_empty() != account.hoyo_token.is_empty() {
            self.status = "HoYoLAB requires both ID and token.".into();
            return;
        }
        if !self.skport_token.trim().is_empty() {
            match chinaslop_tracker_windows::provider::parse_skport_token(&self.skport_token) {
                Ok(token) => account.skport_token = token,
                Err(error) => {
                    self.status = error;
                    return;
                }
            }
        }
        if let Some(a) = self
            .settings
            .accounts
            .iter_mut()
            .find(|a| a.id == account.id)
        {
            *a = account;
        }
        if self.save() {
            self.clear_drafts();
            self.refresh(ctx);
        }
    }
}

fn fieldset(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let fill = ui.visuals().extreme_bg_color;
    let response = egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(54, 58, 81)))
        .corner_radius(12)
        .inner_margin(20)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add_space(10.0);
            add(ui);
        });
    let galley = ui.painter().layout_no_wrap(
        title.into(),
        egui::FontId::new(15.0, fonts::bold()),
        ui.visuals().text_color(),
    );
    let pos = response.response.rect.min + Vec2::new(28.0, -galley.size().y / 2.0);
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            pos - Vec2::new(7.0, 0.0),
            galley.size() + Vec2::new(14.0, 0.0),
        ),
        0.0,
        fill,
    );
    ui.painter().galley(pos, galley, ui.visuals().text_color());
}
