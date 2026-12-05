//! Public hierarchy contracts without any GUI or platform dependencies.
use maxcraft_core::{CoreError, Matrix4, NodeId, Quaternion, SceneId, Transform, Vec3};
use maxcraft_scene::{NodeKind, Scene, SceneError};

fn scene() -> Scene {
    Scene::new(SceneId::from_raw(1).unwrap(), "Hierarchy").unwrap()
}

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z).unwrap()
}

fn translation(value: Vec3) -> Transform {
    Transform::new(value, Quaternion::IDENTITY, Vec3::ONE)
}

fn create(scene: &mut Scene, name: &str, transform: Transform) -> NodeId {
    scene.create_node(name, NodeKind::Empty, transform).unwrap()
}

fn near(a: Vec3, b: Vec3) {
    for (x, y) in a.to_array().into_iter().zip(b.to_array()) {
        assert!((x - y).abs() <= 1e-10, "{a:?} != {b:?}");
    }
}

fn origin(scene: &Scene, id: NodeId) -> Vec3 {
    scene.state().world_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap()
}

#[test]
fn fresh_nodes_are_roots_with_local_equal_to_world() {
    let mut scene = scene();
    let a = create(&mut scene, "A", translation(v(1.0, 2.0, 3.0)));
    let b = create(&mut scene, "B", Transform::IDENTITY);
    assert_eq!(scene.state().node(a).unwrap().parent(), None);
    assert_eq!(scene.state().roots().map(|n| n.id()).collect::<Vec<_>>(), vec![a, b]);
    assert_eq!(scene.state().local_matrix(a).unwrap(), scene.state().world_matrix(a).unwrap());
    assert_eq!(scene.state().children(a).unwrap(), vec![]);
    assert_eq!(scene.state().ancestors(a).unwrap(), vec![]);
    assert_eq!(scene.state().descendants(a).unwrap(), vec![]);
}

#[test]
fn linking_keeps_local_and_accumulates_world_translation() {
    let mut scene = scene();
    let parent = create(&mut scene, "Parent", translation(v(10.0, 0.0, 0.0)));
    let child = create(&mut scene, "Child", translation(v(5.0, 2.0, 0.0)));
    let local = scene.state().node(child).unwrap().local_transform();
    scene.set_parent(child, Some(parent)).unwrap();
    assert_eq!(scene.state().node(child).unwrap().parent(), Some(parent));
    assert_eq!(scene.state().node(child).unwrap().local_transform(), local);
    assert_eq!(origin(&scene, child), v(15.0, 2.0, 0.0));
    assert_eq!(scene.state().children(parent).unwrap(), vec![child]);
    assert_eq!(scene.state().roots().map(|n| n.id()).collect::<Vec<_>>(), vec![parent]);
}

#[test]
fn multilevel_world_transforms_follow_parent_edits() {
    let mut scene = scene();
    let a = create(&mut scene, "A", translation(v(10.0, 0.0, 0.0)));
    let b = create(&mut scene, "B", translation(v(5.0, 0.0, 0.0)));
    let c = create(&mut scene, "C", translation(v(2.0, 0.0, 0.0)));
    scene.set_parent(b, Some(a)).unwrap();
    scene.set_parent(c, Some(b)).unwrap();
    assert_eq!(origin(&scene, c), v(17.0, 0.0, 0.0));
    scene.set_node_transform(a, translation(v(20.0, 0.0, 0.0))).unwrap();
    assert_eq!(origin(&scene, c), v(27.0, 0.0, 0.0));
    scene.set_node_transform(b, translation(v(0.0, 3.0, 0.0))).unwrap();
    assert_eq!(origin(&scene, c), v(22.0, 3.0, 0.0));
}

