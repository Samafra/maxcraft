//! Exercise the public selection API and its scene invariants.
use maxcraft_core::{LayerId, NodeId, SceneId, Transform};
use maxcraft_scene::{
    LayerProperties, NameMatch, NodeKind, NodeProperties, Scene, SceneError,
    SelectionFilter, SelectionMode, SelectionQuery, MAX_NAME_CHARS,
};
use std::collections::BTreeSet;

fn scene() -> Scene {
    Scene::new(SceneId::from_raw(1).unwrap(), "Selection").unwrap()
}

fn node(scene: &mut Scene, name: &str, kind: NodeKind) -> NodeId {
    scene.create_node(name, kind, Transform::IDENTITY).unwrap()
}

fn geometry(scene: &mut Scene, name: &str) -> NodeId {
    node(scene, name, NodeKind::Geometry)
}

fn selected(scene: &Scene) -> Vec<NodeId> {
    scene.state().selected_nodes().collect()
}

#[test]
fn empty_scene_has_unlocked_unfiltered_empty_selection() {
    let mut scene = scene();
    assert_eq!(scene.state().selection_filter(), SelectionFilter::All);
    assert!(!scene.state().selection_locked());
    assert_eq!(scene.state().selection_count(), 0);
    assert_eq!(scene.state().selection_sets().len(), 0);
    scene.select_all().unwrap();
    scene.invert_selection().unwrap();
    scene.clear_selection().unwrap();
    assert!(selected(&scene).is_empty());
}

#[test]
fn explicit_selection_modes_deduplicate_and_sort_ids() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    let c = geometry(&mut scene, "C");
    scene.select_nodes(SelectionMode::Replace, &[b, a, b]).unwrap();
    assert_eq!(selected(&scene), vec![a, b]);
    assert_eq!(scene.state().selection_count(), 2);
    assert!(scene.state().is_selected(a));
    assert_eq!(scene.state().selected_nodes().next_back(), Some(b));
    scene.select_nodes(SelectionMode::Add, &[c, b]).unwrap();
    assert_eq!(selected(&scene), vec![a, b, c]);
    scene.select_nodes(SelectionMode::Remove, &[a, a]).unwrap();
    assert_eq!(selected(&scene), vec![b, c]);
    scene.select_nodes(SelectionMode::Toggle, &[b, a, a]).unwrap();
    assert_eq!(selected(&scene), vec![a, c]);
    scene.clear_selection().unwrap();
    assert!(selected(&scene).is_empty());
}

#[test]
fn missing_explicit_ids_reject_entire_batch() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    let missing = NodeId::from_raw(999).unwrap();
    scene.select_nodes(SelectionMode::Replace, &[a]).unwrap();
    let before = scene.state().clone();
    for mode in [SelectionMode::Replace, SelectionMode::Add, SelectionMode::Remove, SelectionMode::Toggle] {
        assert_eq!(scene.select_nodes(mode, &[b, missing]), Err(SceneError::NodeNotFound(missing)));
        assert_eq!(scene.state(), &before);
    }
    assert_eq!(scene.state().is_selectable(missing), Err(SceneError::NodeNotFound(missing)));
    assert!(!scene.state().is_selected(missing));
}

#[test]
fn ineligible_explicit_ids_reject_entire_batch() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    let c = geometry(&mut scene, "C");
    scene.set_node_properties(c, NodeProperties { hidden: true, ..NodeProperties::default() }).unwrap();
    scene.select_nodes(SelectionMode::Replace, &[a]).unwrap();
    let before = scene.state().clone();
    for mode in [SelectionMode::Replace, SelectionMode::Add, SelectionMode::Toggle] {
        assert_eq!(scene.select_nodes(mode, &[b, c]), Err(SceneError::NodeNotSelectable(c)));
        assert_eq!(scene.state(), &before);
    }
    scene.select_nodes(SelectionMode::Remove, &[a, c]).unwrap();
    assert!(selected(&scene).is_empty());
}

#[test]
fn select_all_and_invert_only_use_eligible_nodes() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    let c = geometry(&mut scene, "C");
    let d = geometry(&mut scene, "D");
    scene.set_node_properties(c, NodeProperties { hidden: true, ..NodeProperties::default() }).unwrap();
    scene.set_node_properties(d, NodeProperties { frozen: true, ..NodeProperties::default() }).unwrap();
    scene.select_all().unwrap();
    assert_eq!(selected(&scene), vec![a, b]);
    scene.invert_selection().unwrap();
    assert!(selected(&scene).is_empty());
    scene.select_nodes(SelectionMode::Add, &[b]).unwrap();
    scene.invert_selection().unwrap();
    assert_eq!(selected(&scene), vec![a]);
}

