//! Palettes, appearance preference and animated palette transitions.

use serde::{Deserialize, Serialize};

/// The appearance the user asked for; `System` follows macOS.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    Light,
    System,
    Dark,
}

impl Appearance {
    #[cfg(feature = "legacy-egui")]
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    /// Turkish label shown in the settings screen.
    pub const fn title(self) -> &'static str {
        match self {
            Self::System => "Sistem",
            Self::Light => "Açık",
            Self::Dark => "Koyu",
        }
    }

    /// Resolve to a concrete palette.
    #[cfg(feature = "legacy-egui")]
    pub const fn palette(self, system_is_dark: bool) -> Palette {
        match self {
            Self::Light => LIGHT_PALETTE,
            Self::Dark => DARK_PALETTE,
            Self::System if system_is_dark => DARK_PALETTE,
            Self::System => LIGHT_PALETTE,
        }
    }
}

#[cfg(feature = "legacy-egui")]
mod legacy {
    use std::cell::Cell;

    use eframe::egui::{self, Color32, CornerRadius, Stroke, Theme, ThemePreference, Visuals};

    use crate::motion;

    /// One complete surface and ink palette.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Palette {
        pub background: Color32,
        pub sidebar: Color32,
        pub card: Color32,
        pub border: Color32,
        pub text: Color32,
        pub muted: Color32,
        pub accent: Color32,
        pub on_accent: Color32,
        pub chip_hover: Color32,
        pub selection: Color32,
        pub warn: Color32,
        pub faint: Color32,
    }

    /// Warm flat light palette.
    pub const LIGHT_PALETTE: Palette = Palette {
        background: Color32::from_rgb(255, 248, 236),
        sidebar: Color32::from_rgb(255, 233, 199),
        card: Color32::from_rgb(255, 255, 255),
        border: Color32::from_rgb(44, 52, 66),
        text: Color32::from_rgb(44, 52, 66),
        muted: Color32::from_rgb(105, 117, 133),
        accent: Color32::from_rgb(255, 107, 107),
        on_accent: Color32::from_rgb(44, 52, 66),
        chip_hover: Color32::from_rgb(255, 224, 178),
        selection: Color32::from_rgb(255, 216, 168),
        warn: Color32::from_rgb(155, 99, 21),
        faint: Color32::from_rgb(255, 243, 223),
    };

    /// Warm flat dark palette.
    pub const DARK_PALETTE: Palette = Palette {
        background: Color32::from_rgb(30, 34, 48),
        sidebar: Color32::from_rgb(23, 27, 38),
        card: Color32::from_rgb(38, 43, 61),
        border: Color32::from_rgb(72, 82, 110),
        text: Color32::from_rgb(244, 239, 230),
        muted: Color32::from_rgb(158, 171, 192),
        accent: Color32::from_rgb(255, 126, 126),
        on_accent: Color32::from_rgb(30, 34, 48),
        chip_hover: Color32::from_rgb(47, 54, 76),
        selection: Color32::from_rgb(59, 68, 96),
        warn: Color32::from_rgb(255, 206, 84),
        faint: Color32::from_rgb(26, 30, 43),
    };

    impl Palette {
        /// Whether this palette is a dark one (used for egui's base style).
        pub const fn is_dark(self) -> bool {
            (self.background.r() as u32 * 299
                + self.background.g() as u32 * 587
                + self.background.b() as u32 * 114)
                / 1000
                < 128
        }

        /// Blend two palettes channel by channel (used by the fade animation).
        pub fn lerp(from: Self, to: Self, t: f32) -> Self {
            let blend = |from: Color32, to: Color32| motion::lerp_color(from, to, t);
            Self {
                background: blend(from.background, to.background),
                sidebar: blend(from.sidebar, to.sidebar),
                card: blend(from.card, to.card),
                border: blend(from.border, to.border),
                text: blend(from.text, to.text),
                muted: blend(from.muted, to.muted),
                accent: blend(from.accent, to.accent),
                on_accent: blend(from.on_accent, to.on_accent),
                chip_hover: blend(from.chip_hover, to.chip_hover),
                selection: blend(from.selection, to.selection),
                warn: blend(from.warn, to.warn),
                faint: blend(from.faint, to.faint),
            }
        }
    }

    thread_local! {
        /// The palette the UI thread renders with; set once per frame before drawing.
        static ACTIVE: Cell<Palette> = const { Cell::new(LIGHT_PALETTE) };
    }

    /// Select the palette used by the colour accessors below.
    pub fn set_palette(palette: Palette) {
        ACTIVE.with(|active| active.set(palette));
    }

    /// The currently active palette.
    pub fn palette() -> Palette {
        ACTIVE.with(Cell::get)
    }

    pub fn background() -> Color32 {
        palette().background
    }

    pub fn sidebar() -> Color32 {
        palette().sidebar
    }

    pub fn text() -> Color32 {
        palette().text
    }

    pub fn muted() -> Color32 {
        palette().muted
    }

    pub fn accent() -> Color32 {
        palette().accent
    }

    pub fn on_accent() -> Color32 {
        palette().on_accent
    }

    pub fn chip_hover() -> Color32 {
        palette().chip_hover
    }

    pub fn warn() -> Color32 {
        palette().warn
    }

    /// Primary coral accent color for warm flat vector illustrations, buttons, and badges.
    pub const CORAL: Color32 = Color32::from_rgb(255, 107, 107);
    /// Primary secondary accent colors for warm flat vector illustrations and charts.
    #[allow(dead_code)]
    pub const MINT: Color32 = Color32::from_rgb(78, 205, 196);
    /// Sunflower accent color for warnings, cleanable highlights, and dynamic rings.
    #[allow(dead_code)]
    pub const SUNFLOWER: Color32 = Color32::from_rgb(255, 195, 56);
    /// Peach accent color for warm flat vector illustrations and badges.
    #[allow(dead_code)]
    pub const PEACH: Color32 = Color32::from_rgb(255, 167, 112);

    /// Coral accent color used in vector illustrations and badges.
    pub fn coral() -> Color32 {
        CORAL
    }

    /// Mint accent color used in vector illustrations and status indicators.
    #[allow(dead_code)]
    pub fn mint() -> Color32 {
        MINT
    }

    /// Sunflower accent color used in vector illustrations and chart bars.
    #[allow(dead_code)]
    pub fn sunflower() -> Color32 {
        SUNFLOWER
    }

    /// Peach accent color used in vector illustrations.
    #[allow(dead_code)]
    pub fn peach() -> Color32 {
        PEACH
    }

    /// Apply a palette to an egui context.
    ///
    /// Both theme slots receive the same visuals so a macOS theme flip can never
    /// swap in egui's default style behind our back. `Appearance::System` resolves
    /// the palette beforehand; the fade animation passes intermediate palettes here.
    pub fn configure(ctx: &egui::Context, palette: Palette) {
        let dark = palette.is_dark();
        let mut visuals = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = palette.background;
        visuals.window_fill = palette.card;
        visuals.window_stroke = Stroke::new(1.0, palette.border);
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.extreme_bg_color = palette.card;
        visuals.faint_bg_color = palette.faint;
        visuals.override_text_color = Some(palette.text);
        visuals.hyperlink_color = palette.accent;
        visuals.selection.bg_fill = palette.selection;
        visuals.selection.stroke = Stroke::new(1.0, palette.text);
        for widget in [
            &mut visuals.widgets.noninteractive,
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.bg_stroke = Stroke::new(1.0, palette.border);
            widget.fg_stroke = Stroke::new(1.0, palette.text);
        }
        visuals.widgets.inactive.weak_bg_fill = palette.faint;
        visuals.widgets.hovered.weak_bg_fill = palette.chip_hover;
        visuals.widgets.hovered.bg_fill = palette.chip_hover;
        visuals.widgets.open.weak_bg_fill = palette.chip_hover;
        // `active.bg_fill` also drives checked checkboxes and the widget text used by
        // `strong()`; keeping it light (or dark) keeps strong text readable.
        visuals.widgets.active.bg_fill = palette.chip_hover;
        visuals.widgets.active.weak_bg_fill = palette.chip_hover;
        ctx.set_theme(if dark {
            ThemePreference::Dark
        } else {
            ThemePreference::Light
        });
        ctx.set_visuals_of(Theme::Light, visuals.clone());
        ctx.set_visuals_of(Theme::Dark, visuals);
        configure_fonts(ctx);
    }

    /// Configure custom brand fonts (Plus Jakarta Sans and Space Grotesk) matching Stitch web dashboard.
    pub fn configure_fonts(ctx: &egui::Context) {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "PlusJakartaSans".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/fonts/PlusJakartaSans.ttf"
            ))),
        );
        fonts.font_data.insert(
            "SpaceGrotesk".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/fonts/SpaceGrotesk.ttf"
            ))),
        );

        if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            prop.insert(0, "PlusJakartaSans".to_owned());
        }
        if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            mono.insert(0, "SpaceGrotesk".to_owned());
        }

        ctx.set_fonts(fonts);
    }

    /// Native window backdrop so pre-paint frames never show eframe's dark default.
    pub fn clear_color() -> [f32; 4] {
        palette().background.to_normalized_gamma_f32()
    }

    /// Create a consistent rounded surface for cards.
    pub fn card() -> egui::Frame {
        let palette = palette();
        let shadow_color = if palette.is_dark() {
            Color32::from_rgba_unmultiplied(15, 18, 25, 120)
        } else {
            Color32::from_rgba_unmultiplied(44, 52, 66, 120)
        };
        egui::Frame::new()
            .fill(palette.card)
            .stroke(Stroke::new(2.0, palette.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(16))
            .shadow(egui::Shadow {
                offset: [3, 3],
                blur: 0,
                spread: 0,
                color: shadow_color,
            })
    }

    /// Shows a [`card`] that always spans the full width offered by its parent, so
    /// stacked cards share one width instead of shrinking to their content.
    pub fn card_show<R>(
        ui: &mut egui::Ui,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<R> {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
    }

    /// Animates between palettes so an appearance change fades instead of snapping.
    #[derive(Clone, Copy, Debug)]
    pub struct PaletteTransition {
        from: Palette,
        current: Palette,
        target: Palette,
        elapsed: f32,
    }

    impl PaletteTransition {
        pub fn new(palette: Palette) -> Self {
            Self {
                from: palette,
                current: palette,
                target: palette,
                elapsed: motion::PALETTE_FADE_SECONDS,
            }
        }

        /// Point the transition at a new palette, restarting the fade if it differs.
        pub fn set_target(&mut self, target: Palette) {
            if target != self.target {
                self.from = self.current;
                self.target = target;
                self.elapsed = 0.0;
            }
        }

        /// Advance the fade and report whether another frame is needed.
        pub fn advance(&mut self, delta_seconds: f32) -> bool {
            if self.current == self.target {
                return false;
            }
            self.elapsed += delta_seconds.max(0.0);
            let progress = (self.elapsed / motion::PALETTE_FADE_SECONDS).clamp(0.0, 1.0);
            self.current = Palette::lerp(self.from, self.target, motion::ease_out_cubic(progress));
            if progress >= 1.0 {
                self.current = self.target;
                false
            } else {
                true
            }
        }

        pub fn current(&self) -> Palette {
            self.current
        }
    }
}

#[cfg(feature = "legacy-egui")]
pub use legacy::*;

#[cfg(all(test, feature = "legacy-egui"))]
mod tests {
    use super::{Appearance, DARK_PALETTE, LIGHT_PALETTE, PaletteTransition};

    #[test]
    fn appearance_maps_system_to_the_macos_theme() {
        assert_eq!(Appearance::Light.palette(true), LIGHT_PALETTE);
        assert_eq!(Appearance::Dark.palette(false), DARK_PALETTE);
        assert_eq!(Appearance::System.palette(false), LIGHT_PALETTE);
        assert_eq!(Appearance::System.palette(true), DARK_PALETTE);
        assert!(!LIGHT_PALETTE.is_dark());
        assert!(DARK_PALETTE.is_dark());
    }

    #[test]
    fn palette_transition_fades_and_settles_on_the_target() {
        let mut transition = PaletteTransition::new(LIGHT_PALETTE);
        assert!(!transition.advance(1.0 / 60.0));
        transition.set_target(DARK_PALETTE);
        let mut frames = 0;
        let mut animating = true;
        let mut intermediate_seen = false;
        while animating && frames < 120 {
            animating = transition.advance(1.0 / 60.0);
            frames += 1;
            let current = transition.current();
            if current != LIGHT_PALETTE && current != DARK_PALETTE {
                intermediate_seen = true;
            }
        }
        assert!(intermediate_seen, "no fade was rendered");
        assert_eq!(transition.current(), DARK_PALETTE);
        assert!(frames < 60, "fade took {frames} frames");
    }
}
