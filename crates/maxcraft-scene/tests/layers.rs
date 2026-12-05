//! Public layer and property contracts, independent of the UI.
use maxcraft_core::{LayerId, NodeId, SceneId, Transform, Vec3, Quaternion};
use maxcraft_scene::{EffectiveProperties, LayerProperties, NodeKind, NodeProperties, ObjectColor, Scene, SceneError, MAX_NAME_CHARS};

fn scene() -> Scene {
    Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap()
}

fn layer(scene: &mut Scene, name: &str) -> LayerId {
    scene.create_layer(name, LayerProperties::default()).unwrap()
}

fn node(scene: &mut Scene, name: &str) -> NodeId {
    scene.create_node(name, NodeKind::Geometry, Transform::IDENTITY).unwrap()
}

#[test]
fn default_layer_is_current_and_has_nonzero_identity() {
    let scene = scene();
    let state = scene.state();
    let id = state.default_layer();
    assert_eq!(id.get(), 1);
    assert_eq!(state.current_layer(), id);
    assert_eq!(state.layer_count(), 1);
    assert_eq!(state.layer(id).unwrap().name(), "0");
    assert_eq!(state.layer(id).unwrap().properties(), LayerProperties::default());
    assert_eq!(scene.next_layer_raw(), Some(2));
    assert!(state.is_empty());
}

#[test]
fn new_nodes_use_current_layer_and_new_layers_do_not_activate() {
    let mut scene = scene();
    let default = scene.state().default_layer();
    let a = node(&mut scene, "A");
    let other = layer(&mut scene, "Other");
    assert_eq!(scene.state().current_layer(), default);
    scene.set_current_layer(other).unwrap();
    let b = node(&mut scene, "B");
    scene.set_current_layer(default).unwrap();
    let c = node(&mut scene, "C");
    assert_eq!(scene.state().layer_nodes(default).unwrap(), vec![a, c]);
    assert_eq!(scene.state().layer_nodes(other).unwrap(), vec![b]);
    assert_eq!(scene.state().node(b).unwrap().properties(), NodeProperties::default());
}

#[test]
fn layer_names_are_trimmed_unicode_and_case_sensitive() {
    let mut scene = scene();
    let a = layer(&mut scene, "  Iluminación  ");
    let b = layer(&mut scene, "iluminación");
    assert_ne!(a, b);
    assert_eq!(scene.state().layer_by_name("Iluminación").unwrap().id(), a);
    assert_eq!(scene.state().layer_by_name("iluminación").unwrap().id(), b);
    assert!(scene.state().layer_by_name("  Iluminación  ").is_none());
    let long = "ñ".repeat(MAX_NAME_CHARS);
    scene.rename_layer(a, &long).unwrap();
    assert_eq!(scene.state().layer(a).unwrap().name(), long);
}

#[test]
fn invalid_and_duplicate_names_do_not_allocate_or_mutate() {
    let mut scene = scene();
    let a = layer(&mut scene, "A");
    let b = layer(&mut scene, "B");
    let before = scene.state().clone();
    let next = scene.next_layer_raw();
    let long = "a".repeat(MAX_NAME_CHARS + 1);
    for invalid in ["", " ", "name\n", "a\0b", long.as_str()] {
        assert_eq!(scene.create_layer(invalid, LayerProperties::default()), Err(SceneError::InvalidName));
        assert_eq!(scene.rename_layer(a, invalid), Err(SceneError::InvalidName));
    }
    for duplicate in ["  A  ", "0"] {
        assert_eq!(scene.create_layer(duplicate, LayerProperties::default()), Err(SceneError::DuplicateLayerName));
        assert_eq!(scene.rename_layer(b, duplicate), Err(SceneError::DuplicateLayerName));
    }
    assert_eq!(scene.state(), &before);
    assert_eq!(scene.next_layer_raw(), next);
}

