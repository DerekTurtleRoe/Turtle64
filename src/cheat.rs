//! Static patching for explicitly mapped N64 cheat-code writes.
//!
//! A RAM address does not generally identify a ROM location: games can copy,
//! decompress, or generate data at runtime. The caller must supply a verified
//! mapping for the specific game and revision.

use anyhow::{bail, Context, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CodeFormat {
    #[default]
    GameShark,
    XplorerPlain,
    Xplorer,
}

/// A caller-verified contiguous mapping from N64 RAM addresses to ROM offsets.
#[derive(Debug, Clone, Copy)]
pub struct Mapping {
    pub ram_start: u32,
    pub rom_start: usize,
    pub length: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code {
    pub address: u32,
    pub value: u16,
}

/// Xplorer's two published encryption formulas are equivalent modulo 256.
pub fn decrypt_xplorer(code: Code) -> Code {
    let mut address = code.address.to_be_bytes();
    let mut value = code.value.to_be_bytes();
    address[0] ^= 0x68;
    for (byte, key) in address[1..].iter_mut().chain(value.iter_mut()).zip(0x81..=0x85) {
        *byte = byte.wrapping_add(0x2b) ^ key;
    }
    Code { address: u32::from_be_bytes(address), value: u16::from_be_bytes(value) }
}

pub fn encrypt_xplorer(code: Code) -> Code {
    let mut address = code.address.to_be_bytes();
    let mut value = code.value.to_be_bytes();
    address[0] ^= 0x68;
    for (byte, key) in address[1..].iter_mut().chain(value.iter_mut()).zip(0x81..=0x85) {
        *byte = (*byte ^ key).wrapping_sub(0x2b);
    }
    Code { address: u32::from_be_bytes(address), value: u16::from_be_bytes(value) }
}

/// Parse one `XXXXXXXX YYYY` code per line. Blank lines and `#` comments are ignored.
pub fn parse(input: &str, format: CodeFormat) -> Result<Vec<Code>> {
    let mut codes = Vec::new();
    for (index, line) in input.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<_> = line.split_whitespace().collect();
        if parts.len() != 2 || parts[0].len() != 8 || parts[1].len() != 4 {
            bail!("line {}: expected eight hex digits, a space, and four hex digits", index + 1);
        }
        let address = u32::from_str_radix(parts[0], 16).with_context(|| format!("line {}: invalid address", index + 1))?;
        let value = u16::from_str_radix(parts[1], 16).with_context(|| format!("line {}: invalid value", index + 1))?;
        let code = Code { address, value };
        let mut code = if format == CodeFormat::Xplorer { decrypt_xplorer(code) } else { code };
        if format != CodeFormat::GameShark && code.address >> 24 == 0x2a {
            code.address = (code.address & 0x00ff_ffff) | 0xf100_0000;
        }
        codes.push(code);
    }
    if codes.is_empty() {
        bail!("enter at least one cheat code");
    }
    Ok(codes)
}

/// Apply only simple writes to a copy of a big-endian ROM. Nothing is changed
/// on validation failure. If requested, update CRC1/CRC2 when the protected
/// region is touched; the caller is responsible for validating the mapping.
pub fn patch(data: &[u8], codes: &[Code], mapping: Mapping, fix_checksum: bool) -> Result<Vec<u8>> {
    if codes.is_empty() {
        bail!("enter at least one cheat code");
    }
    if mapping.ram_start < 0x8000_0000 || mapping.ram_start >= 0x8080_0000 || mapping.length == 0 {
        bail!("RAM mapping must start within 0x80000000–0x807FFFFF and have nonzero length");
    }
    let ram_end = u64::from(mapping.ram_start) + u64::try_from(mapping.length)?;
    if ram_end > 0x8080_0000 {
        bail!("RAM mapping extends beyond 8 MiB");
    }
    let rom_end = mapping.rom_start.checked_add(mapping.length).context("ROM mapping overflows")?;
    if rom_end > data.len() {
        bail!("ROM mapping extends beyond the ROM");
    }
    let mut writes: Vec<(usize, Vec<u8>)> = Vec::new();
    for (index, code) in codes.iter().enumerate() {
        let kind = (code.address >> 24) as u8;
        let bytes = match kind {
            0x80 | 0xf0 if code.value <= 0xff => vec![code.value as u8],
            0x80 | 0xf0 => bail!("code {}: 8-bit value must be 00XX", index + 1),
            0x81 | 0xf1 => code.value.to_be_bytes().to_vec(),
            _ => bail!("code {}: type {kind:02X} requires runtime behavior or is unsupported; no codes were applied", index + 1),
        };
        let ram = 0x8000_0000 | (code.address & 0x00ff_ffff);
        if bytes.len() == 2 && ram & 1 != 0 {
            bail!("code {}: 16-bit RAM address must be aligned", index + 1);
        }
        let relative = ram.checked_sub(mapping.ram_start).context(format!("code {}: address precedes mapping", index + 1))? as usize;
        let end = relative.checked_add(bytes.len()).context("address overflow")?;
        if end > mapping.length {
            bail!("code {}: address is outside the supplied mapping", index + 1);
        }
        let offset = mapping.rom_start + relative;
        if offset < 0x1000 {
            bail!("code {}: refusing to patch the ROM header or IPL3", index + 1);
        }
        if writes.iter().any(|(start, old)| offset < start + old.len() && *start < offset + bytes.len()) {
            bail!("code {}: overlapping writes are ambiguous", index + 1);
        }
        writes.push((offset, bytes));
    }
    let cic = crate::checksum::identify_cic(data);
    let checksum_end = crate::checksum::checksum_region_end(data, cic);
    let touched_checksum = writes.iter().any(|(offset, bytes)| *offset < checksum_end && offset + bytes.len() > 0x1000);
    let mut result = data.to_vec();
    for (offset, bytes) in writes {
        result[offset..offset + bytes.len()].copy_from_slice(&bytes);
    }
    if fix_checksum && touched_checksum {
        let (crc1, crc2) = crate::checksum::calc_crc(&result, cic)
            .context("cannot recalculate CRC1/CRC2: unknown or unsupported CIC, or ROM too small")?;
        crate::header::write_crc(&mut result, crc1, crc2);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xplorer_published_algorithm_and_roundtrip() {
        let plain = Code { address: 0x8000_1000, value: 0x1234 };
        let encrypted = Code { address: 0xe856_6758, value: 0x6b86 };
        assert_eq!(encrypt_xplorer(plain), encrypted);
        assert_eq!(decrypt_xplorer(encrypted), plain);
        for byte in 0..=255 {
            let a = (byte ^ 0x81u8).wrapping_sub(0x2b);
            let b = (byte ^ 0x01u8).wrapping_sub(0xab);
            assert_eq!(a, b);
        }
    }

    #[test]
    fn patches_mapped_writes_and_rejects_runtime_codes_atomically() {
        let data = vec![0; 0x3000];
        let m = Mapping { ram_start: 0x8000_1000, rom_start: 0x2000, length: 0x100 };
        let codes = parse("80001000 00AB\n81001002 1234\nF0001004 00CD\n", CodeFormat::GameShark).unwrap();
        let result = patch(&data, &codes, m, false).unwrap();
        assert_eq!(&result[0x2000..0x2005], &[0xab, 0, 0x12, 0x34, 0xcd]);
        let conditional = parse("D0001000 0000\n80001000 0001", CodeFormat::GameShark).unwrap();
        assert!(patch(&data, &conditional, m, false).is_err());
        assert_eq!(data[0x2000], 0);
    }

    #[test]
    fn rejects_invalid_and_ambiguous_mappings() {
        let data = vec![0; 0x3000];
        let m = Mapping { ram_start: 0x8000_1000, rom_start: 0x2000, length: 4 };
        for code in ["81001001 1234", "80001004 0001", "80001000 0100", "80001000 0001\n80001000 0002"] {
            assert!(patch(&data, &parse(code, CodeFormat::GameShark).unwrap(), m, false).is_err(), "{code}");
        }
        assert!(patch(&data, &parse("80001000 0001", CodeFormat::GameShark).unwrap(), m, true).is_err());
        assert!(parse("80001000 00xx", CodeFormat::GameShark).is_err());
    }

    #[test]
    fn xplorer_write_once_and_checksum_update() {
        let mut data = vec![0; 0x101000];
        data[0x40..0x1000].copy_from_slice(include_bytes!("../assets/bootcodes/libdragon_r1.bin"));
        let mapping = Mapping { ram_start: 0x8000_1000, rom_start: 0x1000, length: 0x100 };
        let plain = Code { address: 0x2a00_1000, value: 0x1234 };
        let encrypted = encrypt_xplorer(plain);
        let codes = parse(&format!("{:08X} {:04X}", encrypted.address, encrypted.value), CodeFormat::Xplorer).unwrap();
        let result = patch(&data, &codes, mapping, true).unwrap();
        assert_eq!(&result[0x1000..0x1002], &[0x12, 0x34]);
        let (c1, c2) = crate::checksum::calc_crc(&result, crate::checksum::identify_cic(&result)).unwrap();
        assert_eq!(&result[0x10..0x14], &c1.to_be_bytes());
        assert_eq!(&result[0x14..0x18], &c2.to_be_bytes());
        assert!(patch(&data, &parse("2A001000 1234", CodeFormat::GameShark).unwrap(), mapping, true).is_err());
        for format in crate::rom_format::RomFormat::all_targets() {
            let converted = crate::rom_format::from_big_endian(&result, format);
            assert_eq!(crate::rom_format::to_big_endian(&converted, format), result);
        }
    }
}