#[test]
fn category_filter_prunes_but_does_not_restore_selection() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = node(&mut scene, "Camera", NodeKind::Camera);
    scene.select_all().unwrap();
    scene.set_selection_filter(SelectionFilter::Kind(NodeKind::Camera)).unwrap();
    assert_eq!(selected(&scene), vec![b]);
    assert!(!scene.state().is_selectable(a).unwrap());
    assert!(scene.state().is_selectable(b).unwrap());
    assert_eq!(scene.select_nodes(SelectionMode::Add, &[a]), Err(SceneError::NodeNotSelectable(a)));
    scene.set_selection_filter(SelectionFilter::All).unwrap();
    assert_eq!(selected(&scene), vec![b]);
    scene.select_all().unwrap();
    assert_eq!(selected(&scene), vec![a, b]);
}

#[test]
fn all_categories_can_be_filtered_individually() {
    let mut scene = scene();
    let ids: Vec<_> = NodeKind::ALL.into_iter().map(|kind| node(&mut scene, kind.code(), kind)).collect();
    for (kind, id) in NodeKind::ALL.into_iter().zip(ids) {
        scene.set_selection_filter(SelectionFilter::Kind(kind)).unwrap();
        scene.select_all().unwrap();
        assert_eq!(selected(&scene), vec![id]);
    }
}

#[test]
fn changing_category_reconciles_selection_even_when_locked() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    scene.set_selection_filter(SelectionFilter::Kind(NodeKind::Geometry)).unwrap();
    scene.select_all().unwrap();
    scene.set_selection_locked(true);
    scene.set_node_kind(a, NodeKind::Camera).unwrap();
    assert!(selected(&scene).is_empty());
    assert!(scene.state().selection_locked());
    scene.set_node_kind(a, NodeKind::Geometry).unwrap();
    assert!(selected(&scene).is_empty());
}

#[test]
fn individual_hide_and_freeze_prune_selection_without_reselecting() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    scene.select_all().unwrap();
    scene.set_node_properties(a, NodeProperties { hidden: true, ..NodeProperties::default() }).unwrap();
    assert_eq!(selected(&scene), vec![b]);
    scene.set_node_properties(b, NodeProperties { frozen: true, ..NodeProperties::default() }).unwrap();
    assert!(selected(&scene).is_empty());
    scene.set_node_properties(a, NodeProperties::default()).unwrap();
    scene.set_node_properties(b, NodeProperties::default()).unwrap();
    assert!(selected(&scene).is_empty());
    scene.select_all().unwrap();
    assert_eq!(selected(&scene), vec![a, b]);
}

#[test]
fn layer_hide_freeze_and_membership_reconcile_selection() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    let layer = scene.create_layer("Layer", LayerProperties::default()).unwrap();
    scene.set_node_layer(a, layer).unwrap();
    scene.select_all().unwrap();
    scene.set_selection_locked(true);
    scene.set_layer_properties(layer, LayerProperties { hidden: true, ..LayerProperties::default() }).unwrap();
    assert_eq!(selected(&scene), vec![b]);
    scene.set_layer_properties(layer, LayerProperties { frozen: true, ..LayerProperties::default() }).unwrap();
    scene.set_node_layer(b, layer).unwrap();
    assert!(selected(&scene).is_empty());
    scene.set_layer_properties(layer, LayerProperties::default()).unwrap();
    assert!(selected(&scene).is_empty());
    scene.set_selection_locked(false);
    scene.select_all().unwrap();
    assert_eq!(selected(&scene), vec![a, b]);
}

