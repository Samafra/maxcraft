//! Explicit typography compatibility baseline for egui 0.31.1.
//! These are MaxCraft's existing values, not measured Autodesk factory metrics.
use egui::{Context, FontDefinitions, FontFamily, FontId, TextStyle};
use std::collections::BTreeMap;

// Logical UI points, independent of display pixel density.
pub const SMALL_TEXT_SIZE: f32 = 9.0;
pub const BODY_TEXT_SIZE: f32 = 12.5;
pub const BUTTON_TEXT_SIZE: f32 = 12.5;
pub const HEADING_TEXT_SIZE: f32 = 18.0;
pub const MONOSPACE_TEXT_SIZE: f32 = 12.0;

pub const VIEW_LABEL_SIZE: f32 = 12.0;
pub const AXIS_LABEL_SIZE: f32 = 9.0;
pub const TRACK_LABEL_SIZE: f32 = 10.0;
pub const CUBE_LABEL_SIZE: f32 = 9.0;

const PROPORTIONAL_FONTS: &[&str] = &["Ubuntu-Light", "NotoEmoji-Regular", "emoji-icon-font"];
const MONOSPACE_FONTS: &[&str] = &["Hack", "Ubuntu-Light", "NotoEmoji-Regular", "emoji-icon-font"];

fn text_styles() -> BTreeMap<TextStyle, FontId> {
    [
        (TextStyle::Small, FontId::proportional(SMALL_TEXT_SIZE)),
        (TextStyle::Body, FontId::proportional(BODY_TEXT_SIZE)),
        (TextStyle::Button, FontId::proportional(BUTTON_TEXT_SIZE)),
        (TextStyle::Heading, FontId::proportional(HEADING_TEXT_SIZE)),
        (TextStyle::Monospace, FontId::monospace(MONOSPACE_TEXT_SIZE)),
    ]
    .into()
}

fn font_definitions() -> FontDefinitions {
    // Use the existing licensed dependency assets, preserving their tweaks and fallback order.
    let mut fonts = FontDefinitions::default();
    for (family, names) in [
        (FontFamily::Proportional, PROPORTIONAL_FONTS),
        (FontFamily::Monospace, MONOSPACE_FONTS),
    ] {
        fonts.families.insert(family, names.iter().map(|name| (*name).to_owned()).collect());
    }
    fonts
}

pub(crate) fn apply(ctx: &Context) {
    ctx.set_fonts(font_definitions());
    ctx.all_styles_mut(|style| {
        style.text_styles = text_styles();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typography_preserves_pinned_egui_baseline() {
        assert_eq!(text_styles(), egui::Style::default().text_styles);
        assert_eq!(font_definitions(), FontDefinitions::default());
    }

    #[test]
    fn applying_typography_preserves_visuals_and_spacing() {
        let ctx = Context::default();
        let before = ctx.style();
        apply(&ctx);
        let after = ctx.style();
        assert_eq!(after.text_styles, before.text_styles);
        assert_eq!(after.spacing, before.spacing);
        assert_eq!(after.visuals, before.visuals);
    }

    #[test]
    fn english_and_spanish_glyphs_are_available_in_both_families() {
        let ctx = Context::default();
        apply(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            ctx.fonts(|fonts| {
                for font in [FontId::proportional(BODY_TEXT_SIZE), FontId::monospace(MONOSPACE_TEXT_SIZE)] {
                    assert!(fonts.has_glyphs(&font, "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789"));
                    assert!(fonts.has_glyphs(&font, "ÁÉÍÓÚÜÑáéíóúüñ¿¡"));
                    assert!(fonts.row_height(&font) > 0.0);
                }
            });
        });
    }
}
