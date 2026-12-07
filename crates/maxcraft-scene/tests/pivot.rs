//! Public contract of independent pivot, geometry and child frames.
use maxcraft_core::{Matrix4, NodeId, Quaternion, SceneId, Transform, Vec3};
use maxcraft_geometry::PrimitiveKind;
use maxcraft_scene::{PivotEdit, Scene, SceneCommand as C, SceneCommandOutcome, SceneHistory};

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x,y,z).unwrap() }
fn translation(x: f64, y: f64, z: f64) -> Transform {
    Transform::new(v(x,y,z),Quaternion::IDENTITY,Vec3::ONE)
}
fn create(h: &mut SceneHistory, transform: Transform) -> NodeId {
    let SceneCommandOutcome::NodeCreated(id) = h.execute(C::CreatePrimitive {
        name:"Box",transform,params:PrimitiveKind::Box.default_params(),
    }).unwrap() else { panic!("expected ID"); };
    id
}
fn history() -> SceneHistory {
    Scene::new(SceneId::from_raw(1).unwrap(),"Pivot test").unwrap().into_history(32)
}
fn near(a: Matrix4, b: Matrix4) {
    for (a,b) in a.to_rows().iter().flatten().zip(b.to_rows().iter().flatten()) {
        assert!((a-b).abs()<1e-8,"{a} != {b}");
    }
}

#[test]
fn pivot_only_preserves_geometry_and_entire_descendant_branch() {
    let mut h = history();
    let parent = create(&mut h,Transform::new(v(3.,4.,5.),
        Quaternion::from_axis_angle(Vec3::Y,0.3).unwrap(),v(2.,3.,4.)));
    let child = create(&mut h,translation(1.,2.,3.));
    let grandchild = create(&mut h,translation(2.,1.,0.));
    h.execute(C::SetParent {id:child,parent:Some(parent)}).unwrap();
    h.execute(C::SetParent {id:grandchild,parent:Some(child)}).unwrap();
    let before = h.state().clone();
    let next = Transform::new(v(8.,2.,1.),Quaternion::from_axis_angle(Vec3::Z,0.8).unwrap(),v(2.,3.,4.));
    let preview = before.preview_pivot_edit(parent,next,PivotEdit::PivotOnly).unwrap();
    assert_eq!(h.state(),&before);
    assert_eq!(preview.node(parent).unwrap().local_transform(),next);
    for id in [parent,child,grandchild] {
        near(preview.geometry_matrix(id).unwrap(),before.geometry_matrix(id).unwrap());
    }
    for id in [child,grandchild] {
        near(preview.world_matrix(id).unwrap(),before.world_matrix(id).unwrap());
        for axis in [Vec3::X,Vec3::Y,Vec3::Z] {
            let a = preview.world_orientation(id).unwrap().rotate(axis).unwrap();
            let b = before.world_orientation(id).unwrap().rotate(axis).unwrap();
            assert!(a.distance(b).unwrap()<1e-8);
        }
    }
    near(preview.parent_matrix(child).unwrap(),before.parent_matrix(child).unwrap());
    let count = h.undo_len();
    h.execute(C::EditPivot {id:parent,transform:next,edit:PivotEdit::PivotOnly}).unwrap();
    assert_eq!(h.state(),&preview);
    assert_eq!(h.undo_len(),count+1);
    h.undo();
    assert_eq!(h.state(),&before);
    h.redo();
    assert_eq!(h.state(),&preview);
}

