//! Monochrome navigation icons.
//!
//! Icons are white strokes on transparent PNGs and are tinted at draw time, so a
//! single texture per destination serves both the default ink and the selected
//! white-on-blue state. SVG sources and the rasterizer live in `assets/icons/svg`
//! and `tools/svgtopng.swift`; `navigation_icon_assets_decode_to_white_rgba`
//! guards the embedded bytes.

use eframe::egui;

use crate::model::Destination;

/// Rasterized icon edge length in pixels (drawn at 16-30 logical points).
pub const ICON_PIXELS: usize = 96;

const FULL_UV: egui::Rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));

/// Embedded PNG bytes for one navigation destination.
pub fn asset_bytes(destination: Destination) -> &'static [u8] {
    match destination {
        Destination::Overview => include_bytes!("../assets/icons/png/overview.png"),
        Destination::QuickClean => include_bytes!("../assets/icons/png/quick_clean.png"),
        Destination::JunkFiles => include_bytes!("../assets/icons/png/junk_files.png"),
        Destination::Browser => include_bytes!("../assets/icons/png/browser.png"),
        Destination::Duplicates => include_bytes!("../assets/icons/png/duplicates.png"),
        Destination::Photos => include_bytes!("../assets/icons/png/photos.png"),
        Destination::Applications => include_bytes!("../assets/icons/png/applications.png"),
        Destination::Startup => include_bytes!("../assets/icons/png/startup.png"),
        Destination::System => include_bytes!("../assets/icons/png/system_monitor.png"),
        Destination::Statistics => include_bytes!("../assets/icons/png/statistics.png"),
        Destination::Settings => include_bytes!("../assets/icons/png/settings.png"),
    }
}

/// Embedded brand mark for the sidebar header and the overview hero.
pub fn brand_bytes() -> &'static [u8] {
    include_bytes!("../assets/icons/png/brand_maccare.png")
}

/// Decoded icon textures, created once per egui context.
#[derive(Clone)]
pub struct IconSet {
    icons: Vec<(Destination, egui::TextureHandle)>,
    brand: egui::TextureHandle,
}

impl IconSet {
    /// Upload every embedded icon to the given context.
    pub fn load(ctx: &egui::Context) -> Self {
        let icons = Destination::ALL
            .iter()
            .map(|destination| {
                let texture = ctx.load_texture(
                    format!("maccare-icon-{}", destination.title()),
                    decode(asset_bytes(*destination), destination.title()),
                    egui::TextureOptions::LINEAR,
                );
                (*destination, texture)
            })
            .collect();
        let brand = ctx.load_texture(
            "maccare-brand",
            decode(brand_bytes(), "MacCare"),
            egui::TextureOptions::LINEAR,
        );
        Self { icons, brand }
    }

    pub fn texture(&self, destination: Destination) -> &egui::TextureHandle {
        &self
            .icons
            .iter()
            .find(|(loaded, _)| *loaded == destination)
            .expect("every destination icon is loaded")
            .1
    }

    pub fn brand(&self) -> &egui::TextureHandle {
        &self.brand
    }

    /// Paint one icon inside `rect`, multiplied by `tint`.
    pub fn paint(
        &self,
        painter: &egui::Painter,
        destination: Destination,
        rect: egui::Rect,
        tint: egui::Color32,
    ) {
        painter.image(self.texture(destination).id(), rect, FULL_UV, tint);
    }
}

fn decode(bytes: &[u8], name: &str) -> egui::ColorImage {
    let decoded = image::load_from_memory(bytes)
        .unwrap_or_else(|error| panic!("embedded icon {name} does not decode: {error}"));
    let rgba = decoded.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    assert_eq!(
        size,
        [ICON_PIXELS, ICON_PIXELS],
        "embedded icon {name} must be {ICON_PIXELS}px square"
    );
    egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())
}
