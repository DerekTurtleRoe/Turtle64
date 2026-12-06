//! "Compare" tab: two ROMs side by side (header, check codes, hashes) to
//! help diagnose why a dump doesn't match a reference.

use super::Turtle64App;
use crate::compare;
use eframe::egui;

impl Turtle64App {
    fn pick_compare_rom(&mut self, slot_a: bool) {
        if let Some(path) =
            rfd::FileDialog::new().add_filter("N64 ROMs", crate::rom::ROM_EXTENSIONS).add_filter("All files", &["*"]).pick_file()
        {
            self.load_compare_rom(path, Some(slot_a));
        }
    }

    pub(super) fn ui_compare(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("📂 Open ROM A…").clicked() {
                self.pick_compare_rom(true);
            }
            if ui.button("📂 Open ROM B…").clicked() {
                self.pick_compare_rom(false);
            }
            if ui.button("🔀 Swap").clicked() {
                std::mem::swap(&mut self.compare_a, &mut self.compare_b);
            }
            if ui.button("✖ Clear").clicked() {
                self.compare_a = None;
                self.compare_b = None;
            }
            if let Some(a) = &self.single_rom {
                if ui.button("Use Single ROM tab's ROM as A").clicked() {
                    if a.unclassified {
                        self.compare_error = Some("Unclassified images are not available for ROM comparison.".into());
                    } else {
                        self.compare_a = Some(a.clone());
                        self.compare_error = None;
                    }
                }
            }
        });
        ui.weak("Tip: drop two ROM files onto the window to fill A and B. Differences are highlighted.");
        if let Some(err) = &self.compare_error {
            ui.colored_label(crate::theme::bad(), err);
        }

        let (Some(a), Some(b)) = (&self.compare_a, &self.compare_b) else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                let which = match (&self.compare_a, &self.compare_b) {
                    (None, None) => "two ROMs",
                    (None, _) => "ROM A",
                    _ => "ROM B",
                };
                ui.weak(format!("Open {which} to compare."));
            });
            return;
        };

        let rows = compare::rows(a, b);
        let diff = compare::byte_diff(&a.be_data, &b.be_data);
        let diff_color = egui::Color32::from_rgb(0xFF, 0xB8, 0x4D);

        egui::ScrollArea::vertical().show(ui, |ui| {
            let different = rows.iter().skip(compare::IDENTITY_ROWS).filter(|r| r.differs()).count();
            if different == 0 && diff.first_offset.is_none() {
                ui.colored_label(crate::theme::good(), "✅ Everything compared is identical.");
            } else {
                ui.colored_label(diff_color, format!("{different} field(s) differ."));
            }
            ui.label(diff.describe());
            ui.add_space(6.0);
            egui::Grid::new("compare_grid").num_columns(3).striped(true).spacing([20.0, 6.0]).show(ui, |ui| {
                ui.strong("");
                ui.strong("ROM A");
                ui.strong("ROM B");
                ui.end_row();
                for (i, row) in rows.iter().enumerate() {
                    let highlight = i >= compare::IDENTITY_ROWS && row.differs();
                    ui.strong(row.label);
                    for text in [&row.a, &row.b] {
                        let mut t = egui::RichText::new(text).monospace();
                        if highlight {
                            t = t.color(diff_color);
                        }
                        ui.label(t);
                    }
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.weak("Check code is commonly called CRC1/CRC2 or CRC Hi/CRC Lo. The byte comparison is done after normalizing both ROMs to big-endian, so differing byte order alone won't register as a difference.");
        });
    }
}