#[test]
fn rotation_and_nonuniform_scale_apply_in_correct_order() {
    let mut scene = scene();
    let rotation = Quaternion::from_axis_angle(Vec3::Z, std::f64::consts::FRAC_PI_2).unwrap();
    let parent = create(&mut scene, "Parent", Transform::new(v(10.0, 0.0, 0.0), rotation, v(2.0, 3.0, 4.0)));
    let child = create(&mut scene, "Child", translation(Vec3::X));
    scene.set_parent(child, Some(parent)).unwrap();
    near(origin(&scene, child), v(10.0, 2.0, 0.0));
    near(scene.state().world_matrix(child).unwrap().transform_direction(Vec3::Y).unwrap(), v(-3.0, 0.0, 0.0));
}

#[test]
fn world_matrix_preserves_shear_without_trs_decomposition() {
    let mut scene = scene();
    let parent_transform = Transform::new(Vec3::ZERO, Quaternion::IDENTITY, v(2.0, 1.0, 1.0));
    let child_transform = Transform::new(Vec3::ZERO, Quaternion::from_axis_angle(Vec3::Z, std::f64::consts::FRAC_PI_4).unwrap(), Vec3::ONE);
    let parent = create(&mut scene, "Scale", parent_transform);
    let child = create(&mut scene, "Rotate", child_transform);
    scene.set_parent(child, Some(parent)).unwrap();
    let world = scene.state().world_matrix(child).unwrap();
    assert_eq!(world, parent_transform.compose(child_transform).unwrap());
    let x = world.transform_direction(Vec3::X).unwrap();
    let y = world.transform_direction(Vec3::Y).unwrap();
    assert!(x.dot(y).unwrap().abs() > 0.5);
}

#[test]
fn reparent_and_unlink_preserve_local_transform() {
    let mut scene = scene();
    let a = create(&mut scene, "A", translation(v(10.0, 0.0, 0.0)));
    let b = create(&mut scene, "B", translation(v(20.0, 0.0, 0.0)));
    let c = create(&mut scene, "C", translation(Vec3::X));
    scene.set_parent(c, Some(a)).unwrap();
    scene.set_parent(c, Some(b)).unwrap();
    assert_eq!(scene.state().children(a).unwrap(), vec![]);
    assert_eq!(scene.state().children(b).unwrap(), vec![c]);
    assert_eq!(origin(&scene, c), v(21.0, 0.0, 0.0));
    scene.set_parent(c, None).unwrap();
    assert_eq!(origin(&scene, c), Vec3::X);
    assert_eq!(scene.state().node(c).unwrap().local_transform(), translation(Vec3::X));
    assert_eq!(scene.state().roots().count(), 3);
}

#[test]
fn unchanged_parent_is_idempotent() {
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::IDENTITY);
    let b = create(&mut scene, "B", Transform::IDENTITY);
    scene.set_parent(b, Some(a)).unwrap();
    let snapshot = scene.state().clone();
    scene.set_parent(b, Some(a)).unwrap();
    assert_eq!(scene.state(), &snapshot);
    assert_eq!(scene.next_node_raw(), Some(3));
}

#[test]
fn self_parent_rejected_without_mutation() {
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::IDENTITY);
    let snapshot = scene.state().clone();
    assert_eq!(scene.set_parent(a, Some(a)), Err(SceneError::HierarchyCycle(a)));
    assert_eq!(scene.state(), &snapshot);
}

#[test]
fn indirect_cycles_rejected_without_mutation() {
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::IDENTITY);
    let b = create(&mut scene, "B", Transform::IDENTITY);
    let c = create(&mut scene, "C", Transform::IDENTITY);
    scene.set_parent(b, Some(a)).unwrap();
    scene.set_parent(c, Some(b)).unwrap();
    let snapshot = scene.state().clone();
    assert_eq!(scene.set_parent(a, Some(c)), Err(SceneError::HierarchyCycle(a)));
    assert_eq!(scene.set_parent(b, Some(c)), Err(SceneError::HierarchyCycle(b)));
    assert_eq!(scene.state(), &snapshot);
}

