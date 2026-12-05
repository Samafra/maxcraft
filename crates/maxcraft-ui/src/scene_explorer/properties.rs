//! Explicit drafts for real node display properties. No renderer or selection
//! side effects are implemented here: the engine validates and records edits.
use crate::{history_error_text, SceneAdapter};
use eframe::egui;
use maxcraft_core::{CommandKey, HistoryError, LayerId, NodeId};
use maxcraft_i18n::Locale;
use maxcraft_scene::{NodeProperties, ObjectColor, SceneCommand, SceneError};
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NodeValue {
    layer: LayerId,
    properties: NodeProperties,
}

#[derive(Clone, Copy)]
struct Draft {
    id: NodeId,
    original: NodeValue,
    edited: NodeValue,
}

#[derive(Default)]
pub(super) struct NodeEditor {
    draft: Option<Draft>,
    error: Option<HistoryError<SceneError>>,
}

pub(super) fn color_from_rgb([r, g, b]: [u8; 3]) -> ObjectColor {
    ObjectColor::new(r, g, b)
}

pub(super) fn swatch(ui: &mut egui::Ui, color: ObjectColor) {
    let [r, g, b] = color.to_array();
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(theme::MENU_ICON_SIZE), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, egui::Color32::from_rgb(r, g, b));
}

impl NodeEditor {
    pub(super) fn reset(&mut self) {
        self.draft = None;
        self.error = None;
    }

    /// Refresh stale drafts when the authoritative object changes (including
    /// Undo/Redo). Never overwrite a newer engine state with an old draft.
    fn sync(&mut self, scene: &SceneAdapter, id: NodeId) -> bool {
        let Some(node) = scene.state().node(id) else {
            self.reset();
            return false;
        };
        let value = NodeValue { layer: node.layer(), properties: node.properties() };
        if self.draft.is_none_or(|draft| draft.id != id || draft.original != value) {
            self.draft = Some(Draft { id, original: value, edited: value });
            self.error = None;
        }
        true
    }

