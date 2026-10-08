use eframe::egui::{self, RichText};

use crate::{icons, model::Destination, persistence::LocalStore, theme, views};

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
    store: Option<LocalStore>,
    storage_issue: Option<String>,
    icons: Option<icons::IconSet>,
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
            store: None,
            storage_issue: None,
            icons: None,
        }
    }
}

impl MacCareApp {
    /// Construct the desktop app and apply its visual style.
    pub fn new(context: &eframe::CreationContext<'_>) -> Self {
        theme::configure(&context.egui_ctx);
        let mut app = Self::default();
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_absolute());
        if let Some(home) = home {
            match LocalStore::for_home(&home) {
                Ok(store) => {
                    app.settings.load(&store);
                    app.quick_clean.statistics_store = Some(store.clone());
                    app.duplicates.statistics_store = Some(store.clone());
                    app.photos.statistics_store = Some(store.clone());
                    app.clutter.statistics_store = Some(store.clone());
                    app.apps.configure_home(home, Some(store.clone()));
                    app.store = Some(store);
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

    /// Copy the saved thresholds into the views that start scans.
    pub fn apply_preferences(&mut self) {
        self.quick_clean.age_days = self.settings.preferences.quick_clean_age_days;
        self.clutter.clutter_minimum_bytes = self.settings.preferences.clutter_minimum_bytes;
        self.clutter.clutter_minimum_age_days = self.settings.preferences.clutter_minimum_age_days;
    }

    /// Render the app inside a supplied egui UI, including test harnesses.
    pub fn render(&mut self, ui: &mut egui::Ui) {
        // Re-apply the light surface every frame so a macOS theme change can
        // never reintroduce egui's dark default style over the content area.
        theme::configure(ui.ctx());
        self.apply_preferences();
        self.handle_shortcuts(ui.ctx());
        let icons = match &self.icons {
            Some(icons) => icons.clone(),
            None => {
                let loaded = icons::IconSet::load(ui.ctx());
                self.icons = Some(loaded.clone());
                loaded
            }
        };
        egui::Frame::new().fill(theme::BACKGROUND).show(ui, |ui| {
            let compact = ui.available_width() < COMPACT_WIDTH;
            if compact {
                self.render_compact_header(ui, &icons);
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.render_content(ui, &icons));
            } else {
                ui.horizontal_top(|ui| {
                    self.render_sidebar(ui, &icons);
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_min_width((ui.available_width() - 16.0).max(320.0));
                            // A ScrollArea child inherits this row layout, so the
                            // content column needs an explicit vertical layout.
                            ui.vertical(|ui| self.render_content(ui, &icons));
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
            .fill(theme::SIDEBAR)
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
                        ui.add(
                            egui::Image::from_texture(icons.brand())
                                .fit_to_exact_size(egui::vec2(26.0, 26.0))
                                .tint(theme::BLUE),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new("MacCare")
                                .size(13.0)
                                .strong()
                                .color(theme::BLUE),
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
        ui.vertical_centered(|ui| {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(34.0, 26.0), egui::Sense::click());
            if selected || response.hovered() {
                let fill = if selected {
                    theme::BLUE
                } else {
                    theme::CHIP_HOVER
                };
                ui.painter()
                    .rect_filled(rect, egui::CornerRadius::same(7), fill);
            }
            let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0));
            let tint = if selected {
                theme::WHITE_ON_BLUE
            } else {
                theme::TEXT
            };
            icons.paint(ui.painter(), destination, icon_rect, tint);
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
                    ui.label(RichText::new("⏺").size(9.0).color(theme::BLUE));
                } else {
                    ui.add_space(8.0);
                }
                if let Some(shortcut) = destination.shortcut() {
                    ui.label(RichText::new(shortcut).size(9.0).color(theme::MUTED));
                }
            });
        });
    }

    fn render_compact_header(&mut self, ui: &mut egui::Ui, icons: &icons::IconSet) {
        ui.horizontal(|ui| {
            ui.add(
                egui::Image::from_texture(icons.brand())
                    .fit_to_exact_size(egui::vec2(22.0, 22.0))
                    .tint(theme::BLUE),
            );
            ui.label(
                RichText::new("MacCare")
                    .size(23.0)
                    .strong()
                    .color(theme::BLUE),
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

    fn render_content(&mut self, ui: &mut egui::Ui, icons: &icons::IconSet) {
        ui.add_space(20.0);
        if self.selected == Destination::Overview {
            if let Some(destination) = views::overview::show(ui, icons) {
                self.selected = destination;
            }
            return;
        }
        if self.selected == Destination::QuickClean {
            ui.heading(RichText::new(self.selected.title()).size(30.0).strong());
            ui.add_space(12.0);
            ui.label(RichText::new(self.selected.introduction()).size(17.0));
            ui.add_space(16.0);
            theme::card().show(ui, |ui| {
                ui.label(RichText::new("Güvenli işlem").strong().color(theme::AMBER));
                ui.add_space(6.0);
                ui.label("Taramalar sizin başlatmanızla çalışır. Sonuçları inceleyip seçmeden hiçbir dosya taşınmaz.");
            });
            ui.add_space(16.0);
            self.quick_clean.show(ui);
            return;
        }
        ui.heading(RichText::new(self.selected.title()).size(30.0).strong());
        ui.add_space(12.0);
        ui.label(RichText::new(self.selected.introduction()).size(17.0));
        ui.add_space(24.0);
        theme::card().show(ui, |ui| {
            ui.label(RichText::new("Güvenli işlem").strong().color(theme::AMBER));
            ui.add_space(6.0);
            ui.label("Taramalar sizin başlatmanızla çalışır. Sonuçları inceleyip seçmeden hiçbir dosya taşınmaz.");
        });
        ui.add_space(16.0);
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
                self.settings.show(ui, self.store.as_ref());
                self.show_storage_issue(ui);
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
