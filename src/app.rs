use eframe::egui::{self, Color32, RichText};

use crate::{model::Destination, persistence::LocalStore, theme, views};

const COMPACT_WIDTH: f32 = 650.0;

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
    store: LocalStore,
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
            store: LocalStore::for_home(std::path::Path::new(
                &std::env::var_os("HOME").unwrap_or_default(),
            )),
        }
    }
}

impl MacCareApp {
    /// Construct the desktop app and apply its visual style.
    pub fn new(context: &eframe::CreationContext<'_>) -> Self {
        theme::configure(&context.egui_ctx);
        let mut app = Self::default();
        app.settings.load(&app.store);
        app.quick_clean.statistics_store = Some(app.store.clone());
        app.duplicates.statistics_store = Some(app.store.clone());
        app.photos.statistics_store = Some(app.store.clone());
        app.clutter.statistics_store = Some(app.store.clone());
        app
    }

    /// Render the app inside a supplied egui UI, including test harnesses.
    pub fn render(&mut self, ui: &mut egui::Ui) {
        self.quick_clean.age_days = self.settings.preferences.quick_clean_age_days;
        self.clutter.clutter_minimum_bytes = self.settings.preferences.clutter_minimum_bytes;
        self.clutter.clutter_minimum_age_days = self.settings.preferences.clutter_minimum_age_days;
        self.handle_shortcuts(ui.ctx());
        let compact = ui.available_width() < COMPACT_WIDTH;
        if compact {
            self.render_compact_header(ui);
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| self.render_content(ui));
        } else {
            ui.horizontal_top(|ui| {
                self.render_sidebar(ui);
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_min_width((ui.available_width() - 16.0).max(320.0));
                    self.render_content(ui);
                });
            });
        }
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

    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(theme::SIDEBAR)
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.set_min_width(270.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("MacCare")
                            .size(25.0)
                            .strong()
                            .color(theme::BLUE),
                    );
                    ui.label(RichText::new("Açık kaynak · Yerel").color(theme::MUTED));
                    ui.add_space(24.0);
                    for destination in Destination::ALL {
                        self.render_nav_item(ui, destination);
                    }
                });
            });
    }

    fn render_nav_item(&mut self, ui: &mut egui::Ui, destination: Destination) {
        ui.horizontal(|ui| {
            let selected = self.selected == destination;
            let title = destination.title();
            if selected {
                ui.label(RichText::new("✓").strong().color(theme::BLUE));
            } else {
                ui.add_space(13.0);
            }
            let button = egui::Button::new(RichText::new(title).color(if selected {
                Color32::WHITE
            } else {
                theme::TEXT
            }))
            .fill(if selected {
                theme::BLUE
            } else {
                Color32::TRANSPARENT
            })
            .selected(selected)
            .min_size(egui::vec2(225.0, 34.0));
            let response = ui.add(button).on_hover_text(format!(
                "{} {}",
                destination.icon(),
                destination.shortcut().unwrap_or("")
            ));
            if response.clicked() {
                self.selected = destination;
            }
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_selected(selected));
        });
        if let Some(shortcut) = destination.shortcut() {
            ui.label(RichText::new(shortcut).small().color(theme::MUTED));
        }
    }

    fn render_compact_header(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("MacCare")
                .size(23.0)
                .strong()
                .color(theme::BLUE),
        );
        egui::ComboBox::from_label("Araçlar")
            .selected_text(self.selected.title())
            .show_ui(ui, |ui| {
                for destination in Destination::ALL {
                    ui.selectable_value(&mut self.selected, destination, destination.title());
                }
            });
    }

    fn render_content(&mut self, ui: &mut egui::Ui) {
        ui.add_space(20.0);
        if self.selected == Destination::Overview {
            if let Some(destination) = views::overview::show(ui) {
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
            Destination::Statistics => self.statistics.show(ui, &self.store),
            Destination::Settings => self.settings.show(ui, &self.store),
            _ => {}
        }
    }
}

impl eframe::App for MacCareApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}
