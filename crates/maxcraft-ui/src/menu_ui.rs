//! Shared menu presentation and initial shortcut metadata.
use eframe::egui::{self, Vec2};
use maxcraft_theme as theme;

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
        "Save As..." | "Save Copy As..." | "Save Incremental (+)" => "Save",
        "Open Recent" => "Open...",
        "Export Selected..." => "Export...",
        "Compact Material Editor" | "Slate Material Editor" => "Material Editor",
        "New Script" | "Open Script..." => "Script Editor",
        "New Scene Explorer" => "Scene Explorer",
        "New Schematic View" => "Schematic View",
        "Customize User Interface..." => "Preferences...",
        _ => key,
    }
}

pub(crate) fn action(ui: &mut egui::Ui, key: &str, label: &str, checked: Option<bool>, shortcut: &str) -> bool {
    action_with_enabled(ui,key,label,checked,shortcut,enabled(key))
}

// A workspace may opt in to commands that operate only on its sample figures.
pub(crate) fn action_with_enabled(ui: &mut egui::Ui, key: &str, label: &str, checked: Option<bool>, shortcut: &str, enabled: bool) -> bool {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(theme::MENU_ICON_SIZE), egui::Sense::hover());
        let color = theme::icon_state_color_for(ui.visuals().dark_mode, enabled && ui.is_enabled(), false);
        if checked == Some(true) {
            let c = rect.center();
            let r = theme::MENU_ICON_SIZE / 4.0;
            ui.painter().line_segment([c + Vec2::new(-r, 0.0), c + Vec2::new(-r / 3.0, r)], egui::Stroke::new(theme::ICON_STROKE, color));
            ui.painter().line_segment([c + Vec2::new(-r / 3.0, r), c + Vec2::new(r, -r)], egui::Stroke::new(theme::ICON_STROKE, color));
        } else if checked.is_none() {
            crate::icons::paint(ui, icon_key(key), rect, color, theme::MENU_ICON_SIZE);
        }
        ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(shortcut).frame(false)).clicked()
    }).inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_scene_availability() {
        assert!(!enabled("Delete"));
        assert!(enabled("Box"));
        assert!(enabled("Show Grids"));
    }
}
