//! Original vector pictograms; no proprietary images.
use eframe::egui::{self, Pos2, Stroke, Vec2};
use maxcraft_theme as theme;

use crate::icon_catalog::paths;

pub(crate) fn button(ui: &mut egui::Ui, key: &str, label: &str, active: bool, size: Vec2) -> egui::Response {
    let mut button = egui::Button::new("");
    if active {
        button = button.fill(ui.visuals().selection.bg_fill);
    }
    let response = ui.add_sized(size, button);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label));
    let color = response_color(ui, &response, active);
    paint(ui, key, response.rect, color, theme::ICON_DRAW_SIZE);
    response.on_hover_text(label)
}

pub(crate) fn response_color(ui: &egui::Ui, response: &egui::Response, selected: bool) -> egui::Color32 {
    theme::icon_state_color_for(
        ui.visuals().dark_mode,
        response.enabled(),
        selected || response.hovered() || response.has_focus() || response.is_pointer_button_down_on(),
    )
}

pub(crate) fn paint(ui: &egui::Ui, key: &str, rect: egui::Rect, color: egui::Color32, size: f32) {
    let scale = size / f32::from(theme::ICON_GRID_SIZE);
    let origin = rect.center() - Vec2::splat(size / 2.0);
    for path in paths(key) {
        for pair in path.windows(2) {
            let point = |p: [u8; 2]| -> Pos2 {
                origin + Vec2::new(f32::from(p[0]), f32::from(p[1])) * scale
            };
            ui.painter().line_segment([point(pair[0]), point(pair[1])], Stroke::new(theme::ICON_STROKE, color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_unique_keys_and_bounded_nonempty_paths() {
        let mut keys = std::collections::HashSet::new();
        for key in crate::icon_catalog::KEYS {
            assert!(keys.insert(key), "{key}");
            assert!(!paths(key).is_empty(), "{key}");
            for path in paths(key) {
                assert!(path.len() >= 2, "{key}");
                assert!(path.iter().flatten().all(|coordinate| *coordinate <= theme::ICON_GRID_SIZE), "{key}");
            }
        }
        assert!(paths("unknown icon").is_empty());
    }

    #[test]
    fn all_initial_controls_have_original_artwork() {
        for key in crate::menus::TOOLS.iter().chain(crate::menus::PANELS).chain(crate::menus::CATEGORIES) {
            assert!(!paths(key).is_empty(), "{key}");
            for path in paths(key) {
                assert!(path.len() >= 2);
                assert!(path.iter().flatten().all(|coordinate| *coordinate <= theme::ICON_GRID_SIZE));
            }
        }
        assert!(!paths("Ribbon").is_empty());
        for key in crate::viewport_controls::NAVIGATION {
            assert!(!paths(key).is_empty(), "{key}");
        }
        assert!(!paths("Zoom Region").is_empty());
        for key in crate::timeline::PLAYBACK.iter().chain(["Stop Animation", "Time Configuration", "Layers", "Clear Search", "Four Views", "Single View"].iter()) {
            assert!(!paths(key).is_empty(), "{key}");
        }
        for key in crate::menus::PRIMITIVES {
            assert!(!paths(key).is_empty(), "{key}");
        }
    }
}
