# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html) once it reaches 1.0.

## [Unreleased]

### Added

- iQue decryption accepts one-file CDN ZIP archives directly and chooses the detected ROM byte-order extension or `.bin` for other plaintext. The iQue tab structurally decodes documented SKSA and game/manual content IDs while leaving undocumented app IDs opaque.
- Added offline, read-only inspection of 64 MiB iQue NAND data images: validates BBFS copies and file-chain structure, and reports files without extracting or modifying NAND. BBFL linked filesystems and ECC repair remain unsupported.
- Added CIC-5101 check-code calculation, sample-derived 5167/8303/8401/8501 IPL3 fingerprints, and tentative word-sum identification.
- Added a guarded PowerShell script for preparing and publishing stable release tags.
- Added a read-only firmware/unclassified image inspection mode with exact whole-file hashes, tentative header fields, safe handling of unknown or heuristic byte order, explicit ROM byte-order overrides, and clearly labeled batch/CLI output.
- Marked cheat-code patching and the iQue tab as experimental.
- **Cheat-code patching:** apply mapped GameShark, Action Replay and plain/encrypted Xplorer64 simple writes in the Patch tab. Requires an explicit game-specific RAM-to-ROM mapping; runtime-dependent codes are rejected. CRC1/CRC2 recalculation is available when supported.
- **Command-line interface** (`turtle64-cli`): `info`, `hash`, `convert`, `verify`, `rename`, `patch`, `compare`, `formats`, with repeatable `--dat`, txt/csv/json output, per-ROM reports, progress/ETA, `--dry-run` and script-friendly exit codes. The GUI is now behind a default `gui` cargo feature, so the CLI builds without egui/GTK (`--no-default-features`); CI covers this.
- **Windows installer** (Inno Setup, `packaging/windows/turtle64.iss`) with optional PATH entry for the CLI; built and attached to releases.
- **winget** stable and nightly manifest templates and CI (render, `winget validate`, submit via wingetcreate). Nightly and stable installers have separate identities.
- Scheduled nightly prereleases and validated tag-driven releases: versions before 1.0 are pre-alpha prereleases, and stable releases start at 1.0. macOS `.app`/`.dmg` builds remain available; Homebrew cask automation was removed.
- `.deb`/`.rpm` and release archives now include the CLI.
- **Settings tab** with theme customisation: System/Light/Dark mode, five preset colour schemes (Turtle, Ocean, Sunset, Grape, Mono) and a custom accent colour. Status colours (good/bad/warn) now adapt to light themes.
- **Localisation** for 24 languages besides English (es, fr, de, it, pt, nl, pl, sv, da, nb, fi, cs, hu, ro, tr, ru, uk, el, ja, ko, zh-CN, zh-TW, vi, id) with automatic system-language detection. Covers tab names, the Settings tab and key Batch/Log controls; untranslated text falls back to English. CJK languages load a system CJK font when available.
- **Colour emoji** rendered via epaint's `color_fonts` when a system colour emoji font is installed (Segoe UI Emoji, Apple Color Emoji, Noto Color Emoji).
- Batch results **filter box with autocomplete** (egui `CompletionPopup`) matching title, DAT name or path.
- DAT parsing now accepts files with a `<!DOCTYPE>` declaration or UTF-8 BOM (as shipped by No-Intro) and looks up the header without scanning every node.

- Drag and drop: ROMs, folders (to Batch), No-Intro DAT files, iQue `.cmd` files and 64DD disk images can be dropped onto the window.
- Settings persist between sessions (loaded DAT paths, re-validated at startup with missing files reported; recent folders and ROMs; hash/batch/format options; last tab) in the per-user app data folder.
- Batch **Verify only** action and a scan summary ("142 verified, 3 bad dumps, 11 unknown") with a flagged-only filter and click-through to each file.
- Export batch results as TXT, CSV or JSON, either as one combined file or one file per ROM (CSV is guarded against spreadsheet formula injection; existing per-ROM names receive a numeric suffix).
- **Log** tab showing the application log live, with refresh, copy, clear and an errors-only filter.
- CI: fuzz workflow (cargo-fuzz, every target), separate `.deb` and `.rpm` workflows, and a BSD workflow (FreeBSD required; OpenBSD and NetBSD best-effort).
- Rename verified ROMs to their No-Intro names, with a dry-run preview; never overwrites existing files.
- **Compare** tab: two ROMs side by side (header, check codes, hashes, byte-level difference) with differences highlighted.
- Opt-in update check against GitHub Releases (off by default; nothing is downloaded or installed).
- Crash/log file (`turtle64.log`) in the app data folder, including panic messages and backtraces.
- **Patch** tab: IPL3 patching (moved from the Single ROM tab) plus editing of region, PI bus timings (RLS/PGS/PWD/LAT with arrow buttons or typed entry) and game version, following the N64brew ROM Header rules (reserved byte preserved; version locked for Advanced Homebrew headers).
- `cargo-fuzz` targets (`fuzz/`) for the DAT, header, ROM Metadata ZIP, `.cmd`, iQue crypto and MFS parsers, plus a random-input robustness test in the normal test suite.
- iQue decryption selects individual tickets from `ticket.sys` by content ID, rejects truncated or ambiguous arrays, reports truncated SKSA sections, and clarifies that matching metadata hashes does not verify signatures.
- Decode iQue CMD title text with GBK preferred, following iQueTool's interpretation; glyph display depends on available fonts.
- Optionally decompress SHA-1-matching SKSA SA2 raw DEFLATE payloads into a separate file, subject to a 64 MiB limit.

