use super::{widgets::*, *};
impl TrackerApp {
    pub(super) fn events_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().item_spacing.y = 9.0;
        section_heading(ui, "Event timeline");
        ui.add_space(2.0);
        panel(ui, self.accent, self.background.is_some())
            .inner_margin(22)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let old = (self.event_game.clone(), self.event_region.clone());
                let old_category = self.event_category.clone();
                ui.add_enabled_ui(!self.busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width().min(240.0), 70.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.label(
                                    RichText::new("Game")
                                        .size(12.0)
                                        .color(ui.visuals().weak_text_color()),
                                );
                                egui::ComboBox::from_id_salt("event-game")
                                    .width(240.0_f32.min(ui.available_width()))
                                    .selected_text(game_name(&self.event_game))
                                    .show_ui(ui, |ui| {
                                        for game in GAMES {
                                            ui.selectable_value(
                                                &mut self.event_game,
                                                game.into(),
                                                game_name(game),
                                            );
                                        }
                                    });
                            },
                        );
                        if old.0 != self.event_game {
                            self.event_region = self
                                .settings
                                .event_servers
                                .get(&self.event_game)
                                .cloned()
                                .unwrap_or_default();
                            self.event_window_offset = 0;
                        }
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width().min(240.0), 70.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.label(
                                    RichText::new("Server")
                                        .size(12.0)
                                        .color(ui.visuals().weak_text_color()),
                                );
                                egui::ComboBox::from_id_salt("event-server")
                                    .width(240.0_f32.min(ui.available_width()))
                                    .selected_text(if self.event_region.is_empty() {
                                        "My account server"
                                    } else {
                                        server_name(&self.event_region)
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut self.event_region,
                                            String::new(),
                                            "My account server",
                                        );
                                        for region in servers(&self.event_game) {
                                            ui.selectable_value(
                                                &mut self.event_region,
                                                region.to_string(),
                                                server_name(region),
                                            );
                                        }
                                    });
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width().min(240.0), 70.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.label(
                                    RichText::new("Show")
                                        .size(12.0)
                                        .color(ui.visuals().weak_text_color()),
                                );
                                egui::ComboBox::from_id_salt("event-category")
                                    .width(240.0_f32.min(ui.available_width()))
                                    .selected_text(&self.event_category)
                                    .show_ui(ui, |ui| {
                                        for cat in ["All", "Event", "Banner", "Challenge"] {
                                            ui.selectable_value(
                                                &mut self.event_category,
                                                cat.into(),
                                                cat,
                                            );
                                        }
                                    });
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new((ui.available_size_before_wrap().x - 1.0).max(224.0), 41.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button("Later").clicked() {
                                    self.event_window_offset += 7;
                                }
                                if ui.button("Today").clicked() {
                                    self.event_window_offset = 0;
                                }
                                if ui.button("Earlier").clicked() {
                                    self.event_window_offset -= 7;
                                }
                            },
                        );
                    });
                });
                let calendar_changed = old.0 != self.event_game || old.1 != self.event_region;
                if calendar_changed {
                    self.events.clear();
                    self.event_detail = None;
                    self.event_resolved_region.clear();
                    self.event_window_offset = 0;
                    self.load_events(ctx);
                }
                if calendar_changed || old_category != self.event_category {
                    self.settings.event_game = self.event_game.clone();
                    self.settings.event_category = self.event_category.clone();
                    self.settings
                        .event_servers
                        .insert(self.event_game.clone(), self.event_region.clone());
                    self.save();
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add(game_image(ui, &self.event_game, 40.0));
                    ui.label(
                        RichText::new(game_name(&self.event_game))
                            .size(18.0)
                            .family(fonts::bold()),
                    );
                });
                ui.add_space(12.0);
                self.event_details(ctx);
                let now = Utc::now();
                let offset = chrono::FixedOffset::east_opt(
                    server_offset(&self.event_game, &self.event_resolved_region).unwrap_or(8)
                        * 3600,
                )
                .unwrap();
                let start = (now.with_timezone(&offset).date_naive() - Duration::days(7)
                    + Duration::days(self.event_window_offset))
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_local_timezone(offset)
                .unwrap()
                .with_timezone(&Utc);
                let mut entries: Vec<_> = self
                    .events
                    .iter()
                    .filter(|e| {
                        e.end > start
                            && e.start < start + Duration::days(42)
                            && (self.event_category == "All" || e.category == self.event_category)
                    })
                    .collect();
                entries.sort_by_key(|e| {
                    if e.start > now {
                        (1, e.start.timestamp())
                    } else if e.end <= now {
                        (2, -e.end.timestamp())
                    } else {
                        (0, e.end.timestamp())
                    }
                });
                ui.label(
                    RichText::new(format!(
                        "{} – {}",
                        start.with_timezone(&offset).format("%b %-d"),
                        (start + Duration::days(41))
                            .with_timezone(&offset)
                            .format("%b %-d, %Y")
                    ))
                    .size(14.0)
                    .family(fonts::bold()),
                );
                ui.add_space(8.0);
                if entries.is_empty() {
                    ui.label("No confirmed events in this date range and category.");
                }
                let day_width = 56.0;
                let total_width = day_width * 42.0;
                let view_key = ui.make_persistent_id("timeline-view");
                let view = (
                    self.event_game.clone(),
                    self.event_window_offset,
                    ui.available_width().round() as i32,
                );
                let mut scroll = egui::ScrollArea::both();
                if ctx
                    .data(|d| d.get_temp::<(String, i64, i32)>(view_key))
                    .as_ref()
                    != Some(&view)
                {
                    let now_x = (now - start).num_seconds() as f32 / 86400. * day_width;
                    scroll = scroll.horizontal_scroll_offset(
                        (now_x + self.event_window_offset as f32 * day_width
                            - ui.available_width() * 0.3)
                            .max(0.),
                    );
                    ctx.data_mut(|d| d.insert_temp(view_key, view));
                }
                scroll
                    .min_scrolled_height(
                        (88.0 + entries.len() as f32 * 84.0)
                            .min(ctx.content_rect().height() * 0.75),
                    )
                    .max_height(ctx.content_rect().height() * 0.75)
                    .id_salt("timeline")
                    .show_fading(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(total_width + 192., 88.0 + entries.len() as f32 * 84.0),
                            egui::Sense::hover(),
                        );
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(rect, 8.0, Color32::from_rgb(37, 42, 71));
                        for day in 0..42 {
                            let x = rect.left() + day as f32 * day_width;
                            painter.line_segment(
                                [
                                    egui::pos2(x, rect.top() + 68.0),
                                    egui::pos2(x, rect.bottom()),
                                ],
                                egui::Stroke::new(1.0_f32, Color32::from_white_alpha(14)),
                            );
                        }
                        let axis_top = rect.top().max(ui.clip_rect().top());
                        let body = egui::Rect::from_min_max(
                            egui::pos2(ui.clip_rect().left(), axis_top + 87.0),
                            ui.clip_rect().right_bottom(),
                        );
                        for (i, event) in entries.iter().enumerate() {
                            let y = rect.top() + 88.0 + i as f32 * 84.0;
                            if y > body.bottom() {
                                break;
                            }
                            if y + 51.0 < body.top() {
                                continue;
                            }
                            let left = ((event.start - start).num_seconds() as f32 / 86400.0
                                * day_width)
                                .max(0.0);
                            let right = ((event.end - start).num_seconds() as f32 / 86400.0
                                * day_width)
                                .min(total_width);
                            if right <= left {
                                continue;
                            }
                            let bar = egui::Rect::from_min_size(
                                egui::pos2(rect.left() + left, y),
                                Vec2::new(right - left, 51.0),
                            );
                            let art = event_art(ctx, &event.image);
                            let color = art.as_ref().map_or(self.accent, |(_, _, color)| *color);
                            painter.rect_filled(bar, 13.0, color);
                            if let Some((url, size, _)) = art {
                                let target = thumbnail_rect(bar);
                                egui::Image::from_uri(url)
                                    .uv(crop_uv(
                                        target,
                                        size,
                                        event_feed::crop(&self.event_game, event),
                                    ))
                                    .maintain_aspect_ratio(false)
                                    .fit_to_exact_size(target.size())
                                    .corner_radius(13)
                                    .paint_at(ui, target);
                                fade_thumbnail(&painter, target, color);
                            }
                            let ink = event_ink(color);
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                event.name.clone(),
                                egui::FontId::new(17.0, fonts::bold()),
                                ink,
                            );
                            let x = bar.left().max(ui.clip_rect().left() + 15.0) + 16.0;
                            let title_end = if event.image.is_empty() {
                                bar.right() - 12.
                            } else {
                                bar.right() - thumbnail_rect(bar).width() * 0.90
                            };
                            job.wrap.max_width = (title_end - x).clamp(1., 650.);
                            job.wrap.max_rows = 1;
                            job.wrap.break_anywhere = true;
                            let title = painter.layout_job(job);
                            let y = bar.center().y - title.size().y / 2.0;
                            painter
                                .with_clip_rect(bar)
                                .galley(egui::pos2(x, y), title, ink);
                            let remaining = painter.layout_no_wrap(
                                event_label(event, now),
                                egui::FontId::new(12.0, fonts::bold()),
                                Color32::from_rgb(20, 25, 44),
                            );
                            let badge = egui::Rect::from_min_size(
                                egui::pos2(bar.right() + 12.0, bar.center().y - 12.0),
                                remaining.size() + Vec2::new(16.0, 6.0),
                            );
                            painter.rect_filled(badge, 12.0, Color32::from_rgb(226, 229, 238));
                            painter.galley(
                                badge.min + Vec2::new(8.0, 3.0),
                                remaining,
                                Color32::from_rgb(20, 25, 44),
                            );
                            // The sticky date header must not activate an event beneath it.
                            let response = ui.interact(
                                bar.intersect(body),
                                egui::Id::new(("event", i)),
                                egui::Sense::click(),
                            );
                            if response.clicked() {
                                self.event_detail = Some((*event).clone());
                            }
                            response.on_hover_ui(|ui| {
                                ui.label(format!(
                                    "{}\n{} – {} (server time)\n{}",
                                    event.name,
                                    event.start.with_timezone(&offset).format("%b %d %H:%M"),
                                    event.end.with_timezone(&offset).format("%b %d %H:%M"),
                                    event.category
                                ));
                            });
                        }
                        // Keep the calendar axis visible while scrolling a long event list.
                        let axis = egui::Rect::from_min_size(
                            egui::pos2(rect.left(), axis_top),
                            Vec2::new(total_width, 87.0),
                        );
                        painter.rect_filled(axis, 0.0, Color32::from_rgb(37, 42, 71));
                        for day in 0..42 {
                            let x = rect.left() + (day as f32 + 0.5) * day_width;
                            if x + day_width < ui.clip_rect().left()
                                || x - day_width > ui.clip_rect().right()
                            {
                                continue;
                            }
                            let date = (start + Duration::days(day)).with_timezone(&offset);
                            if day == 0 || chrono::Datelike::day(&date) == 1 {
                                painter.text(
                                    egui::pos2(x, axis_top + 8.0),
                                    egui::Align2::CENTER_TOP,
                                    date.format("%b").to_string(),
                                    egui::FontId::new(12.0, fonts::bold()),
                                    Color32::from_rgb(255, 191, 99),
                                );
                            }
                            painter.text(
                                egui::pos2(x, axis_top + 30.0),
                                egui::Align2::CENTER_TOP,
                                date.format("%a").to_string(),
                                egui::FontId::proportional(11.0),
                                Color32::from_rgb(159, 168, 202),
                            );
                            painter.text(
                                egui::pos2(x, axis_top + 48.0),
                                egui::Align2::CENTER_TOP,
                                date.format("%-d").to_string(),
                                egui::FontId::proportional(16.0),
                                Color32::from_rgb(215, 219, 239),
                            );
                        }
                        let x =
                            rect.left() + (now - start).num_seconds() as f32 / 86400.0 * day_width;
                        painter.line_segment(
                            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                            egui::Stroke::new(2.0_f32, Color32::WHITE),
                        );
                        let badge = egui::Rect::from_center_size(
                            egui::pos2(x, axis_top + 76.0),
                            Vec2::new(48.0, 20.0),
                        );
                        painter.rect_filled(badge, 8.0, Color32::from_rgb(237, 240, 255));
                        painter.text(
                            badge.center(),
                            egui::Align2::CENTER_CENTER,
                            now.with_timezone(&offset).format("%H:%M").to_string(),
                            egui::FontId::new(10.0, fonts::bold()),
                            Color32::from_rgb(37, 42, 71),
                        );
                    });
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!self.event_loading, egui::Button::new("Refresh events"))
                        .clicked()
                    {
                        self.event_cache = Default::default();
                        self.load_events(ctx);
                    }
                    if self.event_loading {
                        ui.spinner();
                    }
                    if !self.event_note.is_empty() {
                        ui.label(
                            RichText::new(&self.event_note)
                                .size(12.0)
                                .color(ui.visuals().weak_text_color()),
                        );
                    }
                });
            });
    }
    fn event_details(&mut self, ctx: &egui::Context) {
        let Some(event) = self.event_detail.as_ref() else {
            return;
        };
        let mut close = false;
        let response = egui::Modal::new(egui::Id::new("event-details")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 64.0).clamp(200.0, 600.0));
            ui.horizontal(|ui| {
                close = ui.button("Close").clicked();
            });
            egui::ScrollArea::vertical()
                .min_scrolled_height((ctx.content_rect().height() - 160.0).clamp(100.0, 600.0))
                .max_height((ctx.content_rect().height() - 160.0).max(100.0))
                .show_fading(ui, |ui| {
                    ui.heading(&event.name);
                    if !event.image.is_empty() {
                        ui.add(
                            egui::Image::from_uri(&event.image)
                                .max_width(ui.available_width())
                                .max_height(320.0),
                        );
                    }
                    let offset = chrono::FixedOffset::east_opt(
                        server_offset(&self.event_game, &self.event_resolved_region).unwrap_or(8)
                            * 3600,
                    )
                    .unwrap();
                    ui.label(format!(
                        "{} Server · {}",
                        server_name(&self.event_resolved_region),
                        event.category
                    ));
                    ui.label(format!(
                        "{} – {}",
                        event.start.with_timezone(&offset).format("%b %d, %Y %H:%M"),
                        event.end.with_timezone(&offset).format("%b %d, %Y %H:%M")
                    ));
                    ui.label(event_label(event, Utc::now()));
                    if !event.source.is_empty() && ui.button("Official source").clicked() {
                        open_link(&event.source);
                    }
                });
        });
        if close || response.should_close() {
            self.event_detail = None;
        }
    }
}

