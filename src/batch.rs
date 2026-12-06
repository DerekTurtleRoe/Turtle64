//! Batch conversion engine: scans files/folders, converts each ROM to a
//! target format and/or exports its info to a text report, on a background
//! thread pool, and reports progress back to the GUI thread over a channel.

use crate::dat::DatCollection;
use crate::export::ScanRecord;
use crate::rom::{self, InspectionMode, RomInfo};
use crate::rom_format::RomFormat;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// What a batch job does to each input ROM.
#[derive(Debug, Clone, Copy)]
pub enum BatchMode {
    /// Convert each ROM to `RomFormat` and write the converted ROM.
    Convert(RomFormat),
    /// Parse each ROM and write a `<name>.<ext>_info.txt` report instead of
    /// converting it (the source extension is kept in the report's name so
    /// same-named ROMs of different formats don't overwrite each other).
    ExportInfo,
    /// Convert each ROM to `RomFormat` *and* write a
    /// `<converted name>_info.txt` report alongside the converted output.
    ConvertAndExportInfo(RomFormat),
    /// Only analyze and verify each ROM against the loaded DATs; writes nothing.
    Verify,
}

/// Messages sent by a batch job. File events can arrive in any order.
#[derive(Debug, Clone)]
#[allow(dead_code)] // fields retained for future UI (per-file index/log) use
pub enum BatchEvent {
    Started { total: usize },
    FileDone { index: usize, path: PathBuf, result: Result<PathBuf, String>, record: Box<ScanRecord> },
    Finished,
}

/// Progress and event stream for background workers; dropping it does not cancel them.
/// Call [`BatchJob::cancel`] to stop workers from starting further files.
pub struct BatchJob {
    cancel: Arc<AtomicBool>,
    pub receiver: Receiver<BatchEvent>,
    pub total: usize,
    pub completed: Arc<AtomicUsize>,
    pub started_at: Instant,
    #[allow(dead_code)]
    pub results: Vec<(PathBuf, Result<PathBuf, String>)>,
}

impl BatchJob {
    /// Asks the workers to stop after the files they are currently processing.
    /// Files already in progress still finish and report normally.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// Recursively collects candidate ROM files from a mix of file and folder
/// paths. Explicit files are included regardless of extension; directory
/// scans filter candidates by extension. Canonical paths are used only for
/// deduplication, and an inaccessible input or directory entry is an error.
pub fn collect_rom_files(inputs: &[PathBuf]) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for input in inputs {
        let metadata = std::fs::metadata(input).map_err(|e| std::io::Error::new(e.kind(), format!("{}: {e}", input.display())))?;
        if metadata.is_dir() {
            for entry in walkdir::WalkDir::new(input) {
                let entry = entry.map_err(std::io::Error::other)?;
                if entry.file_type().is_file() && rom::is_probably_rom(entry.path()) {
                    let path = entry.path();
                    if seen.insert(std::fs::canonicalize(path)?) {
                        out.push(path.to_path_buf());
                    }
                }
            }
        } else if metadata.is_file() {
            if seen.insert(std::fs::canonicalize(input)?) {
                out.push(input.clone());
            }
        } else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("not a regular file or directory: {}", input.display()),
            ));
        }
    }
    Ok(out)
}

/// Spawns a small thread pool to process every input file according to
/// `mode` (convert to a target format, or export an info text report),
/// writing outputs into `output_dir` (or alongside the source file when
/// `output_dir` is `None`), and returns a handle for polling progress.
pub fn spawn_batch(files: Vec<PathBuf>, mode: BatchMode, output_dir: Option<PathBuf>, dat: Option<Arc<DatCollection>>) -> BatchJob {
    spawn_batch_with_inspection(files, mode, output_dir, dat, InspectionMode::Auto)
}

