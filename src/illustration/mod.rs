pub mod compile;
pub mod rig;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use eframe::egui::{self, Pos2, Rect};

use crate::model::Destination;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SceneId {
    OverviewHero,
    Scanning,
    Results,
    Cleaned,
    Empty,
}

impl SceneId {
    pub const ALL: [Self; 5] = [
        Self::OverviewHero,
        Self::Scanning,
        Self::Results,
        Self::Cleaned,
        Self::Empty,
    ];
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Illustration {
    Scene(SceneId),
    Character(Destination),
}

fn asset_source(illustration: Illustration, is_dark: bool) -> &'static str {
    match (illustration, is_dark) {
        (Illustration::Scene(SceneId::OverviewHero), false) => {
            include_str!("../../assets/illustrations/light/overview_hero.svg")
        }
        (Illustration::Scene(SceneId::OverviewHero), true) => {
            include_str!("../../assets/illustrations/dark/overview_hero.svg")
        }
        (Illustration::Scene(SceneId::Scanning), false) => {
            include_str!("../../assets/illustrations/light/scanning.svg")
        }
        (Illustration::Scene(SceneId::Scanning), true) => {
            include_str!("../../assets/illustrations/dark/scanning.svg")
        }
        (Illustration::Scene(SceneId::Results), false) => {
            include_str!("../../assets/illustrations/light/results.svg")
        }
        (Illustration::Scene(SceneId::Results), true) => {
            include_str!("../../assets/illustrations/dark/results.svg")
        }
        (Illustration::Scene(SceneId::Cleaned), false) => {
            include_str!("../../assets/illustrations/light/cleaned.svg")
        }
        (Illustration::Scene(SceneId::Cleaned), true) => {
            include_str!("../../assets/illustrations/dark/cleaned.svg")
        }
        (Illustration::Scene(SceneId::Empty), false) => {
            include_str!("../../assets/illustrations/light/empty.svg")
        }
        (Illustration::Scene(SceneId::Empty), true) => {
            include_str!("../../assets/illustrations/dark/empty.svg")
        }

        (Illustration::Character(Destination::Overview), false) => {
            include_str!("../../assets/icons/color/light/overview.svg")
        }
        (Illustration::Character(Destination::Overview), true) => {
            include_str!("../../assets/icons/color/dark/overview.svg")
        }
        (Illustration::Character(Destination::QuickClean), false) => {
            include_str!("../../assets/icons/color/light/quick_clean.svg")
        }
        (Illustration::Character(Destination::QuickClean), true) => {
            include_str!("../../assets/icons/color/dark/quick_clean.svg")
        }
        (Illustration::Character(Destination::JunkFiles), false) => {
            include_str!("../../assets/icons/color/light/junk_files.svg")
        }
        (Illustration::Character(Destination::JunkFiles), true) => {
            include_str!("../../assets/icons/color/dark/junk_files.svg")
        }
        (Illustration::Character(Destination::Browser), false) => {
            include_str!("../../assets/icons/color/light/browser.svg")
        }
        (Illustration::Character(Destination::Browser), true) => {
            include_str!("../../assets/icons/color/dark/browser.svg")
        }
        (Illustration::Character(Destination::Duplicates), false) => {
            include_str!("../../assets/icons/color/light/duplicates.svg")
        }
        (Illustration::Character(Destination::Duplicates), true) => {
            include_str!("../../assets/icons/color/dark/duplicates.svg")
        }
        (Illustration::Character(Destination::Photos), false) => {
            include_str!("../../assets/icons/color/light/photos.svg")
        }
        (Illustration::Character(Destination::Photos), true) => {
            include_str!("../../assets/icons/color/dark/photos.svg")
        }
        (Illustration::Character(Destination::Applications), false) => {
            include_str!("../../assets/icons/color/light/applications.svg")
        }
        (Illustration::Character(Destination::Applications), true) => {
            include_str!("../../assets/icons/color/dark/applications.svg")
        }
        (Illustration::Character(Destination::Startup), false) => {
            include_str!("../../assets/icons/color/light/startup.svg")
        }
        (Illustration::Character(Destination::Startup), true) => {
            include_str!("../../assets/icons/color/dark/startup.svg")
        }
        (Illustration::Character(Destination::System), false) => {
            include_str!("../../assets/icons/color/light/system_monitor.svg")
        }
        (Illustration::Character(Destination::System), true) => {
            include_str!("../../assets/icons/color/dark/system_monitor.svg")
        }
        (Illustration::Character(Destination::Statistics), false) => {
            include_str!("../../assets/icons/color/light/statistics.svg")
        }
        (Illustration::Character(Destination::Statistics), true) => {
            include_str!("../../assets/icons/color/dark/statistics.svg")
        }
        (Illustration::Character(Destination::Settings), false) => {
            include_str!("../../assets/icons/color/light/settings.svg")
        }
        (Illustration::Character(Destination::Settings), true) => {
            include_str!("../../assets/icons/color/dark/settings.svg")
        }
    }
}