#[test]
fn renaming_same_layer_preserves_id_membership_and_current_layer() {
    let mut scene = scene();
    let a = layer(&mut scene, "A");
    scene.set_current_layer(a).unwrap();
    let n = node(&mut scene, "Node");
    let before = scene.state().clone();
    scene.rename_layer(a, " A ").unwrap();
    assert_eq!(scene.state(), &before);
    scene.rename_layer(a, "New").unwrap();
    assert_eq!(scene.state().current_layer(), a);
    assert_eq!(scene.state().node(n).unwrap().layer(), a);
    assert!(scene.state().layer_by_name("A").is_none());
    assert_eq!(scene.state().layer_by_name("New").unwrap().id(), a);
}

#[test]
fn default_layer_name_and_identity_are_protected() {
    let mut scene = scene();
    let id = scene.state().default_layer();
    let before = scene.state().clone();
    assert_eq!(scene.rename_layer(id, "New"), Err(SceneError::DefaultLayerProtected));
    assert_eq!(scene.remove_layer(id), Err(SceneError::DefaultLayerProtected));
    assert_eq!(scene.state(), &before);
    let properties = LayerProperties { hidden: true, ..LayerProperties::default() };
    scene.set_layer_properties(id, properties).unwrap();
    assert_eq!(scene.state().layer(id).unwrap().properties(), properties);
}

#[test]
fn current_layer_cannot_be_removed_even_when_empty() {
    let mut scene = scene();
    let a = layer(&mut scene, "A");
    scene.set_current_layer(a).unwrap();
    let before = scene.state().clone();
    assert_eq!(scene.remove_layer(a), Err(SceneError::CurrentLayerProtected));
    assert_eq!(scene.state(), &before);
    let default = scene.state().default_layer();
    scene.set_current_layer(default).unwrap();
    assert_eq!(scene.remove_layer(a).unwrap().id(), a);
    assert_eq!(scene.state().current_layer(), default);
}

#[test]
fn nonempty_layer_removal_is_rejected_until_members_move() {
    let mut scene = scene();
    let default = scene.state().default_layer();
    let a = layer(&mut scene, "A");
    let n = node(&mut scene, "Node");
    scene.set_node_layer(n, a).unwrap();
    let before = scene.state().clone();
    assert_eq!(scene.remove_layer(a), Err(SceneError::LayerNotEmpty(a)));
    assert_eq!(scene.state(), &before);
    scene.set_node_layer(n, default).unwrap();
    assert_eq!(scene.remove_layer(a).unwrap().name(), "A");
    assert_eq!(scene.state().node(n).unwrap().layer(), default);
    assert_eq!(scene.state().node_count(), 1);
}

#[test]
fn deleted_layer_ids_are_not_reused_and_iteration_is_ordered() {
    let mut scene = scene();
    let default = scene.state().default_layer();
    let a = layer(&mut scene, "Z");
    let b = layer(&mut scene, "A");
    scene.remove_layer(a).unwrap();
    let c = layer(&mut scene, "Z");
    assert_eq!(c.get(), 4);
    assert_eq!(scene.state().layers().map(|l| l.id()).collect::<Vec<_>>(), vec![default, b, c]);
    assert_eq!(scene.state().layers().len(), 3);
    assert_eq!(scene.state().layers().next_back().unwrap().id(), c);
    assert_eq!(scene.next_layer_raw(), Some(5));
}

#[test]
fn missing_layer_and_node_errors_preserve_state() {
    let mut scene = scene();
    let n = node(&mut scene, "N");
    let missing = LayerId::from_raw(99).unwrap();
    let missing_node = NodeId::from_raw(99).unwrap();
    let default = scene.state().default_layer();
    let before = scene.state().clone();
    assert!(scene.state().layer(missing).is_none());
    assert_eq!(scene.state().layer_nodes(missing), Err(SceneError::LayerNotFound(missing)));
    assert_eq!(scene.set_current_layer(missing), Err(SceneError::LayerNotFound(missing)));
    assert_eq!(scene.rename_layer(missing, "New"), Err(SceneError::LayerNotFound(missing)));
    assert_eq!(scene.set_layer_properties(missing, LayerProperties::default()), Err(SceneError::LayerNotFound(missing)));
    assert_eq!(scene.remove_layer(missing), Err(SceneError::LayerNotFound(missing)));
    assert_eq!(scene.set_node_layer(n, missing), Err(SceneError::LayerNotFound(missing)));
    assert_eq!(scene.set_node_layer(missing_node, default), Err(SceneError::NodeNotFound(missing_node)));
    assert_eq!(scene.set_node_properties(missing_node, NodeProperties::default()), Err(SceneError::NodeNotFound(missing_node)));
    assert_eq!(scene.state().effective_properties(missing_node), Err(SceneError::NodeNotFound(missing_node)));
    assert_eq!(scene.state(), &before);
}