    fn cancel(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.edited = draft.original;
        }
        self.error = None;
    }

    fn apply(&mut self, scene: &mut SceneAdapter, id: NodeId) {
        // Recheck the live baseline before applying. If it changed, sync
        // refreshes the draft instead of overwriting external edits.
        if !self.sync(scene, id) { return; }
        let Some(draft) = self.draft else { return; };
        let mut commands = Vec::new();
        if draft.edited.layer != draft.original.layer {
            commands.push(SceneCommand::SetNodeLayer { node: id, layer: draft.edited.layer });
        }
        if draft.edited.properties != draft.original.properties {
            commands.push(SceneCommand::SetNodeProperties { id, properties: draft.edited.properties });
        }
        if commands.is_empty() { return; }
        let key = CommandKey::new("maxcraft.scene.edit_node_properties").expect("static command key");
        match scene.execute_group(key, &commands) {
            Ok(_) => self.reset(),
            Err(error) => self.error = Some(error),
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter, id: NodeId, scroll: bool) {
        if !self.sync(scene, id) { return; }
        ui.separator();
        let heading = ui.strong(locale.text("Object Properties"));
        if scroll { heading.scroll_to_me(Some(egui::Align::Center)); }
        ui.weak(locale.text("Properties apply only with Apply"));
        let Some(draft) = &mut self.draft else { return; };
        let value = &mut draft.edited;
        ui.label(locale.text("Assign layer"));
        let layer_name = scene.state().layer(value.layer).map_or("-", |layer| layer.name());
        egui::ComboBox::from_id_salt(("real_node_layer", id.get())).selected_text(layer_name).show_ui(ui, |ui| {
            for layer in scene.state().layers() {
                ui.selectable_value(&mut value.layer, layer.id(), layer.name());
            }
        });
        ui.label(locale.text("Individual properties"));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut value.properties.hidden, locale.text("Hidden"));
            ui.checkbox(&mut value.properties.frozen, locale.text("Frozen"));
        });
        let layer_color = scene.state().layer(value.layer).map_or(ObjectColor::DEFAULT, |layer| layer.properties().color);
        let mut inherit = value.properties.color.is_none();
        let mut color = value.properties.color.unwrap_or(layer_color).to_array();
        ui.checkbox(&mut inherit, locale.text("Inherit layer color"));
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text("Object Color"));
            ui.add_enabled_ui(!inherit, |ui| { ui.color_edit_button_srgb(&mut color); });
        });
        value.properties.color = (!inherit).then(|| color_from_rgb(color));
        let dirty = draft.original != draft.edited;
        let mut apply = false;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            apply = ui.add_enabled(dirty, egui::Button::new(locale.text("Apply"))).clicked();
            cancel = ui.add_enabled(dirty || self.error.is_some(), egui::Button::new(locale.text("Cancel"))).clicked();
        });
        if apply {
            self.apply(scene, id);
        } else if cancel {
            self.cancel();
        }
        // Display committed values, not the uncommitted draft.
        if let Ok(effective) = scene.state().effective_properties(id) {
            ui.label(locale.text("Effective properties"));
            ui.horizontal_wrapped(|ui| {
                let mut hidden = effective.hidden;
                let mut frozen = effective.frozen;
                ui.add_enabled(false, egui::Checkbox::new(&mut hidden, locale.text("Hidden")));
                ui.add_enabled(false, egui::Checkbox::new(&mut frozen, locale.text("Frozen")));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(locale.text("Effective color"));
                swatch(ui, effective.color);
                ui.label(format!("{:?}", effective.color.to_array()));
            });
        }
        if let Some(error) = &self.error {
            ui.label(history_error_text(locale, error));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::Transform;
    use maxcraft_scene::{LayerProperties, NodeKind, SceneCommandOutcome, SelectionMode};

    fn setup() -> (SceneAdapter, NodeId, LayerId) {
        let mut scene = SceneAdapter::initial();
        let SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreateNode {
            name: "Node", kind: NodeKind::Geometry, transform: Transform::IDENTITY,
        }).unwrap() else { panic!("expected node"); };
        let SceneCommandOutcome::LayerCreated(layer) = scene.execute(SceneCommand::CreateLayer {
            name: "Layer A", properties: LayerProperties { hidden: true, frozen: false, color: ObjectColor::new(1, 2, 3) },
        }).unwrap() else { panic!("expected layer"); };
        (scene, id, layer)
    }

    #[test]
    fn node_draft_cancel_and_noop_leave_history_unchanged() {
        let (mut scene, id, layer) = setup();
        let before = scene.state().clone();
        let summary = scene.summary();
        let mut editor = NodeEditor::default();
        assert!(editor.sync(&scene, id));
        editor.draft.as_mut().unwrap().edited.layer = layer;
        editor.cancel();
        editor.apply(&mut scene, id);
        assert_eq!(scene.state(), &before);
        assert_eq!(scene.summary(), summary);
    }

    #[test]
    fn membership_and_flags_commit_as_one_transaction_and_undo_exactly() {
        let (mut scene, id, layer) = setup();
        scene.execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[id] }).unwrap();
        let before = scene.state().clone();
        let mut editor = NodeEditor::default();
        editor.sync(&scene, id);
        let draft = editor.draft.as_mut().unwrap();
        draft.edited.layer = layer;
        draft.edited.properties.frozen = true;
        editor.apply(&mut scene, id);
        assert!(editor.error.is_none());
        let effective = scene.state().effective_properties(id).unwrap();
        assert!(effective.hidden && effective.frozen);
        assert_eq!(effective.color.to_array(), [1, 2, 3]);
        assert_eq!(scene.summary().selection_count, 0);
        assert_eq!(scene.undo().unwrap().as_str(), "maxcraft.scene.edit_node_properties");
        assert_eq!(scene.state(), &before);
        scene.redo();
        assert_eq!(scene.state().node(id).unwrap().layer(), layer);
    }

    #[test]
    fn override_color_and_restore_inheritance() {
        let (mut scene, id, layer) = setup();
        let mut editor = NodeEditor::default();
        editor.sync(&scene, id);
        let draft = editor.draft.as_mut().unwrap();
        draft.edited.layer = layer;
        draft.edited.properties.color = Some(color_from_rgb([10, 20, 30]));
        editor.apply(&mut scene, id);
        assert_eq!(scene.state().effective_properties(id).unwrap().color.to_array(), [10, 20, 30]);
        editor.sync(&scene, id);
        editor.draft.as_mut().unwrap().edited.properties.color = None;
        editor.apply(&mut scene, id);
        assert_eq!(scene.state().effective_properties(id).unwrap().color.to_array(), [1, 2, 3]);
    }

    #[test]
    fn rejected_membership_rolls_back_other_edits_and_preserves_draft() {
        let (mut scene, id, _) = setup();
        let mut editor = NodeEditor::default();
        editor.sync(&scene, id);
        let draft = editor.draft.as_mut().unwrap();
        draft.edited.layer = LayerId::from_raw(999).unwrap();
        draft.edited.properties.hidden = true;
        let before = scene.state().clone();
        let summary = scene.summary();
        editor.apply(&mut scene, id);
        assert!(editor.error.is_some());
        assert!(editor.draft.unwrap().edited.properties.hidden);
        assert_eq!(scene.state(), &before);
        assert_eq!(scene.summary(), summary);
    }

    #[test]
    fn stale_draft_does_not_overwrite_newer_node_properties() {
        let (mut scene, id, layer) = setup();
        let mut editor = NodeEditor::default();
        editor.sync(&scene, id);
        editor.draft.as_mut().unwrap().edited.layer = layer;
        scene.execute(SceneCommand::SetNodeProperties {
            id, properties: NodeProperties { frozen: true, ..Default::default() },
        }).unwrap();
        let before = scene.state().clone();
        editor.apply(&mut scene, id);
        assert_eq!(scene.state(), &before);
        assert!(editor.draft.unwrap().edited.properties.frozen);
        scene.execute(SceneCommand::RemoveNode { id }).unwrap();
        assert!(!editor.sync(&scene, id));
        assert!(editor.draft.is_none());
    }
}