### Changed

- Expanded getting-started, troubleshooting, contributor, and security-reporting guidance; clarified file handling and verification limits.
- ECDH now rejects private scalars outside the sect233r1 group order and public points outside its prime-order subgroup.
- Corrected 5101, 7102, and fingerprint-matched 8303 entry points, accounted for 5101's extended checksum region when patching, and labeled 64DD CIC inference and unsupported check codes accurately.
- Batch conversions and reports now refuse to overwrite existing files, including source ROMs. Byte-swapped DAT matching works independently of the native-hash display option and retains entries with colliding CRC32 values.
- Verified-ROM renaming now refuses destination races instead of potentially overwriting an existing file.
- Fixed batch completion reporting so results are received before a job is marked complete, and reduced unnecessary UI repaints while it runs.
- Batch scans now report inaccessible inputs instead of silently omitting them, and overlapping input paths are deduplicated.
- Batch output now requires a selected folder when “write next to source” is disabled.
- CLI comparison exit status now reflects differences in normalized ROM bytes rather than filenames.
- Updated egui and eframe to 0.38 and refreshed Cargo dependencies; removed unused direct dependencies.

- Advanced Homebrew controller bytes 0x01-0x03 are now decoded as the wiki's enumeration (Rumble / Controller / Transfer Pak) instead of a bitfield, which mislabelled Transfer Pak.

- The legacy CRC1/CRC2 values are now labelled **Check code** in the app, docs, and exported text, with a note that they are commonly called CRC1/CRC2 or CRC Hi/CRC Lo.

- The `'C'` region code is no longer labelled "China / iQue": it has never been used by any official N64 or iQue ROM, so it is noted as unreliable and flagged yellow in the confidence estimate.
- Text decoding is now strictly ASCII + JIS X 0201 (credit: Jhynjhiruu). Shift-JIS and GBK support and the `encoding_rs` dependency were removed.
- iQue now has its own tab; the iQue container-header row moved there from the Single ROM tab.

### Added

