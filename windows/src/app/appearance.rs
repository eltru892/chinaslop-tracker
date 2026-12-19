use super::{widgets::*, *};
use chinaslop_tracker_windows::storage::write_settings_file;
use image::GenericImageView;
use serde::{Deserialize, Serialize};

const DEMO_APPEARANCE_FILE: &str = "appearance.json";
const PALETTE_SAMPLE_SIZE: u32 = 64;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(super) struct Draft {
    pub palette: usize,
    pub background: String,
    pub dim: u8,
    pub color: [u8; 3],
}
#[derive(Deserialize)]
pub(super) struct Artwork {
    name: String,
    image: String,
    #[serde(skip)]
    thumbnail: std::cell::OnceCell<Option<String>>,
}

impl Artwork {
    fn thumbnail_uri(&self) -> Option<&str> {
        self.thumbnail
            .get_or_init(|| {
                let root = assets();
                let thumb = root.join(self.image.replace(".webp", "-thumb.webp"));
                let path = if thumb.is_file() {
                    thumb
                } else {
                    root.join(&self.image)
                };
                reqwest::Url::from_file_path(path).ok().map(String::from)
            })
            .as_deref()
    }
}

impl Draft {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            palette: settings.palette,
            background: settings.background.clone(),
            dim: settings.background_dim,
            color: settings.appearance_color,
        }
    }

    fn apply_to(&self, settings: &mut Settings) {
        settings.palette = self.palette;
        settings.background.clone_from(&self.background);
        settings.background_dim = self.dim;
        settings.appearance_color = self.color;
    }
}
impl TrackerApp {
    pub(super) fn load_demo_appearance(&mut self, ctx: &egui::Context, directory: PathBuf) {
        let saved = std::fs::read(directory.join(DEMO_APPEARANCE_FILE));
        self.demo_appearance_dir = Some(directory);
        match saved {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(draft) => {
                    self.appearance_draft = draft;
                    self.apply_appearance(ctx);
                }
                Err(_) => self.status = "Saved demo appearance is unreadable.".into(),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => self.status = "Could not read saved demo appearance.".into(),
        }
    }

    pub(super) fn flush_appearance(&mut self, ctx: &egui::Context) {
        // Commit once after a slider or color drag, even if Settings has closed.
        if self.appearance_pending
            && ctx.input(|i| !i.pointer.any_down() || i.viewport().close_requested())
        {
            self.save_appearance();
            ctx.request_repaint();
        }
    }

    fn save_appearance(&mut self) {
        self.appearance_pending = false;
        let result = if !self.appearance_draft.background.is_empty()
            && self.background.is_none()
            && !self.demo
        {
            Err("Could not load this image. Choose another file or remove it.".into())
        } else if self.demo {
            self.write_demo_appearance()
        } else {
            self.persist_appearance()
        };
        self.status = match &result {
            Ok(()) => "Appearance saved".into(),
            Err(error) => error.clone(),
        };
        self.appearance_feedback = Some(result);
    }

    fn persist_appearance(&mut self) -> Result<()> {
        if !self.locked_error.is_empty() {
            return Err(self.locked_error.clone());
        }
        let vault = self.vault.as_ref().ok_or("Local storage is unavailable.")?;
        let mut next = self.settings.clone();
        self.appearance_draft.apply_to(&mut next);
        vault.save(&next)?;
        // Verify using the same encrypted file and decoder as the next launch.
        self.settings = next;
        if Draft::from_settings(&vault.load()?) != self.appearance_draft {
            return Err("Could not verify the saved appearance. Please retry.".into());
        }
        Ok(())
    }

    fn write_demo_appearance(&self) -> Result<()> {
        let directory = self
            .demo_appearance_dir
            .as_ref()
            .ok_or("Demo appearance storage is unavailable.")?;
        std::fs::create_dir_all(directory)
            .map_err(|_| "Could not create demo appearance storage.")?;
        let bytes = serde_json::to_vec(&self.appearance_draft)
            .map_err(|_| "Could not serialize demo appearance.")?;
        write_settings_file(directory, DEMO_APPEARANCE_FILE, &bytes)
    }

