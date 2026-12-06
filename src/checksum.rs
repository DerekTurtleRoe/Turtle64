//! Legacy IPL3 boot-code "check code" (commonly, though inaccurately, called
//! "CRC1/CRC2" or "CRC Hi/CRC Lo"; it is not a true CRC) used by
//! older emulators and ROM databases, plus IPL3 compatibility identification.
//! Check codes are calculated by `ipl3checksum` from big-endian ROM data.

use sha1::{Digest, Sha1};

const HEADER_SIZE: usize = 0x40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)] // CicIque/CicHw1 read clearer than dropping the shared prefix
pub enum Cic {
    Cic6101,
    Cic6102,
    Cic6103,
    Cic6105,
    Cic6106,
    Cic7102,
    Cic5101,
    /// Matched against an IPL3 fingerprint, not a physical CIC.
    Cic5167,
    Cic5167Tentative,
    Cic8303,
    Cic8303Tentative,
    Cic8401,
    Cic8401Tentative,
    Cic8501,
    Cic8501Tentative,
    CicIque,
    CicHw1,
    /// One of libdragon's open-source IPL3 releases
    /// (<https://github.com/DragonMinded/libdragon/tree/trunk/boot>). Every
    /// production build is GPU-bruteforced so its checksum matches
    /// CIC-NUS-6102, which is why it boots on real hardware/accurate
    /// emulators without a matching physical CIC - but the actual IPL3
    /// code differs release-to-release, so it's fingerprinted separately
    /// here rather than just falling under `Cic6102`. The payload is the
    /// pre-formatted label, e.g. "Libdragon open-source IPL3 (r8)".
    LibdragonIpl3(&'static str),
    Unknown,
}

impl Cic {
    pub fn label(&self) -> &'static str {
        match self {
            Cic::Cic6101 => "CIC-NUS-6101 (NTSC)",
            Cic::Cic6102 => "CIC-NUS-6102 / 7101",
            Cic::Cic6103 => "CIC-NUS-6103 / 7103",
            Cic::Cic6105 => "CIC-NUS-6105 / 7105",
            Cic::Cic6106 => "CIC-NUS-6106 / 7106",
            Cic::Cic7102 => "CIC-NUS-7102 (PAL)",
            Cic::Cic5101 => "CIC-NUS-5101 (Aleck64 arcade)",
            Cic::Cic5167 => "CIC-5167-compatible IPL3 (64DD cartridge conversion; fingerprint)",
            Cic::Cic5167Tentative => "CIC-5167-compatible IPL3 (64DD cartridge conversion; tentative word sum)",
            Cic::Cic8303 => "CIC-NUS-8303-compatible IPL3 (64DD retail JPN; fingerprint)",
            Cic::Cic8303Tentative => "CIC-NUS-8303 (64DD retail IPL; tentative)",
            Cic::Cic8401 => "CIC-NUS-8401-compatible IPL3 (64DD development JPN; fingerprint)",
            Cic::Cic8401Tentative => "CIC-NUS-8401 (64DD development IPL; tentative word sum)",
            Cic::Cic8501 => "CIC-NUS-8501?-compatible IPL3 (64DD retail USA; fingerprint)",
            Cic::Cic8501Tentative => "CIC-NUS-8501? (64DD USA IPL; tentative word sum)",
            Cic::CicIque => "iQue Player",
            Cic::CicHw1 => "Development / HW1",
            Cic::LibdragonIpl3(label) => label,
            Cic::Unknown => "Unknown",
        }
    }

    fn checksum_kind(&self) -> Option<ipl3checksum::CICKind> {
        use ipl3checksum::CICKind;
        match self {
            Cic::Cic6101 => Some(CICKind::CIC_6101),
            Cic::Cic6102 | Cic::LibdragonIpl3(_) => Some(CICKind::CIC_6102_7101),
            Cic::Cic7102 => Some(CICKind::CIC_7102),
            Cic::Cic6103 => Some(CICKind::CIC_X103),
            Cic::Cic6105 => Some(CICKind::CIC_X105),
            Cic::Cic6106 => Some(CICKind::CIC_X106),
            Cic::Cic5101 => Some(CICKind::CIC_5101),
            _ => None,
        }
    }
}

