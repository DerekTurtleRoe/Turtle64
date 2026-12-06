#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    for disk_type in 0..8u32 {
        let _ = turtle64::dd_mfs::MfsVolume::parse(data, disk_type, 0);
    }
});
