//! Settings tab: theme mode, colour scheme, accent colour and language.

use super::Turtle64App;
use crate::i18n::{tr, LANGUAGES};
use crate::theme::{Scheme, ThemeMode};
use eframe::egui;

impl Turtle64App {
    pub(super) fn ui_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading(format!("🎨 {}", tr("Appearance")));
        egui::Grid::new("settings_grid").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label(tr("Theme"));
            ui.horizontal(|ui| {
                let s = &mut self.settings;
                ui.selectable_value(&mut s.theme_mode, ThemeMode::System, format!("🖥 {}", tr("System")));
                ui.selectable_value(&mut s.theme_mode, ThemeMode::Light, format!("☀ {}", tr("Light")));
                ui.selectable_value(&mut s.theme_mode, ThemeMode::Dark, format!("🌙 {}", tr("Dark")));
            });
            ui.end_row();

            ui.label(tr("Color scheme"));
            ui.horizontal_wrapped(|ui| {
                for scheme in Scheme::ALL {
                    let label = if scheme == Scheme::Custom { tr("Custom") } else { scheme.name() };
                    let swatch = {
                        let [r, g, b] = scheme.rgb(self.settings.theme_custom);
                        egui::Color32::from_rgb(r, g, b)
                    };
                    ui.selectable_value(&mut self.settings.theme_scheme, scheme, egui::RichText::new(format!("● {label}")).color(swatch));
                }
            });
            ui.end_row();

            if self.settings.theme_scheme == Scheme::Custom {
                ui.label(tr("Custom accent color"));
                ui.color_edit_button_srgb(&mut self.settings.theme_custom);
                ui.end_row();
            }

            ui.label(format!("🌐 {}", tr("Language")));
            let current = if self.settings.language == "auto" {
                tr("Automatic (system)").to_string()
            } else {
                LANGUAGES.iter().find(|l| l.code == self.settings.language).map(|l| l.native.to_string()).unwrap_or_default()
            };
            egui::ComboBox::from_id_salt("language_combo").selected_text(current).height(400.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.settings.language, "auto".to_string(), tr("Automatic (system)"));
                for l in LANGUAGES {
                    ui.selectable_value(&mut self.settings.language, l.code.to_string(), l.native);
                }
            });
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.weak(tr("Settings are saved automatically."));
    }
}
