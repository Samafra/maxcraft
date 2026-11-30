//! Explicit dark widget-state colors, geometry and timing.
use crate::{metrics::*, palette::*};
use egui::{Color32, Context, CornerRadius, Visuals};

/// Disabled takes precedence over selection, hover, press and keyboard focus.
pub fn icon_state_color(enabled: bool, highlighted: bool) -> Color32 {
    if !enabled {
        MENU_DISABLED
    } else if highlighted {
        ICON_HIGHLIGHT
    } else {
        ICON_FOREGROUND
    }
}

pub(crate) fn apply_timing(ctx: &Context) {
    ctx.style_mut(|style| {
        style.animation_time = WIDGET_ANIMATION_SECONDS;
    });
}

pub(crate) fn dark_visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.window_stroke.color = WINDOW_BORDER;
    visuals.window_stroke.width = WINDOW_STROKE_WIDTH;
    visuals.window_corner_radius = CornerRadius::same(WINDOW_CORNER_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(MENU_CORNER_RADIUS);
    visuals.window_shadow.offset = WINDOW_SHADOW_OFFSET;
    visuals.window_shadow.blur = WINDOW_SHADOW_BLUR;
    visuals.window_shadow.spread = WINDOW_SHADOW_SPREAD;
    visuals.popup_shadow.offset = POPUP_SHADOW_OFFSET;
    visuals.popup_shadow.blur = POPUP_SHADOW_BLUR;
    visuals.popup_shadow.spread = WINDOW_SHADOW_SPREAD;
    visuals.resize_corner_size = WINDOW_RESIZE_CORNER_SIZE;
    visuals.clip_rect_margin = WINDOW_CLIP_MARGIN;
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
    visuals.selection.stroke.width = SELECTION_STROKE_WIDTH;
    visuals.text_cursor.stroke.width = TEXT_CURSOR_STROKE_WIDTH;
    visuals.text_cursor.on_duration = TEXT_CURSOR_ON_SECONDS;
    visuals.text_cursor.off_duration = TEXT_CURSOR_OFF_SECONDS;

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
    // Keep the existing widget geometry exactly, including active/focus expansion.
    widgets.noninteractive.bg_stroke.width = WIDGET_BASE_STROKE;
    widgets.noninteractive.fg_stroke.width = WIDGET_BASE_STROKE;
    widgets.noninteractive.corner_radius = CornerRadius::same(WIDGET_CORNER_RADIUS);
    widgets.noninteractive.expansion = WIDGET_REST_EXPANSION;
    // Inactive background stroke stays egui's transparent zero-width stroke.
    widgets.inactive.fg_stroke.width = WIDGET_BASE_STROKE;
    widgets.inactive.corner_radius = CornerRadius::same(WIDGET_CORNER_RADIUS);
    widgets.inactive.expansion = WIDGET_REST_EXPANSION;
    widgets.hovered.bg_stroke.width = WIDGET_BASE_STROKE;
    widgets.hovered.fg_stroke.width = WIDGET_HOVER_FOREGROUND_STROKE;
    widgets.hovered.corner_radius = CornerRadius::same(WIDGET_HOVER_CORNER_RADIUS);
    widgets.hovered.expansion = WIDGET_INTERACT_EXPANSION;
    widgets.active.bg_stroke.width = WIDGET_BASE_STROKE;
    widgets.active.fg_stroke.width = WIDGET_ACTIVE_FOREGROUND_STROKE;
    widgets.active.corner_radius = CornerRadius::same(WIDGET_CORNER_RADIUS);
    widgets.active.expansion = WIDGET_INTERACT_EXPANSION;
    widgets.open.bg_stroke.width = WIDGET_BASE_STROKE;
    widgets.open.fg_stroke.width = WIDGET_BASE_STROKE;
    widgets.open.corner_radius = CornerRadius::same(WIDGET_CORNER_RADIUS);
    widgets.open.expansion = WIDGET_REST_EXPANSION;
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_icon_state_overrides_highlight() {
        assert_eq!(icon_state_color(false, false), MENU_DISABLED);
        assert_eq!(icon_state_color(false, true), MENU_DISABLED);
        assert_eq!(icon_state_color(true, false), ICON_FOREGROUND);
        assert_eq!(icon_state_color(true, true), ICON_HIGHLIGHT);
    }

    #[test]
    fn explicit_timing_matches_previous_default() {
        let ctx = Context::default();
        let before = ctx.style();
        apply_timing(&ctx);
        let after = ctx.style();
        assert_eq!(after.animation_time, before.animation_time);
        assert_eq!(after.interaction, before.interaction);
        assert_eq!(after.spacing, before.spacing);
    }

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
