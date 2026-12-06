//! Log tab: live view of the application log file.

use super::Turtle64App;
use crate::i18n::tr;
use eframe::egui;
use std::time::{Duration, Instant};

const REFRESH: Duration = Duration::from_secs(1);
const MAX_VIEW_BYTES: u64 = 256 * 1024;

impl Turtle64App {
    fn reload_log(&mut self) {
        self.log_text = crate::logging::read_tail(MAX_VIEW_BYTES);
        self.log_loaded_at = Some(Instant::now());
    }

    pub(super) fn ui_log(&mut self, ui: &mut egui::Ui) {
        if self.log_loaded_at.is_none_or(|t| t.elapsed() >= REFRESH) {
            self.reload_log();
        }
        ui.ctx().request_repaint_after(REFRESH);

        ui.heading("📝 Log");
        ui.weak(format!("{} — nothing is ever sent anywhere; attach this file to bug reports.", crate::logging::log_path().display()));
        ui.horizontal(|ui| {
            if ui.button(format!("🔄 {}", tr("Refresh"))).clicked() {
                self.reload_log();
            }
            if ui.button(format!("📋 {}", tr("Copy"))).clicked() {
                ui.ctx().copy_text(self.log_text.clone());
            }
            if ui.button(format!("🗑 {}", tr("Clear"))).clicked() {
                if let Err(e) = crate::logging::clear() {
                    crate::logging::error(&format!("could not clear log: {e}"));
                }
                self.reload_log();
            }
            ui.checkbox(&mut self.log_errors_only, tr("Errors only"));
        });
        ui.separator();

        let text: String = if self.log_errors_only {
            // Panic backtraces span several lines, so keep continuation lines
            // that follow an ERROR entry.
            let mut keep = false;
            let mut out = String::new();
            for line in self.log_text.lines() {
                if line.starts_with('[') {
                    keep = line.contains("] ERROR:");
                }
                if keep {
                    out.push_str(line);
                    out.push('\n');
                }
            }
            out
        } else {
            self.log_text.clone()
        };

        egui::ScrollArea::both().id_salt("log_view").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            if text.is_empty() {
                ui.weak("The log is empty.");
            } else {
                ui.add(egui::Label::new(egui::RichText::new(text).monospace()).extend());
            }
        });
    }
}
