#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod app;
mod artwork;
fn main() -> eframe::Result {
    let icon = artwork::window_icon(256);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_decorations(!cfg!(target_os = "windows"))
            .with_inner_size([1440.0, 960.0])
            .with_min_inner_size([480.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Chinaslop Tracker",
        options,
        Box::new(|cc| Ok(Box::new(app::TrackerApp::new(cc)))),
    )
}
