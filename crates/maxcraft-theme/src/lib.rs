//! Central visual tokens. Values are provisional, not measured Autodesk reference values.
use egui::Context;

mod dialog_layout;
mod metrics;
mod scale;
mod palette;
mod typography;
mod widgets;

pub use dialog_layout::*;
pub use metrics::*;
pub use palette::*;
pub use scale::*;
pub use typography::*;
pub use widgets::{icon_state_color, icon_state_color_for, quad_header_fill, quad_row_fill};

pub fn apply(ctx: &Context) {
    // Configure both system appearance slots, not just the current style.
    ctx.set_visuals_of(egui::Theme::Dark, widgets::dark_visuals());
    ctx.set_visuals_of(egui::Theme::Light, widgets::light_visuals());
    typography::apply(ctx);
    metrics::apply(ctx);
    widgets::apply_timing(ctx);
}
