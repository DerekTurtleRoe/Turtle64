//! Side-by-side comparison of two ROMs, for diagnosing "why doesn't this
//! dump match?".

use crate::rom::RomInfo;

pub struct CompareRow {
    pub label: &'static str,
    pub a: String,
    pub b: String,
}

impl CompareRow {
    pub fn differs(&self) -> bool {
        self.a != self.b
    }
}

fn header_or_dash<T: ToString>(rom: &RomInfo, f: impl Fn(&crate::header::RomHeader) -> T) -> String {
    rom.header.as_ref().map(|h| f(h).to_string()).unwrap_or_else(|| "—".to_string())
}

fn check_code(rom: &RomInfo) -> String {
    match (rom.calculated_crc1, rom.calculated_crc2) {
        (Some(a), Some(b)) => format!("{a:08X} / {b:08X}"),
        _ => "—".to_string(),
    }
}

/// The first two rows are file name and byte order, which can differ even
/// when normalized ROM payloads match.
pub const IDENTITY_ROWS: usize = 2;

/// Builds display rows; differences in these rows are not necessarily byte differences.
pub fn rows(a: &RomInfo, b: &RomInfo) -> Vec<CompareRow> {
    let file = |r: &RomInfo| r.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let row = |label, a: String, b: String| CompareRow { label, a, b };
    vec![
        row("File", file(a), file(b)),
        row("Byte order", a.detected_format.label().to_string(), b.detected_format.label().to_string()),
        row("Size (bytes)", a.file_size.to_string(), b.file_size.to_string()),
        row("Title", header_or_dash(a, |h| h.game_title.trim().to_string()), header_or_dash(b, |h| h.game_title.trim().to_string())),
        row(
            "Game code",
            header_or_dash(a, |h| format!("{}{}", h.category_code, h.unique_code)),
            header_or_dash(b, |h| format!("{}{}", h.category_code, h.unique_code)),
        ),
        row("Region", header_or_dash(a, |h| h.destination_code), header_or_dash(b, |h| h.destination_code)),
        row("ROM version", header_or_dash(a, |h| h.rom_version), header_or_dash(b, |h| h.rom_version)),
        row(
            "PI timings",
            header_or_dash(a, |h| format!("0x{:08X}", h.pi_timings)),
            header_or_dash(b, |h| format!("0x{:08X}", h.pi_timings)),
        ),
        row(
            "Clock rate",
            header_or_dash(a, |h| format!("0x{:08X}", h.clock_rate_raw)),
            header_or_dash(b, |h| format!("0x{:08X}", h.clock_rate_raw)),
        ),
        row(
            "Boot address",
            header_or_dash(a, |h| format!("0x{:08X}", h.boot_address)),
            header_or_dash(b, |h| format!("0x{:08X}", h.boot_address)),
        ),
        row("Libultra", header_or_dash(a, |h| h.libultra_version.clone()), header_or_dash(b, |h| h.libultra_version.clone())),
        row("CIC / IPL3", a.cic.label().to_string(), b.cic.label().to_string()),
        row(
            "Header check code",
            header_or_dash(a, |h| format!("{:08X} / {:08X}", h.crc1, h.crc2)),
            header_or_dash(b, |h| format!("{:08X} / {:08X}", h.crc1, h.crc2)),
        ),
        row("Calculated check code", check_code(a), check_code(b)),
        row("CRC32", format!("{:08X}", a.hashes.crc32), format!("{:08X}", b.hashes.crc32)),
        row("MD5", a.hashes.md5.clone(), b.hashes.md5.clone()),
        row("SHA-1", a.hashes.sha1.clone(), b.hashes.sha1.clone()),
        row("FNV-1a (64)", format!("{:016X}", a.hashes.fnv1a64), format!("{:016X}", b.hashes.fnv1a64)),
        row("XXH64", format!("{:016X}", a.hashes.xxh64), format!("{:016X}", b.hashes.xxh64)),
        row("No-Intro", a.verification.label(), b.verification.label()),
    ]
}

/// Byte-level difference between the two normalized (big-endian) images.
#[derive(Debug, PartialEq, Eq)]
pub struct ByteDiff {
    pub differing_bytes: usize,
    pub first_offset: Option<usize>,
    pub last_offset: Option<usize>,
    pub size_a: usize,
    pub size_b: usize,
}

/// Counts unequal bytes and extra trailing bytes, recording first and last offsets.
pub fn byte_diff(a: &[u8], b: &[u8]) -> ByteDiff {
    let common = a.len().min(b.len());
    let mut count = 0;
    let (mut first, mut last) = (None, None);
    for i in 0..common {
        if a[i] != b[i] {
            count += 1;
            first.get_or_insert(i);
            last = Some(i);
        }
    }
    if a.len() != b.len() {
        count += a.len().abs_diff(b.len());
        first.get_or_insert(common);
        last = Some(a.len().max(b.len()) - 1);
    }
    ByteDiff { differing_bytes: count, first_offset: first, last_offset: last, size_a: a.len(), size_b: b.len() }
}

impl ByteDiff {
    pub fn describe(&self) -> String {
        match (self.first_offset, self.last_offset) {
            (None, _) | (_, None) => "Identical once normalized to big-endian.".to_string(),
            (Some(f), Some(l)) => {
                let size_note = if self.size_a != self.size_b {
                    format!(" Sizes differ ({} vs {} bytes).", self.size_a, self.size_b)
                } else {
                    String::new()
                };
                format!("{} differing byte(s), from offset 0x{f:X} to 0x{l:X}.{size_note}", self.differing_bytes)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_and_different() {
        assert!(byte_diff(b"abc", b"abc").first_offset.is_none());
        let d = byte_diff(b"abcdef", b"abXdeY");
        assert_eq!((d.differing_bytes, d.first_offset, d.last_offset), (2, Some(2), Some(5)));
    }

    #[test]
    fn length_mismatch_counts_extra_bytes() {
        let d = byte_diff(b"abc", b"abcde");
        assert_eq!((d.differing_bytes, d.first_offset, d.last_offset), (2, Some(3), Some(4)));
        assert!(d.describe().contains("Sizes differ"));
    }
}
