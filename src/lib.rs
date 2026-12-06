//! Turtle64 library crate. The GUI binary (`main.rs`) is a thin shell around
//! these modules; keeping them in a library lets the fuzz targets in `fuzz/`
//! and the integration tests exercise the parsers directly.

#[cfg(feature = "gui")]
pub mod app;
pub mod batch;
pub mod bootcode;
pub mod build_info;
pub mod cheat;
pub mod checksum;
pub mod cjk;
pub mod cmd;
pub mod compare;
pub mod confidence;
pub mod dat;
pub mod dd_cic;
pub mod dd_convert;
pub mod dd_disk;
pub mod dd_geometry;
pub mod dd_mfs;
pub mod export;
#[cfg(feature = "gui")]
pub mod fonts;
pub mod hashes;
pub mod header;
pub mod header_patch;
#[cfg(feature = "gui")]
pub mod i18n;
pub mod ique_content_id;
pub mod ique_crypto;
pub mod ique_ecc;
pub mod ique_nand;
pub mod jisx0201;
pub mod logging;
pub mod metadata;
pub mod rename;
pub mod rom;
pub mod rom_format;
pub mod settings;
#[cfg(feature = "gui")]
pub mod theme;
pub mod update;
