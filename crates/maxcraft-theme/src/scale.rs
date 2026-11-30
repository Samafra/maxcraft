//! User interface zoom, relative to the native OS/browser pixel density.
use egui::{Context, Vec2};

pub const UI_SCALE_PERCENTAGES: [u16; 5] = [100, 125, 150, 175, 200];
pub const MIN_ENLARGED_WORKSPACE: Vec2 = Vec2::new(1024.0, 720.0);

pub fn ui_scale_factor(percent: u16) -> Option<f32> {
    UI_SCALE_PERCENTAGES.contains(&percent).then(|| f32::from(percent) / 100.0)
}

/// Always allow reset or reduction. Guard only increases against a conservative
/// minimum logical workspace; do not override the OS's native pixel density.
pub fn ui_scale_available(size: Vec2, current: f32, percent: u16) -> bool {
    let Some(target) = ui_scale_factor(percent) else {
        return false;
    };
    if target <= 1.0 {
        return true;
    }
    if !current.is_finite() || current <= 0.0 {
        return false;
    }
    if target <= current {
        return true;
    }
    let projected = size * (current / target);
    projected.x >= MIN_ENLARGED_WORKSPACE.x && projected.y >= MIN_ENLARGED_WORKSPACE.y
}

pub fn set_ui_scale(ctx: &Context, percent: u16) -> bool {
    if !ui_scale_available(ctx.screen_rect().size(), ctx.zoom_factor(), percent) {
        return false;
    }
    if let Some(target) = ui_scale_factor(percent) {
        ctx.set_zoom_factor(target);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_scale_factors_and_guard() {
        for (percent, factor) in UI_SCALE_PERCENTAGES.into_iter().zip([1.0, 1.25, 1.5, 1.75, 2.0]) {
            assert_eq!(ui_scale_factor(percent), Some(factor));
        }
        assert_eq!(ui_scale_factor(110), None);
        assert!(ui_scale_available(Vec2::new(2048.0, 1440.0), 1.0, 200));
        assert!(!ui_scale_available(Vec2::new(1024.0, 720.0), 1.0, 125));
        assert!(ui_scale_available(Vec2::new(640.0, 480.0), 2.0, 125));
        assert!(ui_scale_available(Vec2::ZERO, 2.0, 100));
    }

    #[test]
    fn app_zoom_multiplies_native_density_instead_of_replacing_it() {
        let ctx = Context::default();
        for native in [1.0, 2.0] {
            for percent in UI_SCALE_PERCENTAGES {
                let input = || {
                    let mut raw = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(2400.0, 1800.0))),
                        ..Default::default()
                    };
                    raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(native);
                    raw
                };
                let _ = ctx.run(input(), |ctx| {
                    assert!(set_ui_scale(ctx, percent));
                });
                let _ = ctx.run(input(), |ctx| {
                    assert_eq!(ctx.native_pixels_per_point(), Some(native));
                    assert_eq!(ctx.pixels_per_point(), native * ui_scale_factor(percent).unwrap());
                });
            }
        }
    }
}
