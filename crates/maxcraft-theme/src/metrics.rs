//! Provisional logical UI metrics; not measured Autodesk factory values.
use egui::{style::{ScrollStyle, Spacing}, Context, Margin, Vec2};

pub const EXPLORER_WIDTH: f32 = 180.0;
pub const COMMAND_WIDTH: f32 = 285.0;
pub const TRACK_HEIGHT: f32 = 23.0;
pub const GRID_STEP: f32 = 24.0;
pub const GRID_STROKE: f32 = 0.6;
pub const VIEW_BORDER: f32 = 2.0;
// Initial real-scene wireframe presentation; not reference-certified.
pub const REAL_WIRE_STROKE: f32 = 1.0;
/// CPU preview caps (longer output axis), not reference renderer limits.
pub const REAL_SHADED_PERFORMANCE_SIDE: u32 = 320;
pub const REAL_SHADED_STANDARD_SIDE: u32 = 512;
pub const REAL_SHADED_HIGH_SIDE: u32 = 768;
pub const REAL_SHADED_AMBIENT: f64 = 0.32;
pub const REAL_SHADED_DIFFUSE: f64 = 0.68;
pub const REAL_SHADED_LIGHT: [f64; 3] = [-0.4, 0.5, 1.0];
pub const REAL_SHADED_SELECTION_MIX: f64 = 0.28;
pub const REAL_SELECTED_WIRE_STROKE: f32 = 1.5;
pub const AXIS_STROKE: f32 = 1.5;
pub const TRACK_TICK_STROKE: f32 = 1.0;
// Provisional preview metrics and colors, not Autodesk factory values.
pub const GRID_AXIS_STROKE: f32 = 1.0;
pub const GRID_MAJOR_STROKE: f32 = 0.8;
pub const GRID_PREVIEW_EXTENT: i32 = 10;
pub const GRID_PREVIEW_SCALE: f32 = 0.024;
pub const GRID_PREVIEW_DEPTH: f32 = 0.018;
pub const AXIS_INSET: f32 = 27.0;
pub const AXIS_LENGTH: f32 = 16.0;
pub const PRIMITIVE_BUTTON_WIDTH: f32 = 100.0;
pub const PRIMITIVE_BUTTON_HEIGHT: f32 = 21.0;
pub const TRACK_END_PADDING: f32 = 13.0;

// Original icon artwork and provisional toolbar layout metrics.
pub const ICON_GRID_SIZE: u8 = 24;
pub const ICON_DRAW_SIZE: f32 = 20.0;
pub const ICON_STROKE: f32 = 1.25;
pub const TOOL_BUTTON_SIZE: f32 = 29.0;
pub const PANEL_TAB_SIZE: f32 = 36.0;
pub const CATEGORY_TAB_SIZE: f32 = 28.0;
pub const ICON_GAP: f32 = 2.0;
pub const FILTER_WIDTH: f32 = 92.0;
pub const COORDINATE_WIDTH: f32 = 88.0;
pub const GEOMETRY_SELECTOR_WIDTH: f32 = 220.0;
pub const NAME_MIN_WIDTH: f32 = 40.0;
pub const COLOR_SWATCH_WIDTH: f32 = 32.0;
pub const NAME_FIELD_PADDING: f32 = 16.0;
pub const EXPLORER_MIN_WIDTH: f32 = 120.0;
pub const EXPLORER_MAX_WIDTH: f32 = 320.0;
pub const EXPLORER_MAX_FRACTION: f32 = 0.30;
pub const COMMAND_MIN_WIDTH: f32 = 230.0;
pub const COMMAND_MAX_WIDTH: f32 = 420.0;
pub const COMMAND_MAX_FRACTION: f32 = 0.45;

// Provisional viewport overlay and navigation metrics.
pub const VIEW_MENU_INSET: f32 = 5.0;
pub const VIEW_MENU_HEIGHT: f32 = 24.0;
pub const VIEW_MENU_GAP: f32 = 0.0;
pub const VIEW_MENU_PADDING: f32 = 1.0;
pub const NAV_BUTTON_SIZE: f32 = 24.0;
pub const CUBE_SIZE: f32 = 66.0;
pub const CUBE_MARGIN: f32 = 12.0;
pub const CUBE_TOP_OFFSET: f32 = 30.0;

