mod appearance;
mod check_dialog;
mod dashboard;
mod events;
mod fonts;
mod history;
mod scroll;
mod settings;
use scroll::FadingScroll;
mod shell;
mod visual;
mod widgets;
mod window_chrome;
use chinaslop_tracker_windows::{
    check_in::{self, CheckResult},
    events::{self as event_feed, Calendar},
    model::*,
    provider::{Progress, Provider, Result},
    storage::{History, Vault},
};
use chrono::{Duration, Utc};
use eframe::egui::{self, Color32, RichText, Vec2};
use fs2::FileExt;
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration as StdDuration, Instant},
};
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Daily,
    Weekly,
    History,
    Events,
    Settings,
}
enum Message {
    Progress(String),
    Refreshed(String, Vec<Snapshot>, StdDuration),
    Checked(String, Vec<CheckResult>),
    Events(u64, String, bool, Result<Calendar>),
}
pub struct TrackerApp {
    capture: Option<visual::Capture>,
    settings: Settings,
    appearance_draft: appearance::Draft,
    appearance_feedback: Option<Result<()>>,
    appearance_pending: bool,
    demo_appearance_dir: Option<PathBuf>,
    vault: Option<Vault>,
    history: Option<History>,
    _lock: Option<std::fs::File>,
    provider: Option<Provider>,
    locked_error: String,
    demo: bool,
    page: Page,
    previous_page: Page,
    scroll_to_weekly: bool,
    settings_tab: usize,
    custom_interval: bool,
    show_tokens: bool,
    snapshots: Vec<Snapshot>,
    checks: Vec<CheckResult>,
    check_dialog_open: bool,
    status: String,
    busy: bool,
    tx: mpsc::Sender<Message>,
    rx: mpsc::Receiver<Message>,
    next_refresh: Instant,
    next_check: Instant,
    next_events: Instant,
    credential_id: String,
    credential_token: String,
    skport_token: String,
    delete_confirmation: bool,
    history_profile: String,
    history_views: [history::Table; 2],
    events: Vec<Event>,
    event_game: String,
    event_region: String,
    event_category: String,
    event_note: String,
    event_loading: bool,
    event_request: u64,
    event_cache: chinaslop_tracker_windows::event_cache::EventCache,
    event_resolved_region: String,
    event_window_offset: i64,
    event_detail: Option<Event>,
    background: Option<egui::TextureHandle>,
    background_key: String,
    background_color: Option<[u8; 3]>,
    accent: Color32,
    art_search: String,
    artwork: Vec<appearance::Artwork>,
}
impl TrackerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(target_os = "windows")]
        window_chrome::round_corners(cc);
        let capture = visual::Capture::from_args();
        let mut app = Self::with_context(
            &cc.egui_ctx,
            capture.is_some() || std::env::args().any(|arg| arg == "--demo"),
        );
        if app.demo && capture.is_none() {
            if let Some(dirs) =
                directories::ProjectDirs::from("com", "ChinaslopTracker", "Rust Demo")
            {
                app.load_demo_appearance(&cc.egui_ctx, dirs.data_local_dir().into());
            } else {
                app.status = "Could not locate demo appearance storage.".into();
            }
        }
        app.capture = capture;
        app
    }

    fn with_context(ctx: &egui::Context, demo: bool) -> Self {
        Self::with_storage(ctx, demo, Vault::new)
    }

    fn with_storage(ctx: &egui::Context, demo: bool, open: impl FnOnce() -> Result<Vault>) -> Self {
        fonts::install(ctx);
        egui_extras::install_image_loaders(ctx);
        ctx.set_visuals(egui::Visuals::dark());
        ctx.style_mut(|style| {
            style.spacing.button_padding = Vec2::new(16.0, 11.0);
            style.spacing.item_spacing = Vec2::new(12.0, 9.0);
            style.spacing.interact_size.y = 36.0;
            style.spacing.combo_height = 280.0;
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
            style.text_styles.insert(
                egui::TextStyle::Button,
                egui::FontId::new(13.0, fonts::bold()),
            );
            style.text_styles.insert(
                egui::TextStyle::Heading,
                egui::FontId::new(21.0, fonts::bold()),
            );
        });
        let (tx, rx) = mpsc::channel();
        let mut settings = Settings::default();
        let mut vault = None;
        let mut history = None;
        let mut lock = None;
        let mut locked_error = String::new();
        if !demo {
            match open().and_then(|v| {
                let file = std::fs::OpenOptions::new()
                    .create(true)
                    .truncate(false)
                    .read(true)
                    .write(true)
                    .open(v.root.join("app.lock"))
                    .map_err(|_| "Could not open application lock.".to_string())?;
                file.try_lock_exclusive()
                    .map_err(|_| "Another Rust tracker is already open.".to_string())?;
                let settings = v.load()?;
                let history = History::open(&v.root.join("history.sqlite"))?;
                Ok((v, settings, history, file))
            }) {
                Ok((v, s, h, l)) => {
                    vault = Some(v);
                    settings = s;
                    history = Some(h);
                    lock = Some(l);
                }
                Err(error) => locked_error = error,
            }
        }
        if !settings.accounts.iter().any(|a| a.id == settings.active_id) {
            settings.active_id = settings
                .accounts
                .first()
                .map(|a| a.id.clone())
                .unwrap_or_default();
        }
        if demo {
            settings.accounts = ["Lumine", "Stelle", "Endministrator"]
                .iter()
                .enumerate()
                .map(|(i, name)| Account {
                    id: format!("sample-{i}"),
                    name: (*name).into(),
                    ..Account::default()
                })
                .collect();
            settings.active_id = "sample-0".into();
        }
        let provider = Provider::new();
        let status = provider
            .as_ref()
            .err()
            .cloned()
            .unwrap_or_else(|| "Ready".into());
        let mut app = Self {
            capture: None,
            appearance_draft: appearance::Draft::from_settings(&settings),
            appearance_feedback: None,
            appearance_pending: false,
            demo_appearance_dir: None,
            history_profile: settings.active_id.clone(),
            settings,
            vault,
            history,
            _lock: lock,
            provider: provider.ok(),
            locked_error,
            demo,
            page: if demo { Page::Daily } else { Page::Settings },
            previous_page: Page::Daily,
            scroll_to_weekly: false,
            settings_tab: 0,
            custom_interval: false,
            show_tokens: true,
            snapshots: if demo { sample_snapshots() } else { vec![] },
            checks: vec![],
            check_dialog_open: false,
            status,
            busy: false,
            tx,
            rx,
            next_refresh: Instant::now() + StdDuration::from_secs(1800),
            next_check: Instant::now(),
            next_events: Instant::now(),
            credential_id: String::new(),
            credential_token: String::new(),
            skport_token: String::new(),
            delete_confirmation: false,
            history_views: [history::Table::new(5), history::Table::new(3)],
            events: vec![],
            event_game: "genshin".into(),
            event_region: String::new(),
            event_category: "All".into(),
            event_note: String::new(),
            event_loading: false,
            event_request: 0,
            event_cache: Default::default(),
            event_resolved_region: String::new(),
            event_window_offset: 0,
            event_detail: None,
            background: None,
            background_key: String::new(),
            background_color: None,
            accent: Color32::from_rgb(112, 221, 186),
            art_search: String::new(),
            artwork: serde_json::from_str(include_str!("../assets/backgrounds.json"))
                .unwrap_or_default(),
        };
        if GAMES.contains(&app.settings.event_game.as_str()) {
            app.event_game = app.settings.event_game.clone();
        }
        if ["All", "Event", "Banner", "Challenge"].contains(&app.settings.event_category.as_str()) {
            app.event_category = app.settings.event_category.clone();
        }
        app.event_region = app
            .settings
            .event_servers
            .get(&app.event_game)
            .filter(|region| servers(&app.event_game).contains(&region.as_str()))
            .cloned()
            .unwrap_or_default();
        app.apply_appearance(ctx);
        if app.settings.active().is_some() && !demo {
            app.page = Page::Daily;
            app.restore_progress();
            app.refresh(ctx);
        }
        // Preview routes are only honored in demo mode: no credentials or real history are loaded.
        if demo {
            for snapshot in &mut app.snapshots {
                snapshot.nickname = "Lumine".into();
            }
        }
        if demo
            && let Some(route) =
                std::env::args().find_map(|arg| arg.strip_prefix("--demo-page=").map(str::to_owned))
        {
            app.page = match route.as_str() {
                "weekly" => Page::Weekly,
                "events" => Page::Events,
                "history" => Page::History,
                "settings" | "appearance" => Page::Settings,
                _ => Page::Daily,
            };
            if route == "appearance" {
                app.settings_tab = 1;
            }
            if app.page == Page::History {
                app.reload_history();
            }
            if app.page == Page::Events {
                app.load_events(ctx);
            }
        }
        app
    }
    fn save(&mut self) -> bool {
        if self.demo {
            self.status = "Sample mode: changes are not saved.".into();
            return true;
        }
        if !self.locked_error.is_empty() {
            self.status = self.locked_error.clone();
            return false;
        }
        let result = self
            .vault
            .as_ref()
            .ok_or("Local storage is unavailable.".into())
            .and_then(|v| v.save(&self.settings));
        if let Err(error) = result {
            self.status = error;
            false
        } else {
            true
        }
    }
    fn progress(&self, ctx: &egui::Context) -> Progress {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        Arc::new(move |s| {
            let _ = tx.send(Message::Progress(s));
            ctx.request_repaint();
        })
    }
    fn refresh(&mut self, ctx: &egui::Context) {
        if self.busy || !self.locked_error.is_empty() {
            return;
        }
        self.next_refresh = Instant::now()
            + StdDuration::from_secs(self.settings.refresh_minutes.clamp(1, 1440) as u64 * 60);
        if self.demo {
            self.snapshots = sample_snapshots();
            if let Some(account) = self.settings.active() {
                for snapshot in &mut self.snapshots {
                    snapshot.nickname.clone_from(&account.name);
                }
            }
            self.status = "Sample data refreshed".into();
            return;
        }
        let Some(account) = self.settings.active().cloned() else {
            self.status = "Add an account in Settings.".into();
            return;
        };
        let Some(provider) = self.provider.clone() else {
            return;
        };
        self.busy = true;
        self.status = "Starting refresh…".into();
        let tx = self.tx.clone();
        let progress = self.progress(ctx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            let data = provider.collect(&account, progress);
            let _ = tx.send(Message::Refreshed(account.id, data, start.elapsed()));
            ctx.request_repaint();
        });
    }
    fn check_in(&mut self, ctx: &egui::Context, manual: bool) {
        if self.busy || self.demo || !self.locked_error.is_empty() {
            return;
        }
        let Some(account) = self.settings.active().cloned() else {
            return;
        };
        let Some(provider) = self.provider.clone() else {
            return;
        };
        self.busy = true;
        self.checks.clear();
        self.check_dialog_open = manual;
        self.status = "Checking attendance…".into();
        self.next_check = Instant::now() + StdDuration::from_secs(1800);
        let tx = self.tx.clone();
        let progress = self.progress(ctx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = check_in::run(&provider, &account, progress);
            let _ = tx.send(Message::Checked(account.id, result));
            ctx.request_repaint();
        });
    }
    fn load_events(&mut self, ctx: &egui::Context) {
        if !self.locked_error.is_empty() {
            return;
        }
        self.next_events = Instant::now() + StdDuration::from_secs(900);
        if self.demo {
            self.events = [
                ("Sample limited event", "Event", 2),
                ("Sample character banner", "Banner", 6),
                ("Sample weapon banner", "Banner", 6),
                ("Sample combat challenge", "Challenge", 9),
                ("Upcoming login rewards", "Event", 13),
                ("Recent challenge", "Challenge", -1),
            ]
            .into_iter()
            .map(|(name, category, days)| Event {
                name: name.into(),
                category: category.into(),
                start: Utc::now() + Duration::days(if days == 13 { 2 } else { -3 }),
                end: Utc::now() + Duration::days(days),
                image: reqwest::Url::from_file_path(
                    assets().join(format!("{}-logo.png", self.event_game)),
                )
                .map(|u| u.to_string())
                .unwrap_or_default(),
                source: String::new(),
            })
            .collect();
            self.sort_events();
            self.event_resolved_region = servers(&self.event_game)[0].into();
            self.event_note = "Sample schedule".into();
            return;
        }
        let Some(provider) = self.provider.clone() else {
            return;
        };
        let account = self.settings.active().cloned().unwrap_or_default();
        let game = self.event_game.clone();
        let mut region = self.event_region.clone();
        if game == "endfield" && region.is_empty() {
            region = self
                .snapshots
                .iter()
                .find(|s| s.game == game)
                .map(|s| server_name(&s.region).into())
                .unwrap_or_else(|| "Asia".into());
        }
        self.event_request += 1;
        let request = self.event_request;
        let key = chinaslop_tracker_windows::event_cache::cache_key(&account, &game, &region);
        if let Some(calendar) = self.event_cache.get(&key, Instant::now()) {
            self.event_loading = false;
            self.show_calendar(calendar);
            return;
        }
        self.event_loading = true;
        self.event_note = "Loading official calendar…".into();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                event_feed::load(&provider, &account, &game, &region)
            }))
            .unwrap_or_else(|_| Err("Calendar worker failed.".into()));
            match result {
                Ok(mut calendar) => {
                    let _ = tx.send(Message::Events(
                        request,
                        key.clone(),
                        false,
                        Ok(calendar.clone()),
                    ));
                    ctx.request_repaint();
                    // Enrichment never prevents an otherwise usable schedule being displayed.
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        event_feed::enrich(&provider, &game, &mut calendar);
                    }));
                    let _ = tx.send(Message::Events(request, key, true, Ok(calendar)));
                }
                Err(error) => {
                    let _ = tx.send(Message::Events(request, key, true, Err(error)));
                }
            }
            ctx.request_repaint();
        });
    }

    fn show_calendar(&mut self, mut calendar: Calendar) {
        event_feed::supplement(&self.event_game, &mut calendar, Utc::now());
        self.event_resolved_region = calendar.region;
        self.events = calendar.events;
        self.sort_events();
        self.event_note = calendar.note;
    }
    fn sort_events(&mut self) {
        self.events
            .sort_by(|a, b| a.end.cmp(&b.end).then_with(|| a.name.cmp(&b.name)));
    }
    fn receive(&mut self) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                Message::Progress(text) => self.status = text,
                Message::Refreshed(id, snapshots, elapsed) => {
                    self.busy = false;
                    if id != self.settings.active_id {
                        continue;
                    }
                    let mut error = self
                        .history
                        .as_mut()
                        .and_then(|h| h.save_for_profile(&snapshots, &id).err());
                    let name = ["genshin", "endfield", "hsr", "zzz"].iter().find_map(|g| {
                        snapshots
                            .iter()
                            .find(|s| s.game == *g && s.error.is_empty() && !s.nickname.is_empty())
                            .map(|s| s.nickname.clone())
                    });
                    if let Some(name) = name
                        && let Some(account) =
                            self.settings.accounts.iter_mut().find(|a| a.id == id)
                        && account.name != name
                    {
                        account.name = name;
                        if !self.save() {
                            error = Some(self.status.clone());
                        }
                    }
                    let failures = snapshots.iter().filter(|s| !s.error.is_empty()).count();
                    self.snapshots = snapshots;
                    self.status = error.unwrap_or_else(|| {
                        format!(
                            "Updated in {:.1}s · {failures} connection issue(s)",
                            elapsed.as_secs_f64()
                        )
                    });
                    if self.page == Page::History {
                        self.reload_history();
                    }
                }
                Message::Checked(id, results) => {
                    self.busy = false;
                    if id == self.settings.active_id {
                        self.status = format!(
                            "Check-in: {} / 4 confirmed",
                            results.iter().filter(|r| r.complete).count()
                        );
                        self.checks = results;
                    }
                }
                Message::Events(request, key, finished, result) => {
                    if request != self.event_request {
                        continue;
                    }
                    self.event_loading = !finished;
                    match result {
                        Ok(calendar) => {
                            if finished {
                                self.event_cache
                                    .insert(key, calendar.clone(), Instant::now());
                            }
                            self.show_calendar(calendar);
                        }
                        Err(error) => {
                            if self.events.is_empty() {
                                self.show_calendar(Calendar {
                                    events: vec![],
                                    region: self.event_region.clone(),
                                    note: error,
                                });
                            } else {
                                self.event_note = error;
                            }
                            self.next_events = Instant::now() + StdDuration::from_secs(60);
                        }
                    }
                }
            }
        }
    }
    fn connected(&self, game: &str) -> bool {
        self.settings.active().is_some_and(|a| {
            if game == "endfield" {
                !a.skport_token.is_empty()
            } else {
                !a.hoyo_id.is_empty() && !a.hoyo_token.is_empty()
            }
        })
    }

    fn restore_progress(&mut self) {
        self.snapshots.clear();
        if let Some(history) = &self.history
            && let Ok(mut saved) = history.latest_for_profile(&self.settings.active_id)
        {
            saved.retain(|s| self.connected(&s.game));
            saved.sort_by_key(|s| std::cmp::Reverse(s.observed_at));
            self.snapshots = saved;
        }
    }

    fn change_account(&mut self, id: String, ctx: &egui::Context) {
        if self.busy {
            return;
        }
        self.event_request += 1;
        self.event_loading = false;
        self.event_detail = None;
        self.settings.active_id = id;
        self.save();
        self.restore_progress();
        self.events.clear();
        self.checks.clear();
        self.clear_drafts();
        self.next_check = Instant::now();
        self.next_events = Instant::now();
        self.refresh(ctx);
    }
    fn clear_drafts(&mut self) {
        self.check_dialog_open = false;
        // Discard in-flight responses when saved connection details change.
        self.event_request += 1;
        self.event_loading = false;
        self.events.clear();
        self.event_detail = None;
        self.next_events = Instant::now();
        self.credential_id.clear();
        self.credential_token.clear();
        self.skport_token.clear();
        self.delete_confirmation = false;
    }
    fn reload_history(&mut self) {
        if !self
            .settings
            .accounts
            .iter()
            .any(|account| account.id == self.history_profile)
        {
            self.history_profile = self.settings.active_id.clone();
            for view in &mut self.history_views {
                view.page = 0;
            }
        }
        for index in 0..2 {
            self.reload_history_table(index);
        }
    }
    fn reload_history_table(&mut self, index: usize) {
        let weekly = index == 1;
        let table = &mut self.history_views[index];
        if self.demo {
            let profile_name = self
                .settings
                .accounts
                .iter()
                .find(|account| account.id == self.history_profile)
                .map(|account| account.name.clone())
                .unwrap_or_default();
            table.total = 24;
            table.set_rows(
                (table.page * table.size..((table.page + 1) * table.size).min(24))
                    .flat_map(|i| {
                        let profile_name = profile_name.clone();
                        sample_snapshots().into_iter().map(move |mut s| {
                            s.nickname = profile_name.clone();
                            s.observed_at -= Duration::days(i as i64 * if weekly { 7 } else { 1 });
                            (period(&s, weekly), s)
                        })
                    })
                    .collect(),
            );
        } else if let Some(history) = &self.history {
            match history.read_profile_periods(
                &self.history_profile,
                weekly,
                table.page,
                table.size,
            ) {
                Ok((rows, total)) => {
                    table.set_rows(rows);
                    table.total = total;
                }
                Err(error) => {
                    table.set_rows(Vec::new());
                    table.total = 0;
                    self.status = error;
                }
            }
        }
    }
}
impl eframe::App for TrackerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.prepare_capture(ctx);
        self.receive();
        if !self.demo && !self.busy && self.locked_error.is_empty() {
            if self.settings.active().is_some() {
                if Instant::now() >= self.next_refresh {
                    self.refresh(ctx);
                } else if self.settings.automatic_check_in && Instant::now() >= self.next_check {
                    self.check_in(ctx, false);
                }
            }
            if !self.event_loading
                && self.page == Page::Events
                && Instant::now() >= self.next_events
            {
                self.load_events(ctx);
            }
        }
        ctx.request_repaint_after(StdDuration::from_secs(60));
        if self.busy || self.event_loading {
            ctx.request_repaint_after(StdDuration::from_millis(250));
        }
        self.render_shell(ctx);
        self.flush_appearance(ctx);
        self.show_check_dialog(ctx);
        widgets::system_click_cursor(ctx);
        self.capture_frame(ctx);
    }
}
fn assets() -> PathBuf {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("assets")));
    if let Some(path) = beside.filter(|p| p.exists()) {
        path
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
    }
}
fn open_link(url: &str) {
    if reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "https") {
        let _ = webbrowser::open(url);
    }
}

