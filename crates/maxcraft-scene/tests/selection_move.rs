//! Contract tests for the first multi-selection transform operation.
use maxcraft_core::{NodeId, Quaternion, SceneId, Transform, Vec3};
use maxcraft_geometry::PrimitiveKind;
use maxcraft_scene::{PivotEdit, Scene, SceneCommand as C, SceneCommandOutcome, SceneHistory, SelectionMode};

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn at(x: f64, y: f64, z: f64) -> Transform {
    Transform::new(v(x,y,z), Quaternion::IDENTITY, Vec3::ONE)
}
fn history() -> SceneHistory {
    Scene::new(SceneId::from_raw(1).unwrap(), "Selection move").unwrap().into_history(64)
}
fn create(h: &mut SceneHistory, transform: Transform) -> NodeId {
    let SceneCommandOutcome::NodeCreated(id) = h.execute(C::CreatePrimitive {
        name: "Box", transform, params: PrimitiveKind::Box.default_params(),
    }).unwrap() else { panic!("expected node"); };
    id
}
fn select(h: &mut SceneHistory, ids: &[NodeId]) {
    h.execute(C::SelectNodes { mode: SelectionMode::Replace, ids }).unwrap();
}
fn near(a: Vec3, b: Vec3) {
    assert!(a.distance(b).unwrap() < 1e-8, "{a:?} != {b:?}");
}

#[test]
fn world_move_different_parent_frames_and_single_history_entry() {
    let mut h = history();
    let parent = create(&mut h, Transform::new(v(7.,2.,0.),
        Quaternion::from_axis_angle(Vec3::Z, 0.7).unwrap(), v(2.,3.,1.)));
    let a = create(&mut h, at(1.,2.,3.));
    let b = create(&mut h, at(-5.,3.,2.));
    h.execute(C::SetParent { id: a, parent: Some(parent) }).unwrap();
    // A compensated parent child frame must also be included.
    h.execute(C::EditPivot { id: parent, transform: at(4.,2.,1.), edit: PivotEdit::PivotOnly }).unwrap();
    select(&mut h, &[a,b]);
    h.execute(C::SetSelectionLocked { locked: true }).unwrap();
    let before = h.state().clone();
    let count = h.undo_len();
    let delta = v(5.,-2.,3.);
    let (preview, changes) = before.preview_selection_move(delta).unwrap();
    assert_eq!(h.state(), &before);
    assert_eq!(changes.iter().map(|(id,_)| *id).collect::<Vec<_>>(), vec![a,b]);
    for id in [a,b] {
        let old = before.geometry_matrix(id).unwrap();
        let new = preview.geometry_matrix(id).unwrap();
        near(new.transform_point(Vec3::ZERO).unwrap(),
            old.transform_point(Vec3::ZERO).unwrap().try_add(delta).unwrap());
        for axis in [Vec3::X,Vec3::Y,Vec3::Z] {
            near(new.transform_direction(axis).unwrap(), old.transform_direction(axis).unwrap());
        }
        let old = before.node(id).unwrap();
        let new = preview.node(id).unwrap();
        assert_eq!(old.local_transform().rotation(), new.local_transform().rotation());
        assert_eq!(old.local_transform().scale(), new.local_transform().scale());
        assert_eq!(old.geometry_offset(), new.geometry_offset());
        assert_eq!(old.child_offset(), new.child_offset());
    }
    assert_eq!(preview.node(parent), before.node(parent));
    assert!(preview.selection_locked());
    assert_eq!(preview.selected_nodes().collect::<Vec<_>>(), vec![a,b]);
    assert!(h.move_selection_world(delta).unwrap());
    assert_eq!(h.state(), &preview);
    assert_eq!(h.undo_len(), count+1);
    h.undo();
    assert_eq!(h.state(), &before);
    h.redo();
    assert_eq!(h.state(), &preview);
}

#[test]
fn selected_ancestor_moves_descendants_once_through_unselected_link() {
    let mut h = history();
    let grandchild = create(&mut h, at(3.,0.,0.));
    let child = create(&mut h, at(2.,0.,0.));
    let root = create(&mut h, at(1.,0.,0.));
    let other = create(&mut h, at(-8.,0.,0.));
    h.execute(C::SetParent { id: child, parent: Some(root) }).unwrap();
    h.execute(C::SetParent { id: grandchild, parent: Some(child) }).unwrap();
    select(&mut h, &[grandchild,root]);
    let before = h.state().clone();
    assert_eq!(before.selected_transform_roots().unwrap(), vec![root]);
    let delta = v(9.,3.,-4.);
    let (preview, changes) = before.preview_selection_move(delta).unwrap();
    assert_eq!(changes.len(),1);
    for id in [root,child,grandchild] {
        near(preview.world_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap(),
            before.world_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap().try_add(delta).unwrap());
    }
    assert_eq!(preview.node(child),before.node(child));
    assert_eq!(preview.node(grandchild),before.node(grandchild));
    assert_eq!(preview.node(other),before.node(other));
    assert!(h.move_selection_world(delta).unwrap());
    assert_eq!(h.state(),&preview);
}

#[test]
fn invalid_parent_rejects_all_and_preserves_redo() {
    let mut h = history();
    let a = create(&mut h, at(2.,0.,0.));
    let parent = create(&mut h, Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(1.,0.,1.)));
    let b = create(&mut h, at(3.,0.,0.));
    h.execute(C::SetParent { id: b, parent: Some(parent) }).unwrap();
    select(&mut h, &[a,b]);
    h.execute(C::RenameNode { id: a, name: "Temporary" }).unwrap();
    h.undo();
    let before = h.state().clone();
    let counts = (h.undo_len(),h.redo_len());
    assert!(before.preview_selection_move(Vec3::X).is_err());
    assert!(h.move_selection_world(Vec3::X).is_err());
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
}

#[test]
fn empty_and_zero_moves_preserve_state_and_redo() {
    let mut h = history();
    let a = create(&mut h, at(2.,0.,0.));
    assert!(!h.move_selection_world(Vec3::X).unwrap());
    select(&mut h, &[a]);
    h.execute(C::RenameNode { id: a, name: "Temporary" }).unwrap();
    h.undo();
    let before = h.state().clone();
    let counts = (h.undo_len(),h.redo_len());
    let (preview, changes) = before.preview_selection_move(Vec3::ZERO).unwrap();
    assert_eq!(preview,before);
    assert!(changes.is_empty());
    assert!(!h.move_selection_world(Vec3::ZERO).unwrap());
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
}

#[test]
fn metadata_in_selection_rejects_complete_move() {
    let mut h = history();
    let a = create(&mut h, at(2.,0.,0.));
    let SceneCommandOutcome::NodeCreated(b) = h.execute(C::CreateNode {
        name: "Metadata", kind: maxcraft_scene::NodeKind::Geometry, transform: Transform::IDENTITY,
    }).unwrap() else { panic!("expected node"); };
    select(&mut h, &[a,b]);
    let before = h.state().clone();
    let count = h.undo_len();
    assert!(matches!(before.selected_transform_roots(), Err(maxcraft_scene::SceneError::NodeHasNoGeometry(id)) if id == b));
    assert!(h.move_selection_world(Vec3::X).is_err());
    assert_eq!(h.state(),&before);
    assert_eq!(h.undo_len(),count);
}
