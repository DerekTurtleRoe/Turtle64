//! Turtle64 egui application: UI glue tying together ROM loading, header
//! display, hashing, DAT verification, single-file conversion, and batch
//! conversion with progress reporting.

use crate::batch::{BatchEvent, BatchJob};
use crate::dat::{DatCollection, DatKind};
use crate::dd_disk::{DdDiskInfo, DiskFormat};
use crate::dd_mfs::MfsEntry;
use crate::i18n::tr;
use crate::rom::RomInfo;
use crate::rom_format::RomFormat;
use eframe::egui;
use std::path::{Path, PathBuf};

/// Appends `suffix` to a path's full file name (name + extension), e.g.
/// `game.z64` + `_info.txt` -> `game.z64_info.txt`, preserving the parent
/// directory. Used so an auto-generated info report sits right next to the
/// file it describes without a second save dialog.
fn append_to_file_name(path: &Path, suffix: &str) -> PathBuf {
    let name = path.file_name().map(|s| format!("{}{suffix}", s.to_string_lossy())).unwrap_or_else(|| format!("output{suffix}"));
    path.with_file_name(name)
}

fn same_existing_file(a: &Path, b: &Path) -> bool {
    a == b || std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(x, y)| x == y)
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Single,
    Patch,
    Compare,
    Batch,
    Disk,
    Ique,
    Log,
    Settings,
    About,
}

/// What the Batch tab's "Action" selector does to each input ROM. Mirrors
/// `batch::BatchMode`, but kept separate since it drives UI state (e.g.
/// whether the target-format picker is shown) independently of the target
/// format itself.
#[derive(PartialEq, Clone, Copy)]
enum BatchAction {
    Convert,
    ExportInfo,
    ConvertAndExportInfo,
    Verify,
}

pub struct Turtle64App {
    tab: Tab,

    // DAT database (shared, immutable once loaded)
    dat: DatCollection,
    dat_error: Option<String>,
    dat_status: Option<String>,

    // Single ROM tab
    single_rom: Option<RomInfo>,
    single_error: Option<String>,
    single_status: Option<String>,
    single_target_format: RomFormat,
    single_use_native_hashes: bool,
    single_inspection_mode: crate::rom::InspectionMode,
    single_export_info_after_convert: bool,

    // IPL3 boot-code dump/patch (Single ROM tab)
    bootcode_list: Vec<PathBuf>,
    selected_bootcode: Option<PathBuf>,
    fix_crc_on_patch: bool,
    metadata_lang: Option<String>,
    patched_rom: Option<RomInfo>,
    patch_error: Option<String>,
    patch_status: Option<String>,

    // Patch tab (header edit form)
    patch_region: u8,
    patch_pi: crate::header_patch::PiFields,
    patch_version: u8,
    patch_form_synced: bool,
    cheat_codes: String,
    cheat_format: crate::cheat::CodeFormat,
    cheat_ram_start: String,
    cheat_rom_start: String,
    cheat_length: String,
    cheat_fix_crc: bool,

    // Compare tab
    compare_a: Option<RomInfo>,
    compare_b: Option<RomInfo>,
    compare_error: Option<String>,

    // Persistent settings, update check, scan results
    settings: crate::settings::Settings,
    update_rx: Option<std::sync::mpsc::Receiver<crate::update::UpdateResult>>,
    update_result: Option<crate::update::UpdateResult>,
    batch_records: Vec<crate::export::ScanRecord>,
    batch_flagged_only: bool,
    batch_filter: String,
    applied_appearance: Option<(crate::theme::ThemeMode, crate::theme::Scheme, [u8; 3], String)>,
    rename_plan: Option<Vec<crate::rename::RenamePlan>>,
    batch_status: Option<String>,
    batch_export_format: crate::export::ReportFormat,
    log_text: String,
    log_loaded_at: Option<std::time::Instant>,
    log_errors_only: bool,

    // Batch tab
    batch_inputs: Vec<PathBuf>,
    batch_target_format: RomFormat,
    batch_action: BatchAction,
    batch_output_dir: Option<PathBuf>,
    batch_same_as_source: bool,
    batch_job: Option<BatchJob>,
    batch_log: Vec<String>,
    batch_error_count: usize,

    // 64DD Disk tab
    disk_info: Option<DdDiskInfo>,
    disk_error: Option<String>,
    disk_target_format: DiskFormat,
    disk_status: Option<String>,
    disk_export_info_after_convert: bool,

    // iQue tab
    ique_cmd: Option<crate::cmd::CmdFile>,
    ique_cmd_error: Option<String>,
    ique_cmd_auto: bool,
    ique_dec: ique_tab::IqueDecryptState,
    ique_nand: ique_tab::IqueNandState,
}

