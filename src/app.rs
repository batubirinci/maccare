use eframe::egui::{self, Color32, RichText};

use crate::{icons, model::Destination, motion, persistence::LocalStore, theme, views};

const COMPACT_WIDTH: f32 = 650.0;
/// Narrow icon rail width, matching the reference app's sidebar proportions.
const SIDEBAR_RAIL_WIDTH: f32 = 88.0;

/// Native MacCare window state.
pub struct MacCareApp {
    selected: Destination,
    quick_clean: views::quick_clean::QuickCleanView,
    duplicates: views::duplicates::DuplicatesView,
    photos: views::photos::PhotosView,
    clutter: views::clutter::ClutterView,
    apps: views::apps::AppsView,
    startup: views::startup::StartupView,
    system: views::system_monitor::SystemMonitorView,
    statistics: views::statistics::StatisticsView,
    settings: views::settings::SettingsView,
    browser: views::browser::BrowserView,
    store: Option<LocalStore>,
    storage_issue: Option<String>,
    appearance: theme::Appearance,
    transition: theme::PaletteTransition,
    /// Animated 0..1 progress per navigation destination (hover and selection).
    chip_progress: [f32; Destination::ALL.len()],
}

impl Default for MacCareApp {
    fn default() -> Self {
        Self {
            selected: Destination::Overview,
            quick_clean: views::quick_clean::QuickCleanView::default(),
            duplicates: views::duplicates::DuplicatesView::new(
                views::selected_folder::FolderMode::Duplicates,
            ),
            photos: views::photos::PhotosView::new(views::selected_folder::FolderMode::Photos),
            clutter: views::clutter::ClutterView::new(views::selected_folder::FolderMode::Clutter),
            apps: views::apps::AppsView::default(),
            startup: views::startup::StartupView::default(),
            system: views::system_monitor::SystemMonitorView::default(),
            statistics: views::statistics::StatisticsView::default(),
            settings: views::settings::SettingsView::default(),
            browser: views::browser::BrowserView,
            store: None,
            storage_issue: None,
            appearance: theme::Appearance::default(),
            transition: theme::PaletteTransition::new(theme::LIGHT_PALETTE),
            chip_progress: [0.0; Destination::ALL.len()],
        }
    }
}

