//! Read-only inspection helpers for iQue Player NAND data and spare ECC.
//! The filesystem checksum and layout follow the iQueBrew NAND documentation;
//! malformed chains are reported and never followed without bounds checks.

use anyhow::{bail, ensure, Result};
use std::collections::HashSet;

pub const BLOCK_SIZE: usize = 0x4000;
pub const BLOCK_COUNT: usize = 0x1000;
pub const NAND_DATA_SIZE: usize = BLOCK_SIZE * BLOCK_COUNT;

const FS_FIRST_BLOCK: usize = 0xFF0;
const FS_BLOCK_COUNT: usize = 0x10;
const FS_ENTRY_OFFSET: usize = 0x2000;
const FS_ENTRY_SIZE: usize = 0x14;
const FS_ENTRY_COUNT: usize = 0x199;
const FS_FOOTER_OFFSET: usize = 0x3FF4;
const FS_CHECKSUM: u16 = 0xCAD7;
const FIRST_DATA_BLOCK: usize = 0x40;

/// A recognized filesystem footer and its validation status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsCopy {
    pub block: usize,
    pub sequence: u32,
    pub checksum_valid: bool,
    pub supported: bool,
}

/// Structural outcome of following a file's FAT chain; not content verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainStatus {
    Empty,
    Valid,
    InvalidStart,
    TooLarge,
    OutOfRange,
    Loop,
    PrematureEnd,
    UnexpectedContinuation,
    InvalidFatValue,
}

impl ChainStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Valid => "chain valid",
            Self::InvalidStart => "invalid starting block",
            Self::TooLarge => "file exceeds NAND capacity",
            Self::OutOfRange => "block is outside the file-data area",
            Self::Loop => "FAT chain contains a loop",
            Self::PrematureEnd => "FAT chain ends before file size",
            Self::UnexpectedContinuation => "FAT chain continues past file size",
            Self::InvalidFatValue => "FAT chain points to a reserved or bad block",
        }
    }
}

/// A directory entry and its independently checked chain status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NandFileEntry {
    pub name: String,
    pub size: u32,
    pub start_block: i16,
    pub chain_status: ChainStatus,
}

/// The selected checksum-valid BBFS copy, observed copies, and file entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NandFsInfo {
    pub selected_block: usize,
    pub sequence: u32,
    pub copies: Vec<FsCopy>,
    pub files: Vec<NandFileEntry>,
}

fn checksum_valid(block: &[u8]) -> bool {
    block.as_chunks::<2>().0.iter().fold(0u16, |sum, pair| sum.wrapping_add(u16::from_be_bytes(*pair))) == FS_CHECKSUM
}

fn read_i16(data: &[u8], offset: usize) -> i16 {
    i16::from_be_bytes([data[offset], data[offset + 1]])
}

fn field_text(data: &[u8]) -> String {
    data.iter().take_while(|&&b| b != 0).filter(|&&b| b != b' ').map(|&b| if b.is_ascii_graphic() { b as char } else { '_' }).collect()
}

fn chain_status(fs: &[u8], start: i16, size: u32) -> ChainStatus {
    if size == 0 {
        return ChainStatus::Empty;
    }
    let needed = u64::from(size).div_ceil(BLOCK_SIZE as u64);
    if needed > (FS_FIRST_BLOCK - FIRST_DATA_BLOCK) as u64 {
        return ChainStatus::TooLarge;
    }
    if start < 0 {
        return ChainStatus::InvalidStart;
    }
    let mut current = start as usize;
    let mut visited = HashSet::with_capacity(needed as usize);
    for index in 0..needed {
        if !(FIRST_DATA_BLOCK..FS_FIRST_BLOCK).contains(&current) {
            return ChainStatus::OutOfRange;
        }
        if !visited.insert(current) {
            return ChainStatus::Loop;
        }
        let next = read_i16(fs, current * 2);
        if index + 1 == needed {
            return match next {
                -1 => ChainStatus::Valid,
                n if n >= 0 => ChainStatus::UnexpectedContinuation,
                _ => ChainStatus::InvalidFatValue,
            };
        }
        match next {
            n if n >= 0 => current = n as usize,
            -1 => return ChainStatus::PrematureEnd,
            _ => return ChainStatus::InvalidFatValue,
        }
    }
    ChainStatus::TooLarge
}