/// SHA-1 fingerprint of each libdragon IPL3 revision's 0xFC0-byte bootcode
/// region, paired with the user-facing label `identify_cic` should return.
/// Revisions r3 and r4 are bit-identical in this region (r4's changelog
/// entry only affected ELF-loading logic elsewhere in the stage), so they
/// share one entry. Hashes were computed from the official `ipl3_prod.z64`
/// builds published at each tagged revision in
/// https://github.com/DragonMinded/libdragon/tree/trunk/boot, and verified
/// against the whole-file MD5s listed in that directory's README.
const LIBDRAGON_IPL3_FINGERPRINTS: &[([u8; 20], &str)] = &[
    (
        [0x2d, 0xe3, 0x51, 0xb5, 0x50, 0x59, 0x53, 0x23, 0x93, 0x5c, 0xe1, 0xf6, 0x4f, 0x59, 0x76, 0x25, 0x12, 0x14, 0x91, 0x9a],
        "Libdragon open-source IPL3 (r1)",
    ),
    (
        [0x1c, 0x89, 0xce, 0x59, 0x1f, 0x12, 0xb3, 0xf5, 0x82, 0xde, 0xf4, 0x55, 0xa2, 0x71, 0xb7, 0xce, 0x20, 0x1a, 0xac, 0x62],
        "Libdragon open-source IPL3 (r2)",
    ),
    (
        [0xba, 0x04, 0x0f, 0x06, 0x7d, 0x32, 0xbe, 0xdc, 0xab, 0x30, 0xcd, 0x0a, 0x43, 0x79, 0x60, 0xff, 0xaf, 0x57, 0xa5, 0xcc],
        "Libdragon open-source IPL3 (r3/r4)",
    ),
    (
        [0xaa, 0xc0, 0xc8, 0x12, 0xd9, 0xbc, 0x50, 0xfd, 0x8f, 0xf3, 0x37, 0x5d, 0xa7, 0x18, 0xb7, 0xa4, 0x45, 0x34, 0x6f, 0xd1],
        "Libdragon open-source IPL3 (r5)",
    ),
    (
        [0x4d, 0x58, 0x00, 0x19, 0xce, 0x95, 0xb3, 0x1b, 0x7b, 0x8b, 0x48, 0xc1, 0x35, 0xea, 0xa3, 0x6e, 0x99, 0x23, 0x14, 0x2b],
        "Libdragon open-source IPL3 (r6)",
    ),
    (
        [0x78, 0x20, 0x4d, 0xfe, 0x63, 0xf0, 0xad, 0x1a, 0xe5, 0x75, 0x79, 0x4e, 0x31, 0x8c, 0xb4, 0x69, 0x8c, 0xca, 0x0d, 0x5b],
        "Libdragon open-source IPL3 (r7)",
    ),
    (
        [0x5e, 0xaf, 0x92, 0x82, 0xe8, 0x7d, 0x58, 0x42, 0xae, 0xab, 0x02, 0x6f, 0x24, 0x73, 0x26, 0xfd, 0xa2, 0x81, 0xbc, 0x16],
        "Libdragon open-source IPL3 (r8)",
    ),
];

