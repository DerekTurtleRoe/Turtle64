//! Turtle64 command-line front-end. A thin clap wrapper over the `turtle64`
//! library; it never links the GUI when built with `--no-default-features`.

use clap::{Parser, Subcommand, ValueEnum};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use turtle64::batch::{self, BatchEvent, BatchMode};
use turtle64::dat::DatCollection;
use turtle64::export::{self, ReportFormat, ScanRecord, ScanStatus, ScanSummary};
use turtle64::header_patch::{HeaderEdits, PiFields};
use turtle64::rename::{self, RenameAction};
use turtle64::rom::{InspectionMode, RomInfo};
use turtle64::rom_format::RomFormat;

/// Exit codes: 0 success, 1 flagged results (bad dump / unknown / error), 2 usage or I/O failure.
#[derive(Parser)]
#[command(name = "turtle64-cli", version = turtle64::build_info::version(), about = "Turtle64 N64 ROM toolkit (command line)")]
struct Cli {
    /// No-Intro DAT file(s) used for verification (repeatable).
    #[arg(short, long, global = true, value_name = "FILE")]
    dat: Vec<PathBuf>,
    /// Suppress progress and informational output.
    #[arg(short, long, global = true)]
    quiet: bool,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum Fmt {
    Txt,
    Csv,
    Json,
}

impl From<Fmt> for ReportFormat {
    fn from(f: Fmt) -> Self {
        match f {
            Fmt::Txt => ReportFormat::Txt,
            Fmt::Csv => ReportFormat::Csv,
            Fmt::Json => ReportFormat::Json,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Target {
    /// Big-endian (.z64)
    Z64,
    /// Byte-swapped (.v64)
    V64,
    /// Little-endian (.n64)
    N64,
}

impl From<Target> for RomFormat {
    fn from(t: Target) -> Self {
        match t {
            Target::Z64 => RomFormat::BigEndian,
            Target::V64 => RomFormat::ByteSwapped,
            Target::N64 => RomFormat::LittleEndian,
        }
    }
}

impl From<Target> for InspectionMode {
    fn from(t: Target) -> Self {
        match t {
            Target::Z64 => Self::BigEndian,
            Target::V64 => Self::ByteSwapped,
            Target::N64 => Self::LittleEndian,
        }
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// Show header, check codes, hashes and DAT status for one ROM.
    Info {
        rom: PathBuf,
        /// Output format.
        #[arg(short, long, value_enum, default_value = "txt")]
        format: Fmt,
        /// Also hash the ROM in its native (on-disk) byte order.
        #[arg(long)]
        native_hashes: bool,
        /// Inspect as an unclassified, read-only firmware image.
        #[arg(long)]
        firmware: bool,
    },
    /// Print CRC32, MD5 and SHA-1 (big-endian normalised) for ROMs.
    Hash {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Hash exact whole-file bytes rather than a normalized ROM payload.
        #[arg(long)]
        raw: bool,
    },
    /// Convert ROMs (files or folders) to another byte order.
    Convert {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Target format.
        #[arg(short, long, value_enum)]
        to: Target,
        /// Output directory (default: next to each source).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Also write a `_info.txt` report next to each converted ROM.
        #[arg(long)]
        with_info: bool,
        /// Explicitly treat every input as this ROM byte order.
        #[arg(long, value_enum)]
        source_format: Option<Target>,
    },
    /// Verify ROMs (files or folders) against the DATs and print a summary.
    Verify {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Report format written to --output (or stdout).
        #[arg(short, long, value_enum, default_value = "txt")]
        format: Fmt,
        /// Write the combined report to this file instead of stdout.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Instead write one report per ROM into this directory.
        #[arg(long, value_name = "DIR", conflicts_with = "output")]
        per_rom: Option<PathBuf>,
        /// List only flagged files (bad dumps, unknown, errors) in text output.
        #[arg(long)]
        flagged_only: bool,
    },
    /// Rename verified-good dumps to their DAT names.
    Rename {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Show the plan without renaming.
        #[arg(short = 'n', long)]
        dry_run: bool,
    },
    /// Edit header fields (region, PI timings, version) and write a new big-endian ROM.
    Patch {
        rom: PathBuf,
        /// Output file (default: source name followed by _patched.z64).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Destination code character, e.g. E, J, P.
        #[arg(long)]
        region: Option<char>,
        /// Full PI BSD DOM1 timings value, e.g. 0x80371240.
        #[arg(long, value_parser = parse_u32)]
        pi_timings: Option<u32>,
        /// ROM version byte (decimal or 0x hex).
        #[arg(long = "rom-version", value_parser = parse_u8)]
        version: Option<u8>,
        /// Do not recompute CRC1/CRC2 afterwards.
        #[arg(long)]
        no_fix_crc: bool,
        /// Explicitly treat the input as this ROM byte order.
        #[arg(long, value_enum)]
        source_format: Option<Target>,
    },
    /// Show header, check code, hash and byte differences between two ROMs.
    Compare { a: PathBuf, b: PathBuf },
    /// List supported formats.
    Formats,
}

fn parse_u32(s: &str) -> Result<u32, String> {
    let t = s.trim();
    match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16),
        None => t.parse(),
    }
    .map_err(|e| e.to_string())
}

fn parse_u8(s: &str) -> Result<u8, String> {
    parse_u32(s).and_then(|v| u8::try_from(v).map_err(|e| e.to_string()))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

fn load_dats(paths: &[PathBuf], quiet: bool) -> anyhow::Result<Option<Arc<DatCollection>>> {
    if paths.is_empty() {
        return Ok(None);
    }
    let mut col = DatCollection::default();
    for (p, r) in col.load_files(paths) {
        match r {
            Ok(kind) if !quiet => eprintln!("loaded DAT {} ({kind:?})", p.display()),
            Ok(_) => {}
            Err(e) => anyhow::bail!("failed to load DAT {}: {e}", p.display()),
        }
    }
    Ok(Some(Arc::new(col)))
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    let dats = load_dats(&cli.dat, cli.quiet)?;
    let quiet = cli.quiet;
    match cli.command {
        Cmd::Formats => {
            for f in RomFormat::all_targets() {
                println!("{:<4} {}", f.extension(), f.label());
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Info { rom, format, native_hashes, firmware } => {
            let mode = if firmware { InspectionMode::Firmware } else { InspectionMode::Auto };
            let info = RomInfo::load_with_mode(&rom, dats.as_deref(), native_hashes, mode)?;
            let rec = ScanRecord::from_rom(&info);
            match format {
                Fmt::Txt => println!("{}", info.info_text()),
                f => print!("{}", export::render_one(&rec, f.into())),
            }
            Ok(status_code(&[rec]))
        }
        Cmd::Hash { inputs, raw } => {
            let files = batch::collect_rom_files(&inputs)?;
            anyhow::ensure!(!files.is_empty(), "no ROM files found");
            let mut failed = false;
            for f in files {
                match RomInfo::load(&f, None, false) {
                    Ok(i) => {
                        if i.unclassified && !raw {
                            eprintln!("{}: unclassified; hashes are of the raw whole file, not a normalized ROM", f.display());
                        }
                        let h = if raw { &i.raw_file_hashes } else { &i.hashes };
                        println!("{:08X}  {}  {}  {}", h.crc32, h.md5, h.sha1, f.display());
                    }
                    Err(e) => {
                        eprintln!("{}: {e}", f.display());
                        failed = true;
                    }
                }
            }
            Ok(if failed { ExitCode::from(1) } else { ExitCode::SUCCESS })
        }
        Cmd::Convert { inputs, to, output, with_info, source_format } => {
            if let Some(d) = &output {
                std::fs::create_dir_all(d)?;
            }
            let target: RomFormat = to.into();
            let mode = if with_info { BatchMode::ConvertAndExportInfo(target) } else { BatchMode::Convert(target) };
            let recs = run_batch(&inputs, mode, output, dats, quiet, source_format.map(Into::into).unwrap_or_default())?;
            Ok(status_code_errors_only(&recs))
        }
        Cmd::Verify { inputs, format, output, per_rom, flagged_only } => {
            let recs = run_batch(&inputs, BatchMode::Verify, None, dats, quiet, InspectionMode::Auto)?;
            let shown: Vec<ScanRecord> =
                if flagged_only { recs.iter().filter(|r| r.status.is_flagged()).cloned().collect() } else { recs.clone() };
            if let Some(dir) = per_rom {
                std::fs::create_dir_all(&dir)?;
                let n = export::write_per_rom(&shown, &dir, format.into())?;
                if !quiet {
                    eprintln!("wrote {n} report(s) to {}", dir.display());
                }
            } else if let Some(out) = output {
                std::fs::write(&out, export::render_combined(&shown, format.into()))?;
                if !quiet {
                    eprintln!("wrote {}", out.display());
                }
            } else {
                print!("{}", export::render_combined(&shown, format.into()));
            }
            eprintln!("{}", ScanSummary::tally(&recs).headline());
            Ok(status_code(&recs))
        }
        Cmd::Rename { inputs, dry_run } => {
            anyhow::ensure!(dats.is_some(), "rename needs at least one --dat file");
            let recs = run_batch(&inputs, BatchMode::Verify, None, dats, quiet, InspectionMode::Auto)?;
            let plans = rename::plan_renames(&recs);
            let mut conflicts = false;
            for p in &plans {
                match &p.action {
                    RenameAction::Rename => println!("{} -> {}", p.from.display(), p.to.display()),
                    RenameAction::AlreadyNamed => {}
                    RenameAction::Conflict(why) => {
                        conflicts = true;
                        eprintln!("skip {}: {why}", p.from.display());
                    }
                }
            }
            if !dry_run {
                let actionable: Vec<_> = plans.iter().filter(|p| matches!(p.action, RenameAction::Rename)).cloned().collect();
                for (from, _to, r) in rename::execute(&actionable) {
                    if let Err(e) = r {
                        conflicts = true;
                        eprintln!("failed {}: {e}", from.display());
                    }
                }
            }
            Ok(if conflicts { ExitCode::from(1) } else { ExitCode::SUCCESS })
        }
        Cmd::Patch { rom, output, region, pi_timings, version, no_fix_crc, source_format } => {
            let info = RomInfo::load_with_mode(&rom, dats.as_deref(), false, source_format.map(Into::into).unwrap_or_default())?;
            let edits = HeaderEdits {
                region: region.map(|c| u8::try_from(c as u32)).transpose()?,
                pi: pi_timings.map(PiFields::from_timings),
                version,
            };
            anyhow::ensure!(
                edits.region.is_some() || edits.pi.is_some() || edits.version.is_some(),
                "nothing to patch: give --region, --pi-timings or --rom-version"
            );
            let (mut patched, notes) = info.with_header_edits(&edits, dats.as_deref())?;
            if !no_fix_crc {
                if let (Some(c1), Some(c2)) = (patched.calculated_crc1, patched.calculated_crc2) {
                    turtle64::header::write_crc(&mut patched.be_data, c1, c2);
                    patched = RomInfo::from_be_data(
                        patched.path.clone(),
                        patched.detected_format,
                        patched.has_ique_header,
                        patched.be_data.clone(),
                        None,
                        dats.as_deref(),
                    );
                }
            }
            let out = output.unwrap_or_else(|| {
                let stem = rom.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "rom".into());
                rom.with_file_name(format!("{stem}_patched.z64"))
            });
            anyhow::ensure!(out != rom, "refusing to overwrite the input ROM");
            patched.convert_to_new_file(RomFormat::BigEndian, &out)?;
            for n in notes {
                eprintln!("note: {n}");
            }
            if !quiet {
                eprintln!("wrote {}", out.display());
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Compare { a, b } => {
            let ia = RomInfo::load(&a, dats.as_deref(), false)?;
            let ib = RomInfo::load(&b, dats.as_deref(), false)?;
            ia.ensure_rom()?;
            ib.ensure_rom()?;
            let rows = turtle64::compare::rows(&ia, &ib);
            for r in &rows {
                println!("{} {}", if r.differs() { "!=" } else { "==" }, format_row(r));
            }
            let diff = turtle64::compare::byte_diff(&ia.be_data, &ib.be_data);
            println!("{}", diff.describe());
            Ok(if diff.differing_bytes > 0 { ExitCode::from(1) } else { ExitCode::SUCCESS })
        }
    }
}

fn format_row(r: &turtle64::compare::CompareRow) -> String {
    format!("{:<24} {} | {}", r.label, r.a, r.b)
}

fn status_code(recs: &[ScanRecord]) -> ExitCode {
    if recs.iter().any(|r| r.status.is_flagged()) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn status_code_errors_only(recs: &[ScanRecord]) -> ExitCode {
    if recs.iter().any(|r| r.status == ScanStatus::Error) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn run_batch(
    inputs: &[PathBuf],
    mode: BatchMode,
    output: Option<PathBuf>,
    dats: Option<Arc<DatCollection>>,
    quiet: bool,
    inspection: InspectionMode,
) -> anyhow::Result<Vec<ScanRecord>> {
    let files = batch::collect_rom_files(inputs)?;
    anyhow::ensure!(!files.is_empty(), "no ROM files found");
    let job = batch::spawn_batch_with_inspection(files, mode, output, dats, inspection);
    let total = job.total;
    let show = !quiet && std::io::stderr().is_terminal();
    let mut recs: Vec<(usize, ScanRecord)> = Vec::with_capacity(total);
    while recs.len() < total {
        match job.receiver.recv() {
            Ok(BatchEvent::FileDone { index, path, result, record }) => {
                if let Err(e) = &result {
                    eprintln!("\n{}: {e}", path.display());
                }
                recs.push((index, *record));
                if show {
                    let done = recs.len();
                    let secs = job.started_at.elapsed().as_secs_f64();
                    let eta = if done > 0 { secs / done as f64 * (total - done) as f64 } else { 0.0 };
                    eprint!("\r[{done}/{total}] {:.0}% ETA {eta:.0}s   ", done as f64 * 100.0 / total as f64);
                    let _ = std::io::stderr().flush();
                }
            }
            Ok(_) => {}
            Err(_) => anyhow::bail!("batch workers stopped before all files were processed"),
        }
    }
    if show {
        eprintln!();
    }
    recs.sort_by_key(|(i, _)| *i);
    Ok(recs.into_iter().map(|(_, r)| r).collect())
}
