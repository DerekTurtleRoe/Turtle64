//! Deterministic random-input smoke test for the parsers that handle
//! untrusted data. The same entry points are covered by the cargo-fuzz
//! targets in `fuzz/`; this keeps a cheap version running in normal CI.

use std::path::Path;
use turtle64::{cmd, dat, dd_mfs, header, ique_crypto, metadata, rom_format};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }
}

#[test]
fn parsers_never_panic_on_random_input() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for i in 0..300 {
        let len = [0usize, 1, 3, 0x3F, 0x40, 0x100, 0x1000, 0x2000, 5000][i % 9] + (rng.next() % 64) as usize;
        let mut data = rng.bytes(len);
        // Bias a share of inputs toward plausible magic values so deeper code runs.
        match i % 4 {
            0 if data.len() >= 4 => data[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]),
            1 if data.len() >= 4 => data[..4].copy_from_slice(&[0x37, 0x80, 0x40, 0x12]),
            2 if data.len() >= 4 => data[..4].copy_from_slice(&[0x40, 0x12, 0x37, 0x80]),
            _ => {}
        }

        let _ = rom_format::detect_format_and_offset(&data);
        let _ = header::parse_header(&data);
        let _ = metadata::load_for_rom(Path::new("fuzz.z64"), &data, true);
        let _ = cmd::CmdFile::parse(Path::new("fuzz.cmd"), &data);
        let _ = dd_mfs::MfsVolume::parse(&data, (i % 8) as u32, (rng.next() % 4000) as u16);
        let _ = ique_crypto::select_ticket(&data, rng.next() as u32);
        let _ = ique_crypto::decompress_sa2(&data);
        let _ = ique_crypto::sksa_decrypt_sk(&data, &[0u8; 16], &[0u8; 16]);
        let _ = dat::DatDatabase::load_from_str(&String::from_utf8_lossy(&data));
    }
}

#[test]
fn dat_parser_handles_malformed_xml() {
    let cases = [
        "",
        "<",
        "<datafile>",
        "<datafile><game name=\"x\"><rom name=\"a\" size=\"-1\" crc=\"zz\"/></game></datafile>",
        "<!DOCTYPE x [<!ENTITY a \"&a;\">]><datafile>&a;</datafile>",
        "<datafile><header><name>\u{0}</name></header></datafile>",
    ];
    for c in cases {
        let _ = dat::DatDatabase::load_from_str(c);
    }
}
