//! Exercise the real UI-to-engine boundary without creating an egui window.
use maxcraft_core::{CommandKey, CoreError, HistoryError, LayerId, NodeId, SceneId, Transform};
use maxcraft_i18n::Locale;
use maxcraft_scene::{
    LayerProperties, NameMatch, NodeKind, NodeProperties, ObjectColor, Scene, SceneCommand as C,
    SceneCommandOutcome as Outcome, SceneError, SelectionMode, SelectionQuery,
};
use maxcraft_ui::{history_error_text, node_kind_text, scene_error_text, SceneAdapter};

fn adapter(capacity: usize) -> SceneAdapter {
    SceneAdapter::new(Scene::new(SceneId::from_raw(1).unwrap(), "Untitled").unwrap(), capacity)
}

fn node(adapter: &mut SceneAdapter, name: &str, kind: NodeKind) -> NodeId {
    let Outcome::NodeCreated(id) = adapter.execute(C::CreateNode {
        name, kind, transform: Transform::IDENTITY,
    }).unwrap() else { panic!("expected node identity"); };
    id
}

fn layer(adapter: &mut SceneAdapter, name: &str) -> LayerId {
    let Outcome::LayerCreated(id) = adapter.execute(C::CreateLayer {
        name, properties: LayerProperties::default(),
    }).unwrap() else { panic!("expected layer identity"); };
    id
}

fn key(name: &'static str) -> CommandKey {
    CommandKey::new(name).unwrap()
}

#[test]
fn empty_adapter_uses_one_real_document_without_sample_nodes() {
    let adapter = adapter(64);
    let summary = adapter.summary();
    assert_eq!(summary.id.get(), 1);
    assert_eq!(summary.node_count, 0);
    assert_eq!(summary.layer_count, 1);
    assert_eq!(summary.selection_count, 0);
    assert!(!summary.selection_locked);
    assert_eq!(summary.undo_key, None);
    assert_eq!(summary.redo_key, None);
    assert_eq!(adapter.history_capacity(), 64);
    assert!(adapter.node_rows(SelectionQuery::All).unwrap().is_empty());
    let rows = adapter.layer_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "0");
    assert!(rows[0].is_current && rows[0].is_default);
    assert_eq!(rows[0].node_count, 0);
}

#[test]
fn adapter_preserves_existing_document_identity_and_high_water_marks() {
    let mut scene = Scene::new(SceneId::from_raw(42).unwrap(), "Existing").unwrap();
    let first = scene.create_node("Removed", NodeKind::Geometry, Transform::IDENTITY).unwrap();
    scene.remove_node(first).unwrap();
    let layer = scene.create_layer("Existing layer", LayerProperties::default()).unwrap();
    scene.set_current_layer(layer).unwrap();
    let before = scene.state().clone();
    let mut adapter = SceneAdapter::new(scene, 8);
    assert_eq!(adapter.state(), &before);
    assert_eq!(adapter.summary().id.get(), 42);
    assert_eq!(adapter.summary().undo_key, None);
    let id = node(&mut adapter, "New", NodeKind::Camera);
    assert_eq!(id.get(), 2);
    assert_eq!(adapter.state().node(id).unwrap().layer(), layer);
}

#[test]
fn node_rows_reflect_hierarchy_layers_and_effective_properties() {
    let mut adapter = adapter(8);
    let parent = node(&mut adapter, "Parent", NodeKind::Geometry);
    let child = node(&mut adapter, "Cámara", NodeKind::Camera);
    let layer = layer(&mut adapter, "Lights and cameras");
    let color = ObjectColor::new(1, 2, 3);
    adapter.execute_group(key("test.rows"), &[
        C::SetParent { id: child, parent: Some(parent) },
        C::SetNodeLayer { node: child, layer },
        C::SetLayerProperties { id: layer, properties: LayerProperties { hidden: true, frozen: false, color } },
        C::SetNodeProperties { id: child, properties: NodeProperties { frozen: true, ..NodeProperties::default() } },
        C::SelectAll,
    ]).unwrap();
    let rows = adapter.node_rows(SelectionQuery::All).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, parent);
    assert!(rows[0].selected && rows[0].selectable);
    let row = rows[1];
    assert_eq!(row.id, child);
    assert_eq!(row.name, "Cámara");
    assert_eq!(row.kind, NodeKind::Camera);
    assert_eq!(row.parent, Some(parent));
    assert_eq!(row.layer, layer);
    assert_eq!(row.layer_name, "Lights and cameras");
    assert_eq!(row.local_transform, Transform::IDENTITY);
    assert!(!row.properties.hidden && row.properties.frozen);
    assert!(row.effective.hidden && row.effective.frozen);
    assert_eq!(row.effective.color, color);
    assert!(!row.selected && !row.selectable);
    assert_eq!(adapter.summary().selection_count, 1);
}