impl MacCareApp {
    /// Construct the desktop app and apply its visual style.
    pub fn new(context: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();
        let system_dark = context.egui_ctx.system_theme() == Some(egui::Theme::Dark);
        app.appearance = theme::Appearance::default();
        let palette = app.appearance.palette(system_dark);
        theme::set_palette(palette);
        theme::configure(&context.egui_ctx, palette);
        app.transition = theme::PaletteTransition::new(palette);
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_absolute());
        if let Some(home) = home {
            match LocalStore::for_home(&home) {
                Ok(store) => {
                    app.attach_store(store.clone());
                    app.apps.configure_home(home, Some(store));
                }
                Err(error) => {
                    app.apps.configure_home(home, None);
                    app.storage_issue = Some(format!("Yerel veri klasörü doğrulanamadı: {error}"));
                }
            }
        } else {
            app.storage_issue =
                Some("HOME mutlak bir klasör değil; yerel kayıtlar kapalı.".to_owned());
        }
        app
    }

    /// Attach a local store to the app and every view that records statistics.
    pub fn attach_store(&mut self, store: LocalStore) {
        self.settings.load(&store);
        self.quick_clean.statistics_store = Some(store.clone());
        self.duplicates.statistics_store = Some(store.clone());
        self.photos.statistics_store = Some(store.clone());
        self.clutter.statistics_store = Some(store.clone());
        self.store = Some(store);
    }

    /// The preferences as currently rendered by the settings screen.
    #[allow(dead_code)] // Read by the integration tests in tests/ui.rs.
    pub fn preferences(&self) -> &crate::persistence::Preferences {
        &self.settings.preferences
    }

    /// Currently selected navigation destination.
    #[allow(dead_code)]
    pub fn selected(&self) -> Destination {
        self.selected
    }

    /// Editable preferences, shared with the settings screen.
    #[allow(dead_code)] // Driven by the integration tests in tests/ui.rs.
    pub fn preferences_mut(&mut self) -> &mut crate::persistence::Preferences {
        &mut self.settings.preferences
    }

    /// Copy the saved thresholds and appearance into the live app state.
    pub fn apply_preferences(&mut self) {
        self.quick_clean.age_days = self.settings.preferences.quick_clean_age_days;
        self.clutter.clutter_minimum_bytes = self.settings.preferences.clutter_minimum_bytes;
        self.clutter.clutter_minimum_age_days = self.settings.preferences.clutter_minimum_age_days;
        self.appearance = self.settings.preferences.appearance;
    }

    /// Animated chip progress (0..1) for one destination.
    #[allow(dead_code)] // Read by the integration tests in tests/ui.rs.
    pub fn chip_progress(&self, destination: Destination) -> f32 {
        self.chip_progress[destination as usize]
    }

    /// The palette this app last rendered with.
    #[allow(dead_code)] // Read by the integration tests in tests/ui.rs.
    pub fn current_palette(&self) -> theme::Palette {
        self.transition.current()
    }

    /// Resolve, animate and apply the palette for this frame.
    fn apply_appearance(&mut self, ctx: &egui::Context) {
        let system_dark = ctx.system_theme() == Some(egui::Theme::Dark);
        self.transition
            .set_target(self.appearance.palette(system_dark));
        let delta = ctx.input(|input| input.stable_dt).min(0.1);
        let animating = self.transition.advance(delta);
        let palette = self.transition.current();
        theme::set_palette(palette);
        theme::configure(ctx, palette);
        if animating {
            ctx.request_repaint();
        }
    }

    /// Render the app inside a supplied egui UI, including test harnesses.
    pub fn render(&mut self, ui: &mut egui::Ui) {
        // The palette is re-applied every frame: the appearance can change with
        // the settings screen or with macOS itself, and the fade animation needs
        // intermediate palettes.
        self.apply_preferences();
        self.apply_appearance(ui.ctx());
        self.handle_shortcuts(ui.ctx());
        let time_seconds = ui.input(|i| i.time) as f32;
        let reduce_motion = self.preferences().reduce_motion;
        let _is_dark = ui.visuals().dark_mode;
        if !cfg!(test)
            && !reduce_motion
            && (self.selected == Destination::Overview || self.selected == Destination::QuickClean)
        {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        let icons = icons::set();
        egui::Frame::new().fill(theme::background()).show(ui, |ui| {
            let compact = ui.available_width() < COMPACT_WIDTH;
            if compact {
                with_content_margins(ui, true, |ui| self.render_compact_header(ui, icons));
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        with_content_margins(ui, true, |ui| {
                            self.render_content(ui, icons, time_seconds, reduce_motion)
                        })
                    });
            } else {
                ui.horizontal_top(|ui| {
                    self.render_sidebar(ui, icons);
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // A ScrollArea child inherits this row layout, so the
                            // content column needs an explicit vertical layout.
                            ui.vertical(|ui| {
                                with_content_margins(ui, false, |ui| {
                                    self.render_content(ui, icons, time_seconds, reduce_motion)
                                })
                            });
                        });
                });
            }
        });
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let keys = [
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
            egui::Key::Num5,
            egui::Key::Num6,
            egui::Key::Num7,
            egui::Key::Num8,
            egui::Key::Num9,
        ];
        for (destination, key) in Destination::ALL.iter().zip(keys) {
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, key)) {
                self.selected = *destination;
            }
        }
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, icons: &icons::IconSet) {
        egui::Frame::new()
            .fill(theme::sidebar())
            .inner_margin(egui::Margin::symmetric(8, 12))
            .show(ui, |ui| {
                // Constrain the rail so centered icons cannot stretch the
                // sidebar across the window. The explicit vertical layout is
                // required because a Frame child inherits the parent's
                // (horizontal) layout.
                ui.set_width(SIDEBAR_RAIL_WIDTH);
                ui.set_min_height(ui.available_height());
                ui.vertical(|ui| {
                    ui.vertical_centered(|ui| {
                        icons.brand_image(ui, 26.0, theme::accent());
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new("MacCare")
                                .size(13.0)
                                .strong()
                                .color(theme::accent()),
                        );
                    });
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .id_salt("sidebar-rail")
                        .show(ui, |ui| {
                            ui.set_width(SIDEBAR_RAIL_WIDTH);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.vertical_centered(|ui| {
                                for destination in Destination::ALL {
                                    self.render_nav_item(ui, destination, icons);
                                }
                            });
                        });
                });
            });
    }

    fn render_nav_item(
        &mut self,
        ui: &mut egui::Ui,
        destination: Destination,
        icons: &icons::IconSet,
    ) {
        let selected = self.selected == destination;
        let title = destination.title();
        let index = destination as usize;
        ui.vertical_centered(|ui| {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(34.0, 26.0), egui::Sense::click());
            let hovered = response.hovered();
            // Animate the chip so selection and hover fade in instead of snapping.
            let delta = ui.input(|input| input.stable_dt).min(0.1);
            let target = if selected {
                1.0
            } else if hovered {
                0.5
            } else {
                0.0
            };
            let progress = &mut self.chip_progress[index];
            let animating = motion::approach(progress, target, delta, motion::DEFAULT_SMOOTHING);
            let progress = *progress;
            if progress > 0.01 {
                let fill = if selected {
                    motion::lerp_color(theme::chip_hover(), theme::accent(), progress)
                } else {
                    motion::lerp_color(Color32::TRANSPARENT, theme::chip_hover(), progress)
                };
                ui.painter()
                    .rect_filled(rect, egui::CornerRadius::same(7), fill);
            }
            let scale = 1.0 + 0.08 * progress;
            let icon_rect =
                egui::Rect::from_center_size(rect.center(), egui::vec2(18.0 * scale, 18.0 * scale));
            let tint = if selected {
                theme::on_accent()
            } else {
                theme::text()
            };
            icons.paint(ui.painter(), destination, icon_rect, tint);
            if animating {
                ui.ctx().request_repaint();
            }
            let response = response.on_hover_text(match destination.shortcut() {
                Some(shortcut) => format!("{title} · {shortcut}"),
                None => title.to_owned(),
            });
            // Keep the full Turkish title as the accessible name of the icon rail.
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    selected,
                    title,
                )
            });
            if response.clicked() {
                self.selected = destination;
            }
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_selected(selected));
            ui.horizontal(|ui| {
                if selected {
                    ui.label(RichText::new("⏺").size(9.0).color(theme::accent()));
                } else {
                    ui.add_space(8.0);
                }
                if let Some(shortcut) = destination.shortcut() {
                    ui.label(RichText::new(shortcut).size(9.0).color(theme::muted()));
                }
            });
        });
    }

    fn render_compact_header(&mut self, ui: &mut egui::Ui, icons: &icons::IconSet) {
        ui.horizontal(|ui| {
            icons.brand_image(ui, 22.0, theme::accent());
            ui.label(
                RichText::new("MacCare")
                    .size(23.0)
                    .strong()
                    .color(theme::accent()),
            );
        });
        egui::ComboBox::from_label("Araçlar")
            .selected_text(self.selected.title())
            .show_ui(ui, |ui| {
                for destination in Destination::ALL {
                    ui.selectable_value(&mut self.selected, destination, destination.title());
                }
            });
    }

    fn render_content(
        &mut self,
        ui: &mut egui::Ui,
        icons: &icons::IconSet,
        time_seconds: f32,
        reduce_motion: bool,
    ) {
        ui.add_space(20.0);
        if self.selected == Destination::Overview {
            if let Some(destination) = views::overview::show(ui, icons, time_seconds, reduce_motion)
            {
                self.selected = destination;
            }
            return;
        }
        if self.selected == Destination::QuickClean {
            self.quick_clean.show(ui, time_seconds, reduce_motion);
            return;
        }
        match self.selected {
            Destination::Duplicates => self.duplicates.show(ui),
            Destination::Photos => self.photos.show(ui),
            Destination::JunkFiles => self.clutter.show(ui),
            Destination::Applications => self.apps.show(ui),
            Destination::Startup => self.startup.show(ui),
            Destination::System => self.system.show(ui),
            Destination::Statistics => {
                self.statistics.show(ui, self.store.as_ref());
                self.show_storage_issue(ui);
            }
            Destination::Settings => {
                self.settings.show(ui, self.store.as_ref(), icons);
                self.show_storage_issue(ui);
            }
            Destination::Browser => {
                if let Some(dest) = self.browser.show(ui) {
                    self.selected = dest;
                }
            }
            _ => {}
        }
    }

    fn show_storage_issue(&self, ui: &mut egui::Ui) {
        if let Some(issue) = &self.storage_issue {
            ui.label(issue);
        }
    }
}