#[test]
fn effective_visibility_and_freezing_combine_independent_flags() {
    let mut scene = scene();
    let id = scene.state().default_layer();
    let n = node(&mut scene, "N");
    for layer_hidden in [false, true] {
        for layer_frozen in [false, true] {
            for hidden in [false, true] {
                for frozen in [false, true] {
                    scene.set_layer_properties(id, LayerProperties { hidden: layer_hidden, frozen: layer_frozen, color: ObjectColor::DEFAULT }).unwrap();
                    let own = NodeProperties { hidden, frozen, color: None };
                    scene.set_node_properties(n, own).unwrap();
                    assert_eq!(scene.state().effective_properties(n).unwrap(), EffectiveProperties {
                        hidden: hidden || layer_hidden,
                        frozen: frozen || layer_frozen,
                        color: ObjectColor::DEFAULT,
                    });
                    assert_eq!(scene.state().node(n).unwrap().properties(), own);
                }
            }
        }
    }
}

#[test]
fn individual_color_overrides_layer_and_can_be_reset() {
    let mut scene = scene();
    let id = scene.state().default_layer();
    let n = node(&mut scene, "N");
    let red = ObjectColor::new(255, 0, 0);
    let blue = ObjectColor::new(0, 0, 255);
    let green = ObjectColor::new(0, 255, 0);
    assert_eq!(ObjectColor::default().to_array(), [192, 192, 192]);
    scene.set_layer_properties(id, LayerProperties { color: red, ..LayerProperties::default() }).unwrap();
    assert_eq!(scene.state().effective_properties(n).unwrap().color, red);
    scene.set_node_properties(n, NodeProperties { color: Some(blue), ..NodeProperties::default() }).unwrap();
    scene.set_layer_properties(id, LayerProperties { color: green, ..LayerProperties::default() }).unwrap();
    assert_eq!(scene.state().effective_properties(n).unwrap().color, blue);
    scene.set_node_properties(n, NodeProperties::default()).unwrap();
    assert_eq!(scene.state().effective_properties(n).unwrap().color, green);
}

#[test]
fn moving_node_preserves_local_flags_transform_and_parent() {
    let mut scene = scene();
    let default = scene.state().default_layer();
    let a = layer(&mut scene, "A");
    let p = node(&mut scene, "Parent");
    let n = node(&mut scene, "N");
    let child = node(&mut scene, "Child");
    scene.set_parent(n, Some(p)).unwrap();
    scene.set_parent(child, Some(n)).unwrap();
    let own = NodeProperties { frozen: true, ..NodeProperties::default() };
    scene.set_node_properties(n, own).unwrap();
    let t = Transform::new(Vec3::X, Quaternion::IDENTITY, Vec3::ONE);
    scene.set_node_transform(n, t).unwrap();
    let world = scene.state().world_matrix(n).unwrap();
    scene.set_layer_properties(a, LayerProperties { hidden: true, ..LayerProperties::default() }).unwrap();
    scene.set_node_layer(n, a).unwrap();
    let edited = scene.state().node(n).unwrap();
    assert_eq!(edited.parent(), Some(p));
    assert_eq!(edited.local_transform(), t);
    assert_eq!(edited.properties(), own);
    assert_eq!(scene.state().world_matrix(n).unwrap(), world);
    assert_eq!(scene.state().node(child).unwrap().layer(), default);
    assert_eq!(scene.state().node(p).unwrap().layer(), default);
    assert!(scene.state().effective_properties(n).unwrap().hidden);
    assert!(!scene.state().effective_properties(child).unwrap().hidden);
    assert!(!scene.state().effective_properties(child).unwrap().frozen);
}

