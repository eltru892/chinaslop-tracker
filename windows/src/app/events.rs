use super::{widgets::*, *};
impl TrackerApp {
    pub(super) fn events_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().item_spacing.y = 9.0;
        ui.label(
            RichText::new("Ongoing events")
                .size(32.0)
                .family(fonts::bold())
                .strong(),
        );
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
                if old != (self.event_game.clone(), self.event_region.clone()) {
                    self.events.clear();
                    self.event_detail = None;
                    self.event_resolved_region.clear();
                    self.event_window_offset = 0;
                    self.load_events(ctx);
                }
                if old != (self.event_game.clone(), self.event_region.clone())
                    || old_category != self.event_category
                {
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
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} Server",
                                server_name(&self.event_resolved_region)
                            ))
                            .size(12.0)
                            .color(ui.visuals().weak_text_color()),
                        );
                    });
                });
                ui.add_space(12.0);
                self.event_details(ctx);
                let mut entries: Vec<_> = self
                    .events
                    .iter()
                    .filter(|e| {
                        e.start <= Utc::now()
                            && e.end > Utc::now()
                            && (self.event_category == "All" || e.category == self.event_category)
                    })
                    .collect();
                entries.sort_by(|a, b| a.end.cmp(&b.end).then(a.name.cmp(&b.name)));
                if entries.is_empty() {
                    ui.label("No ongoing events loaded. Only confirmed end dates are shown.");
                    if ui
                        .add_enabled(!self.event_loading, egui::Button::new("Refresh events"))
                        .clicked()
                    {
                        self.event_cache = Default::default();
                        self.load_events(ctx);
                    }
                    return;
                }
                let offset = chrono::FixedOffset::east_opt(
                    server_offset(&self.event_game, &self.event_resolved_region).unwrap_or(8)
                        * 3600,
                )
                .unwrap();
                let now = Utc::now();
                let start = (now.with_timezone(&offset).date_naive() - Duration::days(7)
                    + Duration::days(self.event_window_offset))
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_local_timezone(offset)
                .unwrap()
                .with_timezone(&Utc);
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
                let day_width = 56.0;
                let total_width = day_width * 42.0;
                egui::ScrollArea::both()
                    .min_scrolled_height(
                        (88.0 + entries.len() as f32 * 84.0)
                            .min(ctx.content_rect().height() * 0.75),
                    )
                    .max_height(ctx.content_rect().height() * 0.75)
                    .id_salt("timeline")
                    .show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(total_width, 88.0 + entries.len() as f32 * 84.0),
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
                        for (i, event) in entries.iter().enumerate() {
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
                                egui::pos2(rect.left() + left, rect.top() + 88.0 + i as f32 * 84.0),
                                Vec2::new(right - left, 52.0),
                            );
                            let thumbnail = event_feed::thumbnail_url(&event.image);
                            let image_url = if ctx
                                .try_load_image(&thumbnail, egui::load::SizeHint::default())
                                .is_err()
                            {
                                event.image.clone()
                            } else {
                                thumbnail
                            };
                            let mut color = self.accent;
                            if !event.image.is_empty()
                                && let Ok(egui::load::ImagePoll::Ready { image }) =
                                    ctx.try_load_image(&image_url, egui::load::SizeHint::default())
                            {
                                let pixels = &image.pixels;
                                let step = (pixels.len() / 128).max(1);
                                let samples: Vec<_> = pixels
                                    .iter()
                                    .step_by(step)
                                    .filter(|p| p.a() > 128)
                                    .collect();
                                if !samples.is_empty() {
                                    let n = samples.len() as u32;
                                    color = Color32::from_rgb(
                                        (samples.iter().map(|p| p.r() as u32).sum::<u32>() / n / 2
                                            + 110) as u8,
                                        (samples.iter().map(|p| p.g() as u32).sum::<u32>() / n / 2
                                            + 110) as u8,
                                        (samples.iter().map(|p| p.b() as u32).sum::<u32>() / n / 2
                                            + 110) as u8,
                                    );
                                }
                            }
                            painter.rect_filled(bar, 8.0, color);
                            if !event.image.is_empty() {
                                let art = egui::Rect::from_min_max(
                                    egui::pos2((bar.right() - 200.0).max(bar.left()), bar.top()),
                                    bar.right_bottom(),
                                );
                                let uv = match ctx
                                    .try_load_image(&image_url, egui::load::SizeHint::default())
                                {
                                    Ok(egui::load::ImagePoll::Ready { image }) => cover_uv(
                                        Vec2::new(image.size[0] as f32, image.size[1] as f32),
                                        art.size(),
                                    ),
                                    _ => egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::pos2(1.0, 1.0),
                                    ),
                                };
                                egui::Image::from_uri(&image_url)
                                    .uv(uv)
                                    .maintain_aspect_ratio(false)
                                    .fit_to_exact_size(art.size())
                                    .corner_radius(8)
                                    .paint_at(ui, art);
                                // Fade the artwork into its sampled bar color, with only a light tint at the right edge.
                                let mut fade = egui::Mesh::default();
                                for (pos, alpha) in [
                                    (art.left_top(), 255),
                                    (art.right_top(), 22),
                                    (art.right_bottom(), 22),
                                    (art.left_bottom(), 255),
                                ] {
                                    fade.colored_vertex(
                                        pos,
                                        Color32::from_rgba_unmultiplied(
                                            color.r(),
                                            color.g(),
                                            color.b(),
                                            alpha,
                                        ),
                                    );
                                }
                                fade.add_triangle(0, 1, 2);
                                fade.add_triangle(0, 2, 3);
                                painter.add(egui::Shape::mesh(fade));
                            }
                            let clipped = painter.with_clip_rect(bar.shrink(10.0));
                            clipped.text(
                                egui::pos2(
                                    bar.left().max(ui.clip_rect().left()) + 12.0,
                                    bar.center().y,
                                ),
                                egui::Align2::LEFT_CENTER,
                                &event.name,
                                egui::FontId::new(15.0, fonts::bold()),
                                Color32::from_rgb(15, 20, 30),
                            );
                            let remaining = painter.layout_no_wrap(
                                duration(event.end - now),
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
                            let body = egui::Rect::from_min_max(
                                egui::pos2(
                                    ui.clip_rect().left(),
                                    rect.top().max(ui.clip_rect().top()) + 87.0,
                                ),
                                ui.clip_rect().right_bottom(),
                            );
                            let response = ui.interact(
                                bar.intersect(body),
                                egui::Id::new(("event", i)),
                                egui::Sense::click(),
                            );
                            if response.clicked() {
                                self.event_detail = Some((*event).clone());
                            }
                            response.on_hover_text(format!(
                                "{}\n{} – {} (server time)\n{}",
                                event.name,
                                event.start.with_timezone(&offset).format("%b %d %H:%M"),
                                event.end.with_timezone(&offset).format("%b %d %H:%M"),
                                event.category
                            ));
                        }
                        // Keep the calendar axis visible while scrolling a long event list.
                        let axis_top = rect.top().max(ui.clip_rect().top());
                        let axis = egui::Rect::from_min_size(
                            egui::pos2(rect.left(), axis_top),
                            Vec2::new(total_width, 87.0),
                        );
                        painter.rect_filled(axis, 0.0, Color32::from_rgb(37, 42, 71));
                        for day in 0..42 {
                            let date = (start + Duration::days(day)).with_timezone(&offset);
                            let x = rect.left() + (day as f32 + 0.5) * day_width;
                            if day == 0 || date.format("%d").to_string() == "01" {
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
                ui.add_space(12.0);
                ui.label(
                    RichText::new("Calendar dates use the selected server time.")
                        .size(12.0)
                        .color(ui.visuals().weak_text_color()),
                );
            });
    }
    fn event_details(&mut self, ctx: &egui::Context) {
        let Some(event) = self.event_detail.clone() else {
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
                .show(ui, |ui| {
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
                    ui.label(format!("Ends in {}", duration(event.end - Utc::now())));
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

#[cfg(test)]
mod tests {
    use super::*;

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
