//! Exercise native layouts without a desktop session or access to saved accounts.
use super::*;

#[test]
fn native_pages_render_at_wide_and_narrow_sizes() {
    for width in [480.0, 900.0, 1440.0] {
        for (page, tab) in [
            (Page::Daily, 0),
            (Page::Weekly, 0),
            (Page::History, 0),
            (Page::Events, 0),
            (Page::Settings, 0),
            (Page::Settings, 1),
            (Page::Settings, 2),
        ] {
            let ctx = egui::Context::default();
            let mut app = TrackerApp::with_context(&ctx, true);
            app.page = page;
            app.settings_tab = tab;
            app.reload_history();
            app.load_events(&ctx);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(width, 960.0),
                )),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| app.render_shell(ctx));
            assert!(!output.shapes.is_empty());
        }
    }
}

/// Optional layout export for visual QA. Only synthetic data is rendered.
#[test]
#[ignore = "Writes native previews for visual review; set TRACKER_PREVIEW_DIR"]
fn export_native_previews() {
    let folder = std::env::var("TRACKER_PREVIEW_DIR").expect("Set a preview output folder");
    std::fs::create_dir_all(&folder).unwrap();
    let requested = std::env::var("TRACKER_PREVIEW_PAGES").ok();
    for (name, page, tab, width) in [
        ("daily", Page::Daily, 0, 1440.0),
        ("weekly-footer", Page::Weekly, 0, 1440.0),
        ("narrow", Page::Daily, 0, 480.0),
        ("history", Page::History, 0, 1440.0),
        ("history-narrow", Page::History, 0, 480.0),
        ("security", Page::Settings, 2, 1440.0),
        ("events", Page::Events, 0, 1440.0),
        ("event-details", Page::Events, 0, 1440.0),
        ("settings", Page::Settings, 0, 1440.0),
        ("appearance", Page::Settings, 1, 1440.0),
    ] {
        if requested
            .as_ref()
            .is_some_and(|pages| !pages.split(',').any(|page| page == name))
        {
            continue;
        }
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_context(&ctx, true);
        app.page = page;
        app.settings_tab = tab;
        app.scroll_to_weekly = page == Page::Weekly;
        for table in &mut app.history_views {
            table.size = 3;
        }
        app.reload_history();
        app.load_events(&ctx);
        if name == "event-details" {
            app.event_detail = app.events.first().cloned();
        }
        let mut textures = std::collections::HashMap::new();
        for frame in 0..40 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(width, 1000.0),
                    )),
                    time: Some(frame as f64 / 60.0),
                    ..Default::default()
                },
                |ctx| app.render_shell(ctx),
            );
            for (id, delta) in output.textures_delta.set {
                let egui::ImageData::Color(image) = delta.image;
                if let Some([x, y]) = delta.pos {
                    let atlas: &mut egui::ColorImage = textures.get_mut(&id).unwrap();
                    for row in 0..image.size[1] {
                        let start = (y + row) * atlas.size[0] + x;
                        atlas.pixels[start..start + image.size[0]].copy_from_slice(
                            &image.pixels[row * image.size[0]..(row + 1) * image.size[0]],
                        );
                    }
                } else {
                    textures.insert(id, (*image).clone());
                }
            }
            if frame == 39 {
                let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                let rendered = rasterize(width as u32, 1000, &primitives, &textures);
                rendered
                    .save(std::path::Path::new(&folder).join(format!("{name}.png")))
                    .unwrap();
            }
            std::thread::sleep(StdDuration::from_millis(40));
        }
    }
}