#[test]
fn lock_rejects_all_explicit_selection_changes_but_not_queries() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    scene.select_all().unwrap();
    scene.create_selection_set("Saved").unwrap();
    scene.set_selection_locked(true);
    let before = scene.state().clone();
    for mode in [SelectionMode::Replace, SelectionMode::Add, SelectionMode::Remove, SelectionMode::Toggle] {
        assert_eq!(scene.select_nodes(mode, &[a]), Err(SceneError::SelectionLocked));
        assert_eq!(scene.select_query(mode, SelectionQuery::All), Err(SceneError::SelectionLocked));
        assert_eq!(scene.recall_selection_set("Saved", mode), Err(SceneError::SelectionLocked));
    }
    assert_eq!(scene.clear_selection(), Err(SceneError::SelectionLocked));
    assert_eq!(scene.select_all(), Err(SceneError::SelectionLocked));
    assert_eq!(scene.invert_selection(), Err(SceneError::SelectionLocked));
    assert_eq!(scene.set_selection_filter(SelectionFilter::All), Err(SceneError::SelectionLocked));
    assert_eq!(scene.state(), &before);
    assert!(scene.state().is_selectable(a).unwrap());
    assert_eq!(scene.state().query_nodes(SelectionQuery::All).unwrap(), vec![a]);
    scene.set_selection_locked(false);
    scene.clear_selection().unwrap();
    assert!(selected(&scene).is_empty());
}

#[test]
fn name_queries_support_exact_substring_and_unicode_lowercase() {
    let mut scene = scene();
    let a = geometry(&mut scene, "Cámara001");
    let b = node(&mut scene, "CÁMARA002", NodeKind::Camera);
    let c = geometry(&mut scene, "Cámara001");
    let q = |text, matching| SelectionQuery::Name { text, matching };
    assert_eq!(scene.state().query_nodes(q("Cámara001", NameMatch::Exact)).unwrap(), vec![a, c]);
    assert_eq!(scene.state().query_nodes(q("Cámara", NameMatch::Contains)).unwrap(), vec![a, c]);
    assert_eq!(scene.state().query_nodes(q("cámara", NameMatch::ContainsIgnoreCase)).unwrap(), vec![a, b, c]);
    assert!(scene.state().query_nodes(q("", NameMatch::Exact)).unwrap().is_empty());
    assert_eq!(scene.state().query_nodes(q("", NameMatch::Contains)).unwrap(), vec![a, b, c]);
}

#[test]
fn name_query_selection_filters_matches_without_filtering_raw_query() {
    let mut scene = scene();
    let a = geometry(&mut scene, "Object");
    let b = node(&mut scene, "Object", NodeKind::Camera);
    let c = geometry(&mut scene, "Object");
    scene.set_node_properties(c, NodeProperties { frozen: true, ..NodeProperties::default() }).unwrap();
    scene.set_selection_filter(SelectionFilter::Kind(NodeKind::Geometry)).unwrap();
    let query = SelectionQuery::Name { text: "Object", matching: NameMatch::Exact };
    assert_eq!(scene.state().query_nodes(query).unwrap(), vec![a, b, c]);
    scene.select_query(SelectionMode::Replace, query).unwrap();
    assert_eq!(selected(&scene), vec![a]);
    scene.select_query(SelectionMode::Replace, SelectionQuery::Kind(NodeKind::Camera)).unwrap();
    assert!(selected(&scene).is_empty());
}

#[test]
fn layer_queries_and_selection_respect_effective_properties() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    let c = geometry(&mut scene, "C");
    let layer = scene.create_layer("L", LayerProperties::default()).unwrap();
    scene.set_node_layer(b, layer).unwrap();
    scene.set_node_layer(c, layer).unwrap();
    scene.set_node_properties(c, NodeProperties { hidden: true, ..NodeProperties::default() }).unwrap();
    let query = SelectionQuery::Layer(layer);
    assert_eq!(scene.state().query_nodes(query).unwrap(), vec![b, c]);
    scene.select_nodes(SelectionMode::Replace, &[a]).unwrap();
    scene.select_query(SelectionMode::Add, query).unwrap();
    assert_eq!(selected(&scene), vec![a, b]);
    scene.select_query(SelectionMode::Remove, query).unwrap();
    assert_eq!(selected(&scene), vec![a]);
}

#[test]
fn hierarchy_queries_are_sorted_and_skip_ineligible_on_selection() {
    let mut scene = scene();
    let root = geometry(&mut scene, "Root");
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    let c = geometry(&mut scene, "C");
    scene.set_parent(a, Some(root)).unwrap();
    scene.set_parent(b, Some(root)).unwrap();
    scene.set_parent(c, Some(a)).unwrap();
    scene.set_node_properties(a, NodeProperties { hidden: true, ..NodeProperties::default() }).unwrap();
    assert_eq!(scene.state().query_nodes(SelectionQuery::ParentOf(c)).unwrap(), vec![a]);
    assert!(scene.state().query_nodes(SelectionQuery::ParentOf(root)).unwrap().is_empty());
    assert_eq!(scene.state().query_nodes(SelectionQuery::ChildrenOf(root)).unwrap(), vec![a, b]);
    assert_eq!(scene.state().query_nodes(SelectionQuery::AncestorsOf(c)).unwrap(), vec![root, a]);
    assert_eq!(scene.state().query_nodes(SelectionQuery::DescendantsOf(root)).unwrap(), vec![a, b, c]);
    scene.select_query(SelectionMode::Replace, SelectionQuery::DescendantsOf(root)).unwrap();
    assert_eq!(selected(&scene), vec![b, c]);
    scene.select_query(SelectionMode::Replace, SelectionQuery::AncestorsOf(c)).unwrap();
    assert_eq!(selected(&scene), vec![root]);
}

