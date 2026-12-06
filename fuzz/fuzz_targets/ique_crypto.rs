#![no_main]
use libfuzzer_sys::fuzz_target;
use turtle64::ique_crypto;

fuzz_target!(|data: &[u8]| {
    let _ = ique_crypto::select_ticket(data, 0x0123_4567);
    let _ = ique_crypto::decompress_sa2(data);
    let _ = ique_crypto::sksa_decrypt_sk(data, &[0u8; 16], &[0u8; 16]);
});
