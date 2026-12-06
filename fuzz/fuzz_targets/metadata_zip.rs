#![no_main]
use libfuzzer_sys::fuzz_target;
use std::path::Path;

// Exercises the ZIP-embedded-in-ROM metadata path.
fuzz_target!(|data: &[u8]| {
    let _ = turtle64::metadata::load_for_rom(Path::new("fuzz.z64"), data, true);
});
