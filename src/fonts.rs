//! Runtime system-font fallbacks: a colour emoji font (rendered through
//! epaint's `color_fonts` support) and a CJK font for ja/ko/zh. Nothing is
//! bundled; missing fonts simply leave egui's built-in fonts in place.

use egui::{FontData, FontDefinitions, FontFamily};
use std::path::Path;
use std::sync::Arc;

const COLOR_EMOJI: &[&str] = &[
    "C:\\Windows\\Fonts\\seguiemj.ttf",
    "/System/Library/Fonts/Apple Color Emoji.ttc",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/google-noto-color-emoji-fonts/Noto-COLRv1.ttf",
    "/usr/share/fonts/google-noto-emoji/NotoColorEmoji.ttf",
    "/usr/share/fonts/NotoColorEmoji.ttf",
    "/usr/local/share/fonts/noto/NotoColorEmoji.ttf",
    "/usr/local/share/fonts/NotoColorEmoji.ttf",
];

/// (path, face index) candidates per language.
fn cjk_candidates(lang: &str) -> Vec<(&'static str, u32)> {
    let noto_idx = match lang {
        "ja" => 0,
        "ko" => 1,
        "zh-CN" => 2,
        _ => 3,
    };
    let mut v: Vec<(&'static str, u32)> = match lang {
        "ja" => vec![
            ("C:\\Windows\\Fonts\\YuGothM.ttc", 0),
            ("C:\\Windows\\Fonts\\meiryo.ttc", 0),
            ("/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc", 0),
        ],
        "ko" => vec![("C:\\Windows\\Fonts\\malgun.ttf", 0), ("/System/Library/Fonts/AppleSDGothicNeo.ttc", 0)],
        "zh-CN" => vec![("C:\\Windows\\Fonts\\msyh.ttc", 0), ("/System/Library/Fonts/PingFang.ttc", 0)],
        _ => vec![("C:\\Windows\\Fonts\\msjh.ttc", 0), ("/System/Library/Fonts/PingFang.ttc", 0)],
    };
    for p in [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/OTF/NotoSansCJK-Regular.ttc",
    ] {
        v.push((p, noto_idx));
    }
    v
}

fn read(path: &str) -> Option<Vec<u8>> {
    let p = Path::new(path);
    if p.is_file() {
        std::fs::read(p).ok()
    } else {
        None
    }
}

/// Installs the fallback fonts for `lang` ("en", "ja", …) into `ctx`.
pub fn install(ctx: &egui::Context, lang: &str) {
    let mut fonts = FontDefinitions::default();

    if let Some(bytes) = COLOR_EMOJI.iter().find_map(|p| read(p)) {
        fonts.font_data.insert("color-emoji".into(), Arc::new(FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            // Ahead of the bundled monochrome emoji font so colour glyphs win.
            fonts.families.entry(family).or_default().insert(1, "color-emoji".into());
        }
    }

    if crate::i18n::needs_cjk(lang).is_some() {
        if let Some((bytes, idx)) = cjk_candidates(lang).into_iter().find_map(|(p, i)| read(p).map(|b| (b, i))) {
            let mut data = FontData::from_owned(bytes);
            data.index = idx;
            fonts.font_data.insert("cjk".into(), Arc::new(data));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push("cjk".into());
            }
        }
    }

    ctx.set_fonts(fonts);
}
