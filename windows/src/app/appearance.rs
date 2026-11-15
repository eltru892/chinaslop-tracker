use super::{widgets::*, *};
impl TrackerApp {
    pub(super) fn appearance(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Appearance");
        let old = self.settings.palette;
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Mint", "Purple", "Blue", "Rose", "Amber"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.settings.palette, i, *name);
            }
        });
        if old != self.settings.palette {
            self.settings.background.clear();
            self.save();
            self.load_background(ctx);
        }
        ui.horizontal(|ui| {
            if ui.button("Choose background image").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
            {
                self.settings.background = path.to_string_lossy().into();
                self.save();
                self.load_background(ctx);
            }
            if ui.button("Remove background").clicked() {
                self.settings.background.clear();
                self.save();
                self.load_background(ctx);
            }
        });
        let mut dim_percent = (self.settings.background_dim as f32 / 2.55).round() as u8;
        if ui
            .add(
                egui::Slider::new(&mut dim_percent, 0..=90)
                    .suffix("%")
                    .text("Background dimming"),
            )
            .changed()
        {
            self.settings.background_dim = (dim_percent as f32 * 2.55).round() as u8;
            self.save();
        }
        ui.add_space(16.0);
        ui.label("Find an operator");
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.art_search)
                .hint_text("Search backgrounds")
                .margin(egui::Margin::symmetric(10, 9))
                .desired_width(ui.available_width()),
        );
        ui.add_space(8.0);
        let mut chosen = None;
        let query = self.art_search.to_lowercase();
        let matches: Vec<_> = self
            .artwork
            .iter()
            .filter(|item| {
                item["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&query)
            })
            .collect();
        let column_count = ((ui.available_width() / 150.0) as usize).max(1);
        egui::ScrollArea::vertical()
            .id_salt("background-picker")
            .max_height(300.0)
            .show(ui, |ui| {
                for row in matches.chunks(column_count) {
                    ui.horizontal(|ui| {
                        for item in row {
                            let name = item["name"].as_str().unwrap_or("");
                            let file = item["image"].as_str().unwrap_or("");
                            // The gallery uses bundled thumbnails; only the selected wallpaper is decoded in full.
                            let thumbnail = assets().join(file.replace(".webp", "-thumb.webp"));
                            let path = if thumbnail.exists() {
                                thumbnail
                            } else {
                                assets().join(file)
                            };
                            ui.allocate_ui_with_layout(
                                Vec2::new(140.0, 112.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    if let Ok(url) = reqwest::Url::from_file_path(path) {
                                        let uri = url.to_string();
                                        let uv = match ctx
                                            .try_load_image(&uri, egui::load::SizeHint::default())
                                        {
                                            Ok(egui::load::ImagePoll::Ready { image }) => cover_uv(
                                                Vec2::new(
                                                    image.size[0] as f32,
                                                    image.size[1] as f32,
                                                ),
                                                Vec2::new(140.0, 80.0),
                                            ),
                                            _ => egui::Rect::from_min_max(
                                                egui::Pos2::ZERO,
                                                egui::pos2(1.0, 1.0),
                                            ),
                                        };
                                        if ui
                                            .add(
                                                egui::Image::from_uri(uri)
                                                    .uv(uv)
                                                    .maintain_aspect_ratio(false)
                                                    .fit_to_exact_size(Vec2::new(140.0, 80.0))
                                                    .corner_radius(8)
                                                    .sense(egui::Sense::click()),
                                            )
                                            .clicked()
                                        {
                                            chosen = Some(format!("asset:{file}"));
                                        }
                                    }
                                    ui.label(RichText::new(name).size(13.0).color(
                                        if self.settings.background == format!("asset:{file}") {
                                            self.accent
                                        } else {
                                            MUTED
                                        },
                                    ));
                                },
                            );
                        }
                    });
                }
                if matches.is_empty() {
                    ui.label("No operators match your search.");
                }
            });
        if let Some(path) = chosen {
            self.settings.background = path;
            self.save();
            self.load_background(ctx);
        }
    }
    pub(super) fn load_background(&mut self, ctx: &egui::Context) {
        self.background_key = self.settings.background.clone();
        self.background = None;
        self.accent = [
            Color32::from_rgb(112, 221, 186),
            Color32::from_rgb(189, 167, 255),
            Color32::from_rgb(130, 185, 255),
            Color32::from_rgb(245, 170, 200),
            Color32::from_rgb(243, 187, 104),
        ][self.settings.palette.min(4)];
        if !self.settings.background.is_empty() {
            let path = if let Some(file) = self.settings.background.strip_prefix("asset:") {
                assets().join(file)
            } else {
                PathBuf::from(&self.settings.background)
            };
            match image::open(path) {
                Ok(image) => {
                    let rgba = image.thumbnail(1920, 1920).to_rgba8();
                    let pixels: Vec<_> = rgba
                        .pixels()
                        .step_by((rgba.len() / 4 / 256).max(1))
                        .filter(|p| p[3] > 128)
                        .collect();
                    if !pixels.is_empty() {
                        let n = pixels.len() as u32;
                        self.accent = Color32::from_rgb(
                            (pixels.iter().map(|p| p[0] as u32).sum::<u32>() / n / 2 + 110) as u8,
                            (pixels.iter().map(|p| p[1] as u32).sum::<u32>() / n / 2 + 110) as u8,
                            (pixels.iter().map(|p| p[2] as u32).sum::<u32>() / n / 2 + 110) as u8,
                        );
                    }
                    self.background = Some(ctx.load_texture(
                        "wallpaper",
                        egui::ColorImage::from_rgba_unmultiplied(
                            [rgba.width() as usize, rgba.height() as usize],
                            rgba.as_raw(),
                        ),
                        egui::TextureOptions::LINEAR,
                    ));
                }
                Err(_) => self.status = "Background could not be loaded.".into(),
            }
        }
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(TEXT);
        visuals.panel_fill = Color32::from_rgb(
            self.accent.r() / 18 + 14,
            self.accent.g() / 18 + 18,
            self.accent.b() / 18 + 25,
        );
        visuals.window_fill = visuals.panel_fill;
        visuals.extreme_bg_color = Color32::from_rgb(
            self.accent.r() / 26 + 6,
            self.accent.g() / 26 + 10,
            self.accent.b() / 26 + 18,
        );
        visuals.widgets.inactive.bg_fill = visuals.panel_fill;
        visuals.widgets.inactive.weak_bg_fill = visuals.panel_fill;
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, self.accent.gamma_multiply(0.25));
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.noninteractive,
        ] {
            widget.corner_radius = egui::CornerRadius::same(9);
        }
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.45);
        visuals.widgets.active.bg_fill = self.accent.gamma_multiply(0.35);
        visuals.widgets.hovered.bg_fill = self.accent.gamma_multiply(0.25);
        ctx.set_visuals(visuals);
        ctx.style_mut(|style| {
            style.spacing.button_padding = Vec2::new(14.0, 10.0);
            style.spacing.interact_size.y = 36.0;
            style.spacing.combo_height = 280.0;
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
            style
                .text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(25.0));
        });
    }
}