// Provisional timeline and explorer metrics.
pub const TIME_SLIDER_HEIGHT: f32 = 22.0;
pub const TIME_THUMB_WIDTH: f32 = 58.0;
pub const TRACK_CURSOR_STROKE: f32 = 1.5;
pub const EXPLORER_BUTTON_SIZE: f32 = 24.0;
pub const PREVIEW_FPS: f64 = 30.0;

pub const SELECTION_NAME_WIDTH: f32 = 120.0;

pub const FLYOUT_ARROW_HALF_WIDTH: f32 = 3.0;
pub const FLYOUT_ARROW_HALF_HEIGHT: f32 = 2.0;

pub const MENU_ICON_SIZE: f32 = 16.0;
pub const SEARCH_WIDTH: f32 = 420.0;
pub const SEARCH_INPUT_WIDTH: f32 = 350.0;
pub const SEARCH_RESULTS_HEIGHT: f32 = 260.0;

// Provisional contextual menu metrics.
pub const QUAD_WIDTH: f32 = 224.0;
pub const QUAD_ROW_HEIGHT: f32 = 22.0;
pub const QUAD_GAP: f32 = 3.0;
pub const QUAD_MARGIN: f32 = 6.0;

// Provisional ribbon geometry.
pub const RIBBON_TOOL_SIZE: f32 = 26.0;
pub const RIBBON_TOOLS_PER_ROW: usize = 6;

// Provisional creation-parameter widget metrics.
pub const PARAMETER_WIDTH: f32 = 66.0;
pub const PARAMETER_SPEED: f64 = 0.1;

// Provisional settings dialog metrics.
pub const DIALOG_WIDTH: f32 = 400.0;
pub const DIALOG_NUMBER_WIDTH: f32 = 76.0;
pub const DIALOG_HEIGHT_FRACTION: f32 = 0.75;

// Provisional material editor geometry and original preview artwork.
pub const MATERIAL_SLOT_SIZE: f32 = 86.0;
pub const MATERIAL_NODE_WIDTH: f32 = 144.0;
pub const MATERIAL_NODE_HEIGHT: f32 = 70.0;
pub const MATERIAL_NODE_HEADER: f32 = 24.0;
pub const MATERIAL_NODE_STEP_X: f32 = 176.0;
pub const MATERIAL_NODE_STEP_Y: f32 = 94.0;
pub const MATERIAL_GRAPH_WIDTH: f32 = 550.0;
pub const MATERIAL_GRAPH_HEIGHT: f32 = 400.0;
pub const MATERIAL_GRAPH_INSET: f32 = 12.0;
pub const MATERIAL_GRID_STEP: f32 = 24.0;
pub const MATERIAL_SOCKET_HIT: f32 = 16.0;
pub const MATERIAL_SOCKET_RADIUS: f32 = 4.0;
pub const MATERIAL_BROWSER_WIDTH: f32 = 155.0;
pub const MATERIAL_PROPERTIES_WIDTH: f32 = 210.0;
pub const MATERIAL_NAV_WIDTH: f32 = 150.0;
pub const MATERIAL_NAV_HEIGHT: f32 = 100.0;
pub const MATERIAL_WINDOW_WIDTH: f32 = 960.0;
pub const MATERIAL_NODE_LIMIT: usize = 12;

// Provisional graph and scripting editor geometry.
pub const GRAPH_WINDOW_WIDTH: f32 = 840.0;
pub const GRAPH_TREE_WIDTH: f32 = 175.0;
pub const GRAPH_CANVAS_WIDTH: f32 = 560.0;
pub const GRAPH_CANVAS_HEIGHT: f32 = 300.0;
pub const GRAPH_STEP: f32 = 48.0;
pub const GRAPH_LABEL_MARGIN: f32 = 24.0;
pub const GRAPH_PAN_LIMIT: f32 = 100000.0;
pub const SCRIPT_TAB_LIMIT: usize = 8;
pub const SCRIPT_EDITOR_ROWS: usize = 14;
pub const SCRIPT_LISTENER_ROWS: usize = 5;

