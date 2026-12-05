//! Real layer explorer. IDs and membership come from the scene adapter.
//! The editor owns only presentation state and explicit, discardable drafts.
use super::properties::{color_from_rgb, swatch};
use crate::{history_error_text, node_kind_text, SceneAdapter, SceneLayerRow};
use eframe::egui;
use maxcraft_core::{CommandKey, HistoryError, LayerId, NodeId};
use maxcraft_i18n::Locale;
use maxcraft_scene::{LayerProperties, SceneCommand, SceneCommandOutcome, SceneError, MAX_NAME_CHARS};
use maxcraft_theme as theme;
use std::collections::BTreeSet;

#[derive(Clone, PartialEq, Eq)]
struct LayerValue {
    name: String,
    properties: LayerProperties,
}

struct Draft {
    id: LayerId,
    original: LayerValue,
    edited: LayerValue,
}

#[derive(Default)]
pub(super) struct LayerExplorer {
    focused: Option<LayerId>,
    new_name: String,
    draft: Option<Draft>,
    confirm_delete: bool,
    error: Option<HistoryError<SceneError>>,
}

fn can_delete(row: SceneLayerRow<'_>) -> bool {
    !row.is_default && !row.is_current && row.node_count == 0
}

/// A name match or a member name match includes the layer. The resulting
/// membership list is complete, not silently truncated by the search.
fn matching_layers(scene: &SceneAdapter, search: &str) -> BTreeSet<LayerId> {
    let needle = search.trim().to_lowercase();
    let mut ids: BTreeSet<_> = scene.state().layers()
        .filter(|layer| layer.name().to_lowercase().contains(&needle))
        .map(|layer| layer.id()).collect();
    ids.extend(scene.state().nodes()
        .filter(|node| node.name().to_lowercase().contains(&needle))
        .map(|node| node.layer()));
    ids
}

impl LayerExplorer {
    fn focus(&mut self, id: LayerId) {
        self.focused = Some(id);
        self.draft = None;
        self.confirm_delete = false;
        self.error = None;
    }

    fn sync(&mut self, scene: &SceneAdapter) {
        let id = self.focused.filter(|id| scene.state().layer(*id).is_some())
            .unwrap_or_else(|| scene.state().current_layer());
        if self.focused != Some(id) {
            self.focus(id);
        }
        let layer = scene.state().layer(id).expect("current layer exists");
        let value = LayerValue { name: layer.name().to_owned(), properties: layer.properties() };
        if self.draft.as_ref().is_none_or(|draft| draft.id != id || draft.original != value) {
            self.draft = Some(Draft { id, original: value.clone(), edited: value });
            self.error = None;
            self.confirm_delete = false;
        }
    }

    fn create(&mut self, scene: &mut SceneAdapter) {
        match scene.execute(SceneCommand::CreateLayer { name: &self.new_name, properties: LayerProperties::default() }) {
            Ok(SceneCommandOutcome::LayerCreated(id)) => {
                self.new_name.clear();
                self.focus(id);
            }
            Ok(_) => unreachable!("creation returns layer identity"),
            Err(error) => self.error = Some(error),
        }
    }

    fn activate(&mut self, scene: &mut SceneAdapter, id: LayerId) {
        if scene.state().current_layer() != id {
            self.error = scene.execute(SceneCommand::SetCurrentLayer { id }).err();
            self.confirm_delete = false;
        }
    }