#[test]
fn invalid_queries_preserve_current_selection() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    scene.select_nodes(SelectionMode::Replace, &[a]).unwrap();
    let before = scene.state().clone();
    let missing = NodeId::from_raw(999).unwrap();
    for query in [SelectionQuery::ParentOf(missing), SelectionQuery::ChildrenOf(missing),
        SelectionQuery::AncestorsOf(missing), SelectionQuery::DescendantsOf(missing)] {
        assert_eq!(scene.select_query(SelectionMode::Replace, query), Err(SceneError::NodeNotFound(missing)));
    }
    let layer = LayerId::from_raw(999).unwrap();
    assert_eq!(scene.select_query(SelectionMode::Replace, SelectionQuery::Layer(layer)), Err(SceneError::LayerNotFound(layer)));
    assert_eq!(scene.state(), &before);
}

#[test]
fn named_sets_capture_ids_and_follow_rename_of_nodes() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    scene.select_all().unwrap();
    scene.create_selection_set("  Grupo ñ  ").unwrap();
    scene.clear_selection().unwrap();
    scene.rename_node(a, "Renamed").unwrap();
    assert_eq!(scene.state().selection_set("Grupo ñ"), Some(&BTreeSet::from([a, b])));
    assert!(scene.state().selection_set("  Grupo ñ  ").is_none());
    scene.recall_selection_set("Grupo ñ", SelectionMode::Replace).unwrap();
    assert_eq!(selected(&scene), vec![a, b]);
}

#[test]
fn named_sets_keep_temporarily_ineligible_members_and_recall_later() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = node(&mut scene, "B", NodeKind::Camera);
    scene.select_all().unwrap();
    scene.create_selection_set("Both").unwrap();
    scene.set_node_properties(a, NodeProperties { hidden: true, ..NodeProperties::default() }).unwrap();
    scene.set_selection_filter(SelectionFilter::Kind(NodeKind::Geometry)).unwrap();
    scene.recall_selection_set("Both", SelectionMode::Replace).unwrap();
    assert!(selected(&scene).is_empty());
    assert_eq!(scene.state().selection_set("Both"), Some(&BTreeSet::from([a, b])));
    scene.set_selection_filter(SelectionFilter::All).unwrap();
    scene.set_node_properties(a, NodeProperties::default()).unwrap();
    scene.recall_selection_set("Both", SelectionMode::Add).unwrap();
    assert_eq!(selected(&scene), vec![a, b]);
    scene.recall_selection_set("Both", SelectionMode::Toggle).unwrap();
    assert!(selected(&scene).is_empty());
}

#[test]
fn named_set_crud_and_order_do_not_modify_active_selection() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    let b = geometry(&mut scene, "B");
    scene.select_nodes(SelectionMode::Replace, &[a]).unwrap();
    scene.create_selection_set("Z").unwrap();
    scene.create_selection_set("A").unwrap();
    scene.select_nodes(SelectionMode::Replace, &[b]).unwrap();
    scene.set_selection_locked(true);
    scene.update_selection_set("Z").unwrap();
    scene.rename_selection_set("Z", "M").unwrap();
    scene.rename_selection_set("M", " M ").unwrap();
    assert_eq!(scene.state().selection_sets().map(|(name, _)| name).collect::<Vec<_>>(), vec!["A", "M"]);
    assert_eq!(scene.remove_selection_set("A").unwrap(), BTreeSet::from([a]));
    assert_eq!(scene.state().selection_set("M"), Some(&BTreeSet::from([b])));
    assert_eq!(selected(&scene), vec![b]);
}

