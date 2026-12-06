//! Original MaxCraft palette. Factory Autodesk RGB values have not been verified.
use egui::Color32;

// Existing MaxCraft colors, preserved without changes.
pub const PANEL: Color32 = Color32::from_gray(55);
pub const INACTIVE_WIDGET: Color32 = Color32::from_gray(72);
pub const SELECTION: Color32 = Color32::from_rgb(65, 105, 140);
pub const VIEW_PERSPECTIVE: Color32 = Color32::from_gray(42);
pub const VIEW_ORTHOGRAPHIC: Color32 = Color32::from_gray(49);
pub const REAL_FROZEN_WIRE: Color32 = Color32::from_gray(128);
pub const REAL_FROZEN_SURFACE: [u8; 3] = [128, 128, 128];
/// Original provisional editor ink/selection colors for depth-aware modes.
pub const REAL_EDGED_INK: [u8; 3] = [28, 28, 28];
pub const REAL_SURFACE_OUTLINE: [u8; 3] = [255, 255, 255];
pub const REAL_HIDDEN_SELECTED_DARK_BG: [u8; 3] = [243, 217, 115];
pub const REAL_HIDDEN_SELECTED_LIGHT_BG: [u8; 3] = [20, 45, 67];
pub const GRID: Color32 = Color32::from_gray(69);
pub const ACTIVE_BORDER: Color32 = Color32::from_rgb(220, 184, 70);
pub const INACTIVE_BORDER: Color32 = Color32::from_gray(22);
pub const TRACK_BACKGROUND: Color32 = Color32::from_gray(36);
pub const TEXT: Color32 = Color32::LIGHT_GRAY;
pub const TRACK_TICK: Color32 = Color32::GRAY;
pub const AXIS_X: Color32 = Color32::LIGHT_RED;
pub const AXIS_YZ: Color32 = Color32::LIGHT_GREEN;
pub const AXIS_Z: Color32 = Color32::from_rgb(85, 135, 220);
pub const KEY_ACTIVE_BORDER: Color32 = Color32::from_rgb(220, 65, 65);
pub const GRID_MAJOR: Color32 = Color32::from_gray(85);
pub const ICON_FOREGROUND: Color32 = Color32::from_gray(192);
pub const ICON_HIGHLIGHT: Color32 = Color32::from_gray(240);
pub const OBJECT_COLOR: [u8; 3] = [128, 170, 200];
pub const CUBE_TOP: Color32 = Color32::from_gray(165);
pub const CUBE_FRONT: Color32 = Color32::from_gray(125);
pub const CUBE_SIDE: Color32 = Color32::from_gray(145);
pub const CUBE_HOVER: Color32 = Color32::from_rgb(110, 170, 210);
pub const CUBE_OUTLINE: Color32 = Color32::from_gray(72);
pub const CUBE_TEXT: Color32 = Color32::from_gray(30);
pub const TIME_SLIDER_BACKGROUND: Color32 = Color32::from_gray(47);
pub const TIME_THUMB: Color32 = Color32::from_gray(95);
pub const TRACK_CURSOR: Color32 = Color32::from_rgb(220, 184, 70);
pub const MENU_DISABLED: Color32 = Color32::from_gray(100);
pub const QUAD_HEADER: Color32 = Color32::from_gray(72);
pub const QUAD_BACKGROUND: Color32 = Color32::from_gray(47);
pub const MATERIAL_SAMPLE: Color32 = Color32::from_gray(180);
pub const MATERIAL_WIRE: Color32 = Color32::from_rgb(170, 170, 110);

// Colors previously inherited from egui 0.31.1's dark visuals.
// These are a compatibility baseline, not measured 3ds Max colors.
pub const LABEL_TEXT: Color32 = Color32::from_gray(140);
pub const BUTTON_TEXT: Color32 = Color32::from_gray(180);
pub const HOVER_TEXT: Color32 = Color32::from_gray(240);
pub const PRESSED_TEXT: Color32 = Color32::WHITE;
pub const OPEN_TEXT: Color32 = Color32::from_gray(210);
pub const NONINTERACTIVE_BACKGROUND: Color32 = Color32::from_gray(27);
pub const SEPARATOR: Color32 = Color32::from_gray(60);
pub const BUTTON_BACKGROUND: Color32 = Color32::from_gray(60);
pub const HOVER_BACKGROUND: Color32 = Color32::from_gray(70);
pub const HOVER_BORDER: Color32 = Color32::from_gray(150);
pub const PRESSED_BACKGROUND: Color32 = Color32::from_gray(55);
pub const PRESSED_BORDER: Color32 = Color32::WHITE;
pub const OPEN_BACKGROUND: Color32 = Color32::from_gray(27);
pub const OPEN_BUTTON_BACKGROUND: Color32 = Color32::from_gray(45);
pub const OPEN_BORDER: Color32 = Color32::from_gray(60);
pub const SELECTION_TEXT: Color32 = Color32::from_rgb(192, 222, 255);
pub const INPUT_BACKGROUND: Color32 = Color32::from_gray(10);
pub const CODE_BACKGROUND: Color32 = Color32::from_gray(64);
pub const WINDOW_BORDER: Color32 = Color32::from_gray(60);
pub const LINK_TEXT: Color32 = Color32::from_rgb(90, 170, 255);
pub const WARNING_TEXT: Color32 = Color32::from_rgb(255, 143, 0);
pub const ERROR_TEXT: Color32 = Color32::from_rgb(255, 0, 0);
pub const TEXT_CURSOR: Color32 = Color32::from_rgb(192, 222, 255);
pub const SHADOW_ALPHA: u8 = 96;
pub const FAINT_LUMINANCE: u8 = 5;

