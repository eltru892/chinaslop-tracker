//! Resample original artwork once at its physical display size, rather than shrinking
//! a large texture with the GPU's bilinear sampler on every frame.
use eframe::egui;
use image::{
    RgbaImage,
    imageops::{self, FilterType},
};

pub fn raster(bytes: &[u8], size: [u32; 2], trim: bool) -> RgbaImage {
    let mut source = image::load_from_memory(bytes)
        .expect("Valid bundled artwork")
        .to_rgba8();
    if trim {
        let mut bounds = (source.width(), source.height(), 0, 0);
        for (x, y, pixel) in source.enumerate_pixels() {
            if pixel[3] > 8 {
                bounds = (
                    bounds.0.min(x),
                    bounds.1.min(y),
                    bounds.2.max(x),
                    bounds.3.max(y),
                );
            }
        }
        if bounds.0 <= bounds.2 && bounds.1 <= bounds.3 {
            source = imageops::crop_imm(
                &source,
                bounds.0,
                bounds.1,
                bounds.2 - bounds.0 + 1,
                bounds.3 - bounds.1 + 1,
            )
            .to_image();
        }
    }
    let scale =
        (size[0] as f32 / source.width() as f32).min(size[1] as f32 / source.height() as f32);
    let width = (source.width() as f32 * scale).round().max(1.0) as u32;
    let height = (source.height() as f32 * scale).round().max(1.0) as u32;
    // Filter premultiplied color so transparent edge pixels cannot create halos.
    let mut linear = image::DynamicImage::ImageRgba8(source).to_rgba32f();
    for pixel in linear.pixels_mut() {
        for channel in 0..3 {
            pixel[channel] *= pixel[3];
        }
    }
    // Area-average large reductions first. Lanczos then handles the final 2:1
    // reduction without expensive full-resolution filtering during startup.
    if width.saturating_mul(2) < linear.width() && height.saturating_mul(2) < linear.height() {
        // thumbnail's integer rounding is unsuitable for normalized float channels.
        let premultiplied = image::DynamicImage::ImageRgba32F(linear).to_rgba16();
        linear = image::DynamicImage::ImageRgba16(imageops::thumbnail(
            &premultiplied,
            width * 2,
            height * 2,
        ))
        .to_rgba32f();
    }
    let mut filtered = imageops::resize(&linear, width, height, FilterType::Lanczos3);
    for pixel in filtered.pixels_mut() {
        let alpha = pixel[3].clamp(0.0, 1.0);
        for channel in 0..3 {
            pixel[channel] = if alpha > 0.0 {
                (pixel[channel] / alpha).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        pixel[3] = alpha;
    }
    let filtered = image::DynamicImage::ImageRgba32F(filtered).to_rgba8();
    let mut target = RgbaImage::new(size[0], size[1]);
    imageops::overlay(
        &mut target,
        &filtered,
        ((size[0] - width) / 2).into(),
        ((size[1] - height) / 2).into(),
    );
    target
}

pub fn ui_image(ui: &egui::Ui, name: &str, bytes: &[u8], size: egui::Vec2) -> egui::Image<'static> {
    let pixels = [
        (size.x * ui.ctx().pixels_per_point())
            .round()
            .clamp(1.0, 1024.0) as u32,
        (size.y * ui.ctx().pixels_per_point())
            .round()
            .clamp(1.0, 1024.0) as u32,
    ];
    let key = egui::Id::new(("artwork-at-display-size", name, pixels));
    let cached = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(key));
    let texture = cached.unwrap_or_else(|| {
        let image = raster(bytes, pixels, false);
        let texture = ui.ctx().load_texture(
            name,
            egui::ColorImage::from_rgba_unmultiplied(
                [pixels[0] as usize, pixels[1] as usize],
                image.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(key, texture.clone()));
        texture
    });
    egui::Image::new((texture.id(), size)).fit_to_exact_size(size)
}

/// A face-focused application badge remains readable at taskbar sizes.
pub fn app_icon(pixels: u32) -> RgbaImage {
    let source = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .expect("Valid bundled logo")
        .to_rgba8();
    let side = (source.height() as f32 * 0.78).round() as u32;
    let left = (source.width() as f32 * 0.20).round() as u32;
    let top = source.height() - side;
    let cropped = imageops::crop_imm(&source, left, top, side, side).to_image();
    let mut encoded = std::io::Cursor::new(Vec::new());
    cropped
        .write_to(&mut encoded, image::ImageFormat::Png)
        .expect("Encode icon crop");
    let foreground = raster(encoded.get_ref(), [pixels, pixels], false);
    let mut badge = RgbaImage::new(pixels, pixels);
    let radius = (pixels as f32 * 0.18).max(3.0);
    for (x, y, target) in badge.enumerate_pixels_mut() {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let cx = px.clamp(radius, pixels as f32 - radius);
        let cy = py.clamp(radius, pixels as f32 - radius);
        let coverage =
            (radius + 0.5 - ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()).clamp(0.0, 1.0);
        let source = foreground.get_pixel(x, y);
        let alpha = source[3] as f32 / 255.0;
        for (channel, background) in [21.0, 27.0, 42.0].iter().enumerate() {
            target[channel] =
                (source[channel] as f32 * alpha + background * (1.0 - alpha)).round() as u8;
        }
        target[3] = (coverage * 255.0).round() as u8;
    }
    badge
}

pub fn window_icon(pixels: u32) -> egui::IconData {
    let image = app_icon(pixels);
    egui::IconData {
        rgba: image.into_raw(),
        width: pixels,
        height: pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icon_frames_have_exact_pixel_sizes_and_transparent_corners() {
        for size in [16, 28, 32, 56, 84, 112, 256] {
            let image = app_icon(size);
            assert_eq!(image.dimensions(), (size, size));
            assert_eq!(image.get_pixel(0, 0)[3], 0);
            assert!(image.pixels().any(|pixel| pixel[3] == 255));
        }
    }
}
