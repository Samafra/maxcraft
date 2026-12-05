//! Public transactional scene API, including history and identity ownership.
use maxcraft_core::{CommandKey, HistoryError, LayerId, NodeId, Quaternion, SceneId, Transform, Vec3};
use maxcraft_scene::{
    LayerProperties, NameMatch, NodeKind, NodeProperties, ObjectColor, Scene, SceneCommand as C,
    SceneCommandOutcome as Outcome, SceneError, SceneHistory, SelectionFilter, SelectionMode,
    SelectionQuery,
};
use std::collections::BTreeSet;

fn scene() -> Scene {
    Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap()
}

fn key(name: &'static str) -> CommandKey {
    CommandKey::new(name).unwrap()
}

fn create_node(name: &str) -> C<'_> {
    C::CreateNode { name, kind: NodeKind::Geometry, transform: Transform::IDENTITY }
}

fn create_layer(name: &str) -> C<'_> {
    C::CreateLayer { name, properties: LayerProperties::default() }
}

fn node(history: &mut SceneHistory, name: &str) -> NodeId {
    let Outcome::NodeCreated(id) = history.execute(create_node(name)).unwrap() else {
        panic!("expected node identity");
    };
    id
}

fn layer(history: &mut SceneHistory, name: &str) -> LayerId {
    let Outcome::LayerCreated(id) = history.execute(create_layer(name)).unwrap() else {
        panic!("expected layer identity");
    };
    id
}

fn rejected(index: usize, command: C<'_>, source: SceneError) -> HistoryError<SceneError> {
    HistoryError::Rejected { index, command: command.key(), source }
}

#[test]
fn session_consumes_document_with_original_state_and_allocators() {
    let mut scene = scene();
    let a = scene.create_node("A", NodeKind::Empty, Transform::IDENTITY).unwrap();
    let b = scene.create_layer("L", LayerProperties::default()).unwrap();
    scene.set_current_layer(b).unwrap();
    scene.select_all().unwrap();
    scene.create_selection_set("Saved").unwrap();
    let before = scene.state().clone();
    let mut history = scene.into_history(8);
    assert_eq!(history.state(), &before);
    assert_eq!(history.capacity(), 8);
    assert_eq!(history.next_node_raw(), Some(2));
    assert_eq!(history.next_layer_raw(), Some(3));
    assert_eq!(history.undo_len(), 0);
    assert_eq!(history.redo_len(), 0);
    assert!(!history.can_undo() && !history.can_redo());
    assert_eq!(history.undo_key(), None);
    assert_eq!(history.redo_key(), None);
    assert_eq!(history.undo(), None);
    assert_eq!(history.redo(), None);
    assert!(history.state().is_selected(a));
    let new = node(&mut history, "New");
    assert_eq!(history.state().node(new).unwrap().layer(), b);
}

#[test]
fn create_undo_redo_restores_same_identity_and_exact_state() {
    let mut history = scene().into_history(8);
    let initial = history.state().clone();
    let id = node(&mut history, "A");
    let created = history.state().clone();
    let command = create_node("A").key();
    assert_eq!(history.undo_key(), Some(command));
    assert_eq!(history.undo(), Some(command));
    assert_eq!(history.state(), &initial);
    assert_eq!(history.next_node_raw(), Some(2));
    assert_eq!(history.redo_key(), Some(command));
    assert_eq!(history.redo(), Some(command));
    assert_eq!(history.state(), &created);
    assert!(history.state().node(id).is_some());
    assert_eq!(history.next_node_raw(), Some(2));
}

#[test]
fn new_branch_after_undo_never_reuses_node_or_layer_id() {
    let mut history = scene().into_history(8);
    let old_node = node(&mut history, "Old");
    let old_layer = layer(&mut history, "Old layer");
    history.undo();
    history.undo();
    let new_node = node(&mut history, "New");
    let new_layer = layer(&mut history, "New layer");
    assert_eq!(new_node.get(), old_node.get() + 1);
    assert_eq!(new_layer.get(), old_layer.get() + 1);
    assert!(!history.can_redo());
    assert!(history.state().node(old_node).is_none());
    assert!(history.state().layer(old_layer).is_none());
}