/// Starts a batch with the same inspection mode applied to every input.
/// `FileDone` carries the original input index; wait for all file events or
/// channel closure rather than treating the completed counter as delivery.
pub fn spawn_batch_with_inspection(
    files: Vec<PathBuf>,
    mode: BatchMode,
    output_dir: Option<PathBuf>,
    dat: Option<Arc<DatCollection>>,
    inspection: InspectionMode,
) -> BatchJob {
    let (tx, rx): (Sender<BatchEvent>, Receiver<BatchEvent>) = std::sync::mpsc::channel();
    let total = files.len();
    let completed = Arc::new(AtomicUsize::new(0));
    let cancel = Arc::new(AtomicBool::new(false));

    let _ = tx.send(BatchEvent::Started { total });

    let queue = Arc::new(Mutex::new(files.into_iter().enumerate().collect::<Vec<(usize, PathBuf)>>()));

    let worker_count = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);

    for _ in 0..worker_count {
        let queue = Arc::clone(&queue);
        let tx = tx.clone();
        let completed = Arc::clone(&completed);
        let cancel = Arc::clone(&cancel);
        let output_dir = output_dir.clone();
        let dat = dat.clone();

        std::thread::spawn(move || loop {
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            let item = {
                let mut q = queue.lock().unwrap();
                q.pop()
            };
            let Some((index, path)) = item else { break };

            let (result, record) = process_one(&path, mode, output_dir.as_deref(), dat.as_deref(), inspection);
            completed.fetch_add(1, Ordering::SeqCst);
            let _ = tx.send(BatchEvent::FileDone { index, path, result, record: Box::new(record) });
        });
    }

    // The channel closes once every worker drops its sender.
    drop(tx);

    BatchJob { cancel, receiver: rx, total, completed, started_at: Instant::now(), results: Vec::new() }
}

fn process_one(
    path: &Path,
    mode: BatchMode,
    output_dir: Option<&Path>,
    dat: Option<&DatCollection>,
    inspection: InspectionMode,
) -> (Result<PathBuf, String>, ScanRecord) {
    // Batch mode never needs native-order hashes; it's a single-ROM
    // "checking ROM info" option only.
    let info = match RomInfo::load_with_mode(path, dat, false, inspection) {
        Ok(info) => info,
        Err(e) => {
            let msg = format!("read/parse failed: {e}");
            crate::logging::error(&format!("batch: {}: {msg}", path.display()));
            return (Err(msg.clone()), ScanRecord::from_error(path.to_path_buf(), msg));
        }
    };
    let mut record = ScanRecord::from_rom(&info);
    let result = write_outputs(&info, path, mode, output_dir);
    if let Err(e) = &result {
        crate::logging::error(&format!("batch: {}: {e}", path.display()));
        record = ScanRecord::from_error(path.to_path_buf(), e.clone());
    }
    (result, record)
}

fn write_outputs(info: &RomInfo, path: &Path, mode: BatchMode, output_dir: Option<&Path>) -> Result<PathBuf, String> {
    let file_stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "rom".to_string());

    match mode {
        BatchMode::Verify => Ok(path.to_path_buf()),
        BatchMode::Convert(target) => {
            let out_name = format!("{file_stem}.{}", target.extension());
            let out_path = match output_dir {
                Some(dir) => dir.join(out_name),
                None => path.with_file_name(out_name),
            };
            info.convert_to_new_file(target, &out_path).map_err(|e| format!("write failed: {e}"))?;
            Ok(out_path)
        }
        BatchMode::ExportInfo => {
            // Include the source file's own extension in the report name
            // (e.g. "game.z64_info.txt" vs "game.v64_info.txt") so that
            // same-named ROMs of different formats in one folder don't
            // overwrite each other's info reports.
            let file_name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| file_stem.clone());
            let out_name = format!("{file_name}_info.txt");
            let out_path = match output_dir {
                Some(dir) => dir.join(out_name),
                None => path.with_file_name(out_name),
            };
            write_new(&out_path, info.info_text().as_bytes()).map_err(|e| format!("write failed: {e}"))?;
            Ok(out_path)
        }
        BatchMode::ConvertAndExportInfo(target) => {
            let out_name = format!("{file_stem}.{}", target.extension());
            let out_path = match output_dir {
                Some(dir) => dir.join(&out_name),
                None => path.with_file_name(&out_name),
            };
            info.convert_to_new_file(target, &out_path).map_err(|e| format!("write failed: {e}"))?;

            // The converted output's own name (with its new extension)
            // already disambiguates same-named ROMs of different formats.
            let info_out_name = format!("{out_name}_info.txt");
            let info_out_path = match output_dir {
                Some(dir) => dir.join(info_out_name),
                None => path.with_file_name(info_out_name),
            };
            let report = info.conversion_info_text(target, &out_path);
            write_new(&info_out_path, report.as_bytes()).map_err(|e| format!("info export failed: {e}"))?;
            Ok(out_path)
        }
    }
}

fn write_new(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(data)
}
