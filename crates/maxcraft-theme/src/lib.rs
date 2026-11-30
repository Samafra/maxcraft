//! Central visual tokens. Values are provisional, not measured Autodesk reference values.
use egui::{Color32, Context};

pub const PANEL: Color32 = Color32::from_gray(55);
pub const INACTIVE_WIDGET: Color32 = Color32::from_gray(72);
pub const SELECTION: Color32 = Color32::from_rgb(65, 105, 140);
pub const VIEW_PERSPECTIVE: Color32 = Color32::from_gray(42);
pub const VIEW_ORTHOGRAPHIC: Color32 = Color32::from_gray(49);
pub const GRID: Color32 = Color32::from_gray(69);
pub const ACTIVE_BORDER: Color32 = Color32::from_rgb(220, 184, 70);
pub const INACTIVE_BORDER: Color32 = Color32::from_gray(22);
pub const TRACK_BACKGROUND: Color32 = Color32::from_gray(36);
pub const TEXT: Color32 = Color32::LIGHT_GRAY;
pub const TRACK_TICK: Color32 = Color32::GRAY;
pub const AXIS_X: Color32 = Color32::LIGHT_RED;
pub const AXIS_YZ: Color32 = Color32::LIGHT_GREEN;
pub const EXPLORER_WIDTH: f32 = 180.0;
pub const COMMAND_WIDTH: f32 = 285.0;
pub const TRACK_HEIGHT: f32 = 23.0;
pub const VIEW_LABEL_SIZE: f32 = 12.0;
pub const AXIS_LABEL_SIZE: f32 = 9.0;
pub const TRACK_LABEL_SIZE: f32 = 10.0;
pub const GRID_STEP: f32 = 24.0;
pub const GRID_STROKE: f32 = 0.6;
pub const VIEW_BORDER: f32 = 2.0;
pub const AXIS_STROKE: f32 = 1.5;
pub const TRACK_TICK_STROKE: f32 = 1.0;
// Provisional preview metrics and colors, not Autodesk factory values.
pub const AXIS_Z: Color32 = Color32::from_rgb(85, 135, 220);
pub const KEY_ACTIVE_BORDER: Color32 = Color32::from_rgb(220, 65, 65);
pub const GRID_MAJOR: Color32 = Color32::from_gray(85);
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
pub const ICON_FOREGROUND: Color32 = Color32::from_gray(192);
pub const ICON_HIGHLIGHT: Color32 = Color32::from_gray(240);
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
pub const OBJECT_COLOR: [u8; 3] = [128, 170, 200];

// Provisional viewport overlay and navigation metrics.
pub const VIEW_MENU_INSET: f32 = 5.0;
pub const VIEW_MENU_HEIGHT: f32 = 24.0;
pub const VIEW_MENU_GAP: f32 = 0.0;
pub const VIEW_MENU_PADDING: f32 = 1.0;
pub const NAV_BUTTON_SIZE: f32 = 24.0;
pub const CUBE_SIZE: f32 = 66.0;
pub const CUBE_MARGIN: f32 = 12.0;
pub const CUBE_TOP_OFFSET: f32 = 30.0;
pub const CUBE_LABEL_SIZE: f32 = 9.0;
pub const CUBE_TOP: Color32 = Color32::from_gray(165);
pub const CUBE_FRONT: Color32 = Color32::from_gray(125);
pub const CUBE_SIDE: Color32 = Color32::from_gray(145);
pub const CUBE_HOVER: Color32 = Color32::from_rgb(110, 170, 210);
pub const CUBE_OUTLINE: Color32 = Color32::from_gray(72);
pub const CUBE_TEXT: Color32 = Color32::from_gray(30);

// Provisional timeline and explorer metrics.
pub const TIME_SLIDER_HEIGHT: f32 = 22.0;
pub const TIME_THUMB_WIDTH: f32 = 58.0;
pub const TIME_SLIDER_BACKGROUND: Color32 = Color32::from_gray(47);
pub const TIME_THUMB: Color32 = Color32::from_gray(95);
pub const TRACK_CURSOR_STROKE: f32 = 1.5;
pub const TRACK_CURSOR: Color32 = Color32::from_rgb(220, 184, 70);
pub const EXPLORER_BUTTON_SIZE: f32 = 24.0;
pub const PREVIEW_FPS: f64 = 30.0;

pub const SELECTION_NAME_WIDTH: f32 = 120.0;

pub const FLYOUT_ARROW_HALF_WIDTH: f32 = 3.0;
pub const FLYOUT_ARROW_HALF_HEIGHT: f32 = 2.0;

pub const MENU_ICON_SIZE: f32 = 16.0;
pub const MENU_DISABLED: Color32 = Color32::from_gray(100);
pub const SEARCH_WIDTH: f32 = 420.0;
pub const SEARCH_INPUT_WIDTH: f32 = 350.0;
pub const SEARCH_RESULTS_HEIGHT: f32 = 260.0;

// Provisional contextual menu metrics.
pub const QUAD_WIDTH: f32 = 224.0;
pub const QUAD_ROW_HEIGHT: f32 = 22.0;
pub const QUAD_GAP: f32 = 3.0;
pub const QUAD_MARGIN: f32 = 6.0;
pub const QUAD_HEADER: Color32 = Color32::from_gray(72);
pub const QUAD_BACKGROUND: Color32 = Color32::from_gray(47);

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
pub const MATERIAL_SAMPLE: Color32 = Color32::from_gray(180);
pub const MATERIAL_WIRE: Color32 = Color32::from_rgb(170, 170, 110);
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

pub fn apply(ctx: &Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.widgets.inactive.bg_fill = INACTIVE_WIDGET;
    visuals.selection.bg_fill = SELECTION;
    ctx.set_visuals(visuals);
    // Keep the existing egui font defaults until licensed alternatives
    // have been measured and approved against the reference.
}