type IllustrationCache =
    Mutex<HashMap<(Illustration, bool), std::sync::Arc<[compile::CompiledLayer]>>>;

static CACHE: OnceLock<IllustrationCache> = OnceLock::new();

pub fn get_compiled_layers(
    illustration: Illustration,
    is_dark: bool,
) -> std::sync::Arc<[compile::CompiledLayer]> {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut lock = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(layers) = lock.get(&(illustration, is_dark)) {
        return layers.clone();
    }
    let src = asset_source(illustration, is_dark);
    let compiled: std::sync::Arc<[compile::CompiledLayer]> =
        compile::compile_svg(src).unwrap_or_default().into();
    lock.insert((illustration, is_dark), compiled.clone());
    compiled
}

/// Convenience helper to draw a static character illustration into `rect`.
pub fn draw_character(ui: &mut egui::Ui, rect: Rect, destination: Destination, is_dark: bool) {
    draw(
        ui,
        rect,
        Illustration::Character(destination),
        0.0,
        0.0,
        true,
        is_dark,
    );
}

pub fn draw(
    ui: &mut egui::Ui,
    rect: Rect,
    illustration: Illustration,
    progress: f32,
    time_seconds: f32,
    reduce_motion: bool,
    is_dark: bool,
) {
    if !rect.is_positive() {
        return;
    }

    let layers = get_compiled_layers(illustration, is_dark);
    if layers.is_empty() {
        return;
    }

    let (natural_width, natural_height) = match illustration {
        Illustration::Scene(_) => (480.0, 300.0),
        Illustration::Character(_) => (96.0, 96.0),
    };

    let scale_x = rect.width() / natural_width;
    let scale_y = rect.height() / natural_height;
    let base_scale = scale_x.min(scale_y);
    if base_scale <= 0.0 {
        return;
    }

    let origin = Pos2::new(
        rect.min.x + (rect.width() - natural_width * base_scale) * 0.5,
        rect.min.y + (rect.height() - natural_height * base_scale) * 0.5,
    );

    for layer in layers.iter() {
        let (layer_offset, rot, layer_scale, opacity) =
            rig::layer_transform(&layer.id, time_seconds, progress, reduce_motion);

        let mut transformed_mesh = layer.mesh.clone();
        let pivot = if layer.bounds.is_positive() {
            layer.bounds.center()
        } else {
            Pos2::ZERO
        };

        let has_rotation = rot.abs() > 1e-4;
        let has_scale = (layer_scale - 1.0).abs() > 1e-4;
        let (cos, sin) = if has_rotation {
            (rot.cos(), rot.sin())
        } else {
            (1.0, 0.0)
        };

        for v in &mut transformed_mesh.vertices {
            let rel_x = v.pos.x - pivot.x;
            let rel_y = v.pos.y - pivot.y;

            let (rx, ry) = if has_rotation {
                (rel_x * cos - rel_y * sin, rel_x * sin + rel_y * cos)
            } else {
                (rel_x, rel_y)
            };

            let (sx, sy) = if has_scale {
                (rx * layer_scale, ry * layer_scale)
            } else {
                (rx, ry)
            };

            let local_x = pivot.x + sx + layer_offset.x;
            let local_y = pivot.y + sy + layer_offset.y;

            v.pos = Pos2::new(
                origin.x + local_x * base_scale,
                origin.y + local_y * base_scale,
            );

            if opacity < 0.999 {
                v.color = v.color.gamma_multiply(opacity.clamp(0.0, 1.0));
            }
        }

        ui.painter().add(transformed_mesh);
    }
}
