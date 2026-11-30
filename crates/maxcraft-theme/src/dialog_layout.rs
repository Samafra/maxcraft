//! Shared settings/editor bounds in logical UI points.
use crate::metrics::*;
use egui::Vec2;

pub fn dialog_max_size(screen: Vec2) -> Vec2 {
    (screen - Vec2::splat(DIALOG_SCREEN_MARGIN)).max(Vec2::splat(1.0))
}

pub fn dialog_min_size(screen: Vec2) -> Vec2 {
    Vec2::new(DIALOG_MIN_WIDTH, DIALOG_MIN_HEIGHT).min(dialog_max_size(screen))
}

pub fn dialog_default_width(screen: Vec2, preferred: f32) -> f32 {
    preferred.clamp(dialog_min_size(screen).x, dialog_max_size(screen).x)
}

pub fn dialog_body_height(screen_height: f32, available_height: f32) -> f32 {
    let screen_limit = (screen_height * DIALOG_HEIGHT_FRACTION)
        .min(screen_height - DIALOG_SCREEN_MARGIN - DIALOG_FOOTER_RESERVE);
    screen_limit
        .min(available_height - DIALOG_FOOTER_RESERVE)
        .max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_bounds_follow_logical_screen() {
        for size in [Vec2::new(1440.0, 900.0), Vec2::new(1024.0, 720.0), Vec2::new(640.0, 480.0), Vec2::new(32.0, 32.0)] {
            let maximum = dialog_max_size(size);
            let minimum = dialog_min_size(size);
            assert!(minimum.x >= 1.0 && minimum.y >= 1.0);
            assert!(maximum.x >= minimum.x && maximum.y >= minimum.y);
            for preferred in [DIALOG_WIDTH, GRAPH_WINDOW_WIDTH, MATERIAL_WINDOW_WIDTH] {
                let width = dialog_default_width(size, preferred);
                assert!(width >= minimum.x && width <= maximum.x);
            }
        }
        assert_eq!(dialog_default_width(Vec2::new(1440.0, 900.0), DIALOG_WIDTH), DIALOG_WIDTH);
    }

    #[test]
    fn dialog_body_leaves_footer_space_when_available() {
        assert_eq!(dialog_body_height(900.0, 400.0), 336.0);
        assert_eq!(dialog_body_height(720.0, 1000.0), 540.0);
        assert_eq!(dialog_body_height(32.0, 20.0), 1.0);
    }
}