impl Default for Turtle64App {
    fn default() -> Self {
        Self {
            tab: Tab::Single,
            dat: DatCollection::default(),
            dat_error: None,
            dat_status: None,
            single_rom: None,
            single_error: None,
            single_status: None,
            single_target_format: RomFormat::BigEndian,
            single_use_native_hashes: true,
            single_inspection_mode: Default::default(),
            single_export_info_after_convert: false,
            bootcode_list: {
                let _ = crate::bootcode::ensure_bootcodes_dir();
                crate::bootcode::list_bootcodes()
            },
            selected_bootcode: None,
            fix_crc_on_patch: true,
            metadata_lang: None,
            patched_rom: None,
            patch_error: None,
            patch_status: None,
            patch_region: 0,
            patch_pi: crate::header_patch::PiFields::STANDARD,
            patch_version: 0,
            patch_form_synced: false,
            cheat_codes: String::new(),
            cheat_format: Default::default(),
            cheat_ram_start: String::new(),
            cheat_rom_start: String::new(),
            cheat_length: String::new(),
            cheat_fix_crc: true,
            compare_a: None,
            compare_b: None,
            compare_error: None,
            settings: Default::default(),
            update_rx: None,
            update_result: None,
            batch_records: Vec::new(),
            batch_flagged_only: false,
            batch_filter: String::new(),
            applied_appearance: None,
            rename_plan: None,
            batch_status: None,
            batch_export_format: crate::export::ReportFormat::Csv,
            log_text: String::new(),
            log_loaded_at: None,
            log_errors_only: false,
            batch_inputs: Vec::new(),
            batch_target_format: RomFormat::BigEndian,
            batch_action: BatchAction::Convert,
            batch_output_dir: None,
            batch_same_as_source: true,
            batch_job: None,
            batch_log: Vec::new(),
            batch_error_count: 0,
            disk_info: None,
            disk_error: None,
            disk_target_format: DiskFormat::Ndd,
            disk_status: None,
            disk_export_info_after_convert: false,
            ique_cmd: None,
            ique_cmd_error: None,
            ique_cmd_auto: false,
            ique_dec: Default::default(),
            ique_nand: Default::default(),
        }
    }
}