#[test]
fn parent_properties_do_not_implicitly_propagate_to_child() {
    let mut scene = scene();
    let p = node(&mut scene, "Parent");
    let c = node(&mut scene, "Child");
    scene.set_parent(c, Some(p)).unwrap();
    scene.set_node_properties(p, NodeProperties { hidden: true, frozen: true, color: Some(ObjectColor::new(1, 2, 3)) }).unwrap();
    assert_eq!(scene.state().effective_properties(c).unwrap(), EffectiveProperties {
        hidden: false,
        frozen: false,
        color: ObjectColor::DEFAULT,
    });
}

#[test]
fn deleting_nodes_and_subtrees_updates_membership_without_deleting_layers() {
    let mut scene = scene();
    let a = layer(&mut scene, "A");
    let b = layer(&mut scene, "B");
    let p = node(&mut scene, "P");
    let c = node(&mut scene, "C");
    scene.set_node_layer(p, a).unwrap();
    scene.set_node_layer(c, b).unwrap();
    scene.set_parent(c, Some(p)).unwrap();
    scene.remove_subtree(p).unwrap();
    assert!(scene.state().layer_nodes(a).unwrap().is_empty());
    assert!(scene.state().layer_nodes(b).unwrap().is_empty());
    assert_eq!(scene.state().layer_count(), 3);
    let n = node(&mut scene, "N");
    scene.set_node_layer(n, a).unwrap();
    scene.remove_node(n).unwrap();
    assert!(scene.state().layer_nodes(a).unwrap().is_empty());
}

#[test]
fn clear_nodes_retains_layers_properties_current_and_both_allocators() {
    let mut scene = scene();
    let a = layer(&mut scene, "A");
    scene.set_current_layer(a).unwrap();
    let properties = LayerProperties { hidden: true, ..LayerProperties::default() };
    scene.set_layer_properties(a, properties).unwrap();
    node(&mut scene, "N");
    scene.clear_nodes();
    assert!(scene.state().is_empty());
    assert_eq!(scene.state().layer_count(), 2);
    assert_eq!(scene.state().current_layer(), a);
    assert_eq!(scene.state().layer(a).unwrap().properties(), properties);
    assert_eq!(scene.next_layer_raw(), Some(3));
    let n = node(&mut scene, "New");
    assert_eq!(n.get(), 2);
    assert_eq!(scene.state().node(n).unwrap().layer(), a);
}

#[test]
fn snapshot_copies_layer_properties_and_memberships_independently() {
    let mut scene = scene();
    let a = layer(&mut scene, "A");
    let default = scene.state().default_layer();
    scene.set_current_layer(a).unwrap();
    let n = node(&mut scene, "N");
    let before = scene.state().clone();
    scene.set_node_layer(n, default).unwrap();
    scene.set_current_layer(default).unwrap();
    scene.remove_layer(a).unwrap();
    assert_eq!(before.current_layer(), a);
    assert_eq!(before.layer_nodes(a).unwrap(), vec![n]);
    assert_eq!(before.layer(a).unwrap().name(), "A");
    assert!(scene.state().layer(a).is_none());
}

#[test]
fn separate_documents_have_independent_layers() {
    let mut a = scene();
    let mut b = Scene::new(SceneId::from_raw(2).unwrap(), "B").unwrap();
    let la = layer(&mut a, "A");
    let lb = layer(&mut b, "B");
    assert_eq!(la, lb);
    a.remove_layer(la).unwrap();
    assert_eq!(b.state().layer(lb).unwrap().name(), "B");
    assert_eq!(a.state().layer_count(), 1);
}

#[test]
fn layer_errors_expose_stable_codes() {
    let id = LayerId::from_raw(7).unwrap();
    for (error, code) in [
        (SceneError::LayerNotFound(id), "scene.layer_not_found"),
        (SceneError::DuplicateLayer(id), "scene.duplicate_layer"),
        (SceneError::DuplicateLayerName, "scene.duplicate_layer_name"),
        (SceneError::DefaultLayerProtected, "scene.default_layer_protected"),
        (SceneError::CurrentLayerProtected, "scene.current_layer_protected"),
        (SceneError::LayerNotEmpty(id), "scene.layer_not_empty"),
    ] {
        assert_eq!(error.code(), code);
    }
    assert_eq!(SceneError::LayerNotEmpty(id).to_string(), "scene.layer_not_empty: 7");
}
