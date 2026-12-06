# Contributing to Turtle64

Thank you for helping with Turtle64! Bug reports, documentation, translations,
tests, accessibility, and code improvements are welcome. Turtle64 is pre-alpha
until 1.0; interfaces and formats can still change.

## Set up a development checkout

Install a recent stable [Rust toolchain](https://rustup.rs/) with `rustfmt` and
`clippy`, then clone your fork and run from the repository root:

```sh
cargo build --locked
cargo run --bin turtle64
cargo run --bin turtle64-cli -- --help
```

On Debian/Ubuntu, GUI builds also need:

```sh
sudo apt-get install libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
```

For a CLI-only build without GUI dependencies, use
`cargo build --locked --no-default-features --bin turtle64-cli`. The GUI
feature is enabled by default. See the [README](README.md#building) for
packaging and platform notes.

## Architecture and invariants

- `src/lib.rs` exposes the processing modules; `src/main.rs` launches the GUI
  and `src/bin/turtle64-cli.rs` is the CLI. `src/app.rs` owns shared GUI state
  and `src/app/` contains the tab views.
- `rom_format` detects order from bytes; `rom::RomInfo` normalizes supported
  ROM payloads to big-endian before parsing, hashing, verification, or
  conversion. Unknown or heuristic-only images are read-only unless the user
  explicitly assumes an order. Whole-file hashes include any container header.
- `dat` stores at most one database per kind and tests byte-swapped DATs
  against a byte-swapped representation. A DAT or CMD hash match is not a
  signature check. Do not automate access to No-Intro's DAT-o-MATIC site.
- `batch` collects paths, dispatches workers, and sends per-file results over
  a channel. File results can arrive out of order; consume all results rather
  than assuming a progress counter means all messages have arrived.
- `dd_disk`, `dd_geometry`, `dd_convert`, and `dd_mfs` cover 64DD images.
  D64 conversion loses disk-formatting information; defect-track handling
  is limited. Do not describe a reconstructed disk as a byte-exact original.
- `cmd`, `ique_content_id`, `ique_crypto`, `ique_ecc`, and `ique_nand` cover
  experimental offline iQue support. Do not add keys, device identifiers, or
  copyrighted dumps to fixtures or logs. NAND inspection is read-only and
  structural; no real NAND/spare image was available for its validation.
- `locales/*.txt` use `English|||Translation`, with English source text as
  the key. Untranslated keys fall back to English. Add translations without
  changing the source key or separator; the catalog tests check consistency.

Keep parsing bounds and failure paths explicit. Prefer small documented public
contracts and explanations of non-obvious invariants over comments that merely
repeat the code. Cite specifications or independent evidence when adding
format support, and distinguish verified behavior from assumptions.

## Checks

Before a pull request, run the relevant focused tests, then:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build --no-default-features --bin turtle64-cli
cargo test --no-default-features --test cli
```

These are the core checks in `.github/workflows/ci.yml`; other workflows also
exercise packaging, fuzzing, and BSD builds. To run one test, use e.g.
`cargo test ique_nand::tests`; to inspect public API docs, use
`cargo doc --no-deps --open`. See the README's [fuzzing](README.md#fuzzing)
section for nightly fuzz targets. On Windows, `.\scripts\test-release-stable.ps1`
exercises the stable-release script using temporary Git repositories.

Use synthetic or explicitly redistributable fixtures. Never submit ROMs, disk
images, private keys, console-specific files, or other sensitive material in
issues, pull requests, fixtures, logs, or screenshots. `dumps/` is ignored for
local samples, and the locally supplied private iQuePlayerJailbreak reference
checkout is ignored. Git ignore rules do not protect files already tracked;
review the provenance and redistribution rights of other reference documents
before adding them.

## Pull requests and issues

- Keep changes focused and add regression tests for new or corrected behavior.
- Update the README and Unreleased changelog when user-facing behavior changes.
- Reimplement from specifications or public descriptions; do not copy code from
  ROM64 or romjudge. Preserve required license and attribution information.
- Use the issue forms, provide reproduction steps and your version/platform,
  and redact personal paths and sensitive information from logs.
- Use [SECURITY.md](SECURITY.md) for reporting security issues; don't disclose
  sensitive details in a public issue.

## Creating a stable release

Maintainers can run `.\scripts\release-stable.ps1 -Version 1.0.0` from a clean,
synchronized default-branch checkout. The script asks for confirmation before
committing and pushing the version and release tag. See [Release automation](README.md#installing)
for prerequisites, pre-1.0 restrictions, and fork-specific GitHub Actions and
winget configuration.