// Provisional docking target geometry.
pub const DOCK_ZONE_FRACTION: f32 = 0.12;
pub const DOCK_ZONE_MAX_WIDTH: f32 = 100.0;
// Provisional horizontal docking metrics, bounded by remaining workspace.
pub const DOCK_HORIZONTAL_FRACTION: f32 = 0.30;
pub const DOCK_HORIZONTAL_MIN_HEIGHT: f32 = 90.0;
pub const DOCK_HORIZONTAL_HEIGHT: f32 = 180.0;
// Floating body size and safety margin, in logical UI points.
pub const DOCK_FLOAT_HEIGHT: f32 = 420.0;
pub const DOCK_FLOAT_MARGIN: f32 = 48.0;

// Global spacing previously inherited from egui 0.31.1.
pub const ITEM_SPACING: [f32; 2] = [8.0, 3.0];
pub const WINDOW_MARGIN: i8 = 6;
pub const MENU_MARGIN: i8 = 6;
pub const BUTTON_PADDING: [f32; 2] = [4.0, 1.0];
pub const INDENT: f32 = 18.0;
pub const INTERACT_SIZE: [f32; 2] = [40.0, 18.0];
pub const SLIDER_WIDTH: f32 = 100.0;
pub const SLIDER_RAIL_HEIGHT: f32 = 8.0;
pub const COMBO_WIDTH: f32 = 100.0;
pub const TEXT_EDIT_WIDTH: f32 = 280.0;
pub const CONTROL_ICON_WIDTH: f32 = 14.0;
pub const CONTROL_ICON_INNER_WIDTH: f32 = 8.0;
pub const CONTROL_ICON_SPACING: f32 = 4.0;
pub const DEFAULT_AREA_SIZE: [f32; 2] = [600.0, 400.0];
pub const TOOLTIP_WIDTH: f32 = 500.0;
pub const MENU_WIDTH: f32 = 400.0;
pub const MENU_SPACING: f32 = 2.0;
pub const COMBO_HEIGHT: f32 = 200.0;

// Scrollbar geometry; color/opacity behavior remains the pinned egui baseline.
pub const SCROLL_BAR_WIDTH: f32 = 10.0;
pub const SCROLL_HANDLE_MIN_LENGTH: f32 = 12.0;
pub const SCROLL_INNER_MARGIN: f32 = 4.0;
pub const SCROLL_OUTER_MARGIN: f32 = 0.0;
pub const SCROLL_FLOATING_WIDTH: f32 = 2.0;
pub const SCROLL_ALLOCATED_WIDTH: f32 = 0.0;

// Existing local layout overrides, now named.
pub const TRACK_LABEL_TOP_OFFSET: f32 = 10.0;
pub const VIEW_MENU_VERTICAL_PADDING: f32 = 0.0;

// Widget-state geometry, preserving the egui 0.31.1 dark baseline.
pub const WIDGET_CORNER_RADIUS: u8 = 2;
pub const WIDGET_HOVER_CORNER_RADIUS: u8 = 3;
pub const WIDGET_BASE_STROKE: f32 = 1.0;
pub const WIDGET_HOVER_FOREGROUND_STROKE: f32 = 1.5;
pub const WIDGET_ACTIVE_FOREGROUND_STROKE: f32 = 2.0;
pub const WIDGET_REST_EXPANSION: f32 = 0.0;
pub const WIDGET_INTERACT_EXPANSION: f32 = 1.0;
pub const SELECTION_STROKE_WIDTH: f32 = 1.0;
pub const TEXT_CURSOR_STROKE_WIDTH: f32 = 2.0;
pub const WIDGET_ANIMATION_SECONDS: f32 = 1.0 / 12.0;
pub const TEXT_CURSOR_ON_SECONDS: f32 = 0.5;
pub const TEXT_CURSOR_OFF_SECONDS: f32 = 0.5;