/// Parses the 64 MiB NAND data area. Separate spare data is not required.
/// Only checksum-valid BBFS copies are selected; BBFL copies are reported as
/// unsupported, and no data is modified or extracted. The copy with the
/// highest sequence number is selected. This is structural inspection, not
/// cryptographic authentication.
pub fn inspect_nand(data: &[u8]) -> Result<NandFsInfo> {
    ensure!(data.len() == NAND_DATA_SIZE, "expected a 64 MiB iQue NAND data image, got {} bytes", data.len());
    let mut copies = Vec::new();
    let mut candidates = Vec::new();
    for block_num in FS_FIRST_BLOCK..FS_FIRST_BLOCK + FS_BLOCK_COUNT {
        let start = block_num * BLOCK_SIZE;
        let block = &data[start..start + BLOCK_SIZE];
        let magic = &block[FS_FOOTER_OFFSET..FS_FOOTER_OFFSET + 4];
        if magic != b"BBFS" && magic != b"BBFL" {
            continue;
        }
        let sequence = u32::from_be_bytes(block[FS_FOOTER_OFFSET + 4..FS_FOOTER_OFFSET + 8].try_into()?);
        let supported = magic == b"BBFS";
        let valid = supported && checksum_valid(block);
        copies.push(FsCopy { block: block_num, sequence, checksum_valid: valid, supported });
        if valid {
            candidates.push((block_num, sequence, block));
        }
    }
    let Some((selected_block, sequence, fs)) = candidates.into_iter().max_by_key(|(_, seq, _)| *seq) else {
        bail!("no checksum-valid BBFS filesystem copy was found (BBFL linked filesystems are unsupported)");
    };

    let mut files = Vec::new();
    for index in 0..FS_ENTRY_COUNT {
        let offset = FS_ENTRY_OFFSET + index * FS_ENTRY_SIZE;
        let entry = &fs[offset..offset + FS_ENTRY_SIZE];
        if entry[11] != 1 {
            continue;
        }
        let name = format!("{}.{}", field_text(&entry[..8]), field_text(&entry[8..11]));
        let start_block = read_i16(entry, 12);
        let size = u32::from_be_bytes(entry[16..20].try_into()?);
        files.push(NandFileEntry { name, size, start_block, chain_status: chain_status(fs, start_block, size) });
    }
    Ok(NandFsInfo { selected_block, sequence, copies, files })
}

fn parity(byte: u8) -> u8 {
    (byte.count_ones() & 1) as u8
}

/// Calculates the three-byte NAND Hamming ECC for one 256-byte sector.
pub fn calculate_ecc_256(data: &[u8]) -> Result<[u8; 3]> {
    ensure!(data.len() == 256, "expected 256 bytes for NAND ECC, got {}", data.len());
    let mut row_xor = [0u8; 16];
    let mut column_parity = [0u8; 6];
    let masks = [0x55, 0xAA, 0x33, 0xCC, 0x0F, 0xF0];
    for (index, &byte) in data.iter().enumerate() {
        for pair in 0..8 {
            let row = pair * 2 + usize::from(index & (1 << pair) != 0);
            row_xor[row] ^= byte;
        }
        for (acc, mask) in column_parity.iter_mut().zip(masks) {
            *acc ^= parity(byte & mask);
        }
    }
    let mut ecc = [0u8; 3];
    for bit in 0..8 {
        ecc[0] |= parity(row_xor[bit]) << bit;
        ecc[1] |= parity(row_xor[bit + 8]) << bit;
    }
    for (index, &p) in column_parity.iter().enumerate() {
        ecc[2] |= p << (index + 2);
    }
    ecc[0] = !ecc[0];
    ecc[1] = !ecc[1];
    ecc[2] = (!ecc[2] & 0xFC) | 0x03;
    Ok(ecc)
}

