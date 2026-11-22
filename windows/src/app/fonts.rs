//! Real font weights matching the web UI's Segoe UI fallback on Windows.
use eframe::egui;

pub fn semibold() -> egui::FontFamily {
    egui::FontFamily::Name("ui-semibold".into())
}
pub fn bold() -> egui::FontFamily {
    egui::FontFamily::Name("ui-bold".into())
}
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&egui::FontFamily::Proportional].clone();
    for (family, file) in [
        (egui::FontFamily::Proportional, "segoeui.ttf"),
        (semibold(), "seguisb.ttf"),
        (bold(), "segoeuib.ttf"),
    ] {
        let mut faces = fallback.clone();
        if let Some(root) = std::env::var_os("WINDIR")
            && let Ok(bytes) =
                std::fs::read(std::path::PathBuf::from(root).join("Fonts").join(file))
        {
            fonts
                .font_data
                .insert(file.into(), egui::FontData::from_owned(bytes).into());
            faces.insert(0, file.into());
        }
        // Always register named families, including on non-Windows preview hosts.
        fonts.families.insert(family, faces);
    }
    ctx.set_fonts(fonts);
}
