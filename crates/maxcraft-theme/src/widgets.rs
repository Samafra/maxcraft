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

/// Pictograms use the active appearance instead of fixed dark-mode ink.
pub fn icon_state_color_for(dark: bool, enabled: bool, highlighted: bool) -> Color32 {
    if dark {
        icon_state_color(enabled, highlighted)
    } else if !enabled {
        DAY_DISABLED_ICON
    } else if highlighted {
        DAY_SELECTION_TEXT
    } else {
        DAY_ICON
    }
}

pub fn quad_header_fill(dark: bool) -> Color32 {
    if dark { QUAD_HEADER } else { DAY_QUAD_HEADER }
}

pub fn quad_row_fill(dark: bool, selected: bool) -> Color32 {
    match (dark, selected) {
        (true, true) => SELECTION,
        (true, false) => QUAD_BACKGROUND,
        (false, true) => DAY_SELECTION,
        (false, false) => DAY_QUAD_BACKGROUND,
    }
}

pub(crate) fn apply_timing(ctx: &Context) {
    ctx.all_styles_mut(|style| {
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

/// Preserve widget geometry while replacing the dark appearance colors.
pub(crate) fn light_visuals() -> Visuals {
    let mut visuals = dark_visuals();
    visuals.dark_mode = false;
    visuals.panel_fill = DAY_PANEL;
    visuals.window_fill = DAY_PANEL;
    visuals.window_stroke.color = DAY_BORDER;
    visuals.hyperlink_color = DAY_LINK;
    visuals.extreme_bg_color = DAY_INPUT;
    visuals.code_bg_color = DAY_CODE;
    visuals.warn_fg_color = DAY_WARNING;
    visuals.error_fg_color = DAY_ERROR;
    visuals.window_shadow.color = Color32::from_black_alpha(25);
    visuals.popup_shadow.color = Color32::from_black_alpha(25);
    visuals.text_cursor.stroke.color = DAY_SELECTION_TEXT;
    visuals.selection.bg_fill = DAY_SELECTION;
    visuals.selection.stroke.color = DAY_SELECTION_TEXT;

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = DAY_PANEL;
    widgets.noninteractive.weak_bg_fill = DAY_PANEL;
    widgets.noninteractive.bg_stroke.color = DAY_BORDER;
    widgets.noninteractive.fg_stroke.color = DAY_TEXT;
    widgets.inactive.bg_fill = DAY_BUTTON;
    widgets.inactive.weak_bg_fill = DAY_BUTTON;
    widgets.inactive.fg_stroke.color = DAY_BUTTON_TEXT;
    widgets.hovered.bg_fill = DAY_HOVER;
    widgets.hovered.weak_bg_fill = DAY_HOVER;
    widgets.hovered.bg_stroke.color = DAY_BORDER;
    widgets.hovered.fg_stroke.color = DAY_ACTIVE_TEXT;
    widgets.active.bg_fill = DAY_PRESSED;
    widgets.active.weak_bg_fill = DAY_PRESSED;
    widgets.active.bg_stroke.color = DAY_SELECTION_BORDER;
    widgets.active.fg_stroke.color = DAY_ACTIVE_TEXT;
    widgets.open.bg_fill = DAY_OPEN;
    widgets.open.weak_bg_fill = DAY_OPEN;
    widgets.open.bg_stroke.color = DAY_BORDER;
    widgets.open.fg_stroke.color = DAY_BUTTON_TEXT;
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

    fn luminance(color: Color32) -> f64 {
        let channel = |value: u8| {
            let v = f64::from(value) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }
    fn contrast(a: Color32, b: Color32) -> f64 {
        let a = luminance(a);
        let b = luminance(b);
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn day_controls_have_readable_foregrounds() {
        let visuals = light_visuals();
        let widgets = &visuals.widgets;
        for state in [&widgets.noninteractive, &widgets.inactive, &widgets.hovered, &widgets.active, &widgets.open] {
            for fill in [state.bg_fill, state.weak_bg_fill, visuals.panel_fill, DAY_SELECTION] {
                assert!(contrast(state.fg_stroke.color, fill) >= 4.5);
            }
        }
        assert!(contrast(visuals.selection.stroke.color, visuals.selection.bg_fill) >= 4.5);
        for fill in [DAY_BUTTON, DAY_HOVER, DAY_PRESSED, DAY_SELECTION, DAY_QUAD_HEADER, DAY_QUAD_BACKGROUND] {
            for ink in [DAY_BUTTON_TEXT, DAY_ACTIVE_TEXT, DAY_ICON, DAY_SELECTION_TEXT] {
                assert!(contrast(ink, fill) >= 4.5);
            }
        }
        assert_eq!(icon_state_color_for(false, false, true), DAY_DISABLED_ICON);
        assert_eq!(icon_state_color_for(true, true, true), ICON_HIGHLIGHT);
        assert_eq!(quad_row_fill(true, true), SELECTION);
    }

    #[test]
    fn appearance_switch_retains_both_palettes() {
        let ctx = Context::default();
        ctx.set_theme(egui::Theme::Light);
        crate::apply(&ctx);
        assert_eq!(ctx.style().visuals, light_visuals());
        ctx.set_theme(egui::Theme::Dark);
        assert_eq!(ctx.style().visuals, dark_visuals());
        ctx.set_theme(egui::Theme::Light);
        assert_eq!(ctx.style().visuals, light_visuals());
        assert_eq!(ctx.style_of(egui::Theme::Light).spacing, ctx.style_of(egui::Theme::Dark).spacing);
        assert_eq!(ctx.style_of(egui::Theme::Light).text_styles, ctx.style_of(egui::Theme::Dark).text_styles);
    }

    #[test]
    fn applying_palette_does_not_change_typography_or_spacing() {
        let ctx = egui::Context::default();
        ctx.set_theme(egui::Theme::Dark);
        let before = ctx.style();
        crate::apply(&ctx);
        let after = ctx.style();

        assert_eq!(after.text_styles, before.text_styles);
        assert_eq!(after.spacing, before.spacing);
        assert_eq!(after.visuals, dark_visuals());
    }
}
