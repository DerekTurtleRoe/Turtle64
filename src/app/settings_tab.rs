//! Settings tab: theme mode, colour scheme, accent colour and language.

use super::Turtle64App;
use crate::i18n::{tr, LANGUAGES};
use crate::theme::{Scheme, ThemeMode};
use eframe::egui;

/// Selectable button with a painted colour dot. The dot is drawn rather than
/// typed as a glyph, so it never falls back to a missing-character box.
fn swatch_button(ui: &mut egui::Ui, swatch: egui::Color32, label: &str, selected: bool) -> egui::Response {
    let galley = egui::WidgetText::from(label).into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button);
    let pad = ui.spacing().button_padding;
    let dot = (galley.size().y * 0.7).round();
    let gap = 6.0;
    let size = egui::vec2(dot + gap + galley.size().x + 2.0 * pad.x, (galley.size().y + 2.0 * pad.y).max(ui.spacing().interact_size.y));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact_selectable(&response, selected);
        if selected || response.hovered() || response.has_focus() {
            ui.painter().rect(
                rect.expand(visuals.expansion),
                visuals.corner_radius,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            );
        }
        let center = egui::pos2(rect.left() + pad.x + dot / 2.0, rect.center().y);
        ui.painter().circle(center, dot / 2.0, swatch, egui::Stroke::new(1.0, ui.visuals().weak_text_color()));
        let text_pos = egui::pos2(rect.left() + pad.x + dot + gap, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(text_pos, galley, visuals.text_color());
    }
    response
}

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
                    if swatch_button(ui, swatch, label, self.settings.theme_scheme == scheme).clicked() {
                        self.settings.theme_scheme = scheme;
                    }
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