#[test]
fn transforms_and_names_restore_exact_values() {
    let mut history = scene().into_history(8);
    let id = node(&mut history, "A");
    let before = history.state().clone();
    let t = Transform::new(
        Vec3::new(0.1, 0.2, 0.3).unwrap(),
        Quaternion::from_axis_angle(Vec3::Z, 0.7).unwrap(),
        Vec3::new(-1.0, 0.0, 2.0).unwrap(),
    );
    let group = key("test.edit");
    assert_eq!(history.execute_group(group, &[
        C::RenameScene { name: "Renamed scene" },
        C::RenameNode { id, name: "Renamed node" },
        C::SetNodeTransform { id, transform: t },
        C::SetNodeKind { id, kind: NodeKind::Helper },
    ]).unwrap(), vec![Outcome::Applied; 4]);
    let after = history.state().clone();
    assert_eq!(after.name(), "Renamed scene");
    assert_eq!(after.node(id).unwrap().name(), "Renamed node");
    assert_eq!(after.node(id).unwrap().local_transform(), t);
    assert_eq!(after.node(id).unwrap().kind(), NodeKind::Helper);
    assert_eq!(history.undo(), Some(group));
    assert_eq!(history.state(), &before);
    assert_eq!(history.redo(), Some(group));
    assert_eq!(history.state(), &after);
}

#[test]
fn group_creation_is_one_entry_and_queries_see_candidate_nodes() {
    let mut history = scene().into_history(8);
    let group = key("test.create_group");
    let before = history.state().clone();
    let outcomes = history.execute_group(group, &[
        create_node("New A"), create_layer("Layer"), create_node("New B"),
        C::SelectQuery { mode: SelectionMode::Replace, query: SelectionQuery::Name { text: "New", matching: NameMatch::Contains } },
        C::CreateSelectionSet { name: "Created" },
    ]).unwrap();
    let a = NodeId::from_raw(1).unwrap();
    let b = NodeId::from_raw(2).unwrap();
    let l = LayerId::from_raw(2).unwrap();
    assert_eq!(outcomes, vec![Outcome::NodeCreated(a), Outcome::LayerCreated(l), Outcome::NodeCreated(b), Outcome::Applied, Outcome::Applied]);
    let after = history.state().clone();
    assert_eq!(after.selection_set("Created"), Some(&BTreeSet::from([a,b])));
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.undo(), Some(group));
    assert_eq!(history.state(), &before);
    assert_eq!(history.redo(), Some(group));
    assert_eq!(history.state(), &after);
}

#[test]
fn failed_group_preserves_state_both_stacks_and_consumes_reserved_ids() {
    let mut history = scene().into_history(8);
    let id = node(&mut history, "Existing");
    history.execute(C::RenameNode { id, name: "Redo name" }).unwrap();
    history.undo();
    let before = history.state().clone();
    let undo = history.undo_key();
    let redo = history.redo_key();
    let bad = C::SetParent { id, parent: Some(id) };
    assert_eq!(history.execute_group(key("test.fail"), &[
        create_node("Temporary"),
        create_layer("Temporary layer"),
        C::RenameNode { id, name: "Temporary name" },
        bad,
        create_node("Never applied"),
    ]), Err(rejected(3, bad, SceneError::HierarchyCycle(id))));
    assert_eq!(history.state(), &before);
    assert_eq!((history.undo_len(), history.redo_len()), (1, 1));
    assert_eq!(history.undo_key(), undo);
    assert_eq!(history.redo_key(), redo);
    assert_eq!(history.next_node_raw(), Some(4));
    assert_eq!(history.next_layer_raw(), Some(3));
    history.redo();
    assert_eq!(history.state().node(id).unwrap().name(), "Redo name");
    assert_eq!(node(&mut history, "New").get(), 4);
    assert_eq!(layer(&mut history, "New layer").get(), 3);
}

#[test]
fn failed_creations_consume_ids_without_creating_entities() {
    let mut history = scene().into_history(8);
    let before = history.state().clone();
    let bad = create_node(" ");
    assert_eq!(history.execute(bad), Err(rejected(0, bad, SceneError::InvalidName)));
    let duplicate = create_layer("0");
    assert_eq!(history.execute(duplicate), Err(rejected(0, duplicate, SceneError::DuplicateLayerName)));
    assert_eq!(history.state(), &before);
    assert_eq!(history.next_node_raw(), Some(2));
    assert_eq!(history.next_layer_raw(), Some(3));
    assert!(!history.can_undo() && !history.can_redo());
    assert_eq!(node(&mut history, "Valid").get(), 2);
    assert_eq!(layer(&mut history, "Valid layer").get(), 3);
}

