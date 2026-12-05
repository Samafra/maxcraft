//! Exercise the public document API without any graphics or platform services.
use maxcraft_core::{id::SceneTag, CoreError, IdAllocator, NodeId, Quaternion, SceneId, Transform, Vec3};
use maxcraft_scene::{NodeKind, Scene, SceneError, MAX_NAME_CHARS};

fn scene() -> Scene {
    Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap()
}

fn create(scene: &mut Scene, name: &str) -> NodeId {
    scene.create_node(name, NodeKind::Empty, Transform::IDENTITY).unwrap()
}

#[test]
fn new_document_has_identity_and_empty_registry() {
    let scene = Scene::new(SceneId::from_raw(42).unwrap(), "  Project  ").unwrap();
    assert_eq!(scene.state().id().get(), 42);
    assert_eq!(scene.state().name(), "Project");
    assert!(scene.state().is_empty());
    assert_eq!(scene.state().node_count(), 0);
    assert_eq!(scene.state().nodes().len(), 0);
    assert_eq!(scene.next_node_raw(), Some(1));
}

#[test]
fn names_validate_unicode_and_length() {
    let name = "ñ".repeat(MAX_NAME_CHARS);
    let mut scene = Scene::new(SceneId::from_raw(1).unwrap(), &name).unwrap();
    let node = create(&mut scene, &name);
    assert_eq!(scene.state().name(), name);
    assert_eq!(scene.state().node(node).unwrap().name(), name);
    let too_long = "a".repeat(MAX_NAME_CHARS + 1);
    assert_eq!(scene.rename(&too_long), Err(SceneError::InvalidName));
    assert_eq!(scene.rename_node(node, &too_long), Err(SceneError::InvalidName));
    assert_eq!(scene.state().name(), name);
    assert_eq!(scene.state().node(node).unwrap().name(), name);
}

#[test]
fn invalid_names_do_not_change_state_or_consume_identity() {
    let mut scene = scene();
    let original = scene.state().clone();
    for invalid in ["", "  ", "\nNode", "Node\t", "N\0ode", "a\u{7f}b"] {
        assert_eq!(
            Scene::new(SceneId::from_raw(2).unwrap(), invalid).unwrap_err(),
            SceneError::InvalidName
        );
        assert_eq!(scene.rename(invalid), Err(SceneError::InvalidName));
        assert_eq!(scene.create_node(invalid, NodeKind::Empty, Transform::IDENTITY), Err(SceneError::InvalidName));
        assert_eq!(scene.state(), &original);
        assert_eq!(scene.next_node_raw(), Some(1));
    }
}

#[test]
fn node_creation_preserves_category_and_transform() {
    let mut scene = scene();
    let transform = Transform::new(
        Vec3::new(1.0, -2.0, 3.0).unwrap(),
        Quaternion::from_axis_angle(Vec3::Z, std::f64::consts::FRAC_PI_2).unwrap(),
        Vec3::new(2.0, 3.0, 4.0).unwrap(),
    );
    let id = scene.create_node("  Cámara  ", NodeKind::Camera, transform).unwrap();
    let node = scene.state().node(id).unwrap();
    assert_eq!(node.id(), id);
    assert_eq!(node.name(), "Cámara");
    assert_eq!(node.kind(), NodeKind::Camera);
    assert_eq!(node.local_transform(), transform);
    assert_eq!(scene.state().node_count(), 1);
    assert_eq!(scene.next_node_raw(), Some(2));
    let point = node.local_transform().transform_point(Vec3::X).unwrap();
    assert!(point.distance(Vec3::new(1.0, 0.0, 3.0).unwrap()).unwrap() < 1e-10);
}

#[test]
fn all_node_categories_have_distinct_codes() {
    let mut scene = scene();
    let mut codes = std::collections::BTreeSet::new();
    for kind in NodeKind::ALL {
        assert!(codes.insert(kind.code()));
        let id = scene.create_node(kind.code(), kind, Transform::IDENTITY).unwrap();
        assert_eq!(scene.state().node(id).unwrap().kind(), kind);
    }
    assert_eq!(scene.state().node_count(), 8);
    assert_eq!(NodeKind::default(), NodeKind::Empty);
    assert_eq!(NodeKind::SpaceWarp.code(), "scene.node.space_warp");
}

#[test]
fn duplicate_names_are_distinct_entities() {
    let mut scene = scene();
    let a = create(&mut scene, "Object");
    let b = create(&mut scene, "Object");
    assert_ne!(a, b);
    assert_eq!(scene.state().node(a).unwrap().name(), scene.state().node(b).unwrap().name());
    scene.rename_node(a, "Renamed").unwrap();
    assert_eq!(scene.state().node(b).unwrap().name(), "Object");
}

#[test]
fn iteration_order_is_deterministic_after_removal_and_rename() {
    let mut scene = scene();
    let a = create(&mut scene, "Z");
    let b = create(&mut scene, "A");
    let c = create(&mut scene, "B");
    scene.remove_node(b).unwrap();
    scene.rename_node(c, "0").unwrap();
    let d = create(&mut scene, "C");
    let ids: Vec<_> = scene.state().nodes().map(|node| node.id()).collect();
    assert_eq!(ids, vec![a, c, d]);
    assert_eq!(scene.state().nodes().next_back().unwrap().id(), d);
}