/// Checks both 256-byte sectors in a 512-byte NAND page against the iQue
/// spare layout: upper-sector ECC at 0x8, lower-sector ECC at 0xD. This only
/// compares ECC; it neither locates nor corrects damaged bits.
pub fn page_ecc_matches(data: &[u8], spare: &[u8]) -> Result<bool> {
    ensure!(data.len() == 512, "expected a 512-byte NAND page, got {}", data.len());
    ensure!(spare.len() == 16, "expected a 16-byte NAND spare area, got {}", spare.len());
    let upper = calculate_ecc_256(&data[256..])?;
    let lower = calculate_ecc_256(&data[..256])?;
    Ok(spare[8..11] == upper && spare[13..16] == lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_checksum(block: &mut [u8]) {
        let sum = block[..0x3FFE].as_chunks::<2>().0.iter().fold(0u16, |sum, pair| sum.wrapping_add(u16::from_be_bytes(*pair)));
        block[0x3FFE..0x4000].copy_from_slice(&FS_CHECKSUM.wrapping_sub(sum).to_be_bytes());
    }

    fn synthetic_nand() -> Vec<u8> {
        let mut data = vec![0u8; NAND_DATA_SIZE];
        let fs = &mut data[(BLOCK_COUNT - 1) * BLOCK_SIZE..];
        fs[FS_FOOTER_OFFSET..FS_FOOTER_OFFSET + 4].copy_from_slice(b"BBFS");
        fs[FS_FOOTER_OFFSET + 4..FS_FOOTER_OFFSET + 8].copy_from_slice(&7u32.to_be_bytes());
        fs[FIRST_DATA_BLOCK * 2..FIRST_DATA_BLOCK * 2 + 2].copy_from_slice(&(-1i16).to_be_bytes());
        let entry = &mut fs[FS_ENTRY_OFFSET..FS_ENTRY_OFFSET + FS_ENTRY_SIZE];
        entry[..8].copy_from_slice(b"0010CD30");
        entry[8..11].copy_from_slice(b"app");
        entry[11] = 1;
        entry[12..14].copy_from_slice(&(FIRST_DATA_BLOCK as i16).to_be_bytes());
        entry[16..20].copy_from_slice(&1u32.to_be_bytes());
        write_checksum(fs);
        data
    }

    #[test]
    fn selects_valid_filesystem_copy_and_checks_file_chain() {
        let info = inspect_nand(&synthetic_nand()).unwrap();
        assert_eq!((info.selected_block, info.sequence), (BLOCK_COUNT - 1, 7));
        assert_eq!(info.files.len(), 1);
        assert_eq!(info.files[0].name, "0010CD30.app");
        assert_eq!(info.files[0].chain_status, ChainStatus::Valid);
    }

    #[test]
    fn rejects_bad_filesystem_checksums_and_wrong_image_sizes() {
        assert!(inspect_nand(&[0; 16]).is_err());
        let mut data = synthetic_nand();
        let index = (BLOCK_COUNT - 1) * BLOCK_SIZE + FS_ENTRY_OFFSET + 16;
        data[index] ^= 1;
        assert!(inspect_nand(&data).is_err());
    }

    #[test]
    fn reports_corrupt_chains_without_following_them() {
        let mut data = synthetic_nand();
        let fs = &mut data[(BLOCK_COUNT - 1) * BLOCK_SIZE..];
        fs[FS_ENTRY_OFFSET + 16..FS_ENTRY_OFFSET + 20].copy_from_slice(&0x4001u32.to_be_bytes());
        fs[FIRST_DATA_BLOCK * 2..FIRST_DATA_BLOCK * 2 + 2].copy_from_slice(&(0xFFF_i16).to_be_bytes());
        write_checksum(fs);
        let info = inspect_nand(&data).unwrap();
        assert_eq!(info.files[0].chain_status, ChainStatus::OutOfRange);
    }

    #[test]
    fn nand_ecc_matches_documented_vectors_and_layout() {
        assert_eq!(calculate_ecc_256(&[0; 256]).unwrap(), [0xFF; 3]);
        assert_eq!(calculate_ecc_256(&[0xFF; 256]).unwrap(), [0xFF; 3]);
        let mut first_bit = [0u8; 256];
        first_bit[0] = 1;
        assert_eq!(calculate_ecc_256(&first_bit).unwrap(), [0xAA, 0xAA, 0xAB]);
        let mut data = [0u8; 512];
        data[0] = 1;
        data[511] = 0x80;
        let mut spare = [0xFF; 16];
        spare[8..11].copy_from_slice(&calculate_ecc_256(&data[256..]).unwrap());
        spare[13..16].copy_from_slice(&calculate_ecc_256(&data[..256]).unwrap());
        assert!(page_ecc_matches(&data, &spare).unwrap());
        spare[8] ^= 1;
        assert!(!page_ecc_matches(&data, &spare).unwrap());
    }
}
