use super::{widgets::*, *};

impl TrackerApp {
    pub(super) fn settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.heading("Settings");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.page = self.previous_page;
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (index, label) in ["Accounts", "Appearance", "Security"].iter().enumerate() {
                ui.selectable_value(&mut self.settings_tab, index, *label);
            }
        });
        ui.separator();
        ui.add_space(12.0);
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
            self.account_selector(ui, ctx, "settings-account");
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
        ui.separator();
        ui.label(RichText::new("Refresh and check-in").size(20.0).strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Refresh interval");
            let presets = [5, 10, 30, 60, 120, 240, 480];
            let mut selected =
                if self.custom_interval || !presets.contains(&self.settings.refresh_minutes) {
                    0
                } else {
                    self.settings.refresh_minutes
                };
            egui::ComboBox::from_id_salt("interval")
                .selected_text(if selected == 0 {
                    "Custom".into()
                } else {
                    interval_label(selected)
                })
                .show_ui(ui, |ui| {
                    for minutes in presets {
                        ui.selectable_value(&mut selected, minutes, interval_label(minutes));
                    }
                    ui.selectable_value(&mut selected, 0, "Custom");
                });
            self.custom_interval = selected == 0;
            if self.custom_interval {
                ui.add(
                    egui::DragValue::new(&mut self.settings.refresh_minutes)
                        .range(1..=1440)
                        .suffix(" min"),
                );
            } else {
                self.settings.refresh_minutes = selected;
            }
        });
        ui.checkbox(
            &mut self.settings.automatic_check_in,
            "Automatically check in every day",
        );
        ui.label(
            RichText::new("For the selected account while the tracker is running.")
                .size(13.0)
                .color(MUTED),
        );
        if ui.button("Save schedule").clicked() && self.save() {
            self.next_refresh = Instant::now()
                + StdDuration::from_secs(self.settings.refresh_minutes.clamp(1, 1440) as u64 * 60);
            self.next_check = Instant::now();
            self.status = "Schedule saved".into();
        }
    }

    fn connection_panel(&mut self, ui: &mut egui::Ui, account: &Account, hoyo: bool) {
        panel(self.accent, false).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(280.0);
            ui.label(RichText::new(if hoyo { "HoYoLAB" } else { "SKPORT" }).size(22.0).strong());
            ui.label(RichText::new(if hoyo { "Genshin Impact, Honkai: Star Rail & Zenless Zone Zero" } else { "Arknights: Endfield" }).size(13.0).color(MUTED));
            ui.add_space(12.0);
            let connected = if hoyo { !account.hoyo_token.is_empty() } else { !account.skport_token.is_empty() };
            if hoyo {
                ui.label("HoYoLAB token value");
                ui.add(egui::TextEdit::singleline(&mut self.credential_token).password(!self.show_tokens).margin(egui::Margin::symmetric(10, 9))
                            .desired_width(f32::INFINITY).hint_text("Paste the ltoken_v2 value only"));
                ui.label("HoYoLAB account ID value");
                ui.add(egui::TextEdit::singleline(&mut self.credential_id).margin(egui::Margin::symmetric(10, 9))
                            .desired_width(f32::INFINITY).hint_text("Paste the ltuid_v2 value only"));
            } else {
                ui.label("SKPORT account token");
                ui.add(egui::TextEdit::singleline(&mut self.skport_token).password(!self.show_tokens).margin(egui::Margin::symmetric(10, 9))
                            .desired_width(f32::INFINITY).hint_text("Paste token or account-token JSON"));
            }
            ui.label(RichText::new(if connected { "Connected · leave fields blank to keep saved values" } else { "Not connected" }).size(12.0).color(if connected { self.accent } else { MUTED }));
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
            if ui.add_enabled(connected, egui::Button::new(if hoyo { "Disconnect HoYoLAB" } else { "Disconnect SKPORT" })).on_hover_text(format!("Remove only this connection from {}. History is kept.", account.name)).clicked() {
                if let Some(a) = self.settings.accounts.iter_mut().find(|a| a.id == account.id) {
                    if hoyo { a.hoyo_id.clear(); a.hoyo_token.clear(); } else { a.skport_token.clear(); }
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
            RichText::new("Saved account protection")
                .size(22.0)
                .strong(),
        );
        ui.label("Connections are encrypted locally and unlock automatically through your operating system's credential store.");
        ui.label(RichText::new("The native app uses its own storage. Browser tracker accounts and history are not imported automatically.").color(MUTED));
        if let Some(vault) = &self.vault {
            ui.add_space(12.0);
            ui.label("Data folder");
            ui.label(vault.root.display().to_string());
        }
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

fn interval_label(minutes: u32) -> String {
    if minutes < 60 {
        format!("{minutes} minutes")
    } else if minutes == 60 {
        "1 hour".into()
    } else {
        format!("{} hours", minutes / 60)
    }
}