/// Widest the content column grows; wider windows center it instead.
const MAX_CONTENT_WIDTH: f32 = 1040.0;

/// Wraps a screen in side margins so cards never touch (or spill past) the
/// window edge, and centers the column on very wide windows.
fn with_content_margins<R>(
    ui: &mut egui::Ui,
    compact: bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let side: i8 = if compact { 12 } else { 24 };
    let available = ui.available_width();
    let widest = MAX_CONTENT_WIDTH + f32::from(side) * 2.0;
    let centering = ((available - widest) * 0.5).clamp(0.0, 90.0) as i8;
    let horizontal = side + centering;
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: horizontal,
            right: horizontal,
            top: 0,
            bottom: 16,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

impl eframe::App for MacCareApp {
    /// Keep the native backdrop light; eframe's default is a near-black gray.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::clear_color()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::MacCareApp;

    #[test]
    fn saved_thresholds_reach_the_scan_views() {
        let mut app = MacCareApp::default();
        app.settings.preferences.quick_clean_age_days = 7;
        app.settings.preferences.clutter_minimum_bytes = 4096;
        app.settings.preferences.clutter_minimum_age_days = 30;
        app.apply_preferences();
        assert_eq!(app.quick_clean.age_days, 7);
        assert_eq!(app.clutter.clutter_minimum_bytes, 4096);
        assert_eq!(app.clutter.clutter_minimum_age_days, 30);
    }
}