/// CPU preview of egui's actual tessellated output, for hosts without window-server access.
/// This is test-only; the shipped app still renders with its native GPU backend.
fn rasterize(
    width: u32,
    height: u32,
    primitives: &[egui::ClippedPrimitive],
    textures: &std::collections::HashMap<egui::TextureId, egui::ColorImage>,
) -> image::RgbaImage {
    let mut target = image::RgbaImage::from_pixel(width, height, image::Rgba([12, 16, 27, 255]));
    for primitive in primitives {
        let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive else {
            continue;
        };
        let Some(texture) = textures.get(&mesh.texture_id) else {
            continue;
        };
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let vertices = [
                mesh.vertices[triangle[0] as usize],
                mesh.vertices[triangle[1] as usize],
                mesh.vertices[triangle[2] as usize],
            ];
            let [a, b, c] = vertices.map(|v| v.pos);
            let bounds = egui::Rect::from_points(&[a, b, c])
                .intersect(primitive.clip_rect)
                .intersect(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(width as f32, height as f32),
                ));
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if area.abs() < 0.0001 {
                continue;
            }
            for y in bounds.top().floor().max(0.0) as u32
                ..bounds.bottom().ceil().min(height as f32) as u32
            {
                for x in bounds.left().floor().max(0.0) as u32
                    ..bounds.right().ceil().min(width as f32) as u32
                {
                    let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                    if !primitive.clip_rect.contains(p) {
                        continue;
                    }
                    let v = ((p.x - a.x) * (c.y - a.y) - (p.y - a.y) * (c.x - a.x)) / area;
                    let w = ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / area;
                    let weights = [1.0 - v - w, v, w];
                    if weights.iter().any(|w| *w < 0.0) {
                        continue;
                    }
                    let uv = vertices
                        .iter()
                        .zip(weights)
                        .fold(Vec2::ZERO, |sum, (vertex, weight)| {
                            sum + vertex.uv.to_vec2() * weight
                        });
                    let tx = (uv.x * texture.size[0] as f32)
                        .floor()
                        .clamp(0.0, (texture.size[0] - 1) as f32)
                        as usize;
                    let ty = (uv.y * texture.size[1] as f32)
                        .floor()
                        .clamp(0.0, (texture.size[1] - 1) as f32)
                        as usize;
                    let pixel = texture.pixels[ty * texture.size[0] + tx].to_array();
                    let mut source = [0.0; 4];
                    for channel in 0..4 {
                        source[channel] = vertices
                            .iter()
                            .zip(weights)
                            .map(|(vertex, weight)| {
                                vertex.color.to_array()[channel] as f32 * weight
                            })
                            .sum::<f32>()
                            * pixel[channel] as f32
                            / 255.0;
                    }
                    let destination = target.get_pixel_mut(x, y);
                    for channel in 0..3 {
                        destination[channel] = (source[channel]
                            + destination[channel] as f32 * (1.0 - source[3] / 255.0))
                            .clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    target
}

#[test]
fn sync_timers_follow_dashboard_content() {
    for width in [480.0, 1440.0] {
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_context(&ctx, true);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(width, 5000.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_shell(ctx));
        let output = ctx.run(input, |ctx| app.render_shell(ctx));
        let text_rect = |prefix: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| {
                    if let egui::Shape::Text(text) = &shape.shape
                        && text.galley.job.text.starts_with(prefix)
                    {
                        Some(text.galley.rect.translate(text.pos.to_vec2()))
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| panic!("Missing label: {prefix}"))
        };
        let ready = text_rect("Ready");
        let synced = text_rect("Synced");
        let timer = text_rect("Next auto refresh");
        assert!((synced.top() - timer.top()).abs() < 1.0);
        let weekly = text_rect("Weekly Progress");
        assert!(ready.bottom() < weekly.top());
        assert!(weekly.bottom() < synced.top());
        assert!(synced.right() < timer.left());
        assert!(timer.right() <= width);
    }
}

#[test]
fn desktop_events_date_navigation_stays_in_filter_row() {
    let ctx = egui::Context::default();
    let mut app = TrackerApp::with_context(&ctx, true);
    app.page = Page::Events;
    app.load_events(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(1440.0, 1000.0),
        )),
        ..Default::default()
    };
    let _ = ctx.run(input.clone(), |ctx| app.render_shell(ctx));
    let output = ctx.run(input, |ctx| app.render_shell(ctx));
    let rect = |label: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| {
                if let egui::Shape::Text(text) = &shape.shape
                    && text.galley.job.text == label
                {
                    Some(text.galley.rect.translate(text.pos.to_vec2()))
                } else {
                    None
                }
            })
            .unwrap()
    };
    assert!((rect("Later").center().y - rect("Genshin Impact").center().y).abs() < 25.0);
}

#[test]
fn history_defaults_follow_window_width_without_resetting_user_selection() {
    for width in [480.0, 1440.0] {
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_context(&ctx, true);
        app.page = Page::History;
        app.reload_history();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(width, 1000.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_shell(ctx));
        assert_eq!(app.history_views[0].size, 5);
        assert_eq!(
            app.history_views[1].size,
            if width <= 700.0 { 1 } else { 3 }
        );
        app.history_views[0].size = 10;
        let _ = ctx.run(input, |ctx| app.render_shell(ctx));
        assert_eq!(app.history_views[0].size, 10);
    }
}

#[test]
fn event_timeline_keeps_its_first_event_visible() {
    for width in [480.0, 1440.0] {
        let ctx = egui::Context::default();
        let mut app = TrackerApp::with_context(&ctx, true);
        app.page = Page::Events;
        app.load_events(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(width, 1000.0),
            )),
            ..Default::default()
        };
        let mut output = None;
        for _ in 0..3 {
            output = Some(ctx.run(input.clone(), |ctx| app.render_shell(ctx)));
        }
        assert!(
            output.unwrap().shapes.iter().any(|shape| {
                if let egui::Shape::Text(text) = &shape.shape {
                    text.galley.job.text == "Sample limited event"
                        && shape
                            .clip_rect
                            .intersects(egui::Rect::from_min_size(text.pos, text.galley.size()))
                } else {
                    false
                }
            }),
            "First event is hidden at width {width}"
        );
    }
}

#[test]
#[ignore = "Local rendering benchmark with synthetic data; run with --ignored --nocapture"]
fn benchmark_tracker_frames() {
    let ctx = egui::Context::default();
    let mut app = TrackerApp::with_context(&ctx, true);
    app.load_events(&ctx);
    app.events = app.events.iter().cycle().take(100).cloned().collect();
    for (i, event) in app.events.iter_mut().enumerate() {
        event.name = format!("Sample event {i}");
    }
    app.history_views[0].size = usize::MAX;
    app.history_views[0].total = 365;
    let samples = sample_snapshots();
    app.history_views[0].set_rows(
        (0..365)
            .flat_map(|day| {
                let date = (Utc::now() - Duration::days(day))
                    .format("%Y-%m-%d")
                    .to_string();
                samples.iter().cloned().map(move |s| (date.clone(), s))
            })
            .collect(),
    );
    let mut tick = 0;
    for (name, page) in [
        ("dashboard", Page::Daily),
        ("events", Page::Events),
        ("history", Page::History),
        ("gallery", Page::Settings),
    ] {
        app.page = page;
        let mut times = vec![];
        for frame in 0..15 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1440.0, 960.0),
                )),
                time: Some(tick as f64 / 30.0),
                ..Default::default()
            };
            tick += 1;
            let start = Instant::now();
            let _ = ctx.run(input, |ctx| {
                if page == Page::Settings {
                    egui::CentralPanel::default().show(ctx, |ui| app.background_gallery(ui, ctx));
                } else {
                    app.render_shell(ctx);
                }
            });
            if frame >= 5 {
                times.push(start.elapsed());
            }
        }
        times.sort();
        eprintln!("{name}: median {:?} per UI frame", times[times.len() / 2]);
    }
}