// Match the web timeline's contain sizing and right-aligned mask.
fn event_label(event: &Event, now: chrono::DateTime<Utc>) -> String {
    if event.start > now {
        format!("Starts in {}", duration(event.start - now))
    } else if event.end > now {
        format!("Ends in {}", duration(event.end - now))
    } else {
        "Ended".into()
    }
}
fn thumbnail_rect(bar: egui::Rect) -> egui::Rect {
    let size = Vec2::new((bar.width() * 0.36).min(200.), bar.height());
    egui::Rect::from_center_size(bar.right_center() - Vec2::new(size.x / 2., 0.), size)
}
fn crop_uv(target: egui::Rect, size: Vec2, [x, y, zoom]: [f32; 3]) -> egui::Rect {
    let scale = (target.width() / size.x).max(target.height() / size.y) * zoom;
    let extent = target.size() / (size * scale);
    egui::Rect::from_min_size(egui::pos2((1. - extent.x) * x, (1. - extent.y) * y), extent)
}

fn fade_thumbnail(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let mut mesh = egui::Mesh::default();
    for (fraction, alpha) in [(0.0, 255), (0.24, 102), (0.60, 0)] {
        let x = rect.left() + fraction * rect.width();
        let tint = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
        mesh.colored_vertex(egui::pos2(x, rect.top()), tint);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), tint);
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn event_art(ctx: &egui::Context, url: &str) -> Option<(String, Vec2, Color32)> {
    if url.is_empty() {
        return None;
    }
    let key = egui::Id::new(("event-art", url));
    if let Some(ready) = ctx.data(|d| d.get_temp::<(String, Vec2, Color32)>(key)) {
        return Some(ready);
    }
    use chinaslop_tracker_windows::event_cache::{art_path, save_art};
    let thumbnail = event_feed::thumbnail_url(url);
    let load = |uri: &str| ctx.try_load_image(uri, egui::load::SizeHint::default());
    // The file loader and HTTP loader both run asynchronously.
    let path = art_path(url);
    let local = path
        .as_ref()
        .and_then(|path| reqwest::Url::from_file_path(path).ok())
        .map(String::from);
    let (uri, poll) = match local.and_then(|uri| load(&uri).ok().map(|poll| (uri, poll))) {
        Some(pair) => pair,
        None => match (!thumbnail.is_empty()).then(|| load(&thumbnail)) {
            Some(Ok(poll)) => (thumbnail, poll),
            _ => (url.to_owned(), load(url).ok()?),
        },
    };
    let egui::load::ImagePoll::Ready { image } = poll else {
        return None;
    };
    if uri.starts_with("https://")
        && let Some(path) = path
        && let Ok(egui::load::BytesPoll::Ready { bytes, .. }) = ctx.try_load_bytes(&uri)
    {
        std::thread::spawn(move || {
            let _ = save_art(path, bytes.as_ref());
        });
    }
    let [w, h] = image.size;
    if w == 0 || h == 0 {
        return None;
    }
    let sample = image::RgbaImage::from_fn(64, 64, |x, y| {
        let sx = (2 * x as usize + 1) * w / 128;
        let sy = (2 * y as usize + 1) * h / 128;
        image::Rgba(image.pixels[sy * w + sx].to_srgba_unmultiplied())
    });
    let [r, g, b] = appearance::sampled_palette(&sample);
    let color = Color32::from_rgb(r, g, b);
    let ready = (uri, Vec2::new(w as f32, h as f32), color);
    ctx.data_mut(|d| d.insert_temp(key, ready.clone()));
    Some(ready)
}