// Window chrome defaults from egui 0.31.1 (logical points).
pub const WINDOW_CORNER_RADIUS: u8 = 6;
pub const MENU_CORNER_RADIUS: u8 = 6;
pub const WINDOW_STROKE_WIDTH: f32 = 1.0;
pub const WINDOW_SHADOW_OFFSET: [i8; 2] = [10, 20];
pub const WINDOW_SHADOW_BLUR: u8 = 15;
pub const POPUP_SHADOW_OFFSET: [i8; 2] = [6, 10];
pub const POPUP_SHADOW_BLUR: u8 = 8;
pub const WINDOW_SHADOW_SPREAD: u8 = 0;
pub const WINDOW_RESIZE_CORNER_SIZE: f32 = 12.0;
pub const WINDOW_CLIP_MARGIN: f32 = 3.0;

// Settings/editor body limits, allowing space for chrome and fixed footer.
pub const DIALOG_SCREEN_MARGIN: f32 = 48.0;
pub const DIALOG_FOOTER_RESERVE: f32 = 64.0;
pub const DIALOG_MIN_WIDTH: f32 = 180.0;
pub const DIALOG_MIN_HEIGHT: f32 = 100.0;

fn spacing() -> Spacing {
    Spacing {
        item_spacing: Vec2::new(ITEM_SPACING[0], ITEM_SPACING[1]),
        window_margin: Margin::same(WINDOW_MARGIN),
        menu_margin: Margin::same(MENU_MARGIN),
        button_padding: Vec2::new(BUTTON_PADDING[0], BUTTON_PADDING[1]),
        indent: INDENT,
        interact_size: Vec2::new(INTERACT_SIZE[0], INTERACT_SIZE[1]),
        slider_width: SLIDER_WIDTH,
        slider_rail_height: SLIDER_RAIL_HEIGHT,
        combo_width: COMBO_WIDTH,
        text_edit_width: TEXT_EDIT_WIDTH,
        icon_width: CONTROL_ICON_WIDTH,
        icon_width_inner: CONTROL_ICON_INNER_WIDTH,
        icon_spacing: CONTROL_ICON_SPACING,
        default_area_size: Vec2::new(DEFAULT_AREA_SIZE[0], DEFAULT_AREA_SIZE[1]),
        tooltip_width: TOOLTIP_WIDTH,
        menu_width: MENU_WIDTH,
        menu_spacing: MENU_SPACING,
        combo_height: COMBO_HEIGHT,
        scroll: ScrollStyle {
            floating: true,
            bar_width: SCROLL_BAR_WIDTH,
            handle_min_length: SCROLL_HANDLE_MIN_LENGTH,
            bar_inner_margin: SCROLL_INNER_MARGIN,
            bar_outer_margin: SCROLL_OUTER_MARGIN,
            floating_width: SCROLL_FLOATING_WIDTH,
            floating_allocated_width: SCROLL_ALLOCATED_WIDTH,
            ..ScrollStyle::floating()
        },
        indent_ends_with_horizontal_line: false,
    }
}

pub(crate) fn apply(ctx: &Context) {
    ctx.all_styles_mut(|style| {
        style.spacing = spacing();
    });
}

// Provisional viewport splitter metrics, in logical points.
pub const VIEW_SPLITTER_WIDTH: f32 = 6.0;
pub const VIEW_MIN_SIZE: f32 = 80.0;

// Original layout thumbnails for the viewport configuration dialog.
pub const VIEW_LAYOUT_THUMB_WIDTH: f32 = 96.0;
pub const VIEW_LAYOUT_THUMB_HEIGHT: f32 = 60.0;

// Navigation preview limits and gesture metrics, provisional logical UI values.
pub const VIEW_REGION_MIN: f32 = 8.0;
pub const VIEW_ZOOM_SENSITIVITY: f32 = 0.008;
pub const VIEW_ORBIT_SENSITIVITY: f32 = 0.01;
/// Elevation radians per logical point in the real orbit controller.
pub const REAL_ORBIT_ELEVATION_SENSITIVITY: f64 = 0.0088;

// Provisional safe-area preview geometry, not renderer output settings.
pub const SAFE_FRAME_ASPECT: f32 = 16.0 / 9.0;
pub const SAFE_FRAME_INNER: [f32; 2] = [0.9, 0.8];
pub const SAFE_FRAME_STROKE: f32 = 1.0;