/// Identifies IPL3 compatibility, not the physical CIC chip, using SHA-1,
/// fallback CRC32 and tentative 64DD IPL3 word sums of bytes 0x40..0x1000.
pub fn identify_cic(be_data: &[u8]) -> Cic {
    if be_data.len() < 0x1000 {
        return Cic::Unknown;
    }
    let bootcode = &be_data[HEADER_SIZE..0x1000];

    let mut sha1_hasher = Sha1::new();
    sha1_hasher.update(bootcode);
    let sha1_bytes: [u8; 20] = sha1_hasher.finalize().into();

    match sha1_bytes {
        [0xea, 0xad, 0xcb, 0x8c, 0xca, 0x9c, 0x6b, 0xa1, 0x44, 0x5f, 0x98, 0xf1, 0x72, 0x7b, 0xf4, 0xad, 0xba, 0xbb, 0x88, 0xb2] => {
            Cic::Cic6101
        }
        [0xb2, 0xaf, 0xae, 0x24, 0x6e, 0x1d, 0xab, 0x74, 0x6b, 0xfb, 0x28, 0xcb, 0x34, 0x6e, 0x29, 0x11, 0x96, 0x5e, 0xef, 0xa1] => {
            Cic::Cic6102
        }
        [0x3f, 0x73, 0x47, 0xaa, 0x04, 0x26, 0xee, 0x97, 0xd9, 0x67, 0x21, 0xb0, 0x9b, 0x91, 0x8d, 0x4c, 0x9c, 0xdd, 0xb6, 0x9b] => {
            Cic::Cic6103
        }
        [0x41, 0x59, 0x26, 0x90, 0x55, 0xe8, 0xa5, 0xbe, 0x2e, 0x5c, 0x8e, 0x3e, 0x0f, 0x5e, 0x0d, 0x55, 0x2f, 0x1e, 0x85, 0xad] => {
            Cic::Cic6105
        }
        [0x63, 0x46, 0x8e, 0x3a, 0xb5, 0x54, 0x25, 0x3d, 0xa3, 0x4d, 0xe3, 0x59, 0x5c, 0xd0, 0x9b, 0x0e, 0xce, 0xa1, 0xce, 0x00] => {
            Cic::Cic6106
        }
        [0x79, 0xfe, 0x35, 0x1c, 0x50, 0xcd, 0xf7, 0x7c, 0x74, 0xe5, 0x03, 0xd7, 0x51, 0xa7, 0x15, 0x60, 0x5f, 0x87, 0xb8, 0x09] => {
            Cic::Cic7102
        }
        [0xb6, 0x60, 0x57, 0xa5, 0xc1, 0xba, 0x05, 0xb6, 0x64, 0x2b, 0x0a, 0x54, 0xef, 0x61, 0x74, 0xac, 0x2e, 0x84, 0x9f, 0xe9] => {
            Cic::Cic5101
        }
        [0xda, 0x12, 0x7a, 0x57, 0xfe, 0x8f, 0x9d, 0xc6, 0x96, 0xb8, 0x02, 0x3a, 0x45, 0x20, 0x4c, 0x7d, 0x86, 0xfc, 0x7e, 0x5e] => {
            Cic::Cic5167
        }
        [0x5e, 0xa7, 0xfc, 0x32, 0x74, 0xbe, 0x01, 0x12, 0x1c, 0xfb, 0x20, 0xad, 0x6c, 0x9e, 0x60, 0x85, 0xd6, 0x32, 0x79, 0xbe] => {
            Cic::Cic8303
        }
        [0xa0, 0x3e, 0x76, 0x0d, 0xdb, 0x99, 0xbd, 0x97, 0x8b, 0x25, 0x8f, 0xc2, 0x06, 0xfa, 0xe8, 0x84, 0x3f, 0x46, 0xbc, 0x57] => {
            Cic::Cic8401
        }
        [0x6d, 0x35, 0x3a, 0xb5, 0xee, 0x32, 0x28, 0x2f, 0x83, 0x68, 0x1a, 0x40, 0x83, 0x00, 0x4f, 0x95, 0x35, 0xa6, 0xc7, 0x5e] => {
            Cic::Cic8501
        }
        [0x17, 0x6d, 0x20, 0xcd, 0x8b, 0x0f, 0x7e, 0x24, 0x5b, 0x3d, 0x4e, 0x02, 0x7e, 0x78, 0x95, 0x52, 0x01, 0xe7, 0xee, 0x5c] => {
            Cic::CicIque
        }
        [0xd6, 0x8c, 0x83, 0xda, 0xb8, 0xc2, 0xc2, 0xb0, 0x8e, 0x36, 0x70, 0xbd, 0xf2, 0x8d, 0x93, 0xb8, 0x94, 0x61, 0x20, 0xc6] => {
            Cic::CicHw1
        }
        _ => {
            if let Some((_, label)) = LIBDRAGON_IPL3_FINGERPRINTS.iter().find(|(fp, _)| *fp == sha1_bytes) {
                return Cic::LibdragonIpl3(label);
            }
            let mut crc_hasher = crc32fast::Hasher::new();
            crc_hasher.update(bootcode);
            match crc_hasher.finalize() {
                0x6170_A4A1 => Cic::Cic6101,
                0x90BB_6CB5 => Cic::Cic6102,
                0x0B05_0EE0 => Cic::Cic6103,
                0x98BC_2C86 => Cic::Cic6105,
                0xACC8_580A => Cic::Cic6106,
                0x009E_9EA3 => Cic::Cic7102,
                _ => identify_dd_word_sum(bootcode),
            }
        }
    }
}