#[test]
fn empty_group_does_not_change_history_or_allocator() {
    let mut history = scene().into_history(8);
    node(&mut history, "A");
    history.undo();
    let before = history.state().clone();
    assert_eq!(history.execute_group(key("test.empty"), &[]), Err(HistoryError::EmptyTransaction));
    assert_eq!(history.state(), &before);
    assert_eq!(history.next_node_raw(), Some(2));
    assert_eq!(history.next_layer_raw(), Some(2));
    assert_eq!(history.redo_len(), 1);
}

#[test]
fn hierarchy_edits_are_reversible_and_cycles_are_rejected() {
    let mut history = scene().into_history(8);
    let a = node(&mut history, "A");
    let b = node(&mut history, "B");
    let before = history.state().clone();
    let link = C::SetParent { id: b, parent: Some(a) };
    history.execute(link).unwrap();
    let linked = history.state().clone();
    let bad = C::SetParent { id: a, parent: Some(b) };
    assert_eq!(history.execute(bad), Err(rejected(0, bad, SceneError::HierarchyCycle(a))));
    assert_eq!(history.state(), &linked);
    history.undo();
    assert_eq!(history.state(), &before);
    history.redo();
    assert_eq!(history.state(), &linked);
    history.execute(C::SetParent { id: b, parent: None }).unwrap();
    assert_eq!(history.state().node(b).unwrap().parent(), None);
    history.undo();
    assert_eq!(history.state(), &linked);
}

#[test]
fn deleting_subtree_restores_links_layers_selection_and_named_sets() {
    let mut history = scene().into_history(16);
    let a = node(&mut history, "A");
    let b = node(&mut history, "B");
    let l = layer(&mut history, "L");
    history.execute_group(key("test.setup"), &[
        C::SetParent { id: b, parent: Some(a) },
        C::SetNodeLayer { node: b, layer: l },
        C::SelectAll, C::CreateSelectionSet { name: "Both" },
        C::SetSelectionLocked { locked: true },
    ]).unwrap();
    let before = history.state().clone();
    let bad = C::RemoveNode { id: a };
    assert_eq!(history.execute(bad), Err(rejected(0, bad, SceneError::NodeHasChildren(a))));
    history.execute(C::RemoveSubtree { id: a }).unwrap();
    let after = history.state().clone();
    assert!(after.is_empty());
    assert_eq!(after.selection_count(), 0);
    assert_eq!(after.selection_set("Both"), Some(&BTreeSet::new()));
    assert_eq!(after.layer_count(), 2);
    history.undo();
    assert_eq!(history.state(), &before);
    history.redo();
    assert_eq!(history.state(), &after);
    assert_eq!(history.next_node_raw(), Some(3));
}

#[test]
fn leaf_delete_and_clear_nodes_are_reversible() {
    let mut history = scene().into_history(8);
    let a = node(&mut history, "A");
    let b = node(&mut history, "B");
    history.execute(C::SelectAll).unwrap();
    let before = history.state().clone();
    history.execute(C::RemoveNode { id: a }).unwrap();
    let leaf = history.state().clone();
    assert!(leaf.node(a).is_none() && leaf.node(b).is_some());
    history.execute(C::ClearNodes).unwrap();
    assert!(history.state().is_empty());
    history.undo();
    assert_eq!(history.state(), &leaf);
    history.undo();
    assert_eq!(history.state(), &before);
    assert_eq!(history.next_node_raw(), Some(3));
}

