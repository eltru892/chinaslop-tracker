//! Opt-in screenshots from the actual native renderer. Always uses isolated sample data.
use super::*;
pub(super) struct Capture {
    folder: PathBuf,
    stage: usize,
    frames: usize,
    requested: bool,
}
const PAGES: [&str; 19] = [
    "daily",
    "checked-dashboard",
    "refreshing",
    "weekly",
    "events",
    "history",
    "accounts",
    "appearance",
    "custom-color",
    "security",
    "appearance-slider",
    "appearance-gallery",
    "daily-bottom",
    "history-bottom",
    "accounts-bottom",
    "appearance-bottom",
    "events-bottom",
    "check-in-pending",
    "check-in-results",
];
impl Capture {
    pub(super) fn gallery_open(&self) -> bool {
        PAGES[self.stage % PAGES.len()] == "appearance-gallery"
    }
    pub(super) fn scroll_offset(&self) -> Option<f32> {
        if PAGES[self.stage % PAGES.len()] == "weekly" {
            return None;
        }
        if matches!(
            PAGES[self.stage % PAGES.len()],
            "events" | "history" | "daily"
        ) {
            return Some(0.0);
        }
        (self.frames < 2).then(|| {
            if self.gallery_open() {
                360.0
            } else if PAGES[self.stage % PAGES.len()].ends_with("-bottom") {
                100000.0
            } else {
                0.0
            }
        })
    }
    pub(super) fn from_args() -> Option<Self> {
        std::env::args().find_map(|arg| {
            arg.strip_prefix("--visual-check=").map(|path| Self {
                folder: PathBuf::from(path),
                stage: 0,
                frames: 0,
                requested: false,
            })
        })
    }
}
impl TrackerApp {
    pub(super) fn prepare_capture(&mut self, ctx: &egui::Context) {
        let Some(capture) = self.capture.as_ref() else {
            return;
        };
        if capture.frames != 0 {
            return;
        }
        let page = PAGES[capture.stage % PAGES.len()].trim_end_matches("-bottom");
        let width = if capture.stage < PAGES.len() {
            1440.0
        } else {
            480.0
        };
        ctx.set_pixels_per_point(1.0);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(width, 1000.0)));
        self.page = match page {
            "daily" | "checked-dashboard" | "refreshing" => Page::Daily,
            "weekly" => Page::Weekly,
            "events" => Page::Events,
            "history" => Page::History,
            _ => Page::Settings,
        };
        self.checks.clear();
        self.check_dialog_open = page.starts_with("check-in-");
        if self.check_dialog_open {
            self.page = Page::Daily;
            self.checks = if page == "check-in-results" {
                GAMES
                    .iter()
                    .enumerate()
                    .map(|(i, game)| CheckResult {
                        game: (*game).into(),
                        complete: i < 2,
                        message: [
                            "Checked in successfully",
                            "Already checked in",
                            "Verification required. Open the official page.",
                            "Not connected",
                        ][i]
                            .into(),
                        link: check_in::definition(game).3.into(),
                    })
                    .collect()
            } else {
                vec![]
            };
        }
        self.scroll_to_weekly = page == "weekly";
        self.settings_tab = match page {
            "appearance" | "custom-color" | "appearance-slider" | "appearance-gallery" => 1,
            "security" => 2,
            _ => 0,
        };
        if page == "custom-color" {
            self.appearance_draft.background = "asset:endfield-backgrounds/1.webp".into();
            self.appearance_draft.palette = 5;
            self.appearance_draft.color = [33, 115, 93];
            self.apply_appearance(ctx);
        } else if !self.appearance_draft.background.is_empty() {
            self.appearance_draft = appearance::Draft::from_settings(&Settings::default());
            self.apply_appearance(ctx);
        }
        self.busy = page == "refreshing";
        self.next_refresh =
            Instant::now() + StdDuration::from_secs(if self.busy { 5400 } else { 1800 });
        self.status = if self.busy {
            "Starting refresh…"
        } else {
            "Ready to refresh"
        }
        .into();
        if let Some(snapshot) = self.snapshots.iter_mut().find(|s| s.game == "hsr")
            && snapshot.resources.len() == 1
        {
            snapshot.resources.push(Meter {
                label: "Reserved Trailblaze Power".into(),
                current: Some(1200.0),
                maximum: Some(2400.0),
            });
        }
        self.appearance_draft.dim = if page == "appearance-slider" {
            217
        } else {
            Settings::default().background_dim
        };
        if page == "checked-dashboard" {
            self.checks = GAMES
                .iter()
                .map(|game| CheckResult {
                    game: (*game).into(),
                    complete: true,
                    message: check_in::ALREADY_CHECKED_IN.into(),
                    link: String::new(),
                })
                .collect();
            self.status = "Check-in: 4 / 4 confirmed".into();
        }
        self.reload_history();
        if self.page == Page::Events {
            self.load_events(ctx);
        }
    }
    pub(super) fn capture_frame(&mut self, ctx: &egui::Context) {
        let Some(mut capture) = self.capture.take() else {
            return;
        };
        let screenshot = ctx.input(|input| {
            input.events.iter().find_map(|event| {
                if let egui::Event::Screenshot { image, .. } = event {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(image) = screenshot {
            let width = if capture.stage < PAGES.len() {
                1440
            } else {
                480
            };
            std::fs::create_dir_all(&capture.folder).expect("Create visual-check output folder");
            let path = capture.folder.join(format!(
                "native-{}-{width}.png",
                PAGES[capture.stage % PAGES.len()]
            ));
            let rgba: Vec<u8> = image
                .pixels
                .iter()
                .flat_map(|color| color.to_srgba_unmultiplied())
                .collect();
            image::save_buffer(
                path,
                &rgba,
                image.size[0] as u32,
                image.size[1] as u32,
                image::ColorType::Rgba8,
            )
            .expect("Save native screenshot");
            capture.stage += 1;
            capture.frames = 0;
            capture.requested = false;
            if capture.stage == PAGES.len() * 2 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        } else {
            capture.frames += 1;
            if capture.frames >= 20 && !capture.requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                capture.requested = true;
            }
            assert!(capture.frames < 600, "Native screenshot timed out");
        }
        self.capture = Some(capture);
        ctx.request_repaint_after(StdDuration::from_millis(30));
    }
}