#[test]
fn missing_node_or_parent_returns_typed_error() {
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::IDENTITY);
    let missing = NodeId::from_raw(99).unwrap();
    let snapshot = scene.state().clone();
    assert_eq!(scene.set_parent(a, Some(missing)), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(scene.set_parent(missing, Some(a)), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(scene.state().children(missing), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(scene.state().ancestors(missing), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(scene.state().descendants(missing), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(scene.state().world_matrix(missing), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(scene.state().local_matrix(missing), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(scene.remove_subtree(missing), Err(SceneError::NodeNotFound(missing)));
    assert_eq!(scene.state(), &snapshot);
}

#[test]
fn ancestor_and_descendant_order_is_deterministic() {
    let mut scene = scene();
    let a = create(&mut scene, "Root", Transform::IDENTITY);
    let b = create(&mut scene, "Z", Transform::IDENTITY);
    let c = create(&mut scene, "A", Transform::IDENTITY);
    let d = create(&mut scene, "Grandchild", Transform::IDENTITY);
    let e = create(&mut scene, "Unrelated", Transform::IDENTITY);
    scene.set_parent(c, Some(a)).unwrap();
    scene.set_parent(b, Some(a)).unwrap();
    scene.set_parent(d, Some(b)).unwrap();
    assert_eq!(scene.state().children(a).unwrap(), vec![b, c]);
    assert_eq!(scene.state().descendants(a).unwrap(), vec![b, d, c]);
    assert_eq!(scene.state().ancestors(d).unwrap(), vec![b, a]);
    assert_eq!(scene.state().roots().map(|n| n.id()).collect::<Vec<_>>(), vec![a, e]);
}

#[test]
fn deleting_parent_requires_explicit_subtree_operation() {
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::IDENTITY);
    let b = create(&mut scene, "B", Transform::IDENTITY);
    scene.set_parent(b, Some(a)).unwrap();
    let snapshot = scene.state().clone();
    assert_eq!(scene.remove_node(a), Err(SceneError::NodeHasChildren(a)));
    assert_eq!(scene.state(), &snapshot);
    assert_eq!(scene.remove_node(b).unwrap().parent(), Some(a));
    assert!(scene.state().children(a).unwrap().is_empty());
    assert_eq!(scene.remove_node(a).unwrap().id(), a);
    assert!(scene.state().is_empty());
    assert_eq!(scene.next_node_raw(), Some(3));
}

#[test]
fn subtree_removal_does_not_remove_siblings_or_ancestors() {
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::IDENTITY);
    let b = create(&mut scene, "B", Transform::IDENTITY);
    let c = create(&mut scene, "C", Transform::IDENTITY);
    let d = create(&mut scene, "D", Transform::IDENTITY);
    let e = create(&mut scene, "E", Transform::IDENTITY);
    scene.set_parent(b, Some(a)).unwrap();
    scene.set_parent(c, Some(a)).unwrap();
    scene.set_parent(d, Some(b)).unwrap();
    scene.set_parent(e, Some(d)).unwrap();
    let removed = scene.remove_subtree(b).unwrap();
    assert_eq!(removed.iter().map(|n| n.id()).collect::<Vec<_>>(), vec![b, d, e]);
    assert_eq!(scene.state().nodes().map(|n| n.id()).collect::<Vec<_>>(), vec![a, c]);
    assert_eq!(scene.state().children(a).unwrap(), vec![c]);
    assert_eq!(create(&mut scene, "New", Transform::IDENTITY).get(), 6);
}

#[test]
fn removing_root_subtree_and_clearing_retain_identity_high_water() {
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::IDENTITY);
    let b = create(&mut scene, "B", Transform::IDENTITY);
    scene.set_parent(b, Some(a)).unwrap();
    assert_eq!(scene.remove_subtree(a).unwrap().len(), 2);
    assert!(scene.state().is_empty());
    let c = create(&mut scene, "C", Transform::IDENTITY);
    let d = create(&mut scene, "D", Transform::IDENTITY);
    scene.set_parent(d, Some(c)).unwrap();
    scene.clear_nodes();
    assert_eq!(scene.state().roots().count(), 0);
    assert_eq!(create(&mut scene, "E", Transform::IDENTITY).get(), 5);
}

#[test]
fn snapshots_preserve_original_links_and_world_matrices() {
    let mut scene = scene();
    let a = create(&mut scene, "A", translation(Vec3::X));
    let b = create(&mut scene, "B", translation(Vec3::Y));
    scene.set_parent(b, Some(a)).unwrap();
    let snapshot = scene.state().clone();
    let world = snapshot.world_matrix(b).unwrap();
    scene.set_parent(b, None).unwrap();
    scene.remove_node(a).unwrap();
    assert_eq!(snapshot.node(b).unwrap().parent(), Some(a));
    assert_eq!(snapshot.world_matrix(b).unwrap(), world);
    assert_eq!(origin(&scene, b), Vec3::Y);
}

#[test]
fn zero_and_negative_ancestor_scales_are_valid_forward_transforms() {
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::new(Vec3::ZERO, Quaternion::IDENTITY, v(0.0, -2.0, 1.0)));
    let b = create(&mut scene, "B", translation(v(3.0, 4.0, 5.0)));
    scene.set_parent(b, Some(a)).unwrap();
    assert_eq!(origin(&scene, b), v(0.0, -8.0, 5.0));
    assert_eq!(scene.state().world_matrix(b).unwrap().inverse(), Err(CoreError::SingularMatrix));
}

#[test]
fn overflow_is_reported_as_math_not_identity_error() {
    use std::error::Error;
    let mut scene = scene();
    let a = create(&mut scene, "A", translation(v(f64::MAX, 0.0, 0.0)));
    let b = create(&mut scene, "B", translation(v(f64::MAX, 0.0, 0.0)));
    scene.set_parent(b, Some(a)).unwrap();
    let snapshot = scene.state().clone();
    let error = scene.state().world_matrix(b).unwrap_err();
    assert_eq!(error, SceneError::Math(CoreError::NonFiniteResult));
    assert_eq!(error.code(), "core.non_finite_result");
    assert_eq!(error.source().unwrap().downcast_ref::<CoreError>(), Some(&CoreError::NonFiniteResult));
    assert_eq!(scene.state(), &snapshot);
}

#[test]
fn deep_hierarchy_queries_and_removal_are_iterative() {
    let mut scene = scene();
    let root = create(&mut scene, "Root", Transform::IDENTITY);
    let mut last = root;
    for _ in 0..256 {
        let next = create(&mut scene, "Child", translation(Vec3::X));
        scene.set_parent(next, Some(last)).unwrap();
        last = next;
    }
    assert_eq!(scene.state().ancestors(last).unwrap().len(), 256);
    assert_eq!(scene.state().descendants(root).unwrap().len(), 256);
    assert_eq!(origin(&scene, last), v(256.0, 0.0, 0.0));
    assert_eq!(scene.remove_subtree(root).unwrap().len(), 257);
    assert!(scene.state().is_empty());
}

#[test]
fn hierarchy_error_codes_and_local_identity_are_stable() {
    let id = NodeId::from_raw(7).unwrap();
    assert_eq!(SceneError::HierarchyCycle(id).code(), "scene.hierarchy_cycle");
    assert_eq!(SceneError::NodeHasChildren(id).code(), "scene.node_has_children");
    assert_eq!(SceneError::HierarchyCycle(id).to_string(), "scene.hierarchy_cycle: 7");
    let mut scene = scene();
    let a = create(&mut scene, "A", Transform::IDENTITY);
    assert_eq!(scene.state().local_matrix(a).unwrap(), Matrix4::IDENTITY);
}
