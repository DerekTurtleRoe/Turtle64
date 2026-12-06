use std::path::PathBuf;
use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_turtle64-cli"))
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("turtle64-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fake_rom() -> Vec<u8> {
    let mut r = vec![0u8; 0x101000];
    r[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
    r[0x20..0x20 + 4].copy_from_slice(b"TEST");
    r[0x3B..0x3F].copy_from_slice(b"NTSE");
    r
}

#[test]
fn convert_roundtrip_and_hash_agree() {
    let d = temp_dir("convert");
    let z64 = d.join("game.z64");
    std::fs::write(&z64, fake_rom()).unwrap();
    let out = cli().args(["convert", "-q", "--to", "v64", "-o"]).arg(&d).arg(&z64).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v64 = d.join("game.v64");
    assert!(v64.exists());

    let h = |p: &PathBuf| String::from_utf8(cli().arg("hash").arg(p).output().unwrap().stdout).unwrap();
    let hash = |s: String| s.split_whitespace().take(3).collect::<Vec<_>>().join(" ");
    assert_eq!(hash(h(&z64)), hash(h(&v64)));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn verify_without_dat_exports_json() {
    let d = temp_dir("verify");
    std::fs::write(d.join("a.z64"), fake_rom()).unwrap();
    let out = cli().args(["verify", "-q", "--format", "json"]).arg(&d).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok(), "{text}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn patch_region_updates_header() {
    let d = temp_dir("patch");
    let src = d.join("a.z64");
    std::fs::write(&src, fake_rom()).unwrap();
    let dst = d.join("b.z64");
    let out = cli().args(["patch", "-q", "--region", "P", "-o"]).arg(&dst).arg(&src).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read(&dst).unwrap()[0x3E], b'P');
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn missing_input_is_error_code_2() {
    let out = cli().args(["hash", "definitely-missing.z64"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn mixed_missing_inputs_are_errors_and_overlapping_inputs_are_scanned_once() {
    let d = temp_dir("scan-inputs");
    let file = d.join("game.z64");
    std::fs::write(&file, fake_rom()).unwrap();
    let missing = d.join("missing.z64");
    let out = cli().args(["verify", "-q", "--format", "json"]).arg(&file).arg(&missing).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing.z64"));
    let out = cli().args(["verify", "-q", "--format", "json"]).arg(&file).arg(&d).output().unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["files"].as_array().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn unknown_image_requires_explicit_format_for_conversion() {
    let d = temp_dir("unclassified");
    let src = d.join("unknown.bin");
    let mut raw = vec![0u8; 0x2000];
    raw[8..12].copy_from_slice(&0x8000_0400u32.to_be_bytes());
    std::fs::write(&src, &raw).unwrap();
    let info = cli().args(["info", "--format", "json"]).arg(&src).output().unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
    assert_eq!(doc["unclassified"], 1);
    assert_eq!(doc["files"][0]["hash_basis"], "raw whole file");
    let convert = || {
        let mut c = cli();
        c.args(["convert", "--to", "v64", "-o"]).arg(&d).arg(&src);
        c
    };
    assert_eq!(convert().output().unwrap().status.code(), Some(1));
    assert!(!d.join("unknown.v64").exists());
    assert!(convert().args(["--source-format", "z64"]).output().unwrap().status.success());
    assert!(d.join("unknown.v64").exists());
    assert_eq!(std::fs::read(&src).unwrap(), raw);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn batch_conversion_never_overwrites_sources_or_existing_outputs() {
    let d = temp_dir("collision");
    let src = d.join("game.z64");
    let original = fake_rom();
    std::fs::write(&src, &original).unwrap();
    let same = cli().args(["convert", "-q", "--to", "z64"]).arg(&src).output().unwrap();
    assert_eq!(same.status.code(), Some(1));
    assert_eq!(std::fs::read(&src).unwrap(), original);

    let out = d.join("game.v64");
    std::fs::write(&out, b"existing output").unwrap();
    let result = cli().args(["convert", "-q", "--to", "v64"]).arg(&src).output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert_eq!(std::fs::read(&out).unwrap(), b"existing output");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn byteswapped_dat_matches_all_input_orders_without_native_display() {
    use turtle64::hashes::compute_hashes;
    use turtle64::rom_format::{from_big_endian, RomFormat};
    let d = temp_dir("swapped-dat");
    let be = fake_rom();
    let swapped = from_big_endian(&be, RomFormat::ByteSwapped);
    let h = compute_hashes(&swapped);
    let dat = d.join("n64.dat");
    std::fs::write(
        &dat,
        format!(
            r#"<datafile><header><name>Nintendo - Nintendo 64 (ByteSwapped)</name></header><game name="Test"><rom crc="{:08x}" md5="{}" sha1="{}"/></game></datafile>"#,
            h.crc32, h.md5, h.sha1
        ),
    )
    .unwrap();
    for (name, data) in [("test.z64", be.clone()), ("test.v64", swapped), ("test.n64", from_big_endian(&be, RomFormat::LittleEndian))] {
        let path = d.join(name);
        std::fs::write(&path, data).unwrap();
        let out = cli().arg("--dat").arg(&dat).args(["info", "--format", "json"]).arg(path).output().unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(doc["files"][0]["status"], "verified");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn compare_exit_status_reflects_rom_content_not_file_names() {
    let d = temp_dir("compare");
    let a = d.join("a.z64");
    let b = d.join("b.z64");
    let data = fake_rom();
    std::fs::write(&a, &data).unwrap();
    std::fs::write(&b, &data).unwrap();
    assert!(cli().arg("compare").arg(&a).arg(&b).output().unwrap().status.success());
    let mut changed = data;
    changed[0x100] ^= 1;
    std::fs::write(&b, changed).unwrap();
    assert_eq!(cli().arg("compare").arg(&a).arg(&b).output().unwrap().status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn patch_refuses_existing_destination() {
    let d = temp_dir("patch-existing");
    let src = d.join("game.z64");
    let dst = d.join("result.z64");
    std::fs::write(&src, fake_rom()).unwrap();
    std::fs::write(&dst, b"keep").unwrap();
    let out = cli().args(["patch", "--region", "P", "-o"]).arg(&dst).arg(&src).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(std::fs::read(&dst).unwrap(), b"keep");
    let _ = std::fs::remove_dir_all(&d);
}