#[test]
fn object_only_preserves_pivot_and_child_frames() {
    let mut h = history();
    let parent = create(&mut h,translation(1.,2.,3.));
    let child = create(&mut h,translation(4.,0.,0.));
    h.execute(C::SetParent {id:child,parent:Some(parent)}).unwrap();
    let before = h.state().clone();
    let next = Transform::new(v(3.,4.,5.),Quaternion::from_axis_angle(Vec3::Z,0.7).unwrap(),v(2.,3.,4.));
    h.execute(C::EditPivot {id:parent,transform:next,edit:PivotEdit::ObjectOnly}).unwrap();
    let state = h.state();
    near(state.geometry_matrix(parent).unwrap(),next.to_matrix().unwrap());
    assert_eq!(state.world_matrix(parent).unwrap(),before.world_matrix(parent).unwrap());
    assert_eq!(state.world_matrix(child).unwrap(),before.world_matrix(child).unwrap());
    assert_eq!(state.node(parent).unwrap().local_transform(),before.node(parent).unwrap().local_transform());
    assert_ne!(state.world_bounds(parent).unwrap(),before.world_bounds(parent).unwrap());
    // Subsequent ordinary transforms move the offset geometry as well.
    h.execute(C::SetNodeTransform {id:parent,transform:translation(2.,2.,3.)}).unwrap();
    let expected = Matrix4::translation(Vec3::X).try_mul(next.to_matrix().unwrap()).unwrap();
    near(h.state().geometry_matrix(parent).unwrap(),expected);
}

#[test]
fn singular_pivot_edit_is_atomic_and_keeps_redo() {
    let mut h = history();
    let id = create(&mut h,Transform::IDENTITY);
    h.execute(C::SetNodeTransform {id,transform:translation(1.,0.,0.)}).unwrap();
    h.undo();
    let before = h.state().clone();
    let redo = h.redo_len();
    let undo = h.undo_len();
    let singular = Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(1.,0.,1.));
    for edit in [PivotEdit::PivotOnly,PivotEdit::ObjectOnly] {
        assert!(h.execute(C::EditPivot {id,transform:singular,edit}).is_err());
        assert_eq!(h.state(),&before);
        assert_eq!((h.undo_len(),h.redo_len()),(undo,redo));
    }
}

#[test]
fn hierarchy_only_scales_and_rotates_positions_without_changing_linear_frames() {
    let mut h = history();
    let root = create(&mut h,translation(1.,0.,0.));
    let child = create(&mut h,translation(2.,0.,0.));
    let grandchild = create(&mut h,translation(1.,0.,0.));
    h.execute(C::SetParent {id:child,parent:Some(root)}).unwrap();
    h.execute(C::SetParent {id:grandchild,parent:Some(child)}).unwrap();
    let before = h.state().clone();
    let old = before.node(root).unwrap().local_transform();
    let rotation = Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap();
    let next = Transform::new(old.translation(),rotation,Vec3::ONE);
    let preview = before.preview_pivot_edit(root,next,PivotEdit::HierarchyOnly).unwrap();
    assert_eq!(preview.geometry_matrix(root).unwrap(),before.geometry_matrix(root).unwrap());
    for (id, expected) in [(child,v(1.,2.,0.)),(grandchild,v(1.,3.,0.))] {
        let actual = preview.world_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap();
        assert!(actual.distance(expected).unwrap()<1e-8);
        for axis in [Vec3::X,Vec3::Y,Vec3::Z] {
            let a = preview.geometry_matrix(id).unwrap().transform_direction(axis).unwrap();
            let b = before.geometry_matrix(id).unwrap().transform_direction(axis).unwrap();
            assert!(a.distance(b).unwrap()<1e-8);
        }
    }
    let next = Transform::new(old.translation(),old.rotation(),v(2.,1.,1.));
    h.execute(C::EditPivot {id:root,transform:next,edit:PivotEdit::HierarchyOnly}).unwrap();
    assert_eq!(h.state().world_matrix(grandchild).unwrap().transform_point(Vec3::ZERO).unwrap(),v(7.,0.,0.));
    assert_eq!(h.state().node(root).unwrap().local_transform(),old);
    h.undo();
    assert_eq!(h.state(),&before);
    h.redo();
    assert_eq!(h.state().world_matrix(child).unwrap().transform_point(Vec3::ZERO).unwrap(),v(5.,0.,0.));
}
