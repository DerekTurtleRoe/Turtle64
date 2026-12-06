//! "Patch" tab: IPL3 boot-code patching plus header edits (region, PI bus
//! timings, game version). Edits accumulate on a working copy (`patched_rom`)
//! of the ROM from the Single ROM tab and are only written out on save.

use super::Turtle64App;
use crate::header_patch::{self, HeaderEdits, PiFields};
use crate::rom::RomInfo;
use eframe::egui;

const CHECK_CODE_NOTE: &str = "The 'check code' is commonly called CRC1/CRC2 or CRC Hi/CRC Lo (header bytes 0x10-0x17).";

/// A small painted triangle button (no font glyphs, so it renders everywhere).
fn arrow_button(ui: &mut egui::Ui, up: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
    let visuals = ui.style().interact(&response);
    ui.painter().rect_filled(rect, 4.0, visuals.bg_fill);
    let c = rect.center();
    let (w, h) = (5.0, 3.5);
    let pts = if up {
        vec![egui::pos2(c.x - w, c.y + h), egui::pos2(c.x + w, c.y + h), egui::pos2(c.x, c.y - h)]
    } else {
        vec![egui::pos2(c.x - w, c.y - h), egui::pos2(c.x + w, c.y - h), egui::pos2(c.x, c.y + h)]
    };
    ui.painter().add(egui::Shape::convex_polygon(pts, visuals.fg_stroke.color, egui::Stroke::NONE));
    response
}

/// Up/down arrows plus a typed-entry drag value, clamped to `0..=max`.
fn spin(ui: &mut egui::Ui, value: &mut u8, max: u8, hex: bool) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        if arrow_button(ui, false).clicked() {
            *value = value.saturating_sub(1);
        }
        let mut dv = egui::DragValue::new(value).range(0..=max);
        if hex {
            dv = dv.hexadecimal(2, false, true).prefix("0x");
        }
        ui.add(dv);
        if arrow_button(ui, true).clicked() {
            *value = value.saturating_add(1).min(max);
        }
    });
    *value != before
}

impl Turtle64App {
    /// The ROM that patches build on: the in-progress patched copy if any.
    pub(super) fn working_rom(&self) -> Option<&RomInfo> {
        self.patched_rom.as_ref().or(self.single_rom.as_ref())
    }

    fn sync_patch_form(&mut self) {
        let Some(rom) = self.working_rom() else { return };
        let Some(h) = rom.header.as_ref() else { return };
        let (region, pi, version) = (h.destination_code as u8, PiFields::from_timings(h.pi_timings), h.rom_version);
        self.patch_region = region;
        self.patch_pi = pi;
        self.patch_version = version;
        self.patch_form_synced = true;
    }

    fn apply_header_edits(&mut self) {
        let Some(rom) = self.working_rom() else { return };
        let Some(h) = rom.header.as_ref() else { return };
        let edits = HeaderEdits {
            region: (self.patch_region != h.destination_code as u8).then_some(self.patch_region),
            pi: (self.patch_pi != PiFields::from_timings(h.pi_timings)).then_some(self.patch_pi),
            version: (self.patch_version != h.rom_version).then_some(self.patch_version),
        };
        if edits.region.is_none() && edits.pi.is_none() && edits.version.is_none() {
            self.patch_status = Some("Nothing to apply — no header values were changed.".into());
            self.patch_error = None;
            return;
        }
        match rom.with_header_edits(&edits, Some(&self.dat)) {
            Ok((patched, notes)) => {
                self.patch_error = None;
                self.patch_status = Some(if notes.is_empty() {
                    "✅ Header edits applied — preview below, choose \"Save patched ROM As…\" to write it out".to_string()
                } else {
                    format!("✅ Header edits applied ({}) — save to write them out", notes.join("; "))
                });
                self.patched_rom = Some(patched);
                self.patch_form_synced = false;
            }
            Err(e) => {
                crate::logging::error(&format!("header edit failed: {e}"));
                self.patch_error = Some(format!("Failed to apply header edits: {e}"));
            }
        }
    }

