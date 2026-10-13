//! Vector icon set.
//!
//! Every icon ships as SVG source under `assets/icons/svg` and is parsed once at
//! first use into stroke geometry (see [`crate::vector`]). Painting scales that
//! geometry to the requested rectangle and tints it, so the same icon is crisp at
//! 16 px in the rail and at 30 px in a heading, on any display density, and no
//! raster asset or texture upload is involved.

use std::sync::OnceLock;

use eframe::egui::{self, Color32, Rect};

use crate::model::Destination;
use crate::theme::Appearance;
use crate::vector::VectorIcon;

/// The parsed icon set for this process.
pub fn set() -> &'static IconSet {
    static SET: OnceLock<IconSet> = OnceLock::new();
    SET.get_or_init(IconSet::parse)
}

/// Embedded SVG source for one navigation destination.
pub fn asset_source(destination: Destination) -> &'static str {
    match destination {
        Destination::Overview => include_str!("../assets/icons/svg/overview.svg"),
        Destination::QuickClean => include_str!("../assets/icons/svg/quick_clean.svg"),
        Destination::JunkFiles => include_str!("../assets/icons/svg/junk_files.svg"),
        Destination::Browser => include_str!("../assets/icons/svg/browser.svg"),
        Destination::Duplicates => include_str!("../assets/icons/svg/duplicates.svg"),
        Destination::Photos => include_str!("../assets/icons/svg/photos.svg"),
        Destination::Applications => include_str!("../assets/icons/svg/applications.svg"),
        Destination::Startup => include_str!("../assets/icons/svg/startup.svg"),
        Destination::System => include_str!("../assets/icons/svg/system_monitor.svg"),
        Destination::Statistics => include_str!("../assets/icons/svg/statistics.svg"),
        Destination::Settings => include_str!("../assets/icons/svg/settings.svg"),
    }
}

/// Embedded SVG source for the brand mark.
pub fn brand_source() -> &'static str {
    include_str!("../assets/icons/svg/brand_maccare.svg")
}

/// Embedded SVG sources for the appearance selector and accents.
pub fn accent_sources() -> [&'static str; 3] {
    [
        include_str!("../assets/icons/svg/sun.svg"),
        include_str!("../assets/icons/svg/moon.svg"),
        include_str!("../assets/icons/svg/spark.svg"),
    ]
}

/// Small single-colour glyphs used inside cards, chips and badges. They replace
/// emoji text, which has no guaranteed font coverage and rendered as empty boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Compass,
    Flame,
    Cpu,
    Memory,
    Disk,
    Cache,
    Logs,
    Download,
    Folder,
    Desktop,
    Camera,
    UserApps,
    Bolt,
    Search,
    Shield,
    Gear,
    Broom,
    Globe,
    Rocket,
}

impl Glyph {
    pub const ALL: [Glyph; 19] = [
        Glyph::Compass,
        Glyph::Flame,
        Glyph::Cpu,
        Glyph::Memory,
        Glyph::Disk,
        Glyph::Cache,
        Glyph::Logs,
        Glyph::Download,
        Glyph::Folder,
        Glyph::Desktop,
        Glyph::Camera,
        Glyph::UserApps,
        Glyph::Bolt,
        Glyph::Search,
        Glyph::Shield,
        Glyph::Gear,
        Glyph::Broom,
        Glyph::Globe,
        Glyph::Rocket,
    ];

