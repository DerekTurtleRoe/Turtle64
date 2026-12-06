//! Theme customisation: light/dark/system mode, preset colour schemes and a
//! custom accent colour. Applied through egui's stable per-theme
//! `Visuals`/`Style` API (`Context::set_visuals_of`).
//!
//! Status colours (`good`/`bad`/`warn`) adapt to the active theme so text stays
//! readable on both light and dark backgrounds.

use egui::{Color32, Context, CornerRadius, Theme, ThemePreference};
use std::sync::atomic::{AtomicBool, Ordering};

pub use crate::settings::{Scheme, ThemeMode};

/// Accent colour for a scheme.
pub fn accent(scheme: Scheme, custom: [u8; 3]) -> Color32 {
    let [r, g, b] = scheme.rgb(custom);
    Color32::from_rgb(r, g, b)
}

static DARK: AtomicBool = AtomicBool::new(true);

/// Records whether the active theme is dark; called once per frame.
pub fn sync_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

fn pick(dark: Color32, light: Color32) -> Color32 {
    if DARK.load(Ordering::Relaxed) {
        dark
    } else {
        light
    }
}

pub fn good() -> Color32 {
    pick(Color32::LIGHT_GREEN, Color32::from_rgb(0x1B, 0x7A, 0x3A))
}
pub fn bad() -> Color32 {
    pick(Color32::LIGHT_RED, Color32::from_rgb(0xB0, 0x1E, 0x1E))
}
pub fn warn() -> Color32 {
    pick(Color32::YELLOW, Color32::from_rgb(0x9A, 0x6A, 0x00))
}

/// Builds the visuals for one theme variant around `accent`.
fn visuals_for(dark: bool, accent: Color32) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.selection.bg_fill = accent;
    v.selection.stroke.color = if dark { Color32::WHITE } else { Color32::BLACK };
    v.hyperlink_color = if dark { accent.gamma_multiply(1.3) } else { accent.gamma_multiply(0.75) };
    v.widgets.hovered.bg_fill = accent.linear_multiply(if dark { 0.35 } else { 0.25 });
    v.widgets.active.bg_fill = accent.linear_multiply(0.7);
    v.window_corner_radius = CornerRadius::same(8);
    v
}

/// Applies mode, scheme and spacing to the egui context.
pub fn apply(ctx: &Context, mode: ThemeMode, scheme: Scheme, custom: [u8; 3]) {
    let accent = accent(scheme, custom);
    ctx.set_visuals_of(Theme::Dark, visuals_for(true, accent));
    ctx.set_visuals_of(Theme::Light, visuals_for(false, accent));
    ctx.set_theme(match mode {
        ThemeMode::System => ThemePreference::System,
        ThemeMode::Light => ThemePreference::Light,
        ThemeMode::Dark => ThemePreference::Dark,
    });
    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |style| {
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
        });
    }
}
