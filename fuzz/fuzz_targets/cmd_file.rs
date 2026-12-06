#![no_main]
use libfuzzer_sys::fuzz_target;
use std::path::Path;

fuzz_target!(|data: &[u8]| {
    let _ = turtle64::cmd::CmdFile::parse(Path::new("fuzz.cmd"), data);
});