    pub(super) fn appearance(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Appearance").size(18.0).family(fonts::bold()));
        ui.add_space(7.0);
        ui.label(
            RichText::new("Selecting an image automatically matches the palette to its colors. You can also choose a palette below. Changes save automatically on this computer.")
                .size(12.0)
                .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(10.0);
        let before = self.appearance_draft.clone();
        let width = if ui.available_width() >= 700.0 {
            (ui.available_width() - 18.0) / 2.0
        } else {
            ui.available_width()
        };
        ui.label(
            RichText::new("Color palette")
                .size(12.0)
                .family(fonts::bold()),
        );
        let names = [
            "Midnight",
            "Default",
            "Blue",
            "Forest",
            "Plum",
            "Custom",
            "From background image",
        ];
        egui::ComboBox::from_id_salt("appearance-palette")
            .width(width)
            .selected_text(names[self.appearance_draft.palette.min(6)])
            .show_ui(ui, |ui| {
                for i in [1, 0, 2, 3, 4, 5, 6] {
                    ui.add_enabled_ui(
                        i != 6 || !self.appearance_draft.background.is_empty(),
                        |ui| {
                            ui.selectable_value(&mut self.appearance_draft.palette, i, names[i]);
                        },
                    );
                }
            });
        if self.appearance_draft.palette == 5 {
            ui.horizontal(|ui| {
                ui.label("Custom color");
                ui.color_edit_button_srgb(&mut self.appearance_draft.color);
            });
        }
        ui.add_space(10.0);
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_white_alpha(25)))
            .corner_radius(12)
            .inner_margin(if ui.available_width() < 480.0 { 10 } else { 14 })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                egui::CollapsingHeader::new(
                    RichText::new(format!(
                        "Endfield backgrounds   {} images",
                        self.artwork.len()
                    ))
                    .size(16.0)
                    .family(fonts::semibold()),
                )
                .id_salt("endfield-gallery")
                .default_open(false)
                .open(
                    self.capture
                        .as_ref()
                        .filter(|capture| capture.gallery_open())
                        .map(|_| true),
                )
                .show_unindented(ui, |ui| self.background_gallery(ui, ctx));
            });
        ui.add_space(18.0);
        if ui.available_width() >= 700.0 {
            ui.columns(2, |columns| {
                self.background_field(&mut columns[0], ctx);
                self.overlay_field(&mut columns[1]);
            });
        } else {
            self.background_field(ui, ctx);
            ui.add_space(16.0);
            self.overlay_field(ui);
        }
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            if primary_button(ui, "Save appearance", self.accent).clicked() {
                self.save_appearance();
            }
            if ui
                .add_enabled(
                    !self.appearance_draft.background.is_empty(),
                    egui::Button::new("Remove image"),
                )
                .clicked()
            {
                self.appearance_draft.background.clear();
                if self.appearance_draft.palette == 6 {
                    self.appearance_draft.palette = 1;
                }
            }
            if ui
                .add(egui::Button::new("Reset appearance").frame(false))
                .clicked()
            {
                self.appearance_draft = Draft::from_settings(&Settings::default());
            }
        });
        if before != self.appearance_draft {
            self.appearance_feedback = None;
            self.appearance_pending = self.capture.is_none();
        }
        match &self.appearance_feedback {
            Some(Ok(())) => {
                ui.label("Appearance saved");
            }
            Some(Err(error)) => {
                ui.colored_label(Color32::LIGHT_RED, error);
            }
            None => {}
        }
        if before.palette != self.appearance_draft.palette
            || before.color != self.appearance_draft.color
            || before.background != self.appearance_draft.background
        {
            self.apply_appearance(ctx);
        }
    }
    fn background_field(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        ui.label(
            RichText::new("Background image")
                .size(12.0)
                .family(fonts::bold()),
        );
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_white_alpha(30)))
            .corner_radius(11)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    if ui.button("Choose file").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                            .pick_file()
                    {
                        self.appearance_draft.background = path.to_string_lossy().into();
                        self.appearance_draft.palette = 6;
                    }
                    let name = if self.appearance_draft.background.is_empty() {
                        "No file chosen".into()
                    } else {
                        PathBuf::from(&self.appearance_draft.background)
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(name)
                                .size(12.0)
                                .color(ui.visuals().weak_text_color()),
                        )
                        .truncate(),
                    );
                });
            });
        ui.label(
            RichText::new("JPG, PNG or WebP. Keep the image file in place.")
                .size(12.0)
                .color(ui.visuals().weak_text_color()),
        );
    }
    fn overlay_field(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Opacity").size(12.0).family(fonts::bold()));
        let mut percent = (self.appearance_draft.dim as f32 / 2.55).round() as u8;
        ui.label(
            RichText::new(format!("{percent}%"))
                .size(12.0)
                .color(ui.visuals().weak_text_color()),
        );
        overlay_slider(ui, &mut percent, self.accent);
        self.appearance_draft.dim = (percent as f32 * 2.55).round() as u8;
        ui.label(
            RichText::new("Keep text readable over your image.")
                .size(12.0)
                .color(ui.visuals().weak_text_color()),
        );
    }
    pub(super) fn background_gallery(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(18.0);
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
            .filter(|item| query.is_empty() || item.name.to_lowercase().contains(&query))
            .collect();
        let compact = ctx.content_rect().width() <= 500.0;
        let gallery_height = if compact { 400.0 } else { 480.0 };
        egui::ScrollArea::vertical()
            .id_salt("background-picker")
            .min_scrolled_height(gallery_height)
            .max_height(gallery_height)
            .auto_shrink([false, true])
            .show_fading(ui, |ui| {
                let gap = if compact { 8.0 } else { 12.0 };
                ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                let column_count = if compact {
                    2
                } else {
                    ((ui.available_width() + gap) / (170.0 + gap))
                        .floor()
                        .max(1.0) as usize
                };
                let card_width = ((ui.available_width() - gap * (column_count - 1) as f32)
                    / column_count as f32)
                    .max(1.0);
                let image_size = Vec2::new(card_width, card_width / 2.0);
                for row in matches.chunks(column_count) {
                    ui.horizontal(|ui| {
                        for item in row {
                            let name = &item.name;
                            let file = &item.image;
                            ui.allocate_ui_with_layout(
                                Vec2::new(card_width, image_size.y + 32.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    let bounds =
                                        egui::Rect::from_min_size(ui.cursor().min, image_size);
                                    if ui.is_rect_visible(bounds)
                                        && let Some(uri) = item.thumbnail_uri()
                                    {
                                        let uv = match ctx
                                            .try_load_image(uri, egui::load::SizeHint::default())
                                        {
                                            Ok(egui::load::ImagePoll::Ready { image }) => cover_uv(
                                                Vec2::new(
                                                    image.size[0] as f32,
                                                    image.size[1] as f32,
                                                ),
                                                image_size,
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
                                                    .fit_to_exact_size(image_size)
                                                    .corner_radius(8)
                                                    .sense(egui::Sense::click()),
                                            )
                                            .clicked()
                                        {
                                            chosen = Some(format!("asset:{file}"));
                                        }
                                    } else {
                                        ui.allocate_space(image_size);
                                    }
                                    ui.label(RichText::new(name).size(13.0).color(
                                        if self.appearance_draft.background.strip_prefix("asset:")
                                            == Some(file.as_str())
                                        {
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
            self.appearance_draft.background = path;
            self.appearance_draft.palette = 6;
        }
    }
    pub(super) fn apply_appearance(&mut self, ctx: &egui::Context) {
        // Palette drags can produce many updates per second. Keep the current
        // texture and sampled color until a different wallpaper is selected.
        if self.appearance_draft.background != self.background_key {
            self.reload_wallpaper(ctx);
        }
        let base = match self.appearance_draft.palette {
            0 => [7, 11, 19],
            2 => [11, 27, 50],
            3 => [11, 33, 28],
            4 => [36, 20, 44],
            5 => self.appearance_draft.color,
            6 => self.background_color.unwrap_or([23, 34, 56]),
            _ => [12, 16, 27],
        };
        let (h, s, l) = rgb_hsl(base);
        let light = self.appearance_draft.palette != 6 && l > 0.72;
        let saturation = if s < 0.08 {
            0.0
        } else {
            (s * 100.0).clamp(18.0, 48.0)
        };
        let shifted_hue = |offset: f32| ((h + offset + 360.0) % 360.0).round();
        let tone = |dark: f32, bright: f32, weight: f32, offset: f32| {
            hsl_rgb(
                shifted_hue(offset),
                (saturation * weight).round() / 100.0,
                if light { bright } else { dark },
            )
        };
        self.accent = hsl_rgb(
            shifted_hue(30.0),
            if saturation == 0.0 { 0.0 } else { 0.64 },
            if light { 0.32 } else { 0.77 },
        );
        let mut visuals = if light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        visuals.override_text_color = Some(tone(0.95, 0.12, 0.3, 0.0));
        visuals.weak_text_color = Some(tone(0.69, 0.35, 0.35, 0.0));
        visuals.panel_fill = tone(0.12, 0.99, 0.8, 0.0);
        visuals.window_fill = tone(0.07, 0.96, 1.0, -15.0);
        visuals.extreme_bg_color = tone(0.07, 1.0, 0.7, 5.0);
        visuals.widgets.inactive.bg_fill = tone(0.09, 0.94, 0.75, -5.0);
        visuals.widgets.inactive.weak_bg_fill = visuals.extreme_bg_color;
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, tone(0.28, 0.74, 0.65, 15.0));
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.noninteractive,
        ] {
            widget.corner_radius = egui::CornerRadius::same(11);
        }
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.45);
        visuals.widgets.active.bg_fill = self.accent.gamma_multiply(0.35);
        visuals.widgets.hovered.bg_fill = self.accent.gamma_multiply(0.25);
        ctx.data_mut(|data| {
            // Match the web palette's field-button color for the selected settings tab.
            data.insert_temp(
                egui::Id::new("settings-field-button"),
                tone(0.23, 0.88, 0.8, 20.0),
            );
            data.insert_temp(
                egui::Id::new("settings-panel-color"),
                tone(0.13, 0.98, 0.8, 10.0),
            )
        });
        ctx.set_visuals(visuals);
        ctx.request_repaint();
    }

    fn reload_wallpaper(&mut self, ctx: &egui::Context) {
        self.background_key = self.appearance_draft.background.clone();
        self.background = None;
        self.background_color = None;
        if !self.appearance_draft.background.is_empty() {
            let path = if let Some(file) = self.appearance_draft.background.strip_prefix("asset:") {
                assets().join(file)
            } else {
                PathBuf::from(&self.appearance_draft.background)
            };
            match image::open(path) {
                Ok(image) => {
                    self.background_color = Some(sample_background_color(&image));
                    let rgba = image.thumbnail(1920, 1920).to_rgba8();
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
    }
}

#[derive(Clone, Copy, Default)]
struct HueBucket {
    weight: f64,
    rgb: [f64; 3],
}

// Mirror extractBackgroundColor in tracker/ui/shared.js.
fn sample_background_color(image: &image::DynamicImage) -> [u8; 3] {
    if image.width() == 0 || image.height() == 0 {
        return [100; 3];
    }
    let resized;
    let source = if image.width().max(image.height()) > 2560 {
        resized = image.resize(2560, 2560, image::imageops::FilterType::Lanczos3);
        &resized
    } else {
        image
    };
    sampled_palette(&sample_canvas_pixels(source))
}

pub(super) fn sampled_palette(sample: &image::RgbaImage) -> [u8; 3] {
    let mut buckets = [HueBucket::default(); 36];
    let mut neutral_sum = 0.0;
    let mut visible_pixels = 0;
    for pixel in sample.pixels() {
        let [r, g, b, alpha] = pixel.0.map(f64::from);
        if alpha < 128.0 {
            continue;
        }
        neutral_sum += (r + g + b) / 3.0;
        visible_pixels += 1;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = max - min;
        if chroma < 24.0 || max < 35.0 || min > 225.0 {
            continue;
        }
        let hue = if max == r {
            (g - b) / chroma
        } else if max == g {
            (b - r) / chroma + 2.0
        } else {
            (r - g) / chroma + 4.0
        };
        let hue = (hue * 60.0 + 360.0) % 360.0;
        let weight = (chroma / 255.0).powi(2) * (alpha / 255.0);
        let bucket = &mut buckets[(hue / 10.0) as usize];
        bucket.weight += weight;
        for (total, channel) in bucket.rgb.iter_mut().zip([r, g, b]) {
            *total += channel * weight;
        }
    }

    let mut best = HueBucket::default();
    for index in 0..buckets.len() {
        let [left, center, right] = [
            buckets[(index + buckets.len() - 1) % buckets.len()],
            buckets[index],
            buckets[(index + 1) % buckets.len()],
        ];
        let weight = left.weight + center.weight + right.weight;
        if weight > best.weight {
            best = HueBucket {
                weight,
                rgb: std::array::from_fn(|channel| {
                    left.rgb[channel] + center.rgb[channel] + right.rgb[channel]
                }),
            };
        }
    }
    if best.weight > 0.0 {
        best.rgb
            .map(|channel| (channel / best.weight).round() as u8)
    } else if visible_pixels > 0 {
        [(neutral_sum / f64::from(visible_pixels)).round() as u8; 3]
    } else {
        [100; 3]
    }
}

fn sample_canvas_pixels(source: &image::DynamicImage) -> image::RgbaImage {
    // Match the canvas's bilinear sampling at pixel centers. Premultiply alpha so
    // fully transparent source pixels cannot tint neighboring visible pixels.
    let coordinates = |target: u32, length: u32| {
        let center =
            ((f64::from(target) + 0.5) * f64::from(length) / f64::from(PALETTE_SAMPLE_SIZE) - 0.5)
                .max(0.0);
        let lower = center.floor() as u32;
        let fraction = center.fract();
        [
            (lower, 1.0 - fraction),
            ((lower + 1).min(length - 1), fraction),
        ]
    };
    image::RgbaImage::from_fn(PALETTE_SAMPLE_SIZE, PALETTE_SAMPLE_SIZE, |x, y| {
        let mut rgb = [0.0; 3];
        let mut alpha = 0.0;
        for (sy, wy) in coordinates(y, source.height()) {
            for (sx, wx) in coordinates(x, source.width()) {
                let [r, g, b, a] = source.get_pixel(sx, sy).0.map(f64::from);
                let weight = wx * wy * a;
                for (total, channel) in rgb.iter_mut().zip([r, g, b]) {
                    *total += channel * weight;
                }
                alpha += weight;
            }
        }
        if alpha == 0.0 {
            return image::Rgba([0; 4]);
        }
        let [r, g, b] = rgb.map(|channel| (channel / alpha).round() as u8);
        image::Rgba([r, g, b, alpha.round() as u8])
    })
}

fn rgb_hsl(rgb: [u8; 3]) -> (f32, f32, f32) {
    let [r, g, b] = rgb.map(|v| v as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let l = (max + min) / 2.0;
    if d == 0.0 {
        return (220.0, 0.0, l);
    }
    let h = if max == r {
        (g - b) / d
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (
        (h * 60.0 + 360.0) % 360.0,
        d / (1.0 - (2.0 * l - 1.0).abs()),
        l,
    )
}
fn hsl_rgb(h: f32, s: f32, l: f32) -> Color32 {
    let a = s * l.min(1.0 - l);
    let channel = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        ((l - a * (-1.0_f32).max((k - 3.0).min(9.0 - k).min(1.0))) * 255.0).round() as u8
    };
    Color32::from_rgb(channel(0.0), channel(8.0), channel(4.0))
}

/// Keep egui's accessible slider interaction, with the web range control's visible rail and thumb.
fn overlay_slider(ui: &mut egui::Ui, percent: &mut u8, accent: Color32) -> egui::Response {
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = 22.0;
            let visuals = ui.visuals_mut();
            for widget in [
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
            ] {
                widget.bg_fill = Color32::TRANSPARENT;
                widget.fg_stroke = egui::Stroke::NONE;
            }
            ui.add(
                egui::Slider::new(percent, 0..=90)
                    .step_by(5.0)
                    .show_value(false)
                    .trailing_fill(false)
                    .handle_shape(egui::style::HandleShape::Circle),
            )
        })
        .inner;
    let rect = response.rect;
    let radius = rect.height() * 0.4;
    let range = rect.x_range().shrink(radius);
    let center = egui::pos2(egui::lerp(range, *percent as f32 / 90.0), rect.center().y);
    let rail = egui::Rect::from_min_max(
        egui::pos2(range.min, center.y - 3.0),
        egui::pos2(range.max, center.y + 3.0),
    );
    ui.painter().rect(
        rail,
        3.0,
        Color32::from_rgb(65, 70, 78),
        egui::Stroke::new(1.0_f32, Color32::from_gray(125)),
        egui::StrokeKind::Inside,
    );
    ui.painter().rect_filled(
        egui::Rect::from_min_max(rail.min, egui::pos2(center.x, rail.bottom())),
        3.0,
        accent,
    );
    ui.painter().circle_filled(center, 8.0, accent);
    if response.has_focus() {
        ui.painter()
            .circle_stroke(center, 11.0, egui::Stroke::new(1.0_f32, accent));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_only_resolves_visible_thumbnails_and_reuses_paths() {
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_context(&ctx, true);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(480.0, 700.0),
            )),
            ..Default::default()
        };
        for _ in 0..3 {
            let _ = ctx.run(input.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.background_gallery(ui, ctx));
            });
        }
        let resolved = app
            .artwork
            .iter()
            .filter(|a| a.thumbnail.get().is_some())
            .count();
        assert!(resolved > 0 && resolved < app.artwork.len());
        let first = &app.artwork[0];
        let uri = first.thumbnail_uri().unwrap();
        assert!(uri.ends_with("-thumb.webp"));
        assert!(std::ptr::eq(uri, first.thumbnail_uri().unwrap()));
        app.art_search = app.artwork.last().unwrap().name.clone();
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.background_gallery(ui, ctx));
        });
        assert!(app.artwork.last().unwrap().thumbnail.get().is_some());
    }

    #[test]
    fn custom_color_drag_reuses_wallpaper_and_restores_image_palette() {
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_context(&ctx, true);
        app.appearance_draft.background = "asset:endfield-backgrounds/1.webp".into();
        app.appearance_draft.palette = 6;
        app.apply_appearance(&ctx);
        let texture = app.background.as_ref().unwrap().id();
        let sampled = app.background_color.unwrap();
        let image_accent = app.accent;
        app.appearance_draft.palette = 5;
        let start = Instant::now();
        for step in 0..240 {
            app.appearance_draft.color = [step, 90, 140];
            app.apply_appearance(&ctx);
            assert_eq!(app.background.as_ref().unwrap().id(), texture);
            assert_eq!(app.background_color, Some(sampled));
        }
        eprintln!(
            "240 palette updates with one texture: {:?}",
            start.elapsed()
        );
        let custom = app.accent;
        app.appearance_draft.color = [25, 220, 140];
        app.apply_appearance(&ctx);
        assert_ne!(app.accent, custom);
        app.appearance_draft.palette = 6;
        app.apply_appearance(&ctx);
        assert_eq!(app.accent, image_accent);
        assert_eq!(app.background.as_ref().unwrap().id(), texture);
        app.appearance_draft.background.clear();
        app.appearance_draft.palette = 1;
        app.apply_appearance(&ctx);
        assert!(app.background.is_none());
        assert!(app.background_color.is_none());
    }

    #[test]
    fn background_sampling_matches_web_reference_colors() {
        // Expected colors come from the web sampler using these same 64 × 64 pixels.
        let fixtures = [
            (
                &[
                    (3800, [245, 245, 245, 255]),
                    (110, [230, 20, 44, 255]),
                    (100, [230, 45, 20, 255]),
                    (70, [16, 50, 240, 255]),
                    (16, [0, 255, 0, 127]),
                ][..],
                [230, 32, 33],
            ),
            (
                &[
                    (1344, [20, 20, 20, 255]),
                    (1344, [100, 104, 108, 128]),
                    (1344, [238, 238, 238, 255]),
                    (64, [0, 255, 0, 127]),
                ][..],
                [121; 3],
            ),
            (&[(4096, [255, 0, 0, 0])][..], [100; 3]),
        ];
        for (groups, expected) in fixtures {
            let bytes = groups
                .iter()
                .flat_map(|&(count, pixel)| std::iter::repeat_n(pixel, count).flatten())
                .collect();
            let image = image::RgbaImage::from_raw(64, 64, bytes).unwrap().into();
            assert_eq!(sample_background_color(&image), expected);
        }
    }

    #[test]
    fn background_sampling_preserves_the_web_hue_when_downsizing_artwork() {
        let image = image::open(assets().join("endfield-backgrounds/1278.webp")).unwrap();
        let expected = [0x58, 0x99, 0x95]; // Firefox canvas reference from the web tracker.
        for (actual, expected) in sample_background_color(&image).into_iter().zip(expected) {
            assert!(actual.abs_diff(expected) <= 1);
        }
    }

    #[test]
    fn clicking_reset_persists_without_a_second_save_click() {
        let dir = tempfile::tempdir().unwrap();
        let open = || {
            Ok(Vault::with_key_provider(
                dir.path().into(),
                |_| Ok([42; 32]),
            ))
        };
        open()
            .unwrap()
            .save(&Settings {
                palette: 3,
                background_dim: 230,
                ..Default::default()
            })
            .unwrap();
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_storage(&ctx, false, open);
        let mut target = None;
        for frame in 0..5 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1200.0, 900.0),
                )),
                ..Default::default()
            };
            if frame >= 2 {
                let pos = target.expect("Reset button");
                input.events.push(egui::Event::PointerMoved(pos));
                if frame >= 3 {
                    input.events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: frame == 3,
                        modifiers: Default::default(),
                    });
                }
            }
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.appearance(ui, ctx));
                app.flush_appearance(ctx);
            });
            for shape in out.shapes {
                if let egui::Shape::Text(t) = shape.shape
                    && t.galley.text() == "Reset appearance"
                {
                    target = Some(t.visual_bounding_rect().center());
                }
            }
        }
        assert_eq!(app.appearance_feedback, Some(Ok(())));
        drop(app);
        let reopened = TrackerApp::with_storage(&egui::Context::default(), false, open);
        assert_eq!(
            reopened.appearance_draft,
            Draft::from_settings(&Settings::default())
        );
    }

    #[test]
    fn encrypted_appearance_survives_refresh_save_and_restart() {
        let storage = tempfile::tempdir().unwrap();
        let open = || {
            Ok(Vault::with_key_provider(storage.path().into(), |_| {
                Ok([37; 32])
            }))
        };
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_storage(&ctx, false, open);
        assert!(app.locked_error.is_empty());
        app.appearance_draft = Draft {
            palette: 6,
            background: "asset:endfield-backgrounds/1.webp".into(),
            dim: 89,
            color: [65, 43, 21],
        };
        app.apply_appearance(&ctx);
        app.appearance_pending = true;
        app.flush_appearance(&ctx);
        assert_eq!(app.appearance_feedback, Some(Ok(())));
        let expected = app.appearance_draft.clone();
        let accent = app.accent;
        assert!(app.save());
        drop(app);
        let ctx = egui::Context::default();
        let mut reopened = TrackerApp::with_storage(&ctx, false, open);
        assert_eq!(reopened.appearance_draft, expected);
        assert_eq!(reopened.accent, accent);
        assert!(reopened.background.is_some());
        reopened.appearance_draft.background.clear();
        reopened.appearance_draft.palette = 5;
        reopened.save_appearance();
        assert_eq!(reopened.appearance_feedback, Some(Ok(())));
        let custom = reopened.appearance_draft.clone();
        drop(reopened);
        let app = TrackerApp::with_storage(&egui::Context::default(), false, open);
        assert_eq!(app.appearance_draft, custom);
        assert!(app.background.is_none());
    }

    #[test]
    fn saved_demo_appearance_restores_after_reopening() {
        let storage = tempfile::tempdir().unwrap();
        let directory = storage.path().join("demo");
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_context(&ctx, true);
        app.load_demo_appearance(&ctx, directory.clone());
        assert!(!directory.exists());

        app.appearance_draft = Draft {
            palette: 5,
            background: "asset:endfield-backgrounds/1.webp".into(),
            dim: 128,
            color: [65, 43, 21],
        };
        app.save_appearance();
        assert_eq!(app.status, "Appearance saved");
        app.appearance_draft.dim = 153;
        app.save_appearance();
        assert_eq!(app.status, "Appearance saved");
        let saved = app.appearance_draft.clone();
        app.appearance_draft.background.clear();
        drop(app);

        let ctx = egui::Context::default();
        let mut reopened = TrackerApp::with_context(&ctx, true);
        reopened.load_demo_appearance(&ctx, directory.clone());
        assert_eq!(reopened.appearance_draft, saved);
        assert_eq!(reopened.background_key, saved.background);
        assert!(reopened.background.is_some());
        assert_eq!(directory.read_dir().unwrap().count(), 1);
    }

    #[test]
    fn overlay_slider_changes_with_pointer_and_leaves_saved_preferences_alone() {
        let ctx = egui::Context::default();
        let settings = Settings::default();
        let mut draft = Draft::from_settings(&settings);
        let mut percent = (draft.dim as f32 / 2.55).round() as u8;
        let mut rect = egui::Rect::NOTHING;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(500.0, 200.0),
            )),
            ..Default::default()
        };
        for _ in 0..2 {
            let _ = ctx.run(input.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    rect = overlay_slider(ui, &mut percent, Color32::LIGHT_BLUE).rect;
                });
            });
        }
        let position = egui::pos2(rect.right() - 24.0, rect.center().y);
        let mut clicked = input;
        clicked.events = vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ];
        let _ = ctx.run(clicked, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                overlay_slider(ui, &mut percent, Color32::LIGHT_BLUE);
            });
        });
        assert!(
            percent >= 85,
            "Slider must respond to pointer input: {percent}"
        );
        draft.dim = (percent as f32 * 2.55).round() as u8;
        assert_ne!(draft.dim, settings.background_dim);
        assert_eq!(settings.background_dim, 153);
    }
}
