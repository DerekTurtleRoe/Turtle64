use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use turtle64::dat::VerificationStatus;
use turtle64::export::{ScanRecord, ScanStatus, ScanSummary};
use turtle64::hashes::compute_hashes;
use turtle64::rom::{InspectionMode, RomInfo};
use turtle64::rom_format::{self, RomFormat};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new(data: &[u8]) -> Self {
        let path =
            std::env::temp_dir().join(format!("turtle64-inspection-{}-{}.bin", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::write(&path, data).unwrap();
        Self(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).unwrap();
    }
}

#[test]
fn unknown_and_heuristic_images_are_read_only() {
    let mut raw = vec![0x55; 0x2000];
    raw[8..12].copy_from_slice(&0x8000_0400u32.to_be_bytes());
    let file = Fixture::new(&raw);
    let info = RomInfo::load(&file.0, None, true).unwrap();
    assert_eq!(info.detected_format, RomFormat::BigEndian);
    assert!(info.unclassified);
    assert!(info.header.is_some());
    assert_eq!(info.verification, VerificationStatus::NotChecked);
    assert_eq!(turtle64::confidence::assess(&info).level, turtle64::confidence::ConfidenceLevel::Unknown);
    assert_eq!(info.hashes.sha1, compute_hashes(&raw).sha1);
    assert!(info.info_text().contains("Exact whole-file hashes"));
    let record = ScanRecord::from_rom(&info);
    assert_eq!(record.status, ScanStatus::Unclassified);
    assert_eq!(record.hash_basis.as_deref(), Some("raw whole file"));
    assert_eq!(ScanSummary::tally(&[record]).unclassified, 1);
    let out = file.0.with_extension("z64");
    assert!(info.convert_to_file(RomFormat::BigEndian, &out).is_err());
    assert!(!out.exists());
    assert!(info.with_header_edits(&Default::default(), None).is_err());
    assert!(info.with_patched_ipl3(&vec![0; 0xfc0], false, None).is_err());
    assert_eq!(std::fs::read(&file.0).unwrap(), raw);

    let forced = RomInfo::load_with_mode(&file.0, None, false, InspectionMode::BigEndian).unwrap();
    assert!(!forced.unclassified);
    assert!(forced.with_header_edits(&Default::default(), None).is_ok());
}

#[test]
fn firmware_mode_hashes_exact_file_including_container_header() {
    let mut be = vec![0; 0x2000];
    be[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
    be[0x20..0x24].copy_from_slice(b"TEST");
    let mut raw = vec![0x33; 32];
    raw.extend(rom_format::from_big_endian(&be, RomFormat::ByteSwapped));
    let file = Fixture::new(&raw);
    let info = RomInfo::load_with_mode(&file.0, None, false, InspectionMode::Firmware).unwrap();
    assert!(info.unclassified);
    assert_eq!(info.file_size, raw.len() as u64);
    assert_eq!(info.hashes.sha1, compute_hashes(&raw).sha1);
    assert_eq!(info.header.unwrap().game_title.trim(), "TEST");
    assert!(info.calculated_crc1.is_none());
    assert_eq!(info.verification, VerificationStatus::NotChecked);
    let normal = RomInfo::load(&file.0, None, false).unwrap();
    assert!(!normal.unclassified);
    assert_eq!(normal.raw_file_hashes.sha1, compute_hashes(&raw).sha1);
    assert_ne!(normal.raw_file_hashes.sha1, normal.hashes.sha1);
}

#[test]
fn completely_unknown_data_does_not_invent_a_header() {
    let file = Fixture::new(&[0x55; 100]);
    let info = RomInfo::load(&file.0, None, false).unwrap();
    assert!(info.unclassified);
    assert!(info.header.is_none());
    assert!(info.info_text().contains("Header: unavailable or byte order unknown"));
}