// Original viewport navigation overlays in logical UI points.
pub const CUBE_BUTTON_HEIGHT: f32 = 20.0;
pub const CUBE_TARGET_RADIUS: f32 = 4.5;
pub const STEERING_RADIUS: f32 = 76.0;
pub const STEERING_HUB: f32 = 24.0;

// Bounded sample overlay in logical UI points.
pub const STYLE_SAMPLE_WIDTH: f32 = 300.0;
pub const STYLE_SAMPLE_HEIGHT: f32 = 154.0;
pub const STYLE_SAMPLE_MIN: f32 = 120.0;
pub const STYLE_SAMPLE_STROKE: f32 = 1.25;

// UI-only selection playground and gizmo dimensions.
pub const SELECTION_SAMPLE_MIN: f32 = 170.0;
pub const SELECTION_SAMPLE_MAX: f32 = 420.0;
pub const GIZMO_PREVIEW_LENGTH: f32 = 42.0;
pub const GIZMO_PREVIEW_HIT: f32 = 7.0;
pub const SELECTION_SAMPLE_STROKE: f32 = 1.5;

// Selection preview snap indicator in logical points.
pub const SNAP_PREVIEW_MARKER: f32 = 5.0;

// Bounded grid and reference preview geometry.
pub const GRID_MIN_LINE_DISTANCE: f32 = 4.0;
pub const REFERENCE_AXIS_LENGTH: f32 = 32.0;

// Bounded transaction dialog previews, in logical UI points.
pub const OPERATIONS_PREVIEW_WIDTH: f32 = 360.0;
pub const OPERATIONS_PREVIEW_HEIGHT: f32 = 180.0;
pub const OPERATIONS_SCROLL_HEIGHT: f32 = 460.0;

// Bounded sample hierarchy indentation.
pub const SAMPLE_HIERARCHY_INDENT: f32 = 8.0;

// Bounded schematic preview and modifier panel scrolling.
pub const MODIFIER_SCROLL_HEIGHT: f32 = 360.0;
pub const MODIFIER_PREVIEW_WIDTH: f32 = 240.0;
pub const MODIFIER_PREVIEW_HEIGHT: f32 = 132.0;

// Topology diagram metrics, in logical points.
pub const TOPOLOGY_HEIGHT: f32 = 160.0;
pub const TOPOLOGY_HIT_RADIUS: f32 = 8.0;
pub const TOPOLOGY_VERTEX_RADIUS: f32 = 3.2;
pub const TOPOLOGY_SELECTED_STROKE: f32 = 2.5;

// Compact listener width is bounded to leave room for status information.
pub const MINI_LISTENER_WIDTH: f32 = 240.0;
pub const MINI_LISTENER_WIDTH_FRACTION: f32 = 0.35;

// Logical widths for the explorer table, adjustable in its column menu.
pub const EXPLORER_COLUMN_WIDTHS: [f32; 5] = [150.0, 90.0, 80.0, 66.0, 66.0];
pub const EXPLORER_COLUMN_MIN: f32 = 48.0;
pub const EXPLORER_COLUMN_MAX: f32 = 400.0;
pub const EXPLORER_CELL_PADDING: f32 = 4.0;
pub const EXPLORER_SORT_SIZE: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_matches_pinned_egui_baseline() {
        assert_eq!(spacing(), Spacing::default());
    }

    #[test]
    fn applying_metrics_preserves_other_style_settings() {
        let ctx = Context::default();
        let before = ctx.style();
        apply(&ctx);
        let after = ctx.style();

        assert_eq!(after.spacing, before.spacing);
        assert_eq!(after.text_styles, before.text_styles);
        assert_eq!(after.visuals, before.visuals);
        assert_eq!(after.interaction, before.interaction);
    }

    #[test]
    fn explicit_metrics_restore_changed_spacing() {
        let ctx = Context::default();
        ctx.style_mut(|style| {
            style.spacing.item_spacing = Vec2::new(20.0, 20.0);
            style.spacing.window_margin = Margin::same(20);
        });
        apply(&ctx);
        assert_eq!(ctx.style().spacing, spacing());
    }
}