- iQue decryption (iQue tab): `.app` (user-supplied common key + `.cmd`), `.rec` (user-supplied Virage2 dump + `recrypt.sys`), non-SA apps (user-supplied ticket + Virage2 dump, via an independent sect233r1 ECDH implementation), SKSA images (SA1/SA2, optional SK) and direct key/IV modes, verified against the `.cmd` SHA-1. No keys are bundled; the user supplies everything and nothing is saved. Adds `aes` and `cbc` (RustCrypto).
- N64brew [ROM Metadata](https://n64brew.dev/wiki/ROM_Metadata) support (`zip` crate, `metadata.rs`): reads an external `<rom>.meta` ZIP (takes priority) or a ZIP embedded in the ROM when homebrew header byte 0x38 bit 0 is set; shows `metadata.ini` fields (with `[meta.<lang>]` localization), the long description, referenced images, ZIP contents and spec warnings; included in exported info text; "Extract metadata files…" button.

- Full N64brew ROM header coverage: reserved fields (0x00, 0x18-0x1F, 0x34-0x3A), effective libultra clock rate, effective entry point after IPL3's CIC-6103/6106 adjustment, and raw Advanced Homebrew flag/savetype bytes.

- Recognized ROM file extensions now include `.jap`, `.pal`, `.usa`, and `.u64` alongside `.z64`, `.v64`, `.n64`, `.rom`, and `.bin` (file pickers and batch folder scans). Byte order is still always detected from file contents, never the extension.

- FNV-1a (64-bit, `fnv64-rs`) and xxHash (XXH64, `xxhash-rust`) checksums, shown on the Single ROM tab (including the native byte-order set), the 64DD Disk tab, and in exported info text files.

- iQue `.cmd` content-metadata support: a same-named `.cmd` beside the loaded ROM is auto-detected (or open one in the iQue tab); header/contentDesc fields are shown and its app size / SHA-1 are compared against the ROM, assuming nothing about the ROM. Based on the iQueBrew CMD page and jbop1626/iquecrypt.

- Linux packaging: Turtle64 can now be built as a `.deb` (via `cargo-deb`), `.rpm` (via
  `cargo-generate-rpm`), a portable `.AppImage` (via `linuxdeploy`), and a `.flatpak` (via
  `flatpak-builder` against the `org.freedesktop.Platform` runtime, with Cargo dependencies
  vendored at build time so the sandboxed build needs no network access). A shared `.desktop`
  file and AppStream metainfo live under `packaging/linux/`, and a Flatpak manifest lives under
  `packaging/flatpak/`. A new `Linux Packaging` CI workflow builds and uploads all four package
  types as artifacts on every push/PR; `release.yml` attaches them to tagged GitHub Releases
  alongside the existing per-OS archives. An app icon (procedurally generated turtle-shell
  design) was also added and is now used for the window icon and all packaging formats.
- No-Intro DAT verification now supports loading up to **8 DAT files at once**, one per No-Intro
  N64 DAT kind (N64 BigEndian, N64 ByteSwapped, 64DD, Mario no Photopie SmartMedia, iQue CDN, iQue
  Decrypted, Aleck64 BigEndian, Aleck64 ByteSwapped), so a ROM/disk is checked against every
  relevant DAT simultaneously instead of only whichever single DAT was last loaded. "Load DAT…"
  loads one file; "Load all DATs…" multi-selects several (or all 8) at once — each file is
  auto-routed to the correct kind by matching its own `<header><name>` text. The top bar shows a
  collapsible table of every loaded DAT's name, version/date, and entry count. A "Check for DAT
  updates" button re-reads already-loaded DAT files from disk — it performs **no automatic or
  network-based update check on launch or otherwise**, since No-Intro's DAT-o-MATIC site
  explicitly prohibits automated/bot access (and bans offending IPs); users must download updated
  DATs themselves and this button (or a reload) simply picks up the change from disk.
- Full recognition of all 8 [libdragon open-source IPL3](https://github.com/DragonMinded/libdragon/tree/trunk/boot)
  revisions (r1-r8): CIC/bootcode identification now fingerprints each revision by its own
  SHA-1 (rather than reporting "Unknown"), labeling it e.g. "Libdragon open-source IPL3 (r8)",
  while still computing CRC1/CRC2 against CIC-6102's seed, since every libdragon production
  build is GPU-bruteforced specifically to match that checksum. All 8 revisions' raw 0xFC0-byte
  dumps (public domain/Unlicense) are bundled directly in the executable and auto-seeded into the
  `bootcodes` folder on startup, so they're immediately available to dump/patch with — no manual
  download needed. (r3 and r4 are bit-identical in this region, so both are included for
  completeness even though they're the same bytes.)
- GitHub Actions CI (fmt, clippy, build & test on Windows/macOS/Linux), a release workflow that
  builds and publishes binaries for all three platforms on tagged releases, and a Super Linter
  workflow for non-Rust files. I don't have a Mac, so that is just for testing and won't be supported. Linux is also pre-alpha at best. I'm working on it. :D
- Dependabot configuration, issue/PR templates, `CONTRIBUTING.md`, and a GPL-2.0-or-later `LICENSE.md`.
- Single-ROM and single-disk "Export Info to Text" buttons, plus a batch "Export info to text"
  action (the Batch tab was renamed from "Batch Convert" to just "Batch"). Exported report
  filenames include the source file's own extension (e.g. `game.z64_info.txt`) so same-named ROMs
  of different formats don't overwrite each other.
- "Convert & export info" option for both the single ROM/disk tabs (a checkbox next to the convert
  button) and the Batch tab (a third Action), writing a report for the converted output
  immediately after conversion, no second save dialog required.
- Header Game Title and 64DD MFS name decoding (now strict ASCII / JIS X 0201; see Changed).
- A "don't convert to big-endian when checking ROM info" option on the Single ROM tab: computes an
  additional CRC32/MD5/SHA-1 set against the ROM's original, native on-disk byte order, shown
  alongside (not replacing) the normalized hashes used for No-Intro/Redump verification. Header
  fields, CIC detection, and CRC1/CRC2 always use the normalized form, since they're only
  meaningful in the correct byte order.
- egui-based GUI for inspecting and converting N64 cartridge ROMs, with single-file and
  batch/folder processing modes and a live progress bar.
- ROM byte-order detection (big-endian `.z64`, byte-swapped `.v64`, little-endian `.n64`) based on
  file content, never file extension, plus lossless conversion between all three.
- Full N64 ROM header parsing, including the advanced homebrew header
  ([n64brew.dev ROM Header](https://n64brew.dev/wiki/ROM_Header)), and general ROM info (size,
  padding, etc.).
- CRC1/CRC2 boot checksum calculation (matching legacy emulator/ROM database expectations) plus
  CRC32, MD5, and SHA1 hashing.
- No-Intro `.dat` XML verification: match a ROM's hash against a loaded DAT to identify verified
  good dumps, unrecognized ROMs, or likely corrupt/modified dumps.
- CIC/boot-chip identification, including iQue (BBPlayer) and Aleck64 arcade variants.
- IPL3 boot code dumping (for inspection) and patching a ROM's IPL3 from dumps stored in a
  `bootcodes/` folder next to the application.
- PI (Peripheral Interface) timing extraction and grading, matching romjudge's PI-timing checks.
- Full N64DD (64DD) disk image support in its own tab: `.d64`, `.ndd` (raw), and MAME-format disk
  detection, hashing, info display, and conversion between formats (with explicit warnings that
  `.d64` is a lossy, trimmed format). Includes 64DD-specific CIC identification and MFS filesystem
  listing/extraction.
- About tab crediting ROM64, romjudge, and the N64DD tooling/documentation that informed this
  project's independent implementation.

[Unreleased]: https://github.com/derekturtleroe/Turtle64/commits/main