fn event_ink(color: Color32) -> Color32 {
    let [r, g, b] = [color.r(), color.g(), color.b()].map(|c| {
        let v = c as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let luminance = r * 0.2126 + g * 0.7152 + b * 0.0722;
    if 1.05 / (luminance + 0.05) > (luminance + 0.05) / 0.059 {
        Color32::WHITE
    } else {
        Color32::from_rgb(16, 24, 39)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_covers_without_distortion_and_title_contrasts() {
        let bar = egui::Rect::from_min_size(egui::pos2(25.0, 50.0), Vec2::new(300.0, 51.0));
        for size in [
            Vec2::splat(100.0),
            Vec2::new(600.0, 80.0),
            Vec2::new(50.0, 150.0),
        ] {
            let rect = thumbnail_rect(bar);
            assert_eq!(rect.right_center(), bar.right_center());
            let uv = crop_uv(rect, size, [0.7, 0.3, 1.2]);
            assert!(
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)).contains_rect(uv)
            );
            assert!((rect.aspect_ratio() - uv.aspect_ratio() * size.x / size.y).abs() < 0.001);
        }
        assert_eq!(event_ink(Color32::BLACK), Color32::WHITE);
        assert_eq!(event_ink(Color32::WHITE), Color32::from_rgb(16, 24, 39));
    }

    #[test]
    fn event_details_close_on_escape_at_both_sizes() {
        for width in [480.0, 1440.0] {
            let ctx = egui::Context::default();
            let mut app = TrackerApp::with_context(&ctx, true);
            app.load_events(&ctx);
            app.event_detail = app.events.first().cloned();
            assert!(app.event_detail.is_some());
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(width, 900.0),
                )),
                ..Default::default()
            };
            for _ in 0..3 {
                let _ = ctx.run(input.clone(), |ctx| app.event_details(ctx));
            }
            assert!(app.event_detail.is_some());
            input.events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            });
            let _ = ctx.run(input, |ctx| app.event_details(ctx));
            assert!(app.event_detail.is_none());
        }
    }
}