#[test]
fn layer_edits_and_color_resolution_are_reversible() {
    let mut history = scene().into_history(8);
    let id = node(&mut history, "A");
    let l = layer(&mut history, "L");
    history.execute(C::SelectAll).unwrap();
    let before = history.state().clone();
    let red = ObjectColor::new(255, 0, 0);
    let blue = ObjectColor::new(0, 0, 255);
    history.execute_group(key("test.layers"), &[
        C::RenameLayer { id: l, name: "Renamed" },
        C::SetCurrentLayer { id: l },
        C::SetLayerProperties { id: l, properties: LayerProperties { hidden: true, frozen: false, color: red } },
        C::SetNodeLayer { node: id, layer: l },
        C::SetNodeProperties { id, properties: NodeProperties { hidden: false, frozen: true, color: Some(blue) } },
    ]).unwrap();
    let after = history.state().clone();
    let effective = after.effective_properties(id).unwrap();
    assert!(effective.hidden && effective.frozen);
    assert_eq!(effective.color, blue);
    assert_eq!(after.current_layer(), l);
    assert_eq!(after.selection_count(), 0);
    history.undo();
    assert_eq!(history.state(), &before);
    history.redo();
    assert_eq!(history.state(), &after);
}

#[test]
fn layer_removal_protections_and_restore() {
    let mut history = scene().into_history(8);
    let id = node(&mut history, "A");
    let l = layer(&mut history, "L");
    let default = history.state().default_layer();
    let protected = C::RemoveLayer { id: default };
    assert_eq!(history.execute(protected), Err(rejected(0, protected, SceneError::DefaultLayerProtected)));
    history.execute(C::SetCurrentLayer { id: l }).unwrap();
    let remove = C::RemoveLayer { id: l };
    assert_eq!(history.execute(remove), Err(rejected(0, remove, SceneError::CurrentLayerProtected)));
    history.execute(C::SetCurrentLayer { id: default }).unwrap();
    history.execute(C::SetNodeLayer { node: id, layer: l }).unwrap();
    assert_eq!(history.execute(remove), Err(rejected(0, remove, SceneError::LayerNotEmpty(l))));
    history.execute(C::SetNodeLayer { node: id, layer: default }).unwrap();
    let before = history.state().clone();
    history.execute(remove).unwrap();
    assert!(history.state().layer(l).is_none());
    history.undo();
    assert_eq!(history.state(), &before);
    assert_eq!(history.next_layer_raw(), Some(3));
}

#[test]
fn selection_commands_restore_filter_lock_and_membership() {
    let mut history = scene().into_history(12);
    let a = node(&mut history, "A");
    let Outcome::NodeCreated(b) = history.execute(C::CreateNode {
        name: "Camera", kind: NodeKind::Camera, transform: Transform::IDENTITY
    }).unwrap() else { panic!("expected node"); };
    let before = history.state().clone();
    history.execute(C::SelectNodes { mode: SelectionMode::Replace, ids: &[a] }).unwrap();
    history.execute(C::InvertSelection).unwrap();
    assert!(history.state().is_selected(b));
    history.execute(C::ClearSelection).unwrap();
    history.execute(C::SetSelectionFilter { filter: SelectionFilter::Kind(NodeKind::Camera) }).unwrap();
    history.execute(C::SelectAll).unwrap();
    history.execute(C::SetSelectionLocked { locked: true }).unwrap();
    let locked = history.state().clone();
    let bad = C::ClearSelection;
    assert_eq!(history.execute(bad), Err(rejected(0, bad, SceneError::SelectionLocked)));
    assert_eq!(history.state(), &locked);
    for _ in 0..6 { assert!(history.undo().is_some()); }
    assert_eq!(history.state(), &before);
    for _ in 0..6 { assert!(history.redo().is_some()); }
    assert_eq!(history.state(), &locked);
}

#[test]
fn named_set_crud_and_recall_are_reversible() {
    let mut history = scene().into_history(16);
    let a = node(&mut history, "A");
    let b = node(&mut history, "B");
    history.execute(C::SelectNodes { mode: SelectionMode::Replace, ids: &[a] }).unwrap();
    let before = history.state().clone();
    history.execute_group(key("test.sets"), &[
        C::CreateSelectionSet { name: "Saved" },
        C::SelectNodes { mode: SelectionMode::Replace, ids: &[b] },
        C::UpdateSelectionSet { name: "Saved" },
        C::RenameSelectionSet { name: "Saved", new_name: "New" },
        C::ClearSelection,
        C::RecallSelectionSet { name: "New", mode: SelectionMode::Replace },
    ]).unwrap();
    let saved = history.state().clone();
    assert_eq!(saved.selection_set("New"), Some(&BTreeSet::from([b])));
    assert!(saved.is_selected(b));
    history.execute(C::RemoveSelectionSet { name: "New" }).unwrap();
    history.undo();
    assert_eq!(history.state(), &saved);
    history.undo();
    assert_eq!(history.state(), &before);
    history.redo();
    assert_eq!(history.state(), &saved);
}

