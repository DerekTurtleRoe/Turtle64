//! Batch scan results: one [`ScanRecord`] per file, tallied into a
//! [`ScanSummary`] and exportable as CSV or JSON.

use crate::dat::VerificationStatus;
use crate::rom::RomInfo;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScanStatus {
    Verified,
    BadDump,
    Unknown,
    NoDat,
    Unclassified,
    Error,
}

impl ScanStatus {
    pub fn label(&self) -> &'static str {
        match self {
            ScanStatus::Verified => "Verified",
            ScanStatus::BadDump => "Bad dump",
            ScanStatus::Unknown => "Not in DAT",
            ScanStatus::NoDat => "No DAT loaded",
            ScanStatus::Unclassified => "Unclassified (not checked)",
            ScanStatus::Error => "Error",
        }
    }

    /// Statuses worth drawing the user's attention to.
    pub fn is_flagged(&self) -> bool {
        matches!(self, ScanStatus::BadDump | ScanStatus::Unknown | ScanStatus::Unclassified | ScanStatus::Error)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanRecord {
    pub path: PathBuf,
    pub status: ScanStatus,
    /// DAT game name for verified/bad-dump matches.
    pub dat_name: Option<String>,
    pub format: Option<String>,
    pub size: Option<u64>,
    pub title: Option<String>,
    pub cic: Option<String>,
    pub check_code_header: Option<String>,
    pub check_code_calculated: Option<String>,
    pub check_code_valid: Option<bool>,
    pub crc32: Option<String>,
    pub md5: Option<String>,
    pub sha1: Option<String>,
    pub hash_basis: Option<String>,
    pub error: Option<String>,
    /// Full text report (same as the per-ROM `_info.txt`); not serialised to JSON.
    #[serde(skip)]
    pub report: String,
}

impl ScanRecord {
    pub fn from_rom(rom: &RomInfo) -> Self {
        let (status, dat_name) = match &rom.verification {
            VerificationStatus::GoodDump { game_name } => (ScanStatus::Verified, Some(game_name.clone())),
            VerificationStatus::BadDump { game_name } => (ScanStatus::BadDump, Some(game_name.clone())),
            VerificationStatus::NotInDatabase => (ScanStatus::Unknown, None),
            VerificationStatus::NoDatLoaded => (ScanStatus::NoDat, None),
            VerificationStatus::NotChecked => (ScanStatus::Unclassified, None),
        };
        Self {
            path: rom.path.clone(),
            status,
            dat_name,
            format: Some(if rom.unclassified {
                format!("{} (tentative)", rom.detected_format.label())
            } else {
                rom.detected_format.label().to_string()
            }),
            size: Some(rom.file_size),
            title: rom.header.as_ref().filter(|_| !rom.unclassified).map(|h| h.game_title.trim().to_string()),
            cic: (!rom.unclassified).then(|| rom.cic.label().to_string()),
            check_code_header: rom.header.as_ref().filter(|_| !rom.unclassified).map(|h| format!("{:08X}{:08X}", h.crc1, h.crc2)),
            check_code_calculated: rom.calculated_crc1.zip(rom.calculated_crc2).map(|(a, b)| format!("{a:08X}{b:08X}")),
            check_code_valid: rom.checksum_valid,
            crc32: Some(format!("{:08x}", rom.hashes.crc32)),
            md5: Some(rom.hashes.md5.clone()),
            sha1: Some(rom.hashes.sha1.clone()),
            hash_basis: Some(if rom.unclassified { "raw whole file" } else { "normalized ROM payload" }.to_string()),
            error: None,
            report: rom.info_text(),
        }
    }

    pub fn from_error(path: PathBuf, error: String) -> Self {
        let report = format!("Error reading {}: {error}\n", path.display());
        Self {
            report,
            path,
            status: ScanStatus::Error,
            dat_name: None,
            format: None,
            size: None,
            title: None,
            cic: None,
            check_code_header: None,
            check_code_calculated: None,
            check_code_valid: None,
            crc32: None,
            md5: None,
            sha1: None,
            hash_basis: None,
            error: Some(error),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanSummary {
    pub total: usize,
    pub verified: usize,
    pub bad_dumps: usize,
    pub unknown: usize,
    pub no_dat: usize,
    pub unclassified: usize,
    pub errors: usize,
}

impl ScanSummary {
    pub fn tally(records: &[ScanRecord]) -> Self {
        let mut s = ScanSummary { total: records.len(), ..Default::default() };
        for r in records {
            match r.status {
                ScanStatus::Verified => s.verified += 1,
                ScanStatus::BadDump => s.bad_dumps += 1,
                ScanStatus::Unknown => s.unknown += 1,
                ScanStatus::NoDat => s.no_dat += 1,
                ScanStatus::Unclassified => s.unclassified += 1,
                ScanStatus::Error => s.errors += 1,
            }
        }
        s
    }

    pub fn headline(&self) -> String {
        let mut parts =
            vec![format!("{} verified", self.verified), format!("{} bad dumps", self.bad_dumps), format!("{} unknown", self.unknown)];
        if self.no_dat > 0 {
            parts.push(format!("{} not checked (no DAT loaded)", self.no_dat));
        }
        if self.errors > 0 {
            parts.push(format!("{} unreadable", self.errors));
        }
        if self.unclassified > 0 {
            parts.push(format!("{} unclassified (not checked)", self.unclassified));
        }
        format!("{} files: {}", self.total, parts.join(", "))
    }
}

const CSV_HEADER: [&str; 14] = [
    "path",
    "status",
    "dat_name",
    "format",
    "size",
    "title",
    "cic",
    "check_code_header",
    "check_code_calculated",
    "check_code_valid",
    "crc32",
    "md5",
    "sha1",
    "hash_basis",
];

/// Quotes a CSV field per RFC 4180. Fields beginning with `=`, `+`, `-`, `@`,
/// tab or CR are prefixed with `'` so spreadsheets don't evaluate a hostile
/// file name or ROM title as a formula.
fn csv_field(s: &str) -> String {
    let guarded = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// Output format for exported scan results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    Txt,
    Csv,
    Json,
}

impl ReportFormat {
    pub const ALL: [ReportFormat; 3] = [ReportFormat::Txt, ReportFormat::Csv, ReportFormat::Json];

    pub fn extension(&self) -> &'static str {
        match self {
            ReportFormat::Txt => "txt",
            ReportFormat::Csv => "csv",
            ReportFormat::Json => "json",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ReportFormat::Txt => "Text (.txt)",
            ReportFormat::Csv => "CSV (.csv)",
            ReportFormat::Json => "JSON (.json)",
        }
    }
}

/// One document covering every record.
pub fn render_combined(records: &[ScanRecord], format: ReportFormat) -> String {
    match format {
        ReportFormat::Csv => to_csv(records),
        ReportFormat::Json => to_json(records),
        ReportFormat::Txt => {
            let mut out = String::new();
            for (i, r) in records.iter().enumerate() {
                if i > 0 {
                    out.push_str("\n========================================\n\n");
                }
                out.push_str(&r.report);
            }
            out
        }
    }
}

/// A document for a single record.
pub fn render_one(record: &ScanRecord, format: ReportFormat) -> String {
    match format {
        ReportFormat::Txt => record.report.clone(),
        _ => render_combined(std::slice::from_ref(record), format),
    }
}

/// Writes one `<rom file name>_info.<ext>` per record into `dir`, adding a
/// numeric suffix when a destination already exists. The existence check and
/// write are not atomic, so callers must avoid concurrent writers to `dir`.
/// Returns the number of files written.
pub fn write_per_rom(records: &[ScanRecord], dir: &std::path::Path, format: ReportFormat) -> std::io::Result<usize> {
    let mut written = 0;
    for r in records {
        let base = r.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "rom".to_string());
        let mut out = dir.join(format!("{base}_info.{}", format.extension()));
        let mut n = 2;
        while out.exists() {
            out = dir.join(format!("{base}_info_{n}.{}", format.extension()));
            n += 1;
        }
        std::fs::write(&out, render_one(r, format))?;
        written += 1;
    }
    Ok(written)
}

pub fn to_csv(records: &[ScanRecord]) -> String {
    let mut out = CSV_HEADER.join(",");
    out.push_str("\r\n");
    for r in records {
        let opt = |o: &Option<String>| o.as_deref().unwrap_or("").to_string();
        let fields = [
            r.path.display().to_string(),
            r.status.label().to_string(),
            opt(&r.dat_name),
            opt(&r.format),
            r.size.map(|s| s.to_string()).unwrap_or_default(),
            opt(&r.title),
            opt(&r.cic),
            opt(&r.check_code_header),
            opt(&r.check_code_calculated),
            r.check_code_valid.map(|v| v.to_string()).unwrap_or_default(),
            opt(&r.crc32),
            opt(&r.md5),
            opt(&r.sha1),
            opt(&r.hash_basis),
        ];
        out.push_str(&fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

pub fn to_json(records: &[ScanRecord]) -> String {
    #[derive(Serialize)]
    struct Summary<'a> {
        total: usize,
        verified: usize,
        bad_dumps: usize,
        unknown: usize,
        no_dat: usize,
        unclassified: usize,
        errors: usize,
        files: &'a [ScanRecord],
    }
    let s = ScanSummary::tally(records);
    let doc = Summary {
        total: s.total,
        verified: s.verified,
        bad_dumps: s.bad_dumps,
        unknown: s.unknown,
        no_dat: s.no_dat,
        unclassified: s.unclassified,
        errors: s.errors,
        files: records,
    };
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(status: ScanStatus, path: &str) -> ScanRecord {
        let mut r = ScanRecord::from_error(PathBuf::from(path), "x".into());
        r.status = status;
        r.error = None;
        r
    }

    #[test]
    fn tallies_and_headlines() {
        let recs = vec![
            rec(ScanStatus::Verified, "a"),
            rec(ScanStatus::Verified, "b"),
            rec(ScanStatus::BadDump, "c"),
            rec(ScanStatus::Unknown, "d"),
        ];
        let s = ScanSummary::tally(&recs);
        assert_eq!((s.verified, s.bad_dumps, s.unknown, s.total), (2, 1, 1, 4));
        assert_eq!(s.headline(), "4 files: 2 verified, 1 bad dumps, 1 unknown");
    }

    #[test]
    fn per_rom_export_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("t64_export_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let recs = vec![rec(ScanStatus::Verified, "a/game.z64"), rec(ScanStatus::Unknown, "b/game.z64")];
        for fmt in ReportFormat::ALL {
            assert_eq!(write_per_rom(&recs, &dir, fmt).unwrap(), 2);
        }
        assert!(dir.join("game.z64_info.csv").exists() && dir.join("game.z64_info_2.csv").exists());
        assert!(dir.join("game.z64_info_2.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn csv_escapes_quotes_commas_and_formulas() {
        let mut r = rec(ScanStatus::Verified, "dir/a,\"b\".z64");
        r.title = Some("=cmd|' /C calc'!A0".into());
        let csv = to_csv(&[r]);
        let line = csv.lines().nth(1).unwrap();
        assert!(line.starts_with("\"dir/a,\"\"b\"\".z64\",Verified,"));
        assert!(line.contains("'=cmd"));
        assert!(csv.starts_with("path,status,"));
    }

    #[test]
    fn json_is_valid_and_has_summary() {
        let json = to_json(&[rec(ScanStatus::BadDump, "a\"b")]);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["bad_dumps"], 1);
        assert_eq!(v["files"][0]["status"], "bad_dump");
        assert_eq!(v["files"][0]["path"], "a\"b");
    }
}
