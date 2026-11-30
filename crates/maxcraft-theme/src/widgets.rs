//! Explicit dark color bindings; geometry and interaction remain egui defaults.
use crate::palette::*;
use egui::{Color32, Visuals};

pub(crate) fn dark_visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.window_stroke.color = WINDOW_BORDER;
    visuals.hyperlink_color = LINK_TEXT;
    visuals.faint_bg_color = Color32::from_additive_luminance(FAINT_LUMINANCE);
    visuals.extreme_bg_color = INPUT_BACKGROUND;
    visuals.code_bg_color = CODE_BACKGROUND;
    visuals.warn_fg_color = WARNING_TEXT;
    visuals.error_fg_color = ERROR_TEXT;
    visuals.window_shadow.color = Color32::from_black_alpha(SHADOW_ALPHA);
    visuals.popup_shadow.color = Color32::from_black_alpha(SHADOW_ALPHA);
    visuals.text_cursor.stroke.color = TEXT_CURSOR;
    visuals.selection.bg_fill = SELECTION;
    visuals.selection.stroke.color = SELECTION_TEXT;

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = NONINTERACTIVE_BACKGROUND;
    widgets.noninteractive.weak_bg_fill = NONINTERACTIVE_BACKGROUND;
    widgets.noninteractive.bg_stroke.color = SEPARATOR;
    widgets.noninteractive.fg_stroke.color = LABEL_TEXT;
    // Preserve the deliberate distinction: optional button fill vs mandatory widget fill.
    widgets.inactive.weak_bg_fill = BUTTON_BACKGROUND;
    widgets.inactive.bg_fill = INACTIVE_WIDGET;
    widgets.inactive.fg_stroke.color = BUTTON_TEXT;
    widgets.hovered.bg_fill = HOVER_BACKGROUND;
    widgets.hovered.weak_bg_fill = HOVER_BACKGROUND;
    widgets.hovered.bg_stroke.color = HOVER_BORDER;
    widgets.hovered.fg_stroke.color = HOVER_TEXT;
    widgets.active.bg_fill = PRESSED_BACKGROUND;
    widgets.active.weak_bg_fill = PRESSED_BACKGROUND;
    widgets.active.bg_stroke.color = PRESSED_BORDER;
    widgets.active.fg_stroke.color = PRESSED_TEXT;
    widgets.open.bg_fill = OPEN_BACKGROUND;
    widgets.open.weak_bg_fill = OPEN_BUTTON_BACKGROUND;
    widgets.open.bg_stroke.color = OPEN_BORDER;
    widgets.open.fg_stroke.color = OPEN_TEXT;
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_palette_preserves_previous_visuals() {
        let mut expected = Visuals::dark();
        expected.panel_fill = Color32::from_gray(55);
        expected.window_fill = Color32::from_gray(55);
        expected.widgets.inactive.bg_fill = Color32::from_gray(72);
        expected.selection.bg_fill = Color32::from_rgb(65, 105, 140);

        assert_eq!(dark_visuals(), expected);
    }

    #[test]
    fn applying_palette_does_not_change_typography_or_spacing() {
        let ctx = egui::Context::default();
        let before = ctx.style();
        crate::apply(&ctx);
        let after = ctx.style();

        assert_eq!(after.text_styles, before.text_styles);
        assert_eq!(after.spacing, before.spacing);
        assert_eq!(after.visuals, dark_visuals());
    }
}