    /// Embedded SVG source for this glyph.
    pub fn source(self) -> &'static str {
        match self {
            Glyph::Compass => include_str!("../assets/icons/glyphs/compass.svg"),
            Glyph::Flame => include_str!("../assets/icons/glyphs/flame.svg"),
            Glyph::Cpu => include_str!("../assets/icons/glyphs/cpu.svg"),
            Glyph::Memory => include_str!("../assets/icons/glyphs/memory.svg"),
            Glyph::Disk => include_str!("../assets/icons/glyphs/disk.svg"),
            Glyph::Cache => include_str!("../assets/icons/glyphs/cache.svg"),
            Glyph::Logs => include_str!("../assets/icons/glyphs/logs.svg"),
            Glyph::Download => include_str!("../assets/icons/glyphs/download.svg"),
            Glyph::Folder => include_str!("../assets/icons/glyphs/folder.svg"),
            Glyph::Desktop => include_str!("../assets/icons/glyphs/desktop.svg"),
            Glyph::Camera => include_str!("../assets/icons/glyphs/camera.svg"),
            Glyph::UserApps => include_str!("../assets/icons/glyphs/user_apps.svg"),
            Glyph::Bolt => include_str!("../assets/icons/glyphs/bolt.svg"),
            Glyph::Search => include_str!("../assets/icons/glyphs/search.svg"),
            Glyph::Shield => include_str!("../assets/icons/glyphs/shield.svg"),
            Glyph::Gear => include_str!("../assets/icons/glyphs/gear.svg"),
            Glyph::Broom => include_str!("../assets/icons/glyphs/broom.svg"),
            Glyph::Globe => include_str!("../assets/icons/glyphs/globe.svg"),
            Glyph::Rocket => include_str!("../assets/icons/glyphs/rocket.svg"),
        }
    }
}

/// Parsed vector icons, created once per process.
pub struct IconSet {
    icons: Vec<(Destination, VectorIcon)>,
    brand: VectorIcon,
    sun: VectorIcon,
    moon: VectorIcon,
    #[allow(dead_code)]
    spark: VectorIcon,
    glyphs: Vec<(Glyph, VectorIcon)>,
}

impl IconSet {
    fn parse() -> Self {
        let icons = Destination::ALL
            .iter()
            .map(|destination| {
                (
                    *destination,
                    source(asset_source(*destination), destination.title()),
                )
            })
            .collect();
        let [sun, moon, spark] = accent_sources();
        Self {
            icons,
            brand: source(brand_source(), "MacCare brand mark"),
            sun: source(sun, "sun"),
            moon: source(moon, "moon"),
            spark: source(spark, "spark"),
            glyphs: Glyph::ALL
                .iter()
                .map(|glyph| (*glyph, source(glyph.source(), &format!("{glyph:?}"))))
                .collect(),
        }
    }

    /// Vector geometry for one destination.
    pub fn vector(&self, destination: Destination) -> &VectorIcon {
        &self
            .icons
            .iter()
            .find(|(loaded, _)| *loaded == destination)
            .expect("every destination icon is parsed")
            .1
    }

    /// Vector geometry for one card glyph.
    pub fn glyph(&self, glyph: Glyph) -> &VectorIcon {
        &self
            .glyphs
            .iter()
            .find(|(loaded, _)| *loaded == glyph)
            .expect("every glyph is parsed")
            .1
    }

    pub fn brand(&self) -> &VectorIcon {
        &self.brand
    }

    #[allow(dead_code)]
    pub fn spark(&self) -> &VectorIcon {
        &self.spark
    }

    /// Icon that represents an appearance choice (system uses the monitor icon).
    pub fn appearance_icon(&self, appearance: Appearance) -> &VectorIcon {
        match appearance {
            Appearance::System => self.vector(Destination::System),
            Appearance::Light => &self.sun,
            Appearance::Dark => &self.moon,
        }
    }

    /// Paint one icon inside `rect`, tinted with `color`.
    pub fn paint(
        &self,
        painter: &egui::Painter,
        destination: Destination,
        rect: Rect,
        color: Color32,
    ) {
        self.vector(destination).paint(painter, rect, color);
    }

    /// Allocate a square and paint one icon into it, returning the response.
    #[allow(dead_code)]
    pub fn image(
        &self,
        ui: &mut egui::Ui,
        destination: Destination,
        size: f32,
        color: Color32,
    ) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
        self.paint(ui.painter(), destination, rect, color);
        response
    }

    /// Allocate a square and paint the brand mark into it.
    pub fn brand_image(&self, ui: &mut egui::Ui, size: f32, color: Color32) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
        self.brand().paint(ui.painter(), rect, color);
        response
    }
}

fn source(text: &str, name: &str) -> VectorIcon {
    VectorIcon::parse(text)
        .unwrap_or_else(|error| panic!("embedded icon {name} does not parse: {error}"))
}