#[test]
fn named_set_validation_is_atomic_and_case_sensitive() {
    let mut scene = scene();
    scene.create_selection_set("A").unwrap();
    scene.create_selection_set("a").unwrap();
    let before = scene.state().clone();
    let long = "x".repeat(MAX_NAME_CHARS + 1);
    for invalid in ["", " ", "name\n", long.as_str()] {
        assert_eq!(scene.create_selection_set(invalid), Err(SceneError::InvalidName));
        assert_eq!(scene.rename_selection_set("A", invalid), Err(SceneError::InvalidName));
    }
    assert_eq!(scene.create_selection_set(" A "), Err(SceneError::DuplicateSelectionSetName));
    assert_eq!(scene.rename_selection_set("a", "A"), Err(SceneError::DuplicateSelectionSetName));
    assert_eq!(scene.update_selection_set("Missing"), Err(SceneError::SelectionSetNotFound));
    assert_eq!(scene.rename_selection_set("Missing", "New"), Err(SceneError::SelectionSetNotFound));
    assert_eq!(scene.remove_selection_set("Missing"), Err(SceneError::SelectionSetNotFound));
    assert_eq!(scene.recall_selection_set("Missing", SelectionMode::Replace), Err(SceneError::SelectionSetNotFound));
    assert_eq!(scene.state(), &before);
}

#[test]
fn deleting_leaf_and_subtree_removes_ids_from_current_and_all_named_sets() {
    let mut scene = scene();
    let root = geometry(&mut scene, "Root");
    let child = geometry(&mut scene, "Child");
    let other = geometry(&mut scene, "Other");
    scene.set_parent(child, Some(root)).unwrap();
    scene.select_all().unwrap();
    scene.create_selection_set("All").unwrap();
    scene.create_selection_set("Second").unwrap();
    scene.set_selection_locked(true);
    let before = scene.state().clone();
    assert_eq!(scene.remove_node(root), Err(SceneError::NodeHasChildren(root)));
    assert_eq!(scene.state(), &before);
    scene.remove_node(other).unwrap();
    assert_eq!(selected(&scene), vec![root, child]);
    assert_eq!(scene.state().selection_set("All"), Some(&BTreeSet::from([root, child])));
    scene.remove_subtree(root).unwrap();
    assert!(selected(&scene).is_empty());
    for (_, ids) in scene.state().selection_sets() {
        assert!(ids.is_empty());
    }
    assert!(scene.state().selection_locked());
}

#[test]
fn clearing_nodes_retains_set_names_filter_and_lock_but_no_stale_ids() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    scene.set_selection_filter(SelectionFilter::Kind(NodeKind::Geometry)).unwrap();
    scene.select_all().unwrap();
    scene.create_selection_set("Saved").unwrap();
    scene.set_selection_locked(true);
    scene.clear_nodes();
    assert!(selected(&scene).is_empty());
    assert_eq!(scene.state().selection_set("Saved"), Some(&BTreeSet::new()));
    assert_eq!(scene.state().selection_filter(), SelectionFilter::Kind(NodeKind::Geometry));
    assert!(scene.state().selection_locked());
    let b = geometry(&mut scene, "B");
    assert_ne!(a, b);
    scene.set_selection_locked(false);
    scene.recall_selection_set("Saved", SelectionMode::Replace).unwrap();
    assert!(selected(&scene).is_empty());
}

#[test]
fn snapshot_selection_and_saved_sets_are_independent() {
    let mut scene = scene();
    let a = geometry(&mut scene, "A");
    scene.select_all().unwrap();
    scene.create_selection_set("Saved").unwrap();
    let snapshot = scene.state().clone();
    scene.remove_node(a).unwrap();
    scene.remove_selection_set("Saved").unwrap();
    assert_eq!(snapshot.selected_nodes().collect::<Vec<_>>(), vec![a]);
    assert_eq!(snapshot.selection_set("Saved"), Some(&BTreeSet::from([a])));
    assert!(scene.state().selection_set("Saved").is_none());
}

#[test]
fn selection_error_codes_are_stable() {
    let id = NodeId::from_raw(9).unwrap();
    for (error, code) in [
        (SceneError::SelectionLocked, "scene.selection_locked"),
        (SceneError::NodeNotSelectable(id), "scene.node_not_selectable"),
        (SceneError::SelectionSetNotFound, "scene.selection_set_not_found"),
        (SceneError::DuplicateSelectionSetName, "scene.duplicate_selection_set_name"),
    ] {
        assert_eq!(error.code(), code);
    }
    assert_eq!(SceneError::NodeNotSelectable(id).to_string(), "scene.node_not_selectable: 9");
}