    fn cancel(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.edited = draft.original.clone();
        }
        self.confirm_delete = false;
        self.error = None;
    }

    fn apply(&mut self, scene: &mut SceneAdapter) {
        self.sync(scene);
        let Some(draft) = &self.draft else { return; };
        let mut commands = Vec::new();
        if draft.edited.name != draft.original.name {
            commands.push(SceneCommand::RenameLayer { id: draft.id, name: &draft.edited.name });
        }
        if draft.edited.properties != draft.original.properties {
            commands.push(SceneCommand::SetLayerProperties { id: draft.id, properties: draft.edited.properties });
        }
        if commands.is_empty() { return; }
        let key = CommandKey::new("maxcraft.scene.edit_layer_properties").expect("static command key");
        match scene.execute_group(key, &commands) {
            Ok(_) => {
                self.draft = None;
                self.error = None;
                self.confirm_delete = false;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn delete(&mut self, scene: &mut SceneAdapter, id: LayerId) {
        // A disabled UI button is not a substitute for engine validation.
        self.confirm_delete = false;
        match scene.execute(SceneCommand::RemoveLayer { id }) {
            Ok(_) => self.focus(scene.state().current_layer()),
            Err(error) => self.error = Some(error),
        }
    }

    fn layer_list(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &SceneAdapter, search: &str) {
        let matched = matching_layers(scene, search);
        egui::ScrollArea::vertical().id_salt("real_layer_list")
            .max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui, |ui| {
            if matched.is_empty() {
                ui.weak(locale.text("No matching scene layers"));
            }
            for row in scene.layer_rows().into_iter().filter(|row| matched.contains(&row.id)) {
                ui.push_id(("real_layer", row.id.get()), |ui| {
                    let title = if row.is_current {
                        format!("{} ({}) - {}", row.name, row.node_count, locale.text("Current Layer"))
                    } else {
                        format!("{} ({})", row.name, row.node_count)
                    };
                    ui.horizontal_wrapped(|ui| {
                        swatch(ui, row.properties.color);
                        if ui.selectable_label(self.focused == Some(row.id), title).clicked() && self.focused != Some(row.id) {
                            self.focus(row.id);
                        }
                        if row.is_default { ui.weak(locale.text("Default layer")); }
                        if row.properties.hidden { ui.weak(locale.text("Hidden")); }
                        if row.properties.frozen { ui.weak(locale.text("Frozen")); }
                    });
                });
            }
        });
    }

    fn property_ui(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter, row: SceneLayerRow<'_>) {
        ui.separator();
        ui.strong(locale.text("Layer Properties"));
        ui.label(format!("{}: {} ({})", locale.text("Inspect layer"), row.name, row.id.get()));
        ui.weak(locale.text("Properties apply only with Apply"));
        let Some(draft) = &mut self.draft else { return; };
        ui.label(locale.text("Layer Name"));
        let width = (ui.available_width() - theme::NAME_FIELD_PADDING).max(0.0);
        ui.add_enabled(!row.is_default, egui::TextEdit::singleline(&mut draft.edited.name)
            .desired_width(width).char_limit(MAX_NAME_CHARS).clip_text(true));
        if row.is_default { ui.weak(locale.text("Default layer name is protected")); }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut draft.edited.properties.hidden, locale.text("Hidden"));
            ui.checkbox(&mut draft.edited.properties.frozen, locale.text("Frozen"));
        });
        let mut rgb = draft.edited.properties.color.to_array();
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text("Layer color"));
            ui.color_edit_button_srgb(&mut rgb);
        });
        draft.edited.properties.color = color_from_rgb(rgb);
        let dirty = draft.edited != draft.original;
        let mut apply = false;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            apply = ui.add_enabled(dirty && !draft.edited.name.trim().is_empty(), egui::Button::new(locale.text("Apply"))).clicked();
            cancel = ui.add_enabled(dirty || self.error.is_some(), egui::Button::new(locale.text("Cancel"))).clicked();
        });
        if apply {
            self.apply(scene);
        } else if cancel {
            self.cancel();
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!row.is_current, egui::Button::new(locale.text("Set Current Layer"))).clicked() {
                self.activate(scene, row.id);
            }
            if ui.add_enabled(can_delete(row), egui::Button::new(locale.text("Delete Layer"))).clicked() {
                self.confirm_delete = true;
            }
        });
        if !can_delete(row) {
            self.confirm_delete = false;
            ui.weak(locale.text("Only empty non-current non-default layers can be deleted"));
        }
        if self.confirm_delete {
            ui.label(locale.text("Delete this empty layer?"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(locale.text("Confirm layer deletion")).clicked() {
                    self.delete(scene, row.id);
                }
                if ui.button(locale.text("Cancel")).clicked() { self.confirm_delete = false; }
            });
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter, search: &str) -> Option<NodeId> {
        self.sync(scene);
        let width = (ui.available_width() - theme::NAME_FIELD_PADDING).max(0.0);
        ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text(locale.text("Layer Name"))
            .desired_width(width).clip_text(true).char_limit(MAX_NAME_CHARS));
        if ui.add_enabled(!self.new_name.trim().is_empty(), egui::Button::new(locale.text("Create Layer"))).clicked() {
            self.create(scene);
            self.sync(scene);
        }
        ui.weak(format!("{}: {}", locale.text("Scene layer count"), scene.summary().layer_count));
        self.layer_list(ui, locale, scene, search);
        self.sync(scene);
        let id = self.focused?;
        // Own only the display name for this frame, so commands may mutate
        // the document without retaining a borrowed row across an edit.
        let row = scene.layer_rows().into_iter().find(|row| row.id == id)?;
        let name = row.name.to_owned();
        let row = SceneLayerRow {
            id: row.id,
            name: &name,
            properties: row.properties,
            node_count: row.node_count,
            is_default: row.is_default,
            is_current: row.is_current,
        };
        self.property_ui(ui, locale, scene, row);
        if let Some(error) = &self.error {
            ui.label(history_error_text(locale, error));
        }
        let id = self.focused?;
        ui.separator();
        ui.label(locale.text("Layer members"));
        ui.weak(format!("{}: {}", locale.text("Selected scene nodes"), scene.state().selection_count()));
        ui.weak(locale.text("Click to select; context menu to inspect"));
        if ui.add_enabled(!scene.state().selection_locked(), egui::Button::new(locale.text("Select Layer Objects"))).clicked() {
            self.error = scene.execute(SceneCommand::SelectQuery { mode: maxcraft_scene::SelectionMode::Replace, query: maxcraft_scene::SelectionQuery::Layer(id) }).err();
        }
        let mut members = scene.state().nodes().filter(|node| node.layer() == id).peekable();
        if members.peek().is_none() {
            ui.weak(locale.text("No nodes in this layer"));
        }
        let mut inspect = None;
        let mut request = None;
        egui::ScrollArea::vertical().id_salt("real_layer_members")
            .max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui, |ui| {
            for node in members {
                ui.push_id(("real_layer_member", node.id().get()), |ui| {
                    let title = format!("{} ({}) - {}", node.name(), node.id().get(), node_kind_text(locale, node.kind()));
                    let response = ui.selectable_label(scene.state().is_selected(node.id()), title)
                        .on_hover_text(locale.text("Select or inspect node"));
                    if response.clicked() {
                        request = Some((node.id(), crate::scene_selection::click_mode(ui.input(|input| input.modifiers))));
                    }
                    response.context_menu(|ui| {
                        if ui.button(locale.text("Inspect in Scene Explorer")).clicked() {
                            inspect = Some(node.id());
                            ui.close_menu();
                        }
                    });
                });
            }
        });
        if let Some((id, mode)) = request {
            self.error = crate::scene_selection::select_node(scene, id, mode);
        }
        inspect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::Transform;
    use maxcraft_scene::{NodeKind, ObjectColor, SelectionQuery};

    fn create_layer(editor: &mut LayerExplorer, scene: &mut SceneAdapter, name: &str) -> LayerId {
        editor.new_name = name.to_owned();
        editor.create(scene);
        editor.sync(scene);
        editor.focused.unwrap()
    }

    #[test]
    fn real_layers_start_with_default_and_create_does_not_activate() {
        let mut scene = SceneAdapter::initial();
        let default = scene.state().default_layer();
        let mut editor = LayerExplorer::default();
        editor.sync(&scene);
        assert_eq!(editor.focused, Some(default));
        let id = create_layer(&mut editor, &mut scene, "Architecture");
        assert_ne!(id, default);
        assert_eq!(scene.summary().layer_count, 2);
        assert_eq!(scene.state().current_layer(), default);
        editor.activate(&mut scene, id);
        assert_eq!(scene.state().current_layer(), id);
    }

    #[test]
    fn layer_rename_and_properties_group_and_cancel() {
        let mut scene = SceneAdapter::initial();
        let mut editor = LayerExplorer::default();
        let id = create_layer(&mut editor, &mut scene, "Old");
        let before = scene.state().clone();
        let draft = editor.draft.as_mut().unwrap();
        draft.edited.name = "New".to_owned();
        draft.edited.properties.hidden = true;
        editor.cancel();
        editor.apply(&mut scene);
        assert_eq!(scene.state(), &before);
        let draft = editor.draft.as_mut().unwrap();
        draft.edited.name = "New".to_owned();
        draft.edited.properties.frozen = true;
        draft.edited.properties.color = ObjectColor::new(11, 22, 33);
        editor.apply(&mut scene);
        assert_eq!(scene.state().layer(id).unwrap().name(), "New");
        assert!(scene.state().layer(id).unwrap().properties().frozen);
        assert_eq!(scene.undo().unwrap().as_str(), "maxcraft.scene.edit_layer_properties");
        assert_eq!(scene.state(), &before);
        scene.redo();
        assert_eq!(scene.state().layer(id).unwrap().properties().color.to_array(), [11, 22, 33]);
    }

    #[test]
    fn default_layer_rename_rejects_without_partial_property_change() {
        let mut scene = SceneAdapter::initial();
        let mut editor = LayerExplorer::default();
        editor.sync(&scene);
        let before = scene.state().clone();
        let summary = scene.summary();
        let draft = editor.draft.as_mut().unwrap();
        draft.edited.name = "Renamed default".to_owned();
        draft.edited.properties.frozen = true;
        editor.apply(&mut scene);
        assert!(matches!(editor.error, Some(HistoryError::Rejected { source: SceneError::DefaultLayerProtected, .. })));
        assert_eq!(scene.state(), &before);
        assert_eq!(scene.summary(), summary);
    }

    #[test]
    fn duplicate_rename_rejects_all_edits_and_preserves_draft() {
        let mut scene = SceneAdapter::initial();
        let mut editor = LayerExplorer::default();
        create_layer(&mut editor, &mut scene, "A");
        let id = create_layer(&mut editor, &mut scene, "B");
        let before = scene.state().clone();
        let summary = scene.summary();
        let draft = editor.draft.as_mut().unwrap();
        draft.edited.name = "A".to_owned();
        draft.edited.properties.hidden = true;
        editor.apply(&mut scene);
        assert!(matches!(editor.error, Some(HistoryError::Rejected { source: SceneError::DuplicateLayerName, .. })));
        assert_eq!(scene.state(), &before);
        assert_eq!(scene.summary(), summary);
        assert_eq!(editor.draft.as_ref().unwrap().id, id);
        assert!(editor.draft.as_ref().unwrap().edited.properties.hidden);
    }

    #[test]
    fn protected_and_nonempty_layers_cannot_be_deleted() {
        let mut scene = SceneAdapter::initial();
        let mut editor = LayerExplorer::default();
        let default = scene.state().default_layer();
        let current = create_layer(&mut editor, &mut scene, "Current");
        editor.activate(&mut scene, current);
        let SceneCommandOutcome::NodeCreated(node) = scene.execute(SceneCommand::CreateNode {
            name: "Member", kind: NodeKind::Empty, transform: Transform::IDENTITY,
        }).unwrap() else { panic!("expected node"); };
        let empty = create_layer(&mut editor, &mut scene, "Empty");
        let rows = scene.layer_rows();
        assert!(!can_delete(rows[0]));
        assert!(!can_delete(rows[1]));
        assert!(can_delete(rows[2]));
        editor.delete(&mut scene, default);
        assert!(matches!(editor.error, Some(HistoryError::Rejected { source: SceneError::DefaultLayerProtected, .. })));
        editor.delete(&mut scene, current);
        assert!(matches!(editor.error, Some(HistoryError::Rejected { source: SceneError::CurrentLayerProtected, .. })));
        editor.activate(&mut scene, default);
        editor.delete(&mut scene, current);
        assert!(matches!(editor.error, Some(HistoryError::Rejected { source: SceneError::LayerNotEmpty(_), .. })));
        scene.execute(SceneCommand::SetNodeLayer { node, layer: default }).unwrap();
        editor.delete(&mut scene, current);
        assert!(scene.state().layer(current).is_none());
        assert_eq!(editor.focused, Some(default));
        editor.delete(&mut scene, empty);
        assert_eq!(scene.summary().layer_count, 1);
    }

    #[test]
    fn layer_search_and_effective_properties_derive_from_live_scene() {
        let mut scene = SceneAdapter::initial();
        let mut editor = LayerExplorer::default();
        let layer = create_layer(&mut editor, &mut scene, "Reference");
        editor.activate(&mut scene, layer);
        let SceneCommandOutcome::NodeCreated(node) = scene.execute(SceneCommand::CreateNode {
            name: "Cámara", kind: NodeKind::Camera, transform: Transform::IDENTITY,
        }).unwrap() else { panic!("expected node"); };
        assert_eq!(matching_layers(&scene, "CÁMARA"), BTreeSet::from([layer]));
        assert_eq!(matching_layers(&scene, "ref"), BTreeSet::from([layer]));
        assert!(matching_layers(&scene, "missing").is_empty());
        editor.draft.as_mut().unwrap().edited.properties.hidden = true;
        editor.apply(&mut scene);
        let rows = scene.node_rows(SelectionQuery::All).unwrap();
        assert_eq!(rows[0].id, node);
        assert!(rows[0].effective.hidden && !rows[0].properties.hidden);
        assert_eq!(scene.layer_rows()[1].node_count, 1);
    }

    #[test]
    fn stale_layer_draft_refreshes_and_deleted_focus_falls_back() {
        let mut scene = SceneAdapter::initial();
        let mut editor = LayerExplorer::default();
        let layer = create_layer(&mut editor, &mut scene, "Layer");
        editor.draft.as_mut().unwrap().edited.name = "Stale".to_owned();
        scene.execute(SceneCommand::RenameLayer { id: layer, name: "Fresh" }).unwrap();
        editor.apply(&mut scene);
        assert_eq!(scene.state().layer(layer).unwrap().name(), "Fresh");
        scene.execute(SceneCommand::RemoveLayer { id: layer }).unwrap();
        editor.sync(&scene);
        assert_eq!(editor.focused, Some(scene.state().default_layer()));
        assert!(!editor.confirm_delete);
    }
}