// Original provisional display colors.
pub const SAFE_FRAME_COLOR: Color32 = Color32::from_rgb(204, 184, 112);
pub const VIEW_GRADIENT_TOP: Color32 = Color32::from_rgb(65, 72, 81);
pub const VIEW_GRADIENT_BOTTOM: Color32 = Color32::from_rgb(28, 31, 35);

// Original illustrative sample tokens, not renderer material parameters.
pub const STYLE_BLUE: Color32 = Color32::from_rgb(113, 161, 197);
pub const STYLE_WARM: Color32 = Color32::from_rgb(186, 143, 101);
pub const STYLE_CLAY: Color32 = Color32::from_rgb(178, 165, 153);
pub const STYLE_PAPER: Color32 = Color32::from_rgb(222, 219, 211);
pub const STYLE_INK: Color32 = Color32::from_rgb(42, 43, 46);
pub const STYLE_TECH: Color32 = Color32::from_rgb(72, 143, 165);
pub const STYLE_PASTEL: Color32 = Color32::from_rgb(191, 176, 202);
pub const STYLE_WIRE: Color32 = Color32::from_rgb(210, 222, 230);
pub const STYLE_SHADOW: Color32 = Color32::from_black_alpha(110);
pub const STYLE_AO: Color32 = Color32::from_black_alpha(75);

// Original selection preview palette.
pub const SELECTION_PREVIEW_FILL: Color32 = Color32::from_rgba_premultiplied(25, 45, 59, 90);
pub const SELECTION_PREVIEW_HIGHLIGHT: Color32 = Color32::from_rgb(243, 217, 115);

// Original topology sample and soft-selection ramp.
pub const TOPOLOGY_SOFT_NEAR: Color32 = Color32::from_rgb(240, 76, 43);
pub const TOPOLOGY_SOFT_FAR: Color32 = Color32::from_rgb(65, 124, 230);

// Original daytime widget palette; viewport illustrations use separate tokens.
pub const DAY_PANEL: Color32 = Color32::from_gray(246);
pub const DAY_TEXT: Color32 = Color32::from_gray(48);
pub const DAY_BUTTON_TEXT: Color32 = Color32::from_gray(38);
pub const DAY_ACTIVE_TEXT: Color32 = Color32::from_gray(18);
pub const DAY_BUTTON: Color32 = Color32::from_gray(224);
pub const DAY_HOVER: Color32 = Color32::from_gray(211);
pub const DAY_PRESSED: Color32 = Color32::from_gray(198);
pub const DAY_OPEN: Color32 = Color32::from_gray(218);
pub const DAY_BORDER: Color32 = Color32::from_gray(142);
pub const DAY_SELECTION: Color32 = Color32::from_rgb(185, 213, 235);
pub const DAY_SELECTION_TEXT: Color32 = Color32::from_rgb(20, 45, 67);
pub const DAY_SELECTION_BORDER: Color32 = Color32::from_rgb(76, 115, 145);
pub const DAY_ICON: Color32 = Color32::from_gray(52);
pub const DAY_DISABLED_ICON: Color32 = Color32::from_gray(128);
pub const DAY_QUAD_HEADER: Color32 = Color32::from_gray(211);
pub const DAY_QUAD_BACKGROUND: Color32 = Color32::from_gray(232);
pub const DAY_INPUT: Color32 = Color32::WHITE;
pub const DAY_CODE: Color32 = Color32::from_gray(233);
pub const DAY_LINK: Color32 = Color32::from_rgb(0, 77, 132);
pub const DAY_WARNING: Color32 = Color32::from_rgb(133, 67, 0);
pub const DAY_ERROR: Color32 = Color32::from_rgb(165, 25, 25);

// Viewport overlays use the actual backdrop, not the application theme.
pub fn viewport_contrast_ink(background: Color32) -> Color32 {
    // Convert sRGB channels to linear light before comparing luminance.
    let linear = |channel: u8| {
        let v = f64::from(channel) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(background.r())
        + 0.7152 * linear(background.g())
        + 0.0722 * linear(background.b());
    // Pick the larger WCAG contrast ratio; black or white always reaches 4.5:1.
    if (luminance + 0.05) / 0.05 >= 1.05 / (luminance + 0.05) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

// An opaque local backing protects labels over images and steep gradients.
pub const VIEW_OVERLAY_BACKING: Color32 = VIEW_PERSPECTIVE;

#[cfg(test)]
mod viewport_contrast_tests {
    use super::*;

    #[test]
    fn viewport_ink_uses_background_not_theme() {
        for background in [VIEW_PERSPECTIVE, VIEW_ORTHOGRAPHIC, Color32::BLACK] {
            assert_eq!(viewport_contrast_ink(background), Color32::WHITE);
        }
        for background in [Color32::WHITE, Color32::from_gray(128), Color32::YELLOW] {
            assert_eq!(viewport_contrast_ink(background), Color32::BLACK);
        }
    }
}
