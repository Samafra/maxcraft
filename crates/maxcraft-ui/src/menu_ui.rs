//! Shared menu presentation and initial shortcut metadata.
use eframe::egui::{self, Vec2};
use maxcraft_theme as theme;

pub(crate) fn shortcut(key: &str) -> &'static str {
    match key {
        "Search Commands" => "X",
        "Material Editor" => "M",
        "Show Grids" => "G",
        "Maximize Viewport" => "Alt+W",
        "Snaps Toggle" => "S",
        "Angle Snap Toggle" => "A",
        "Select and Move" => "W",
        "Select and Rotate" => "E",
        "Select and Scale" => "R",
        _ => "",
    }
}

// Empty-scene capabilities, not a general scene-selection model.
pub(crate) fn enabled(key: &str) -> bool {
    !matches!(key, "Undo" | "Redo" | "Delete" | "Clone" | "Group..." | "Ungroup"
        | "Explode" | "Object Properties" | "Export Selected...")
}

fn icon_key(key: &str) -> &str {
    match key {
        "Select and Move" => "Move",
        "Select and Rotate" => "Rotate",
        "Select and Scale" => "Scale",
        "Select By Name" => "Select by Name",
        "Render Setup..." => "Render Setup",
        "Track View - Curve Editor" => "Curve Editor",
        "Show Grids" => "Four Views",
        _ => key,
    }
}

pub(crate) fn action(ui: &mut egui::Ui, key: &str, label: &str, checked: Option<bool>) -> bool {
    let enabled = enabled(key);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(theme::MENU_ICON_SIZE), egui::Sense::hover());
        let color = if enabled { theme::ICON_FOREGROUND } else { theme::MENU_DISABLED };
        if checked == Some(true) {
            let c = rect.center();
            let r = theme::MENU_ICON_SIZE / 4.0;
            ui.painter().line_segment([c + Vec2::new(-r, 0.0), c + Vec2::new(-r / 3.0, r)], egui::Stroke::new(theme::ICON_STROKE, color));
            ui.painter().line_segment([c + Vec2::new(-r / 3.0, r), c + Vec2::new(r, -r)], egui::Stroke::new(theme::ICON_STROKE, color));
        } else if checked.is_none() {
            crate::icons::paint(ui, icon_key(key), rect, color, theme::MENU_ICON_SIZE);
        }
        ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(shortcut(key)).frame(false)).clicked()
    }).inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_shortcuts_and_empty_scene_availability() {
        assert_eq!(shortcut("Search Commands"), "X");
        assert_eq!(shortcut("Maximize Viewport"), "Alt+W");
        assert!(!enabled("Delete"));
        assert!(enabled("Box"));
        assert!(enabled("Show Grids"));
    }
}