#[test]
fn zero_capacity_and_resize_follow_core_contract() {
    let mut history = scene().into_history(0);
    node(&mut history, "A");
    assert_eq!(history.undo(), None);
    assert_eq!(history.redo(), None);
    history.set_capacity(2);
    node(&mut history, "B");
    node(&mut history, "C");
    node(&mut history, "D");
    assert_eq!(history.undo_len(), 2);
    history.undo();
    assert_eq!(history.state().node_count(), 3);
    history.set_capacity(1);
    assert_eq!((history.undo_len(), history.redo_len()), (0,1));
    history.redo();
    assert_eq!(history.state().node_count(), 4);
    history.clear_history();
    assert!(!history.can_undo() && !history.can_redo());
    assert_eq!(history.next_node_raw(), Some(5));
}

#[test]
fn successful_no_op_is_recorded_and_invalidates_redo() {
    let mut history = scene().into_history(8);
    node(&mut history, "A");
    history.undo();
    let before = history.state().clone();
    history.execute(C::ClearSelection).unwrap();
    assert_eq!(history.state(), &before);
    assert_eq!(history.undo_len(), 1);
    assert!(!history.can_redo());
}

#[test]
fn into_scene_preserves_high_water_even_after_undo() {
    let mut history = scene().into_history(8);
    node(&mut history, "A");
    layer(&mut history, "L");
    history.undo();
    history.undo();
    let mut scene = history.into_scene();
    assert!(scene.state().is_empty());
    assert_eq!(scene.state().layer_count(), 1);
    assert_eq!(scene.create_node("B", NodeKind::Empty, Transform::IDENTITY).unwrap().get(), 2);
    assert_eq!(scene.create_layer("M", LayerProperties::default()).unwrap().get(), 3);
    let history = SceneHistory::new(scene, 8);
    assert!(!history.can_undo());
    assert_eq!(history.next_node_raw(), Some(3));
    assert_eq!(history.next_layer_raw(), Some(4));
}

#[test]
fn command_keys_are_distinct_and_stable_for_all_requests() {
    let n = NodeId::from_raw(1).unwrap();
    let l = LayerId::from_raw(1).unwrap();
    let commands = [
        C::RenameScene { name: "Scene" }, create_node("A"),
        C::RenameNode { id: n, name: "B" }, C::SetNodeTransform { id: n, transform: Transform::IDENTITY },
        C::SetNodeKind { id: n, kind: NodeKind::Empty }, C::SetParent { id: n, parent: None },
        C::RemoveNode { id: n }, C::RemoveSubtree { id: n }, C::ClearNodes,
        create_layer("L"), C::RenameLayer { id: l, name: "L" }, C::SetCurrentLayer { id: l },
        C::SetLayerProperties { id: l, properties: LayerProperties::default() },
        C::SetNodeLayer { node: n, layer: l }, C::SetNodeProperties { id: n, properties: NodeProperties::default() },
        C::RemoveLayer { id: l }, C::SetSelectionLocked { locked: true },
        C::SetSelectionFilter { filter: SelectionFilter::All },
        C::SelectNodes { mode: SelectionMode::Add, ids: &[n] },
        C::SelectQuery { mode: SelectionMode::Add, query: SelectionQuery::All },
        C::SelectAll, C::InvertSelection, C::ClearSelection,
        C::CreateSelectionSet { name: "A" }, C::UpdateSelectionSet { name: "A" },
        C::RenameSelectionSet { name: "A", new_name: "B" }, C::RemoveSelectionSet { name: "B" },
        C::RecallSelectionSet { name: "B", mode: SelectionMode::Replace },
    ];
    let keys: BTreeSet<_> = commands.iter().map(C::key).collect();
    assert_eq!(keys.len(), 28);
    assert!(keys.iter().all(|key| key.as_str().starts_with("maxcraft.scene.")));
    assert_eq!(create_node("A").key().as_str(), "maxcraft.scene.create_node");
}
