//! Header field edits (region, PI BSD DOM1 timings, version) for big-endian
//! normalized ROM data, following the N64brew ROM Header rules:
//!
//! * byte 0x00 is reserved (not part of the PI configuration) and is kept;
//! * bytes 0x01-0x03 hold RLS (byte 1 bits 4-5), PGS (byte 1 bits 0-3),
//!   PWD (byte 2) and LAT (byte 3);
//! * 0x3E is the destination (region) code;
//! * 0x3F is the ROM version, *unless* the Advanced Homebrew header ("ED" at
//!   0x3C) is present, where 0x3F holds save-type/RTC/region-free flags;
//! * the check code covers 1 MiB from 0x1000, so none of these edits change
//!   it (see [`crate::header::write_crc`] for the check-code field itself).

use anyhow::{bail, Result};

pub const OFFSET_PI: usize = 0x00;
pub const OFFSET_REGION: usize = 0x3E;
pub const OFFSET_VERSION: usize = 0x3F;

/// Destination codes documented on the N64brew wiki, plus NUL (unspecified).
pub const REGION_CODES: &[u8] = b"\0ABCDEFGHIJKLNPSUWXYZ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PiFields {
    /// Release timing, 2 bits (0-3).
    pub rls: u8,
    /// Page size, 4 bits (0-15).
    pub pgs: u8,
    pub pwd: u8,
    pub lat: u8,
}

impl PiFields {
    /// The values used by all known commercial ROMs (0x80371240).
    pub const STANDARD: PiFields = PiFields { rls: 3, pgs: 7, pwd: 0x12, lat: 0x40 };

    pub fn from_timings(timings: u32) -> Self {
        let b = timings.to_be_bytes();
        PiFields { rls: (b[1] >> 4) & 0x3, pgs: b[1] & 0xF, pwd: b[2], lat: b[3] }
    }

    pub fn is_valid(&self) -> bool {
        self.rls <= 3 && self.pgs <= 15
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HeaderEdits {
    pub region: Option<u8>,
    pub pi: Option<PiFields>,
    pub version: Option<u8>,
}

pub fn has_homebrew_header(be_data: &[u8]) -> bool {
    be_data.len() >= 0x40 && &be_data[0x3C..0x3E] == b"ED"
}

/// Applies `edits` to a big-endian header in place, after validating all
/// requested fields. Returns user-facing notes; on validation failure the
/// buffer is unchanged. This does not identify the ROM or update a check code.
pub fn apply(be_data: &mut [u8], edits: &HeaderEdits) -> Result<Vec<String>> {
    if be_data.len() < 0x40 {
        bail!("ROM is smaller than the 0x40-byte header");
    }
    let mut notes = Vec::new();

    if let Some(region) = edits.region {
        if !REGION_CODES.contains(&region) {
            bail!("0x{region:02X} is not a documented destination code");
        }
    }
    if let Some(pi) = &edits.pi {
        if !pi.is_valid() {
            bail!("PI timing out of range: RLS must be 0-3 and PGS 0-15");
        }
    }
    if edits.version.is_some() && has_homebrew_header(be_data) {
        bail!(
            "this ROM uses the Advanced Homebrew header, where byte 0x3F holds the save-type/RTC/region-free flags, not a version number"
        );
    }

    if let Some(region) = edits.region {
        if be_data[OFFSET_REGION] != region {
            be_data[OFFSET_REGION] = region;
            notes.push("Region changed. The CIC boot chip's region lockout on real hardware is not affected by this byte.".to_string());
        }
    }
    if let Some(pi) = edits.pi {
        let old = PiFields::from_timings(u32::from_be_bytes(be_data[0..4].try_into().unwrap()));
        if old != pi {
            // Byte 0 and the unused bits 6-7 of byte 1 are preserved.
            be_data[1] = (be_data[1] & 0xC0) | ((pi.rls & 0x3) << 4) | (pi.pgs & 0xF);
            be_data[2] = pi.pwd;
            be_data[3] = pi.lat;
            if pi != PiFields::STANDARD {
                notes
                    .push("PI timings differ from the standard 0x80371240 values; many emulators use them as a byte-order ID.".to_string());
            }
        }
    }
    if let Some(version) = edits.version {
        be_data[OFFSET_VERSION] = version;
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom() -> Vec<u8> {
        let mut d = vec![0u8; 0x1000];
        d[0..4].copy_from_slice(&0x8037_1240u32.to_be_bytes());
        d[0x3B] = b'N';
        d[0x3E] = b'E';
        d[0x3F] = 1;
        d
    }

    #[test]
    fn standard_pi_fields_round_trip() {
        assert_eq!(PiFields::from_timings(0x8037_1240), PiFields::STANDARD);
        let mut d = rom();
        apply(&mut d, &HeaderEdits { pi: Some(PiFields::STANDARD), ..Default::default() }).unwrap();
        assert_eq!(&d[0..4], &0x8037_1240u32.to_be_bytes());
    }

    #[test]
    fn pi_edit_preserves_reserved_byte_and_unused_bits() {
        let mut d = rom();
        d[0] = 0x81;
        d[1] |= 0xC0;
        apply(&mut d, &HeaderEdits { pi: Some(PiFields { rls: 1, pgs: 9, pwd: 0x20, lat: 0x41 }), ..Default::default() }).unwrap();
        assert_eq!(&d[0..4], &[0x81, 0xC0 | 0x10 | 0x9, 0x20, 0x41]);
    }

    #[test]
    fn rejects_out_of_range_and_unknown_region() {
        let mut d = rom();
        let before = d.clone();
        assert!(apply(&mut d, &HeaderEdits { pi: Some(PiFields { rls: 4, ..PiFields::STANDARD }), ..Default::default() }).is_err());
        assert!(apply(&mut d, &HeaderEdits { region: Some(b'Q'), ..Default::default() }).is_err());
        assert_eq!(d, before);
    }

    #[test]
    fn region_and_version_edit() {
        let mut d = rom();
        apply(&mut d, &HeaderEdits { region: Some(b'P'), version: Some(2), ..Default::default() }).unwrap();
        assert_eq!((d[0x3E], d[0x3F]), (b'P', 2));
    }

    #[test]
    fn version_refused_for_homebrew_header() {
        let mut d = rom();
        d[0x3C] = b'E';
        d[0x3D] = b'D';
        assert!(apply(&mut d, &HeaderEdits { version: Some(2), ..Default::default() }).is_err());
        assert!(apply(&mut d, &HeaderEdits { region: Some(b'J'), ..Default::default() }).is_ok());
        assert_eq!(d[0x3F], 1);
    }

    #[test]
    fn edits_do_not_change_check_code_region() {
        use crate::checksum;
        let mut d = rom();
        d.resize(0x101000, 0x5A);
        let cic = checksum::Cic::Cic6102;
        let before = checksum::calc_crc(&d, cic);
        assert!(before.is_some());
        apply(&mut d, &HeaderEdits { region: Some(b'J'), version: Some(9), pi: Some(PiFields { pwd: 0x13, ..PiFields::STANDARD }) })
            .unwrap();
        assert_eq!(checksum::calc_crc(&d, cic), before);
    }
}