fn game_image(ui: &egui::Ui, game: &str, side: f32) -> egui::Image<'static> {
    let (uri, bytes): (&str, &[u8]) = match game {
        "genshin" => (
            "bytes://genshin",
            include_bytes!("../assets/genshin-logo.png"),
        ),
        "hsr" => ("bytes://hsr", include_bytes!("../assets/hsr-logo.png")),
        "zzz" => ("bytes://zzz", include_bytes!("../assets/zzz-logo.png")),
        _ => (
            "bytes://endfield",
            include_bytes!("../assets/endfield-logo.png"),
        ),
    };
    crate::artwork::ui_image(ui, uri, bytes, Vec2::splat(side))
}
fn refresh_interval(minutes: u32) -> String {
    format!("{}h {:02}m", minutes / 60, minutes % 60)
}

fn week_label(period: &str) -> String {
    chrono::NaiveDate::parse_from_str(period, "%Y-%m-%d")
        .map(|d| {
            format!(
                "Week of {} – {}",
                d.format("%b %-d"),
                (d + Duration::days(7)).format("%b %-d")
            )
        })
        .unwrap_or_else(|_| period.into())
}
fn sample_snapshots() -> Vec<Snapshot> {
    GAMES
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let mut s = Snapshot::failure(g, "");
            s.nickname = "Sample account".into();
            s.region = "Asia".into();
            s.uid = "demo".into();
            s.resources = vec![Meter {
                label: [
                    "Original Resin",
                    "Trailblaze Power",
                    "Battery Charge",
                    "Sanity",
                ][i]
                    .into(),
                current: Some([126.0, 180.0, 132.0, 180.0][i]),
                maximum: Some([200.0, 300.0, 240.0, 240.0][i]),
            }];
            s.daily = vec![Meter {
                label: [
                    "Daily commissions",
                    "Daily training",
                    "Daily engagement",
                    "Daily activity",
                ][i]
                    .into(),
                current: Some([2.0, 500.0, 200.0, 100.0][i]),
                maximum: Some([4.0, 500.0, 400.0, 100.0][i]),
            }];
            if *g == "genshin" {
                s.daily.push(Meter {
                    label: "Extra reward".into(),
                    current: Some(0.0),
                    maximum: Some(1.0),
                });
            }
            s.weekly = vec![Meter {
                label: [
                    "Trounce Domain discounts",
                    "Echo of War",
                    "Notorious Hunt",
                    "Weekly activity",
                ][i]
                    .into(),
                current: Some(1.0),
                maximum: Some(3.0),
            }];
            s.full_at = Some(Utc::now() + Duration::hours(8));
            s
        })
        .collect()
}

#[cfg(test)]
#[path = "app/preview_tests.rs"]
mod preview_tests;
