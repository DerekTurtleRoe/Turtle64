#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = turtle64::rom_format::detect_format_and_offset(data);
    let _ = turtle64::header::parse_header(data);
});