#[test]
fn queries_return_actual_ids_and_do_not_mutate_selection() {
    let mut adapter = adapter(8);
    let a = node(&mut adapter, "Cámara", NodeKind::Camera);
    let b = node(&mut adapter, "CÁMARA", NodeKind::Helper);
    adapter.execute(C::SelectNodes { mode: SelectionMode::Replace, ids: &[a] }).unwrap();
    let before = adapter.state().clone();
    let query = SelectionQuery::Name { text: "cámara", matching: NameMatch::ContainsIgnoreCase };
    let ids: Vec<_> = adapter.node_rows(query).unwrap().iter().map(|row| row.id).collect();
    assert_eq!(ids, vec![a, b]);
    assert_eq!(adapter.node_rows(SelectionQuery::Kind(NodeKind::Helper)).unwrap()[0].id, b);
    let missing = NodeId::from_raw(999).unwrap();
    assert_eq!(adapter.node_rows(SelectionQuery::ChildrenOf(missing)), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(adapter.state(), &before);
}

#[test]
fn layer_rows_include_empty_layers_and_correct_membership_counts() {
    let mut adapter = adapter(8);
    let a = node(&mut adapter, "A", NodeKind::Geometry);
    let b = layer(&mut adapter, "B");
    let c = layer(&mut adapter, "C");
    adapter.execute(C::SetCurrentLayer { id: b }).unwrap();
    node(&mut adapter, "B member", NodeKind::Geometry);
    adapter.execute(C::SetNodeLayer { node: a, layer: b }).unwrap();
    let rows = adapter.layer_rows();
    assert_eq!(rows.len(), 3);
    assert!(rows[0].is_default && !rows[0].is_current);
    assert_eq!(rows[0].node_count, 0);
    assert_eq!(rows[1].id, b);
    assert!(rows[1].is_current && !rows[1].is_default);
    assert_eq!(rows[1].node_count, 2);
    assert_eq!(rows[2].id, c);
    assert_eq!(rows[2].node_count, 0);
    adapter.undo();
    assert_eq!(adapter.layer_rows()[0].node_count, 1);
    assert_eq!(adapter.layer_rows()[1].node_count, 1);
}

#[test]
fn read_projections_refresh_after_undo_redo_and_branching() {
    let mut adapter = adapter(8);
    let a = node(&mut adapter, "A", NodeKind::Geometry);
    let before = adapter.state().clone();
    adapter.execute(C::RenameNode { id: a, name: "Renamed" }).unwrap();
    let after = adapter.state().clone();
    let rename = C::RenameNode { id: a, name: "Renamed" }.key();
    assert_eq!(adapter.summary().undo_key, Some(rename));
    assert_eq!(adapter.node_rows(SelectionQuery::All).unwrap()[0].name, "Renamed");
    assert_eq!(adapter.undo(), Some(rename));
    assert_eq!(adapter.state(), &before);
    assert_eq!(adapter.summary().redo_key, Some(rename));
    assert_eq!(adapter.node_rows(SelectionQuery::All).unwrap()[0].name, "A");
    assert_eq!(adapter.redo(), Some(rename));
    assert_eq!(adapter.state(), &after);
    adapter.undo();
    adapter.undo();
    let b = node(&mut adapter, "B", NodeKind::Geometry);
    assert_ne!(a, b);
    assert_eq!(adapter.summary().redo_key, None);
    assert_eq!(adapter.node_rows(SelectionQuery::All).unwrap()[0].id, b);
}

#[test]
fn adapter_propagates_transaction_failure_without_losing_redo() {
    let mut adapter = adapter(8);
    let a = node(&mut adapter, "A", NodeKind::Geometry);
    adapter.execute(C::RenameNode { id: a, name: "Later" }).unwrap();
    adapter.undo();
    let before = adapter.state().clone();
    let summary = adapter.summary();
    let bad = C::SetParent { id: a, parent: Some(a) };
    let error = adapter.execute_group(key("test.atomic"), &[
        C::RenameNode { id: a, name: "Temporary" }, bad,
    ]).unwrap_err();
    assert_eq!(error, HistoryError::Rejected { index: 1, command: bad.key(), source: SceneError::HierarchyCycle(a) });
    assert_eq!(adapter.state(), &before);
    assert_eq!(adapter.summary(), summary);
    assert!(adapter.redo().is_some());
    assert_eq!(adapter.node_rows(SelectionQuery::All).unwrap()[0].name, "Later");
}

#[test]
fn selection_lock_and_named_sets_use_engine_not_preview_flags() {
    let mut adapter = adapter(8);
    let a = node(&mut adapter, "A", NodeKind::Geometry);
    adapter.execute_group(key("test.selection"), &[
        C::SelectAll, C::CreateSelectionSet { name: "Saved" },
        C::SetSelectionLocked { locked: true },
    ]).unwrap();
    assert_eq!(adapter.summary().selection_count, 1);
    assert!(adapter.summary().selection_locked);
    assert!(adapter.node_rows(SelectionQuery::All).unwrap()[0].selected);
    assert!(adapter.state().selection_set("Saved").unwrap().contains(&a));
    let clear = C::ClearSelection;
    assert_eq!(adapter.execute(clear), Err(HistoryError::Rejected {
        index: 0, command: clear.key(), source: SceneError::SelectionLocked,
    }));
    adapter.undo();
    assert_eq!(adapter.summary().selection_count, 0);
    assert!(!adapter.summary().selection_locked);
    assert!(adapter.state().selection_set("Saved").is_none());
}

#[test]
fn capacity_and_clear_history_do_not_change_live_scene() {
    let mut adapter = adapter(0);
    node(&mut adapter, "A", NodeKind::Geometry);
    assert_eq!(adapter.undo(), None);
    adapter.set_history_capacity(2);
    assert_eq!(adapter.history_capacity(), 2);
    node(&mut adapter, "B", NodeKind::Geometry);
    assert!(adapter.summary().undo_key.is_some());
    let before = adapter.state().clone();
    adapter.clear_history();
    assert_eq!(adapter.state(), &before);
    assert_eq!(adapter.summary().undo_key, None);
    assert_eq!(adapter.summary().redo_key, None);
}

#[test]
fn category_labels_have_spanish_translation_without_theme_key_collision() {
    for kind in NodeKind::ALL {
        let english = node_kind_text(Locale::En, kind);
        assert!(Locale::Es.has_translation(english), "{english}");
        assert!(!node_kind_text(Locale::Es, kind).is_empty());
    }
    assert_eq!(node_kind_text(Locale::Es, NodeKind::Light), "Luces");
    assert_eq!(node_kind_text(Locale::Es, NodeKind::Empty), "Nodo vacío");
}

#[test]
fn typed_scene_and_core_errors_have_translated_labels() {
    let n = NodeId::from_raw(1).unwrap();
    let l = LayerId::from_raw(1).unwrap();
    let errors = [
        SceneError::InvalidName, SceneError::NodeNotFound(n), SceneError::DuplicateNode(n),
        SceneError::HierarchyCycle(n), SceneError::NodeHasChildren(n),
        SceneError::LayerNotFound(l), SceneError::DuplicateLayer(l), SceneError::DuplicateLayerName,
        SceneError::DefaultLayerProtected, SceneError::CurrentLayerProtected, SceneError::LayerNotEmpty(l),
        SceneError::SelectionLocked, SceneError::NodeNotSelectable(n), SceneError::SelectionSetNotFound,
        SceneError::DuplicateSelectionSetName,
    ];
    for error in errors {
        let english = scene_error_text(Locale::En, error);
        assert!(Locale::Es.has_translation(english), "{english}");
        assert_ne!(scene_error_text(Locale::Es, error), english);
    }
    for error in [
        CoreError::NonFiniteInput, CoreError::NonFiniteResult, CoreError::DivisionByZero,
        CoreError::ZeroLength, CoreError::IdExhausted, CoreError::SingularMatrix,
        CoreError::NonAffineMatrix, CoreError::InvalidBounds, CoreError::InvalidInterpolation,
    ] {
        for wrapped in [SceneError::Identity(error), SceneError::Math(error)] {
            let english = scene_error_text(Locale::En, wrapped);
            assert!(Locale::Es.has_translation(english), "{english}");
            assert_ne!(scene_error_text(Locale::Es, wrapped), english);
        }
    }
}

#[test]
fn history_error_label_uses_one_based_position_and_preserves_diagnostic() {
    let command = C::ClearSelection.key();
    let error = HistoryError::Rejected { index: 2, command, source: SceneError::SelectionLocked };
    assert_eq!(history_error_text(Locale::En, &error), "Scene command rejected (Operation number 3): Scene selection is locked");
    assert_eq!(history_error_text(Locale::Es, &error), "Comando de escena rechazado (Número de operación 3): La selección de escena está bloqueada");
    assert_eq!(history_error_text(Locale::Es, &HistoryError::EmptyTransaction), "Transacción de escena vacía");
    assert_eq!(error.code(), "core.history.command_rejected");
}


#[test]
fn scene_audit_large_document_projections_and_history_agree() {
    let mut scene = adapter(64);
    let layer_id = layer(&mut scene, "Large");
    scene.execute(C::SetCurrentLayer { id: layer_id }).unwrap();
    let names: Vec<_> = (0..256).map(|i| format!("Node{i:03}")).collect();
    let create: Vec<_> = names.iter().map(|name| C::CreateNode {
        name, kind: NodeKind::Geometry, transform: Transform::IDENTITY,
    }).collect();
    let outcomes = scene.execute_group(key("maxcraft.audit.create_nodes"), &create).unwrap();
    let ids: Vec<_> = outcomes.into_iter().map(|outcome| match outcome {
        Outcome::NodeCreated(id) => id,
        _ => panic!("expected node identity"),
    }).collect();
    let links: Vec<_> = ids.windows(2).map(|pair| C::SetParent { id: pair[1], parent: Some(pair[0]) }).collect();
    scene.execute_group(key("maxcraft.audit.link_nodes"), &links).unwrap();
    scene.execute(C::SelectAll).unwrap();
    scene.execute(C::CreateSelectionSet { name: "All nodes" }).unwrap();
    let before = scene.state().clone();
    assert_eq!(scene.summary().node_count, 256);
    assert_eq!(scene.summary().selection_count, 256);
    assert_eq!(scene.layer_rows().iter().find(|row| row.id == layer_id).unwrap().node_count, 256);
    let rows = scene.node_rows(SelectionQuery::All).unwrap();
    assert!(rows.iter().all(|row| row.selected && row.selectable));
    assert_eq!(scene.state().descendants(ids[0]).unwrap().len(), 255);
    scene.execute(C::SetLayerProperties { id: layer_id, properties: LayerProperties {
        hidden: true, ..Default::default()
    }}).unwrap();
    assert_eq!(scene.summary().selection_count, 0);
    assert!(scene.node_rows(SelectionQuery::All).unwrap().iter().all(|row| row.effective.hidden && !row.selectable && !row.selected));
    assert_eq!(scene.state().selection_set("All nodes").unwrap().len(), 256);
    scene.undo();
    assert_eq!(scene.state(), &before);
    scene.redo();
    assert_eq!(scene.summary().selection_count, 0);
}

#[test]
fn scene_audit_group_rollback_and_capacity_keep_authoritative_state() {
    let mut scene = adapter(2);
    let a = node(&mut scene, "A", NodeKind::Geometry);
    let b = node(&mut scene, "B", NodeKind::Geometry);
    scene.execute(C::SetParent { id: b, parent: Some(a) }).unwrap();
    let before = scene.state().clone();
    let summary = scene.summary();
    let result = scene.execute_group(key("maxcraft.audit.invalid"), &[
        C::RenameNode { id: b, name: "Changed" },
        C::SetParent { id: a, parent: Some(b) },
    ]);
    assert!(result.is_err());
    assert_eq!(scene.state(), &before);
    assert_eq!(scene.summary(), summary);
    assert!(scene.undo().is_some());
    assert!(scene.undo().is_some());
    assert!(scene.undo().is_none());
    assert_eq!(scene.summary().node_count, 1);
    assert!(scene.redo().is_some());
    assert!(scene.redo().is_some());
    assert_eq!(scene.state(), &before);
}
