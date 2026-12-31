//! The icon of the game (`assets/brand`), where a screen says the game's name.

use egui::{ColorImage, Id, Image, Response, TextureHandle, TextureOptions, Ui, Vec2};

use crate::tokens::radius;

/// The icon, a square of `side` points. It says nothing the name beside it does not.
pub fn icon(ui: &mut Ui, side: f32) -> Response {
    // Drawn at the size it shows: shrunk by the graphics card, the thin line would break.
    let px = (side * ui.ctx().pixels_per_point()).round().max(1.0) as u32;
    let id = Id::unique(("brand-icon", px));
    let kept = ui.data(|d| d.get_temp::<TextureHandle>(id));
    let texture = kept.unwrap_or_else(|| {
        let bytes = include_bytes!("../../../assets/brand/icon-256.png");
        let icon = image::load_from_memory(bytes).expect("the icon is a PNG");
        let icon = icon.resize_exact(px, px, image::imageops::FilterType::Lanczos3);
        let size = [px as usize; 2];
        let image = ColorImage::from_rgba_unmultiplied(size, icon.to_rgba8().as_raw());
        let t = ui
            .ctx()
            .load_texture("brand-icon", image, TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    ui.add(Image::new((texture.id(), Vec2::splat(side))).corner_radius(radius::MD))
}
