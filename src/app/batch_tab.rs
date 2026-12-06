//! "Batch" tab: pick files/folders, then either convert everything to a
//! target format or export each ROM's info to a text report, all on
//! background threads with a live progress bar and log.

use super::{BatchAction, Turtle64App};
use crate::batch::{self, BatchMode};
use crate::i18n::tr;
use crate::rom_format::RomFormat;
use crate::{export, rename};
use eframe::egui;

impl Turtle64App {
    pub(super) fn ui_batch(&mut self, ui: &mut egui::Ui) {
        let running = self.batch_job.is_some();

        ui.horizontal(|ui| {
            ui.add_enabled_ui(!running, |ui| {
                if ui.button("📄 Add Files…").clicked() {
                    if let Some(paths) = rfd::FileDialog::new().add_filter("N64 ROMs", crate::rom::ROM_EXTENSIONS).pick_files() {
                        self.batch_inputs.extend(paths);
                    }
                }
                if ui.button("📁 Add Folder…").clicked() {
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        self.remember_folder(&path);
                        self.batch_inputs.push(path);
                    }
                }
                if !self.settings.recent_folders.is_empty() {
                    ui.menu_button("🕘 Recent folders", |ui| {
                        for p in self.settings.recent_folders.clone() {
                            if ui.button(p.display().to_string()).clicked() {
                                self.batch_inputs.push(p);
                                ui.close();
                            }
                        }
                    });
                }
                if ui.button("🗑 Clear list").clicked() {
                    self.batch_inputs.clear();
                }
            });
        });

