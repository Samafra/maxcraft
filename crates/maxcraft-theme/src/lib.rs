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