#[test]
fn edits_keep_identity_and_other_nodes_unchanged() {
    let mut scene = scene();
    let a = create(&mut scene, "A");
    let b = create(&mut scene, "B");
    let before_b = scene.state().node(b).unwrap().clone();
    let transform = Transform::new(Vec3::Z, Quaternion::IDENTITY, Vec3::ONE);
    scene.rename("  New scene  ").unwrap();
    scene.rename_node(a, "Edited").unwrap();
    scene.set_node_kind(a, NodeKind::Helper).unwrap();
    scene.set_node_transform(a, transform).unwrap();
    let node = scene.state().node(a).unwrap();
    assert_eq!(scene.state().name(), "New scene");
    assert_eq!(scene.state().id().get(), 1);
    assert_eq!(node.id(), a);
    assert_eq!(node.name(), "Edited");
    assert_eq!(node.kind(), NodeKind::Helper);
    assert_eq!(node.local_transform(), transform);
    assert_eq!(scene.state().node(b).unwrap(), &before_b);
    assert_eq!(scene.next_node_raw(), Some(3));
}

#[test]
fn invalid_rename_preserves_existing_node() {
    let mut scene = scene();
    let id = create(&mut scene, "Original");
    let before = scene.state().clone();
    assert_eq!(scene.rename_node(id, " "), Err(SceneError::InvalidName));
    assert_eq!(scene.state(), &before);
}

#[test]
fn missing_node_operations_return_structured_errors() {
    let mut scene = scene();
    let id = NodeId::from_raw(99).unwrap();
    let before = scene.state().clone();
    assert!(scene.state().node(id).is_none());
    assert_eq!(scene.rename_node(id, "Valid"), Err(SceneError::NodeNotFound(id)));
    assert_eq!(scene.set_node_transform(id, Transform::IDENTITY), Err(SceneError::NodeNotFound(id)));
    assert_eq!(scene.set_node_kind(id, NodeKind::Shape), Err(SceneError::NodeNotFound(id)));
    assert_eq!(scene.remove_node(id), Err(SceneError::NodeNotFound(id)));
    assert_eq!(scene.state(), &before);
    assert_eq!(scene.next_node_raw(), Some(1));
}

#[test]
fn removing_node_returns_data_without_reusing_identity() {
    let mut scene = scene();
    let a = create(&mut scene, "A");
    let b = create(&mut scene, "B");
    let expected = scene.state().node(a).unwrap().clone();
    assert_eq!(scene.remove_node(a).unwrap(), expected);
    assert!(scene.state().node(a).is_none());
    assert!(scene.state().node(b).is_some());
    assert_eq!(scene.remove_node(a), Err(SceneError::NodeNotFound(a)));
    let c = create(&mut scene, "C");
    assert_eq!(c.get(), 3);
    assert_ne!(c, a);
}

#[test]
fn clearing_nodes_retains_document_and_allocator() {
    let mut scene = scene();
    create(&mut scene, "A");
    create(&mut scene, "B");
    scene.clear_nodes();
    assert!(scene.state().is_empty());
    assert_eq!(scene.state().id().get(), 1);
    assert_eq!(scene.state().name(), "Scene");
    assert_eq!(scene.next_node_raw(), Some(3));
    scene.clear_nodes();
    assert_eq!(create(&mut scene, "C").get(), 3);
}

#[test]
fn snapshots_remain_independent_of_later_document_changes() {
    let mut scene = scene();
    let a = create(&mut scene, "A");
    let snapshot = scene.state().clone();
    scene.rename("Later").unwrap();
    scene.rename_node(a, "Edited").unwrap();
    scene.remove_node(a).unwrap();
    let b = create(&mut scene, "B");
    assert_eq!(snapshot.name(), "Scene");
    assert_eq!(snapshot.node(a).unwrap().name(), "A");
    assert!(snapshot.node(b).is_none());
    assert!(scene.state().node(a).is_none());
    assert_eq!(b.get(), 2);
}

#[test]
fn independent_documents_have_scoped_node_ids() {
    let mut ids = IdAllocator::<SceneTag>::new();
    let mut a = Scene::new(ids.allocate().unwrap(), "A").unwrap();
    let mut b = Scene::new(ids.allocate().unwrap(), "B").unwrap();
    assert_ne!(a.state().id(), b.state().id());
    let first_a = create(&mut a, "Node A");
    let first_b = create(&mut b, "Node B");
    // Equal raw IDs are valid in different document scopes.
    assert_eq!(first_a, first_b);
    a.remove_node(first_a).unwrap();
    assert_eq!(b.state().node(first_b).unwrap().name(), "Node B");
    assert_eq!(create(&mut a, "A2").get(), 2);
    assert_eq!(create(&mut b, "B2").get(), 2);
}

#[test]
fn zero_and_negative_scales_are_retained_without_forced_inversion() {
    let mut scene = scene();
    let transform = Transform::new(Vec3::ZERO, Quaternion::IDENTITY, Vec3::new(0.0, -2.0, 1.0).unwrap());
    let id = scene.create_node("Flat", NodeKind::Geometry, transform).unwrap();
    let node = scene.state().node(id).unwrap();
    assert_eq!(node.local_transform(), transform);
    assert_eq!(node.local_transform().inverse_matrix(), Err(CoreError::SingularMatrix));
}

#[test]
fn error_codes_and_identity_source_are_stable() {
    use std::error::Error;
    let id = NodeId::from_raw(7).unwrap();
    assert_eq!(SceneError::InvalidName.code(), "scene.invalid_name");
    assert_eq!(SceneError::NodeNotFound(id).code(), "scene.node_not_found");
    assert_eq!(SceneError::DuplicateNode(id).code(), "scene.duplicate_node");
    assert_eq!(SceneError::NodeNotFound(id).to_string(), "scene.node_not_found: 7");
    let exhausted = SceneError::from(CoreError::IdExhausted);
    assert_eq!(exhausted.code(), "core.id_exhausted");
    assert_eq!(exhausted.source().unwrap().downcast_ref::<CoreError>(), Some(&CoreError::IdExhausted));
    assert!(SceneError::InvalidName.source().is_none());
}