        ui.label(format!("{} input(s) selected (files and/or folders)", self.batch_inputs.len()));
        egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
            for p in &self.batch_inputs {
                ui.label(p.display().to_string());
            }
        });

        ui.add_space(8.0);
        ui.separator();

        ui.weak("Tip: you can also drag and drop files and folders onto the window.");
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal(|ui| {
                ui.label("Action:");
                ui.selectable_value(&mut self.batch_action, BatchAction::Verify, "✔ Verify only");
                ui.selectable_value(&mut self.batch_action, BatchAction::Convert, "🔄 Convert format");
                ui.selectable_value(&mut self.batch_action, BatchAction::ExportInfo, "📝 Export info to text");
                ui.selectable_value(&mut self.batch_action, BatchAction::ConvertAndExportInfo, "🔄📝 Convert & export info");
            });
        });

        match self.batch_action {
            BatchAction::Verify => {
                ui.weak("Checks every ROM against the loaded No-Intro DATs without writing anything; results appear in the summary below.");
            }
            BatchAction::ExportInfo => {
                ui.weak("Writes a <name>.<ext>_info.txt report (header, checksums, hashes, No-Intro verification) for each ROM.");
            }
            BatchAction::Convert | BatchAction::ConvertAndExportInfo => {
                ui.horizontal(|ui| {
                    ui.label("Target format:");
                    egui::ComboBox::from_id_salt("batch_target_format").selected_text(self.batch_target_format.label()).show_ui(ui, |ui| {
                        for fmt in RomFormat::all_targets() {
                            ui.selectable_value(&mut self.batch_target_format, fmt, fmt.label());
                        }
                    });
                });
                if self.batch_action == BatchAction::ConvertAndExportInfo {
                    ui.weak("Converts each ROM, then also writes a <converted name>_info.txt report next to it.");
                }
            }
        }

        if self.batch_action != BatchAction::Verify {
            ui.checkbox(&mut self.batch_same_as_source, "Write output next to each source file");
        }
        if !self.batch_same_as_source && self.batch_action != BatchAction::Verify {
            ui.horizontal(|ui| {
                if ui.button("Choose output folder…").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.batch_output_dir = Some(dir);
                    }
                }
                if let Some(dir) = &self.batch_output_dir {
                    ui.label(dir.display().to_string());
                } else {
                    ui.weak("(none selected)");
                }
            });
        }

        ui.add_space(8.0);
        ui.add_enabled_ui(!running && !self.batch_inputs.is_empty(), |ui| {
            let button_label = match self.batch_action {
                BatchAction::Verify => "▶ Start Verification",
                BatchAction::ExportInfo => "▶ Start Batch Info Export",
                BatchAction::Convert => "▶ Start Batch Conversion",
                BatchAction::ConvertAndExportInfo => "▶ Start Batch Conversion + Info Export",
            };
            if ui.button(egui::RichText::new(button_label).strong()).clicked() {
                self.batch_log.clear();
                self.batch_records.clear();
                self.batch_status = None;
                self.rename_plan = None;
                self.batch_error_count = 0;
                let files = match batch::collect_rom_files(&self.batch_inputs) {
                    Ok(files) if !files.is_empty() => files,
                    Ok(_) => {
                        self.batch_status = Some("No ROM files found in the selected inputs.".into());
                        return;
                    }
                    Err(e) => {
                        self.batch_status = Some(format!("Could not scan batch inputs: {e}"));
                        return;
                    }
                };
                let output_dir = if self.batch_action == BatchAction::Verify || self.batch_same_as_source {
                    None
                } else if let Some(dir) = &self.batch_output_dir {
                    Some(dir.clone())
                } else {
                    self.batch_status = Some("Choose an output folder before starting the batch.".into());
                    return;
                };
                let mode = match self.batch_action {
                    BatchAction::Verify => BatchMode::Verify,
                    BatchAction::ExportInfo => BatchMode::ExportInfo,
                    BatchAction::Convert => BatchMode::Convert(self.batch_target_format),
                    BatchAction::ConvertAndExportInfo => BatchMode::ConvertAndExportInfo(self.batch_target_format),
                };
                let job = batch::spawn_batch(files, mode, output_dir, Some(std::sync::Arc::new(self.dat.clone())));
                self.batch_job = Some(job);
            }
        });

        ui.add_space(8.0);

        let mut clear_job = false;
        if let Some(job) = &self.batch_job {
            let completed = self.batch_records.len();
            let total = job.total.max(1);
            let fraction = completed as f32 / total as f32;
            let elapsed = job.started_at.elapsed().as_secs_f32();
            let eta = if completed > 0 {
                let per_item = elapsed / completed as f32;
                let remaining = (total - completed) as f32 * per_item;
                format!(" — ETA {:.0}s", remaining.max(0.0))
            } else {
                String::new()
            };
            ui.add(egui::ProgressBar::new(fraction).text(format!("{completed} / {total}{eta}")).animate(true));
            if completed >= job.total {
                let verb = match self.batch_action {
                    BatchAction::ExportInfo | BatchAction::Verify => "processed",
                    BatchAction::Convert | BatchAction::ConvertAndExportInfo => "converted",
                };
                ui.colored_label(
                    crate::theme::good(),
                    format!("✅ Batch complete: {} {verb}, {} failed", job.total - self.batch_error_count, self.batch_error_count),
                );
                clear_job = true;
            }
        }
        if clear_job {
            self.batch_job = None;
        }

        ui.separator();
        if let Some(status) = &self.batch_status {
            ui.label(status);
        }
        self.ui_batch_summary(ui, running);
        ui.label("Log:");
        egui::ScrollArea::vertical().id_salt("batch_log").stick_to_bottom(true).max_height(220.0).show(ui, |ui| {
            for line in &self.batch_log {
                ui.label(line);
            }
        });
    }

    /// Exports every scanned ROM as one combined document.
    fn save_batch_export_combined(&mut self) {
        let fmt = self.batch_export_format;
        let ext = fmt.extension();
        let name = format!("turtle64_results.{ext}");
        if let Some(path) = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(&name).save_file() {
            let body = export::render_combined(&self.batch_records, fmt);
            self.batch_status = Some(match std::fs::write(&path, body) {
                Ok(()) => format!("✅ Results exported to {}", path.display()),
                Err(e) => {
                    crate::logging::error(&format!("export failed: {e}"));
                    format!("❌ Export failed: {e}")
                }
            });
        }
    }

    /// Exports one file per ROM into a chosen folder.
    fn save_batch_export_per_rom(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("Choose a folder for the per-ROM reports").pick_folder() {
            self.batch_status = Some(match export::write_per_rom(&self.batch_records, &dir, self.batch_export_format) {
                Ok(n) => format!("✅ Wrote {n} report(s) to {}", dir.display()),
                Err(e) => {
                    crate::logging::error(&format!("per-ROM export failed: {e}"));
                    format!("❌ Export failed: {e}")
                }
            });
        }
    }

    fn ui_batch_summary(&mut self, ui: &mut egui::Ui, running: bool) {
        if self.batch_records.is_empty() {
            return;
        }
        let summary = export::ScanSummary::tally(&self.batch_records);
        ui.heading(format!("📊 {}", tr("Scan summary")));
        ui.label(egui::RichText::new(summary.headline()).strong());
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("batch_export_format").selected_text(self.batch_export_format.label()).show_ui(ui, |ui| {
                for f in export::ReportFormat::ALL {
                    ui.selectable_value(&mut self.batch_export_format, f, f.label());
                }
            });
            if ui.button(format!("📑 {}", tr("Export combined file…"))).clicked() {
                self.save_batch_export_combined();
            }
            if ui.button(format!("🗂 {}", tr("Export one file per ROM…"))).clicked() {
                self.save_batch_export_per_rom();
            }
            if ui.add_enabled(!running && summary.verified > 0, egui::Button::new("🏷 Rename verified to No-Intro names…")).clicked() {
                self.rename_plan = Some(rename::plan_renames(&self.batch_records));
            }
            ui.checkbox(&mut self.batch_flagged_only, tr("Show only flagged files"));
        });
        {
            let mut seen = std::collections::HashSet::new();
            let candidates: Vec<(String, &'static str)> = self
                .batch_records
                .iter()
                .filter_map(|r| {
                    let name = r
                        .title
                        .clone()
                        .or_else(|| r.dat_name.clone())
                        .or_else(|| r.path.file_name().map(|n| n.to_string_lossy().into_owned()))?;
                    seen.insert(name.to_lowercase()).then(|| (name, r.status.label()))
                })
                .collect();
            let edit = egui::TextEdit::singleline(&mut self.batch_filter)
                .hint_text(format!("🔎 {}", tr("Filter by title, DAT name or path…")))
                .desired_width(420.0);
            egui::CompletionPopup::new(ui.make_persistent_id("batch_filter_popup")).word_boundary(|_| false).max_height(220.0).show(
                ui,
                edit,
                |q| {
                    let needle = q.word.trim().to_lowercase();
                    if needle.is_empty() {
                        return Vec::new();
                    }
                    candidates
                        .iter()
                        .filter(|(n, _)| n.to_lowercase().contains(&needle) && n.to_lowercase() != needle)
                        .take(8)
                        .map(|(n, status)| egui::Suggestion::new(n.clone()).description(*status))
                        .collect()
                },
            );
        }
        self.ui_rename_window(ui);

        let mut open: Option<std::path::PathBuf> = None;
        let filter = self.batch_filter.trim().to_lowercase();
        egui::ScrollArea::vertical().id_salt("batch_results").max_height(260.0).show(ui, |ui| {
            egui::Grid::new("batch_results_grid").striped(true).num_columns(3).show(ui, |ui| {
                for r in &self.batch_records {
                    if self.batch_flagged_only && !r.status.is_flagged() {
                        continue;
                    }
                    if !filter.is_empty() {
                        let hay =
                            format!("{} {} {}", r.title.as_deref().unwrap_or(""), r.dat_name.as_deref().unwrap_or(""), r.path.display())
                                .to_lowercase();
                        if !hay.contains(&filter) {
                            continue;
                        }
                    }
                    let color = match r.status {
                        export::ScanStatus::Verified => crate::theme::good(),
                        export::ScanStatus::BadDump | export::ScanStatus::Error => crate::theme::bad(),
                        export::ScanStatus::Unknown => crate::theme::warn(),
                        export::ScanStatus::NoDat | export::ScanStatus::Unclassified => ui.visuals().weak_text_color(),
                    };
                    ui.colored_label(color, r.status.label());
                    if ui.link(r.path.display().to_string()).on_hover_text("Open in the Single ROM tab").clicked() {
                        open = Some(r.path.clone());
                    }
                    ui.weak(r.dat_name.clone().or_else(|| r.error.clone()).unwrap_or_default());
                    ui.end_row();
                }
            });
        });
        if let Some(p) = open {
            self.load_single_rom(p);
            self.tab = super::Tab::Single;
        }
        ui.separator();
    }

    fn ui_rename_window(&mut self, ui: &mut egui::Ui) {
        let Some(plans) = &self.rename_plan else { return };
        let (mut confirm, mut cancel) = (false, false);
        egui::Window::new("Rename verified ROMs").collapsible(false).resizable(true).show(ui.ctx(), |ui| {
            let n = plans.iter().filter(|p| p.action == rename::RenameAction::Rename).count();
            let same = plans.iter().filter(|p| p.action == rename::RenameAction::AlreadyNamed).count();
            let conflicts = plans.iter().filter(|p| matches!(p.action, rename::RenameAction::Conflict(_))).count();
            ui.label(format!("{n} will be renamed, {same} already correct, {conflicts} skipped (conflicts). Nothing is overwritten."));
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for p in plans {
                    match &p.action {
                        rename::RenameAction::Rename => {
                            ui.label(format!("{}  →  {}", p.from.display(), p.to.file_name().unwrap_or_default().to_string_lossy()));
                        }
                        rename::RenameAction::Conflict(why) => {
                            ui.colored_label(crate::theme::warn(), format!("skip {}: {why}", p.from.display()));
                        }
                        rename::RenameAction::AlreadyNamed => {}
                    }
                }
            });
            ui.horizontal(|ui| {
                confirm = ui.add_enabled(n > 0, egui::Button::new("Rename files")).clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if cancel {
            self.rename_plan = None;
        } else if confirm {
            let plans = self.rename_plan.take().unwrap_or_default();
            let results = rename::execute(&plans);
            let (mut ok, mut failed) = (0, 0);
            for (from, to, res) in results {
                match res {
                    Ok(()) => {
                        ok += 1;
                        if let Some(r) = self.batch_records.iter_mut().find(|r| r.path == from) {
                            r.path = to;
                        }
                    }
                    Err(e) => {
                        failed += 1;
                        crate::logging::error(&format!("rename {} failed: {e}", from.display()));
                    }
                }
            }
            self.batch_status = Some(format!("🏷 Renamed {ok} file(s), {failed} failed."));
        }
    }
}