    pub(super) fn ui_patch(&mut self, ui: &mut egui::Ui) {
        let Some(rom) = self.working_rom().cloned() else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.weak("Open a ROM on the 🔍 Single ROM tab (or drop one here) to patch it.");
            });
            return;
        };
        if rom.unclassified {
            ui.colored_label(
                crate::theme::warn(),
                "This image is read-only. To patch it, explicitly choose its ROM byte order on the Single ROM tab.",
            );
            return;
        }
        if !self.patch_form_synced {
            self.sync_patch_form();
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(rom.path.display().to_string());
                if self.patched_rom.is_some() && ui.button("↩ Discard all patches").clicked() {
                    self.patched_rom = None;
                    self.patch_status = None;
                    self.patch_error = None;
                    self.patch_form_synced = false;
                }
            });
            ui.weak("Patches are applied to an in-memory copy; the original file is never modified. Save the result when you're done.");

            ui.add_space(8.0);
            ui.separator();
            ui.heading("🧾 Header");
            match rom.header.as_ref() {
                None => {
                    ui.colored_label(crate::theme::bad(), "This ROM has no parseable header.");
                }
                Some(h) => {
                    let homebrew = h.homebrew.is_some();
                    egui::Grid::new("patch_header_grid").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                        ui.strong("Region");
                        let current = self.patch_region as char;
                        egui::ComboBox::from_id_salt("patch_region")
                            .selected_text(format!("{} — {}", display_code(current), crate::header::destination_name(current)))
                            .show_ui(ui, |ui| {
                                for &code in header_patch::REGION_CODES {
                                    let c = code as char;
                                    ui.selectable_value(
                                        &mut self.patch_region,
                                        code,
                                        format!("{} — {}", display_code(c), crate::header::destination_name(c)),
                                    );
                                }
                            });
                        ui.end_row();

                        ui.strong("PI timings");
                        ui.label(format!("0x{:08X}", self.patch_pi_value()));
                        ui.end_row();

                        ui.strong("  Release (RLS, 0-3)");
                        spin(ui, &mut self.patch_pi.rls, 3, false);
                        ui.end_row();
                        ui.strong("  Page size (PGS, 0-15)");
                        spin(ui, &mut self.patch_pi.pgs, 15, false);
                        ui.end_row();
                        ui.strong("  Pulse width (PWD)");
                        spin(ui, &mut self.patch_pi.pwd, 255, true);
                        ui.end_row();
                        ui.strong("  Latency (LAT)");
                        spin(ui, &mut self.patch_pi.lat, 255, true);
                        ui.end_row();

                        ui.strong("Game version");
                        ui.add_enabled_ui(!homebrew, |ui| {
                            spin(ui, &mut self.patch_version, 255, false);
                        });
                        ui.end_row();
                    });
                    if ui.button("Reset PI timings to standard (0x80371240)").clicked() {
                        self.patch_pi = PiFields::STANDARD;
                    }
                    if homebrew {
                        ui.weak(
                            "This ROM has an Advanced Homebrew header: byte 0x3F is the save type there, not a game version, \
                             so the version can't be edited.",
                        );
                    }
                    ui.weak(
                        "Byte 0x00 is reserved and always preserved. Header edits don't change the check code \
                         (it covers only 0x1000-0x100FFF).",
                    );
                    if ui.button("✏ Apply header edits").clicked() {
                        self.apply_header_edits();
                    }
                }
            }

            ui.add_space(12.0);
            ui.separator();
            ui.heading("🚀 IPL3 Boot Code");
            ui.label(format!("IPL3 compatibility: {} — IPL3 spans ROM offset 0x40-0x1000 (0xFC0 bytes)", rom.cic.label()));
            self.ui_ipl3_controls(ui);

            ui.add_space(12.0);
            ui.separator();
            self.ui_cheat_controls(ui);

            if let Some(err) = &self.patch_error {
                ui.colored_label(crate::theme::bad(), err);
            }
            if let Some(status) = &self.patch_status {
                ui.colored_label(crate::theme::good(), status);
            }

            if let Some(patched) = self.patched_rom.clone() {
                egui::CollapsingHeader::new("🔍 Patched ROM preview").default_open(true).show(ui, |ui| {
                    egui::Grid::new("patched_preview_grid").num_columns(2).striped(true).show(ui, |ui| {
                        ui.strong("New CIC / IPL3 compatibility");
                        ui.label(patched.cic.label());
                        ui.end_row();

                        ui.strong("New calculated check code").on_hover_text(CHECK_CODE_NOTE);
                        match (patched.calculated_crc1, patched.calculated_crc2) {
                            (Some(c1), Some(c2)) => {
                                ui.label(format!("0x{c1:08X} / 0x{c2:08X}"));
                            }
                            _ => {
                                ui.weak("Unable to calculate (unknown or unsupported IPL3, or truncated ROM)");
                            }
                        }
                        ui.end_row();

                        if let Some(h) = &patched.header {
                            ui.strong("Header check code (after patch)").on_hover_text(CHECK_CODE_NOTE);
                            ui.label(format!("0x{:08X} / 0x{:08X}", h.crc1, h.crc2));
                            ui.end_row();
                            ui.strong("Region / version");
                            ui.label(format!("{} / v{}", display_code(h.destination_code), h.rom_version));
                            ui.end_row();
                            ui.strong("PI timings");
                            ui.label(format!("0x{:08X}", h.pi_timings));
                            ui.end_row();
                        }

                        ui.strong("Checksum matches header");
                        match patched.checksum_valid {
                            Some(true) => {
                                ui.colored_label(crate::theme::good(), "Yes ✅");
                            }
                            Some(false) => {
                                ui.colored_label(crate::theme::bad(), "No ⚠");
                            }
                            None => {
                                ui.weak("Unknown");
                            }
                        }
                        ui.end_row();

                        ui.strong("CRC32");
                        ui.label(format!("{:08X}", patched.hashes.crc32));
                        ui.end_row();
                        ui.strong("SHA-1");
                        ui.label(&patched.hashes.sha1);
                        ui.end_row();
                        ui.strong("No-Intro");
                        ui.label(patched.verification.label());
                        ui.end_row();
                    });
                });
            }
            if self.patched_rom.is_some() {
                ui.horizontal(|ui| {
                    ui.label("Save as:");
                    egui::ComboBox::from_id_salt("patch_save_format").selected_text(self.single_target_format.label()).show_ui(ui, |ui| {
                        for fmt in crate::rom_format::RomFormat::all_targets() {
                            ui.selectable_value(&mut self.single_target_format, fmt, fmt.label());
                        }
                    });
                    if ui.button("💾 Save patched ROM As…").clicked() {
                        self.save_patched_rom_dialog();
                    }
                });
            }
        });
    }

    fn patch_pi_value(&self) -> u32 {
        let p = &self.patch_pi;
        ((p.rls as u32 & 3) << 28) | ((p.pgs as u32 & 15) << 24) | ((p.pwd as u32) << 8) | p.lat as u32 | 0x8000_0000
    }

    fn ui_cheat_controls(&mut self, ui: &mut egui::Ui) {
        use crate::cheat::CodeFormat;
        ui.heading("GameShark / Action Replay / Xplorer64 — Experimental");
        ui.label("Static ROM edits only: enter one XXXXXXXX YYYY code per line.");
        ui.colored_label(crate::theme::warn(), "A RAM address is not a ROM offset. Supply a verified mapping for this exact game and revision; compressed or dynamically loaded data cannot be mapped this way.");
        ui.weak("80/81 repeated writes and F0/F1 (or Xplorer64 2A) write-once codes become permanent file edits, not runtime cheats. Conditionals, repeaters, buttons, enablers and other runtime codes are rejected.");
        ui.horizontal(|ui| {
            ui.label("Input format:");
            ui.selectable_value(&mut self.cheat_format, CodeFormat::GameShark, "GameShark / Action Replay");
            ui.selectable_value(&mut self.cheat_format, CodeFormat::XplorerPlain, "Xplorer64 (plain)");
            ui.selectable_value(&mut self.cheat_format, CodeFormat::Xplorer, "Encrypted Xplorer64");
        });
        ui.add(
            egui::TextEdit::multiline(&mut self.cheat_codes).desired_rows(5).desired_width(460.0).hint_text("80001000 00AB\n81001002 1234"),
        );
        ui.weak("Mapping describes one contiguous, uncompressed region; all values are hexadecimal.");
        egui::Grid::new("cheat_mapping").num_columns(2).show(ui, |ui| {
            ui.label("RAM start (e.g. 80001000)");
            ui.text_edit_singleline(&mut self.cheat_ram_start);
            ui.end_row();
            ui.label("ROM start offset");
            ui.text_edit_singleline(&mut self.cheat_rom_start);
            ui.end_row();
            ui.label("Mapping length in bytes");
            ui.text_edit_singleline(&mut self.cheat_length);
            ui.end_row();
        });
        ui.checkbox(&mut self.cheat_fix_crc, "Recalculate CRC1/CRC2 when the checksum region changes");
        if !self.cheat_fix_crc {
            ui.colored_label(crate::theme::warn(), "Leaving the old check code can prevent the patched ROM from booting.");
        }
        if ui.button("Apply cheat codes to working copy").clicked() {
            let result = (|| -> anyhow::Result<RomInfo> {
                let hex = |s: &str| usize::from_str_radix(s.trim().trim_start_matches("0x").trim_start_matches("0X"), 16);
                let mapping = crate::cheat::Mapping {
                    ram_start: u32::try_from(hex(&self.cheat_ram_start)?)?,
                    rom_start: hex(&self.cheat_rom_start)?,
                    length: hex(&self.cheat_length)?,
                };
                let codes = crate::cheat::parse(&self.cheat_codes, self.cheat_format)?;
                let rom = self.working_rom().ok_or_else(|| anyhow::anyhow!("No ROM loaded"))?;
                anyhow::ensure!(rom.detected_format != crate::rom_format::RomFormat::Unknown, "unrecognized ROM byte order");
                let data = crate::cheat::patch(&rom.be_data, &codes, mapping, self.cheat_fix_crc)?;
                Ok(RomInfo::from_be_data(rom.path.clone(), rom.detected_format, rom.has_ique_header, data, None, Some(&self.dat)))
            })();
            match result {
                Ok(patched) => {
                    self.patched_rom = Some(patched);
                    self.patch_error = None;
                    self.patch_status = Some("Cheat edits applied to the working copy; save the patched ROM below.".into());
                }
                Err(error) => {
                    self.patch_status = None;
                    self.patch_error = Some(format!("Cheat patch failed: {error:#}"));
                }
            }
        }
    }

    fn ui_ipl3_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("📤 Dump IPL3 to file…").clicked() {
                self.dump_ipl3_dialog();
            }
            ui.label(format!("Bootcodes folder: {}", crate::bootcode::bootcodes_dir().display()));
            if ui.button("🔄 Refresh list").clicked() {
                self.refresh_bootcode_list();
            }
        });

        ui.horizontal(|ui| {
            ui.label("Available dumped IPL3s:");
            let selected_label = self
                .selected_bootcode
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "(none selected)".to_string());
            egui::ComboBox::from_id_salt("bootcode_select").selected_text(selected_label).show_ui(ui, |ui| {
                for path in self.bootcode_list.clone() {
                    let label = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
                    ui.selectable_value(&mut self.selected_bootcode, Some(path), label);
                }
            });
        });
        ui.weak("libdragon_r1.bin .. libdragon_r8.bin (all 8 libdragon open-source IPL3 revisions) are bundled and seeded into the bootcodes folder automatically.");
        if self.bootcode_list.is_empty() {
            ui.weak(format!(
                "No 0xFC0-byte IPL3 dumps found. Drop some into {} (any filename, must be exactly 4032 bytes).",
                crate::bootcode::bootcodes_dir().display()
            ));
        }

        ui.checkbox(&mut self.fix_crc_on_patch, "Recalculate & rewrite header check code (CRC1/CRC2) for the new IPL3/CIC pairing");

        ui.add_enabled_ui(self.selected_bootcode.is_some(), |ui| {
            if ui.button("🔧 Patch selected IPL3 into this ROM").clicked() {
                self.patch_selected_bootcode();
            }
        });
    }
}

fn display_code(c: char) -> String {
    if c == '\0' {
        "none".to_string()
    } else {
        c.to_string()
    }
}
