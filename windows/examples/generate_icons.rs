//! Regenerate Windows ICO frames directly from the original, without serial resizing.
#[allow(dead_code)]
#[path = "../src/artwork.rs"]
mod artwork;
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let sizes = [16_u32, 20, 24, 32, 40, 48, 64, 96, 128, 192, 256];
    let mut frames = Vec::new();
    let preview = Path::new(env!("CARGO_MANIFEST_DIR")).join("artifacts/icon-preview");
    fs::create_dir_all(&preview)?;
    for size in sizes {
        let image = artwork::app_icon(size);
        assert_eq!(image.dimensions(), (size, size));
        assert_eq!(image.get_pixel(0, 0)[3], 0);
        assert!(
            image.pixels().filter(|pixel| pixel[3] > 200).count() > (size * size * 8 / 10) as usize
        );
        image.save(preview.join(format!("icon-{size}.png")))?;
        if size == 256 {
            image.save(root.join("app-icon.png"))?;
        }
        let mut png = Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png)?;
        frames.push(png.into_inner());
    }
    let mut icon = fs::File::create(root.join("app.ico"))?;
    for word in [0_u16, 1, sizes.len() as u16] {
        icon.write_all(&word.to_le_bytes())?;
    }
    let mut offset = 6 + sizes.len() as u32 * 16;
    for (size, frame) in sizes.iter().zip(&frames) {
        let dimension = if *size == 256 { 0 } else { *size as u8 };
        icon.write_all(&[dimension, dimension, 0, 0])?;
        icon.write_all(&1_u16.to_le_bytes())?;
        icon.write_all(&32_u16.to_le_bytes())?;
        icon.write_all(&(frame.len() as u32).to_le_bytes())?;
        icon.write_all(&offset.to_le_bytes())?;
        offset += frame.len() as u32;
    }
    for frame in frames {
        icon.write_all(&frame)?;
    }
    Ok(())
}
