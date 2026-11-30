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
pub use widgets::icon_state_color;

pub fn apply(ctx: &Context) {
    ctx.set_visuals(widgets::dark_visuals());
    typography::apply(ctx);
    metrics::apply(ctx);
    widgets::apply_timing(ctx);
}