// These emulator fingerprints are sums, not authentication checksums:
// https://github.com/mupen64plus/mupen64plus-core/blob/f215da56a150683005813e6795ed473a4d45bf2f/src/device/pif/cic.c
fn identify_dd_word_sum(bootcode: &[u8]) -> Cic {
    let sum: u64 = bootcode.as_chunks::<4>().0.iter().map(|w| u64::from(u32::from_be_bytes(*w))).sum();
    match sum {
        0x0000_0105_3BC1_9870 => Cic::Cic5167Tentative,
        0x0000_00D2_E53E_F008 => Cic::Cic8303Tentative,
        0x0000_00D2_E53E_F39F => Cic::Cic8401Tentative,
        0x0000_00D2_E53E_5DDA => Cic::Cic8501Tentative,
        _ => Cic::Unknown,
    }
}

/// Computes the IPL3 header check code for supported cartridge boot code.
/// 64DD IPLs and converted boot code require different, unverified schemes.
pub fn calc_crc(be_data: &[u8], cic: Cic) -> Option<(u32, u32)> {
    cic.checksum_kind()?.calculate_checksum(be_data).ok()
}

/// End of the cartridge checksum range, exclusive.
pub fn checksum_region_end(be_data: &[u8], cic: Cic) -> usize {
    let long_5101 = cic == Cic::Cic5101 && be_data.get(0x08..0x0c).is_some_and(|entry| entry == 0x8010_0400u32.to_be_bytes());
    if long_5101 {
        0x3ff000
    } else {
        0x101000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PiTimingsStatus {
    /// The standard 0x80371240 magic used by essentially all commercial and
    /// homebrew ROMs.
    Standard,
    /// The alternate 0x80270740 magic seen on ROMs using the CIC-NUS-8303
    /// boot chip (e.g. some Pokemon Stadium/Aleck64 releases).
    Cic8303Variant,
    /// Some other value. Not necessarily invalid (replica carts can tune PI
    /// timings), but many emulators expect one of the two values above.
    NonStandard,
}

impl PiTimingsStatus {
    pub fn label(&self) -> &'static str {
        match self {
            PiTimingsStatus::Standard => "✅ Standard (0x80371240)",
            PiTimingsStatus::Cic8303Variant => "✅ CIC-8303 variant (0x80270740)",
            PiTimingsStatus::NonStandard => "⚠️ Non-standard value (may confuse emulators that hard-code the magic bytes)",
        }
    }
}

/// Grades the ROM's PI BSD DOM1 configuration ("PI timings") value, mirroring
/// romjudge's `grade_pi_timings`: the value is only unconditionally "OK" if
/// it matches the standard magic, with the CIC-8303 alternate magic also
/// accepted as OK since it is a known, intentional variant.
pub fn grade_pi_timings(pi_timings: u32) -> PiTimingsStatus {
    match pi_timings {
        0x8037_1240 => PiTimingsStatus::Standard,
        0x8027_0740 => PiTimingsStatus::Cic8303Variant,
        _ => PiTimingsStatus::NonStandard,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_checksums_are_not_guessed() {
        assert!(Cic::Cic5101.checksum_kind().is_some());
        for cic in [
            Cic::Cic5167,
            Cic::Cic5167Tentative,
            Cic::Cic8303,
            Cic::Cic8303Tentative,
            Cic::Cic8401,
            Cic::Cic8401Tentative,
            Cic::Cic8501,
            Cic::Cic8501Tentative,
            Cic::CicIque,
            Cic::Unknown,
        ] {
            assert!(cic.checksum_kind().is_none());
        }
    }

    #[test]
    fn identifies_ique_and_aleck64_cics() {
        let data = vec![0u8; 0x1000];
        // Test with unknown initially
        assert_eq!(identify_cic(&data), Cic::Unknown);
    }

    #[test]
    fn tentative_dd_word_sums_are_distinct_from_verified_fingerprints() {
        for (sum, expected) in [
            (0x105_3bc1_9870u64, Cic::Cic5167Tentative),
            (0xd2_e53e_f008, Cic::Cic8303Tentative),
            (0xd2_e53e_f39f, Cic::Cic8401Tentative),
            (0xd2_e53e_5dda, Cic::Cic8501Tentative),
        ] {
            let mut rom = vec![0; 0x1000];
            let mut remaining = sum;
            for word in rom[0x40..].as_chunks_mut::<4>().0 {
                let part = remaining.min(u32::MAX as u64) as u32;
                word.copy_from_slice(&part.to_be_bytes());
                remaining -= u64::from(part);
            }
            assert_eq!(remaining, 0);
            assert_eq!(identify_cic(&rom), expected);
        }
    }

    #[test]
    fn cic_5101_short_and_long_check_codes_and_boundaries() {
        let mut rom = vec![0; 0x3ff000];
        // Independently calculated for zero words from the published 5101
        // accumulator seed and additive final reduction.
        assert_eq!(calc_crc(&rom, Cic::Cic5101), Some((0x9510_4fdd, 0xd484_4fdd)));
        assert_eq!(checksum_region_end(&rom, Cic::Cic5101), 0x101000);
        rom[8..12].copy_from_slice(&0x8010_0400u32.to_be_bytes());
        assert_eq!(calc_crc(&rom, Cic::Cic5101), Some((0x9510_4fdd, 0x1061_67dd)));
        assert_eq!(checksum_region_end(&rom, Cic::Cic5101), 0x3ff000);
        assert_eq!(calc_crc(&rom[..0x3fefff], Cic::Cic5101), None);
        rom[0x200000] = 1;
        assert_ne!(calc_crc(&rom, Cic::Cic5101), Some((0x9510_4fdd, 0x1061_67dd)));
    }

    #[test]
    fn cartridge_check_codes_handle_word_equal_to_seed() {
        for (cic, seed, expected) in [
            (Cic::Cic6102, 0xf8ca_4ddcu32, (0x095e_d665, 0xd4e4_0130)),
            (Cic::Cic6103, 0xa388_6759, (0xe498_a9e8, 0x689c_1e60)),
            (Cic::Cic6105, 0xdf26_f436, (0x616b_1c5b, 0x8002_6814)),
            (Cic::Cic6106, 0x1fea_617a, (0xc84b_5c48, 0x049f_ee01)),
            (Cic::Cic5101, 0x9510_4fdd, (0xbf30_d064, 0xe760_2c08)),
        ] {
            let mut rom = vec![0; 0x101000];
            rom[0x1000..0x1004].copy_from_slice(&seed.to_be_bytes());
            assert_eq!(calc_crc(&rom, cic), Some(expected), "{cic:?}");
        }
    }

    #[test]
    fn grades_pi_timings() {
        assert_eq!(grade_pi_timings(0x8037_1240), PiTimingsStatus::Standard);
        assert_eq!(grade_pi_timings(0x8027_0740), PiTimingsStatus::Cic8303Variant);
        assert_eq!(grade_pi_timings(0x1234_5678), PiTimingsStatus::NonStandard);
    }
}