impl Turtle64App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self { settings: crate::settings::Settings::load(), ..Self::default() };
        app.sync_appearance(&cc.egui_ctx);
        app.apply_settings();
        app
    }

    /// Applies theme, language and fonts whenever the relevant settings differ
    /// from what is currently applied.
    fn sync_appearance(&mut self, ctx: &egui::Context) {
        let s = &self.settings;
        let key = (s.theme_mode, s.theme_scheme, s.theme_custom, s.language.clone());
        if self.applied_appearance.as_ref() != Some(&key) {
            let lang: &str = if s.language == "auto" { crate::i18n::detect_system() } else { &s.language };
            let lang_changed = self.applied_appearance.as_ref().map(|a| a.3.as_str()) != Some(s.language.as_str());
            crate::i18n::set_language(lang);
            if lang_changed {
                crate::fonts::install(ctx, crate::i18n::current_code());
            }
            crate::theme::apply(ctx, s.theme_mode, s.theme_scheme, s.theme_custom);
            self.applied_appearance = Some(key);
        }
        crate::theme::sync_dark(ctx.global_style().visuals.dark_mode);
    }

    /// Restores persisted UI settings and re-validates the saved DAT paths:
    /// files that vanished are reported rather than silently dropped.
    fn apply_settings(&mut self) {
        let s = self.settings.clone();
        self.single_use_native_hashes = s.use_native_hashes;
        self.fix_crc_on_patch = s.fix_crc_on_patch;
        self.batch_same_as_source = s.batch_same_as_source;
        self.batch_output_dir = s.batch_output_dir.clone();
        if let Some(f) = RomFormat::all_targets().into_iter().find(|f| f.extension() == s.batch_target_ext) {
            self.batch_target_format = f;
        }
        if let Some(f) = RomFormat::all_targets().into_iter().find(|f| f.extension() == s.single_target_ext) {
            self.single_target_format = f;
        }
        self.tab = match s.last_tab.as_str() {
            "patch" => Tab::Patch,
            "compare" => Tab::Compare,
            "batch" => Tab::Batch,
            "disk" => Tab::Disk,
            "ique" => Tab::Ique,
            "log" => Tab::Log,
            "settings" => Tab::Settings,
            "about" => Tab::About,
            _ => Tab::Single,
        };
        if s.check_updates {
            self.update_rx = Some(crate::update::spawn_check());
        }
        let (existing, missing): (Vec<_>, Vec<_>) = s.dat_paths.iter().cloned().partition(|p| p.is_file());
        if !existing.is_empty() {
            let results = self.dat.load_files(&existing);
            self.apply_dat_load_results(results);
        }
        if !missing.is_empty() {
            let names: Vec<String> = missing.iter().map(|p| p.display().to_string()).collect();
            let prior = self.dat_error.take().map(|e| format!("{e}\n")).unwrap_or_default();
            self.dat_error = Some(format!("{prior}Saved DAT file(s) no longer found: {}", names.join(", ")));
        }
    }

    fn tab_key(&self) -> &'static str {
        match self.tab {
            Tab::Single => "single",
            Tab::Patch => "patch",
            Tab::Compare => "compare",
            Tab::Batch => "batch",
            Tab::Disk => "disk",
            Tab::Ique => "ique",
            Tab::Log => "log",
            Tab::Settings => "settings",
            Tab::About => "about",
        }
    }

    /// Mirrors current UI state into the settings file; only writes when
    /// something actually changed.
    fn persist_settings(&mut self) {
        let mut s = self.settings.clone();
        s.dat_paths = DatKind::ALL.iter().filter_map(|k| self.dat.get(*k).map(|d| d.path.clone())).collect();
        s.use_native_hashes = self.single_use_native_hashes;
        s.fix_crc_on_patch = self.fix_crc_on_patch;
        s.batch_same_as_source = self.batch_same_as_source;
        s.batch_output_dir = self.batch_output_dir.clone();
        s.batch_target_ext = self.batch_target_format.extension().to_string();
        s.single_target_ext = self.single_target_format.extension().to_string();
        s.last_tab = self.tab_key().to_string();
        if s != self.settings {
            s.save();
            self.settings = s;
        }
    }

    fn remember_rom(&mut self, path: &Path) {
        crate::settings::push_recent(&mut self.settings.recent_roms, path);
    }

    fn remember_folder(&mut self, path: &Path) {
        crate::settings::push_recent(&mut self.settings.recent_folders, path);
    }

    /// Routes files/folders dropped onto the window by type and current tab.
    fn handle_dropped(&mut self, paths: Vec<PathBuf>) {
        let mut roms = Vec::new();
        let mut dats = Vec::new();
        for p in paths {
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if p.is_dir() {
                self.remember_folder(&p);
                self.batch_inputs.push(p);
                self.tab = Tab::Batch;
            } else if ext == "dat" || ext == "xml" {
                dats.push(p);
            } else if ext == "cmd" {
                match crate::cmd::CmdFile::load(&p) {
                    Ok(c) => {
                        self.ique_cmd = Some(c);
                        self.ique_cmd_error = None;
                        self.ique_cmd_auto = false;
                    }
                    Err(e) => self.ique_cmd_error = Some(format!("Could not parse {}: {e}", p.display())),
                }
                self.tab = Tab::Ique;
            } else if matches!(ext.as_str(), "ndd" | "d64") {
                self.load_disk(p);
                self.tab = Tab::Disk;
            } else {
                roms.push(p);
            }
        }
        if !dats.is_empty() {
            let results = self.dat.load_files(&dats);
            self.apply_dat_load_results(results);
        }
        if roms.is_empty() {
            return;
        }
        match self.tab {
            Tab::Batch => self.batch_inputs.extend(roms),
            Tab::Compare => {
                for r in roms.into_iter().take(2) {
                    self.load_compare_rom(r, None);
                }
            }
            _ => {
                if roms.len() > 1 {
                    self.batch_inputs.extend(roms);
                    self.tab = Tab::Batch;
                } else {
                    self.load_single_rom(roms.remove(0));
                    if self.tab != Tab::Patch {
                        self.tab = Tab::Single;
                    }
                }
            }
        }
    }

    /// Loads into slot A/B (`None` fills the first empty slot, else B).
    fn load_compare_rom(&mut self, path: PathBuf, slot: Option<bool>) {
        match RomInfo::load(&path, Some(&self.dat), false) {
            Ok(info) if info.unclassified => {
                self.compare_error = Some(format!("{} is an unclassified image; ROM comparison is unavailable.", path.display()));
            }
            Ok(info) => {
                self.compare_error = None;
                self.remember_rom(&path);
                let to_a = slot.unwrap_or(self.compare_a.is_none());
                if to_a {
                    self.compare_a = Some(info);
                } else {
                    self.compare_b = Some(info);
                }
            }
            Err(e) => self.compare_error = Some(format!("Failed to load {}: {e}", path.display())),
        }
    }

    fn load_dat_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("No-Intro DAT", &["dat", "xml"]).pick_file() {
            let results = self.dat.load_files(&[path]);
            self.apply_dat_load_results(results);
        }
    }

    /// Lets the user multi-select several (or all 8) No-Intro N64 DAT files
    /// at once, so they don't have to load them one at a time and switch
    /// between "which DAT is currently active" — each file is parsed and
    /// automatically routed into its matching [`DatKind`] slot.
    fn load_all_dats_dialog(&mut self) {
        let paths = rfd::FileDialog::new().add_filter("No-Intro DAT", &["dat", "xml"]).pick_files();
        if let Some(paths) = paths {
            let results = self.dat.load_files(&paths);
            self.apply_dat_load_results(results);
        }
    }

    fn apply_dat_load_results(&mut self, results: Vec<(PathBuf, Result<crate::dat::DatKind, String>)>) {
        let mut loaded = Vec::new();
        let mut failed = Vec::new();
        for (path, result) in results {
            match result {
                Ok(kind) => loaded.push(kind.label().to_string()),
                Err(e) => failed.push(format!("{}: {e}", path.display())),
            }
        }
        if !loaded.is_empty() {
            self.dat_status = Some(format!("✅ Loaded: {}", loaded.join(", ")));
        }
        self.dat_error = if failed.is_empty() { None } else { Some(failed.join("\n")) };
        // Loading a DAT can change verification results for an already-open
        // ROM/disk, so re-run against the newly loaded DAT set immediately.
        self.reload_single_rom();
    }

    /// Re-reads every currently loaded DAT from its original file path (no
    /// network access — see `DatCollection::recheck_all`), for the manual
    /// "Check for DAT updates" button: if the user has since downloaded a
    /// newer DAT to the same path, this picks up the new version/date/entry
    /// count without re-browsing for the file.
    fn recheck_dats(&mut self) {
        if self.dat.is_empty() {
            self.dat_status = None;
            self.dat_error = Some("No DAT files loaded yet — use \"Load DAT…\" or \"Load all DATs…\" first.".to_string());
            return;
        }
        let results = self.dat.recheck_all();
        let mut failed = Vec::new();
        for (kind, result) in &results {
            if let Err(e) = result {
                failed.push(format!("{}: {e}", kind.label()));
            }
        }
        self.dat_status = Some(format!("🔄 Re-checked {} loaded DAT file(s) from disk.", results.len()));
        self.dat_error = if failed.is_empty() { None } else { Some(failed.join("\n")) };
        self.reload_single_rom();
    }

    fn open_rom_dialog(&mut self) {
        if let Some(path) =
            rfd::FileDialog::new().add_filter("N64 ROMs", crate::rom::ROM_EXTENSIONS).add_filter("All files", &["*"]).pick_file()
        {
            self.load_single_rom(path);
        }
    }

    fn load_single_rom(&mut self, path: PathBuf) {
        if self.single_rom.as_ref().is_some_and(|old| old.path != path) {
            self.single_inspection_mode = crate::rom::InspectionMode::Auto;
        }
        match RomInfo::load_with_mode(&path, Some(&self.dat), self.single_use_native_hashes, self.single_inspection_mode) {
            Ok(info) => {
                if self.single_rom.as_ref().is_none_or(|old| old.path != path) {
                    self.cheat_codes.clear();
                    self.cheat_ram_start.clear();
                    self.cheat_rom_start.clear();
                    self.cheat_length.clear();
                }
                self.remember_rom(&path);
                self.patch_form_synced = false;
                self.single_error = None;
                self.single_status = None;
                self.load_alongside_cmd(&path);
                self.single_rom = Some(info);
                self.patched_rom = None;
                self.patch_error = None;
                self.patch_status = None;
            }
            Err(e) => {
                self.single_error = Some(format!("Failed to load ROM: {e}"));
                self.single_rom = None;
                self.patched_rom = None;
            }
        }
    }

    /// Presumes nothing: a same-named .cmd next to the ROM is loaded for display,
    /// and the iQue tab reports whether it actually matches the ROM.
    fn load_alongside_cmd(&mut self, rom_path: &std::path::Path) {
        self.ique_cmd = None;
        self.ique_cmd_error = None;
        self.ique_cmd_auto = false;
        if let Some(p) = crate::cmd::find_alongside(rom_path) {
            match crate::cmd::CmdFile::load(&p) {
                Ok(c) => {
                    self.ique_cmd = Some(c);
                    self.ique_cmd_auto = true;
                }
                Err(e) => self.ique_cmd_error = Some(format!("Found {} but could not parse it: {e}", p.display())),
            }
        }
    }

    /// Re-runs `load_single_rom` against the already-open ROM's path, used
    /// when the native-hash checkbox is toggled so the displayed info
    /// reflects the new setting immediately.
    fn reload_single_rom(&mut self) {
        if let Some(path) = self.single_rom.as_ref().map(|r| r.path.clone()) {
            self.load_single_rom(path);
        }
    }

    fn export_rom_info_dialog(&mut self) {
        let Some(rom) = &self.single_rom else { return };
        let default_name =
            rom.path.file_name().map(|s| format!("{}_info.txt", s.to_string_lossy())).unwrap_or_else(|| "rom_info.txt".to_string());
        if let Some(out_path) = rfd::FileDialog::new().add_filter("Text file", &["txt"]).set_file_name(&default_name).save_file() {
            if same_existing_file(&out_path, &rom.path) {
                self.single_error = Some("Refusing to overwrite the input image with a report.".to_string());
                return;
            }
            match std::fs::write(&out_path, rom.info_text()) {
                Ok(()) => {
                    self.single_error = None;
                    self.single_status = Some(format!("✅ ROM info exported to {}", out_path.display()));
                }
                Err(e) => self.single_error = Some(format!("Failed to export ROM info: {e}")),
            }
        }
    }

    fn dump_ipl3_dialog(&mut self) {
        let Some(rom) = &self.single_rom else { return };
        let Some(ipl3) = rom.ipl3_bytes() else {
            self.patch_error = Some("ROM is too small to contain an IPL3 region.".to_string());
            return;
        };
        let default_dir = crate::bootcode::ensure_bootcodes_dir().unwrap_or_else(|_| crate::bootcode::bootcodes_dir());
        let default_name =
            rom.path.file_stem().map(|s| format!("{}_ipl3.bin", s.to_string_lossy())).unwrap_or_else(|| "ipl3_dump.bin".to_string());
        if let Some(out_path) = rfd::FileDialog::new().set_directory(&default_dir).set_file_name(&default_name).save_file() {
            match std::fs::write(&out_path, &ipl3) {
                Ok(()) => {
                    self.patch_error = None;
                    self.patch_status = Some(format!("✅ IPL3 dumped to {}", out_path.display()));
                    self.refresh_bootcode_list();
                }
                Err(e) => self.patch_error = Some(format!("Failed to write IPL3 dump: {e}")),
            }
        }
    }

    fn refresh_bootcode_list(&mut self) {
        let _ = crate::bootcode::ensure_bootcodes_dir();
        self.bootcode_list = crate::bootcode::list_bootcodes();
        if let Some(selected) = &self.selected_bootcode {
            if !self.bootcode_list.contains(selected) {
                self.selected_bootcode = None;
            }
        }
    }

    fn patch_selected_bootcode(&mut self) {
        let (Some(rom), Some(bootcode_path)) = (self.working_rom(), self.selected_bootcode.clone()) else {
            return;
        };
        let result = crate::bootcode::load_bootcode_file(&bootcode_path)
            .and_then(|ipl3| rom.with_patched_ipl3(&ipl3, self.fix_crc_on_patch, Some(&self.dat)));
        match result {
            Ok(patched) => {
                self.patch_error = None;
                self.patch_status = Some(format!(
                    "✅ Patched with {} — preview below, choose \"Save patched ROM As…\" to write it out",
                    bootcode_path.display()
                ));
                self.patched_rom = Some(patched);
            }
            Err(e) => {
                self.patch_error = Some(format!("Failed to patch IPL3: {e}"));
                self.patched_rom = None;
            }
        }
    }

    fn save_patched_rom_dialog(&mut self) {
        let Some(patched) = &self.patched_rom else { return };
        let default_name = patched
            .path
            .file_stem()
            .map(|s| format!("{}_patched.{}", s.to_string_lossy(), self.single_target_format.extension()))
            .unwrap_or_else(|| format!("patched.{}", self.single_target_format.extension()));
        if let Some(out_path) = rfd::FileDialog::new().set_file_name(&default_name).save_file() {
            if same_existing_file(&out_path, &patched.path) {
                self.patch_error = Some("Refusing to overwrite the original ROM.".to_string());
                return;
            }
            if let Err(e) = patched.convert_to_file(self.single_target_format, &out_path) {
                self.patch_error = Some(format!("Failed to save patched ROM: {e}"));
            } else {
                self.patch_error = None;
                self.patch_status = Some(format!("✅ Patched ROM saved to {}", out_path.display()));
            }
        }
    }

    fn open_disk_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("64DD Disk Images", crate::dd_disk::DISK_EXTENSIONS)
            .add_filter("All files", &["*"])
            .pick_file()
        {
            self.load_disk(path);
        }
    }

    fn load_disk(&mut self, path: PathBuf) {
        match DdDiskInfo::load(&path) {
            Ok(info) => {
                self.disk_error = None;
                self.disk_status = None;
                self.disk_info = Some(info);
            }
            Err(e) => {
                self.disk_error = Some(format!("Failed to load disk image: {e}"));
                self.disk_info = None;
            }
        }
    }

    fn export_disk_info_dialog(&mut self) {
        let Some(disk) = &self.disk_info else { return };
        let default_name =
            disk.path.file_name().map(|s| format!("{}_info.txt", s.to_string_lossy())).unwrap_or_else(|| "disk_info.txt".to_string());
        if let Some(out_path) = rfd::FileDialog::new().add_filter("Text file", &["txt"]).set_file_name(&default_name).save_file() {
            match std::fs::write(&out_path, disk.info_text()) {
                Ok(()) => {
                    self.disk_error = None;
                    self.disk_status = Some(format!("✅ Disk info exported to {}", out_path.display()));
                }
                Err(e) => self.disk_error = Some(format!("Failed to export disk info: {e}")),
            }
        }
    }

    fn save_converted_disk_dialog(&mut self) {
        let Some(disk) = &self.disk_info else { return };
        let default_name = disk
            .path
            .file_stem()
            .map(|s| format!("{}.{}", s.to_string_lossy(), self.disk_target_format.extension()))
            .unwrap_or_else(|| format!("disk.{}", self.disk_target_format.extension()));
        if let Some(out_path) = rfd::FileDialog::new().set_file_name(&default_name).save_file() {
            let target = self.disk_target_format;
            match disk.convert_to_file(target, &out_path) {
                Ok(()) => {
                    self.disk_status = Some(format!("✅ Saved {} to {}", target.label(), out_path.display()));
                    self.disk_error = None;
                    if self.disk_export_info_after_convert {
                        let info_out_path = append_to_file_name(&out_path, "_info.txt");
                        let report = disk.conversion_info_text(target, &out_path);
                        match std::fs::write(&info_out_path, report) {
                            Ok(()) => {
                                self.disk_status = Some(format!(
                                    "✅ Saved {} to {}; info exported to {}",
                                    target.label(),
                                    out_path.display(),
                                    info_out_path.display()
                                ));
                            }
                            Err(e) => self.disk_error = Some(format!("Conversion succeeded, but info export failed: {e}")),
                        }
                    }
                }
                Err(e) => self.disk_error = Some(format!("Failed to save converted disk image: {e}")),
            }
        }
    }

    fn extract_mfs_entry(&mut self, entry: MfsEntry) {
        let Some(disk) = &self.disk_info else { return };
        let Some(bytes) = disk.extract_mfs_file(&entry) else {
            self.disk_status = Some(format!("❌ Could not extract {}", entry.name));
            return;
        };
        if let Some(out_path) = rfd::FileDialog::new().set_file_name(&entry.name).save_file() {
            match std::fs::write(&out_path, &bytes) {
                Ok(()) => self.disk_status = Some(format!("✅ Extracted {} ({} bytes) to {}", entry.name, bytes.len(), out_path.display())),
                Err(e) => self.disk_status = Some(format!("❌ Failed to write {}: {e}", out_path.display())),
            }
        }
    }

    fn extract_all_mfs(&mut self) {
        let Some(disk) = &self.disk_info else { return };
        let Some(mfs) = &disk.mfs else { return };
        let Some(dir) = rfd::FileDialog::new().set_title("Select a folder to extract all files into").pick_folder() else {
            return;
        };
        let (mut ok, mut failed) = (0usize, 0usize);
        let mut first_err: Option<String> = None;
        for entry in mfs.entries.iter().filter(|e| !e.is_dir) {
            let mut out = dir.clone();
            let mut has_part = false;
            for part in mfs.full_path(entry).split(['/', '\\']) {
                let part = part.trim();
                if part.is_empty() || part == "." || part == ".." {
                    continue;
                }
                let clean: String =
                    part.chars().map(|c| if matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0') { '_' } else { c }).collect();
                out.push(clean);
                has_part = true;
            }
            if !has_part {
                out.push(&entry.name);
            }
            let result = disk.extract_mfs_file(entry).ok_or_else(|| "could not extract data".to_string()).and_then(|bytes| {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&out, bytes).map_err(|e| e.to_string())
            });
            match result {
                Ok(()) => ok += 1,
                Err(e) => {
                    failed += 1;
                    first_err.get_or_insert(format!("{}: {e}", entry.name));
                }
            }
        }
        self.disk_status = Some(if failed == 0 {
            format!("✅ Extracted {ok} file(s) to {}", dir.display())
        } else {
            format!(
                "⚠ Extracted {ok} file(s), {failed} failed (first: {}) — output folder: {}",
                first_err.unwrap_or_default(),
                dir.display()
            )
        });
    }

    fn poll_batch(&mut self) {
        let Some(job) = &mut self.batch_job else {
            return;
        };
        let mut disconnected = false;
        loop {
            match job.receiver.try_recv() {
                Ok(BatchEvent::Started { .. }) | Ok(BatchEvent::Finished) => {}
                Ok(BatchEvent::FileDone { path, result, record, .. }) => {
                    self.batch_records.push(*record);
                    match result {
                        Ok(out) => self.batch_log.push(format!("✅ {} -> {}", path.display(), out.display())),
                        Err(e) => {
                            self.batch_error_count += 1;
                            self.batch_log.push(format!("❌ {}: {}", path.display(), e));
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        let (done, total) = (self.batch_records.len(), job.total);
        if done >= total {
            let verb = match self.batch_action {
                BatchAction::ExportInfo | BatchAction::Verify => "processed",
                BatchAction::Convert | BatchAction::ConvertAndExportInfo => "converted",
            };
            self.batch_status =
                Some(format!("✅ Batch complete: {} {verb}, {} failed", total - self.batch_error_count, self.batch_error_count));
            self.batch_job = None;
        } else if disconnected && job.is_cancelled() {
            let message = format!("⏹ Batch stopped: {done} of {total} files processed, {} failed.", self.batch_error_count);
            self.batch_log.push(message.clone());
            self.batch_status = Some(message);
            self.batch_job = None;
        } else if disconnected {
            let message = format!("Batch stopped unexpectedly after {done} of {total} files.");
            crate::logging::error(&message);
            self.batch_log.push(format!("❌ {message}"));
            self.batch_status = Some(message);
            self.batch_job = None;
        }
    }
}

impl eframe::App for Turtle64App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.sync_appearance(ui.ctx());
        self.poll_batch();
        if self.batch_job.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        let dropped: Vec<PathBuf> =
            ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !dropped.is_empty() {
            self.handle_dropped(dropped);
        }
        if let Some(rx) = &self.update_rx {
            if let Ok(res) = rx.try_recv() {
                self.update_result = Some(res);
                self.update_rx = None;
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
        if ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) {
            let screen = ui.ctx().content_rect();
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop_overlay")));
            painter.rect_filled(screen, 0.0, egui::Color32::from_black_alpha(170));
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Drop ROMs, folders, DAT files, .cmd or disk images",
                egui::FontId::proportional(24.0),
                egui::Color32::WHITE,
            );
        }

        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("🐢 Turtle64").size(26.0).strong());
                ui.label(egui::RichText::new("N64 ROM toolkit").italics().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let loaded = self.dat.loaded_kinds();
                    ui.label(format!("📀 No-Intro DATs: {}/{} loaded", loaded.len(), DatKind::ALL.len()));
                    if ui
                        .button("Check for DAT updates")
                        .on_hover_text(
                            "Re-reads every loaded DAT from its file on disk (no network access — \
                         No-Intro's site prohibits automated/bot downloads). Use this after \
                         manually downloading a newer DAT to the same file path.",
                        )
                        .clicked()
                    {
                        self.recheck_dats();
                    }
                    if ui
                        .button("Load all DATs…")
                        .on_hover_text("Multi-select several (or all 8) No-Intro N64 DAT files at once.")
                        .clicked()
                    {
                        self.load_all_dats_dialog();
                    }
                    if ui.button("Load DAT…").clicked() {
                        self.load_dat_dialog();
                    }
                });
            });
            egui::CollapsingHeader::new("📀 Loaded No-Intro DAT files").default_open(false).show(ui, |ui| {
                egui::Grid::new("dat_versions_grid").striped(true).num_columns(4).show(ui, |ui| {
                    ui.strong("Kind");
                    ui.strong("DAT name");
                    ui.strong("Version / date");
                    ui.strong("Entries");
                    ui.end_row();
                    for kind in DatKind::ALL {
                        ui.label(kind.label());
                        match self.dat.get(kind) {
                            Some(loaded) => {
                                ui.label(&loaded.db.name);
                                let version = loaded.db.version.as_deref().or(loaded.db.date.as_deref()).unwrap_or("unknown");
                                ui.label(version);
                                ui.label(loaded.db.entry_count.to_string());
                            }
                            None => {
                                ui.weak("not loaded");
                                ui.weak("—");
                                ui.weak("—");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
            if let Some(status) = &self.dat_status {
                ui.colored_label(crate::theme::good(), status);
            }
            if let Some(err) = &self.dat_error {
                ui.colored_label(crate::theme::bad(), err);
            }
            ui.add_space(4.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Single, format!("🔍 {}", tr("Single ROM")));
                ui.selectable_value(&mut self.tab, Tab::Patch, format!("🔧 {}", tr("Patch")));
                ui.selectable_value(&mut self.tab, Tab::Compare, format!("⚖ {}", tr("Compare")));
                ui.selectable_value(&mut self.tab, Tab::Batch, format!("📦 {}", tr("Batch")));
                ui.selectable_value(&mut self.tab, Tab::Disk, format!("💽 {}", tr("64DD Disk")));
                ui.selectable_value(&mut self.tab, Tab::Ique, format!("🐲 {} (Experimental)", tr("iQue")));
                ui.selectable_value(&mut self.tab, Tab::Log, format!("📝 {}", tr("Log")));
                ui.selectable_value(&mut self.tab, Tab::Settings, format!("⚙ {}", tr("Settings")));
                ui.selectable_value(&mut self.tab, Tab::About, format!("ℹ {}", tr("About")));
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Single => self.ui_single(ui),
            Tab::Patch => self.ui_patch(ui),
            Tab::Compare => self.ui_compare(ui),
            Tab::Batch => self.ui_batch(ui),
            Tab::Disk => self.ui_disk(ui),
            Tab::Ique => self.ui_ique(ui),
            Tab::Log => self.ui_log(ui),
            Tab::Settings => self.ui_settings(ui),
            Tab::About => self.ui_about(ui),
        });
        self.persist_settings();
    }
}

impl Turtle64App {
    fn ui_about(&mut self, ui: &mut egui::Ui) {
        ui.heading("Turtle64");
        ui.weak(format!("Version {}", crate::build_info::display_version()));
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut self.settings.check_updates, tr("Check GitHub for new releases on startup"))
                .on_hover_text(
                    "Off by default. Contacts api.github.com only; nothing is downloaded or installed, and no data about you is sent.",
                )
                .changed()
                && self.settings.check_updates
            {
                self.update_rx = Some(crate::update::spawn_check());
            }
            if ui.button(tr("Check now")).clicked() {
                self.update_result = None;
                self.update_rx = Some(crate::update::spawn_check());
            }
        });
        match &self.update_result {
            Some(crate::update::UpdateResult::Available { version, url }) => {
                ui.horizontal(|ui| {
                    ui.colored_label(crate::theme::good(), format!("🎉 Version {version} is available:"));
                    ui.hyperlink(url);
                });
            }
            Some(crate::update::UpdateResult::UpToDate) => {
                ui.weak("You are up to date.");
            }
            Some(crate::update::UpdateResult::Failed(e)) => {
                ui.weak(format!("Update check failed: {e}"));
            }
            None if self.update_rx.is_some() => {
                ui.weak("Checking…");
            }
            None => {}
        }
        ui.weak(format!("Settings: {}  ·  Log: {}", crate::settings::settings_path().display(), crate::logging::log_path().display()));
        ui.add_space(8.0);
        ui.label("Inspired by the excellent ROM64 and romjudge projects — convert, inspect, checksum and verify N64 ROMs.");
        ui.add_space(8.0);
        ui.label("Features:");
        ui.label("• Detects ROM byte order (big-endian / byte-swapped / little-endian) from file contents, never file extension");
        ui.label("• Converts between .z64 / .v64 / .n64, single file or whole folders");
        ui.label("• Parses the full N64 ROM header, including the Advanced Homebrew ROM Header");
        ui.label("• Calculates the legacy IPL3 check code (commonly called CRC1/CRC2 or CRC Hi/CRC Lo; with CIC boot-chip detection) and compares against the header");
        ui.label("• Recognized ROM extensions: .z64 .v64 .n64 .jap .pal .usa .u64 .rom .bin (byte order is always detected from contents)");
        ui.label("• Calculates CRC32 / MD5 / SHA-1 for modern ROM databases, plus FNV-1a (64-bit) and xxHash (XXH64) checksums");
        ui.label("• Verifies ROMs against up to 8 loaded No-Intro DAT files at once (N64 BigEndian/ByteSwapped, 64DD, Mario no Photopie SmartMedia, iQue CDN/Decrypted, Aleck64 BigEndian/ByteSwapped) — load one, multi-select several at once, or re-check already-loaded DATs from disk for updates (no automated downloading: No-Intro's site prohibits bot access, so this never touches the network)");
        ui.label("• Dumps a ROM's IPL3 boot code for inspection, or patches in any dumped IPL3 from the \"bootcodes\" folder — bundled with ready-to-use dumps of all 8 libdragon open-source IPL3 revisions (r1-r8), which Turtle64 also fingerprints and identifies by name during CIC detection");
        ui.label("• Full N64DD (64DD disk drive) support: disk info, hashing, CIC identification, MFS filesystem browsing/extraction, and conversion between .d64 / .ndd / MAME disk image formats");
        ui.label("• iQue tab: view iQue .cmd content-metadata files found alongside a ROM (nothing is assumed about the ROM). Note: the 'C' (China) region code has never been used by any official N64 game or iQue ROM, so it is not treated as an iQue indicator. Encrypted .app / .rec content can be decrypted with keys and files you supply yourself — Turtle64 includes no keys");
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label("With thanks to:");
        ui.label("• fnv64-rs (FNV-1a) and xxhash-rust (XXH64) — crates used for the extra checksums");
        ui.label(
        "• iQueBrew wiki (CMD, Ticket, SKSA, Recrypt.sys, Virage2), jbop1626/iquecrypt, marshallh/ique_sksa_decrypt and emoose/iQueTool — references for iQue formats and decryption (no code used)",
    );
        ui.label("• mroach/ROM64 and jkbenaim/romjudge — the tools that inspired Turtle64's cartridge ROM feature set");
        ui.label("• LuigiBlood's 64dd wiki and leo64dd_python — invaluable public documentation of 64DD disk image formats and CICs");
        ui.label("• jkbenaim/leotools — reference for 64DD disk-info fields and MFS filesystem layout");
        ui.label("• Happy-yappH/ddconvert and LuigiBlood/ddconvert_back — reference for MAME physical disk layout conversion");
        ui.label("• Jhynjhiruu — for the guidance that only ASCII and JIS X 0201 text decoding is needed (no Shift-JIS or GBK), and for iQue expertise");
        ui.label("• DragonMinded/libdragon — its open-source IPL3 (public domain/Unlicense) is bundled directly in Turtle64 for IPL3 dumping/patching, and its published revision checksums were used to fingerprint each release for CIC identification");
        ui.weak("No source code from any of the above was copied into Turtle64 — their public documentation and algorithms were independently reimplemented in Rust. The libdragon IPL3 binaries are the one exception: they are redistributed as-is (unmodified, public domain) for convenience.");
    }
}

mod batch_tab;
mod compare_tab;
mod disk_tab;
mod ique_tab;
mod log_tab;
mod patch_tab;
mod settings_tab;
mod single_tab;
