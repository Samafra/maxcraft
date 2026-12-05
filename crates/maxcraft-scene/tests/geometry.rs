//! Public scene/geometry integration, with direct and transactional APIs.
use maxcraft_core::{CommandKey, HistoryError, NodeId, Quaternion, SceneId, Transform, Vec3};
use maxcraft_geometry::{Axis, BoxParams, GeometryError, PrimitiveKind, PrimitiveParams};
use maxcraft_scene::{LayerProperties, NodeKind, NodeProperties, Scene, SceneCommand as C, SceneCommandOutcome as Outcome, SceneError, SceneHistory, SelectionMode};

fn scene() -> Scene {
    Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap()
}
fn box_params(width: f64) -> PrimitiveParams {
    BoxParams { width, ..BoxParams::default() }.into()
}
fn create(params: PrimitiveParams) -> C<'static> {
    C::CreatePrimitive { name: "Primitive", transform: Transform::IDENTITY, params }
}
fn node(h: &mut SceneHistory, params: PrimitiveParams) -> NodeId {
    let Outcome::NodeCreated(id) = h.execute(create(params)).unwrap() else { panic!("expected ID"); };
    id
}
fn translation(x: f64, y: f64, z: f64) -> Transform {
    Transform::new(Vec3::new(x,y,z).unwrap(), Quaternion::IDENTITY, Vec3::ONE)
}
fn invalid() -> SceneError {
    SceneError::Geometry(GeometryError::InvalidDimension { axis: Axis::X })
}

#[test]
fn metadata_nodes_have_no_geometry() {
    let mut s = scene();
    for kind in NodeKind::ALL {
        let id = s.create_node("Metadata",kind,Transform::IDENTITY).unwrap();
        assert!(s.state().node(id).unwrap().geometry().is_none());
        assert_eq!(s.state().local_bounds(id).unwrap(),None);
        assert_eq!(s.state().world_bounds(id).unwrap(),None);
    }
}

#[test]
fn all_ten_primitives_create_real_nodes() {
    let mut s = scene();
    for kind in PrimitiveKind::ALL {
        let p = kind.default_params();
        let id = s.create_primitive(kind.key(),Transform::IDENTITY,p).unwrap();
        let n = s.state().node(id).unwrap();
        assert_eq!(n.kind(),NodeKind::Geometry);
        assert_eq!(n.geometry().unwrap(),&p.evaluate().unwrap());
        assert_eq!(n.layer(),s.state().current_layer());
        assert_eq!(n.parent(),None);
        assert!(!s.state().is_selected(id));
    }
}

#[test]
fn direct_invalid_create_preserves_identity_and_state() {
    let mut s = scene();
    let before = s.state().clone();
    assert_eq!(s.create_primitive("Box",Transform::IDENTITY,box_params(0.0)),Err(invalid()));
    assert_eq!(s.create_primitive(" ",Transform::IDENTITY,box_params(1.0)),Err(SceneError::InvalidName));
    assert_eq!(s.next_node_raw(),Some(1));
    assert_eq!(s.state(),&before);
}

#[test]
fn create_uses_current_layer() {
    let mut s = scene();
    let layer = s.create_layer("Model",LayerProperties::default()).unwrap();
    s.set_current_layer(layer).unwrap();
    let id = s.create_primitive("Box",translation(1.0,2.0,3.0),box_params(2.0)).unwrap();
    assert_eq!(s.state().node(id).unwrap().layer(),layer);
    assert_eq!(s.state().layer_nodes(layer).unwrap(),vec![id]);
    assert_eq!(s.state().node(id).unwrap().local_transform(),translation(1.0,2.0,3.0));
}

#[test]
fn attach_preserves_metadata() {
    let mut s = scene();
    let id = s.create_node("Existing",NodeKind::Geometry,translation(1.0,2.0,3.0)).unwrap();
    s.select_all().unwrap();
    let old = s.state().node(id).unwrap().clone();
    s.attach_primitive(id,box_params(2.0)).unwrap();
    let n = s.state().node(id).unwrap();
    assert_eq!((n.id(),n.name(),n.layer(),n.parent(),n.local_transform(),n.properties()),
        (old.id(),old.name(),old.layer(),old.parent(),old.local_transform(),old.properties()));
    assert!(s.state().is_selected(id));
    assert_eq!(n.geometry().unwrap().params(),box_params(2.0));
}

#[test]
fn attach_rejects_non_geometry_category() {
    let mut s = scene();
    let id = s.create_node("Camera",NodeKind::Camera,Transform::IDENTITY).unwrap();
    let before = s.state().clone();
    assert_eq!(s.attach_primitive(id,box_params(1.0)),Err(SceneError::GeometryRequiresNodeKind(id)));
    assert_eq!(s.state(),&before);
}

#[test]
fn duplicate_attach_rejected() {
    let mut s = scene();
    let id = s.create_primitive("Box",Transform::IDENTITY,box_params(1.0)).unwrap();
    let before = s.state().clone();
    assert_eq!(s.attach_primitive(id,box_params(2.0)),Err(SceneError::NodeAlreadyHasGeometry(id)));
    assert_eq!(s.state(),&before);
}

#[test]
fn invalid_attach_is_atomic() {
    let mut s = scene();
    let id = s.create_node("Metadata",NodeKind::Geometry,Transform::IDENTITY).unwrap();
    let before = s.state().clone();
    assert_eq!(s.attach_primitive(id,box_params(0.0)),Err(invalid()));
    assert_eq!(s.state(),&before);
}

#[test]
fn edit_keeps_id_and_metadata() {
    let mut s = scene();
    let parent = s.create_node("Parent",NodeKind::Empty,Transform::IDENTITY).unwrap();
    let id = s.create_primitive("Box",translation(2.0,0.0,0.0),box_params(1.0)).unwrap();
    s.set_parent(id,Some(parent)).unwrap();
    s.set_node_properties(id,NodeProperties { frozen:true,..NodeProperties::default() }).unwrap();
    let before = s.state().node(id).unwrap().clone();
    s.set_primitive_params(id,box_params(4.0)).unwrap();
    let n = s.state().node(id).unwrap();
    assert_eq!((n.id(),n.name(),n.layer(),n.parent(),n.local_transform(),n.properties()),
        (before.id(),before.name(),before.layer(),before.parent(),before.local_transform(),before.properties()));
    assert_eq!(n.geometry().unwrap().params(),box_params(4.0));
    assert_eq!(n.local_bounds().unwrap().dimensions().unwrap().x(),4.0);
}

#[test]
fn invalid_edit_preserves_snapshot() {
    let mut s = scene();
    let id = s.create_primitive("Box",Transform::IDENTITY,box_params(1.0)).unwrap();
    let before = s.state().clone();
    assert_eq!(s.set_primitive_params(id,box_params(0.0)),Err(invalid()));
    assert!(s.set_primitive_params(id,box_params(1e-20)).is_err());
    assert_eq!(s.state(),&before);
}

#[test]
fn edit_rejects_different_primitive_kind() {
    let mut s = scene();
    let id = s.create_primitive("Box",Transform::IDENTITY,box_params(1.0)).unwrap();
    let before = s.state().clone();
    assert_eq!(s.set_primitive_params(id,PrimitiveKind::Sphere.default_params()),Err(SceneError::Geometry(GeometryError::PrimitiveKindMismatch)));
    assert_eq!(s.state(),&before);
}

#[test]
fn missing_payload_and_missing_node_are_distinct() {
    let mut s = scene();
    let id = s.create_node("Metadata",NodeKind::Geometry,Transform::IDENTITY).unwrap();
    let missing = NodeId::from_raw(99).unwrap();
    assert_eq!(s.set_primitive_params(id,box_params(1.0)),Err(SceneError::NodeHasNoGeometry(id)));
    assert_eq!(s.detach_geometry(id),Err(SceneError::NodeHasNoGeometry(id)));
    assert_eq!(s.attach_primitive(missing,box_params(1.0)),Err(SceneError::NodeNotFound(missing)));
    assert_eq!(s.set_primitive_params(missing,box_params(1.0)),Err(SceneError::NodeNotFound(missing)));
    assert_eq!(s.detach_geometry(missing),Err(SceneError::NodeNotFound(missing)));
    assert_eq!(s.state().world_bounds(missing),Err(SceneError::NodeNotFound(missing)));
    assert_eq!(s.state().local_bounds(missing),Err(SceneError::NodeNotFound(missing)));
}

#[test]
fn category_change_cannot_discard_mesh() {
    let mut s = scene();
    let id = s.create_primitive("Box",Transform::IDENTITY,box_params(1.0)).unwrap();
    let before = s.state().clone();
    assert_eq!(s.set_node_kind(id,NodeKind::Camera),Err(SceneError::GeometryRequiresNodeKind(id)));
    assert_eq!(s.state(),&before);
    s.set_node_kind(id,NodeKind::Geometry).unwrap();
    assert_eq!(s.state(),&before);
}

#[test]
fn detach_is_explicit_and_preserves_node() {
    let mut s = scene();
    let id = s.create_primitive("Box",Transform::IDENTITY,box_params(1.0)).unwrap();
    s.detach_geometry(id).unwrap();
    let n = s.state().node(id).unwrap();
    assert_eq!(n.kind(),NodeKind::Geometry);
    assert!(n.geometry().is_none());
    s.set_node_kind(id,NodeKind::Camera).unwrap();
    assert_eq!(s.state().node(id).unwrap().kind(),NodeKind::Camera);
}

#[test]
fn local_and_translated_world_bounds() {
    let mut s = scene();
    let id = s.create_primitive("Box",translation(10.0,20.0,30.0),box_params(4.0)).unwrap();
    let a = s.state().local_bounds(id).unwrap().unwrap();
    let b = s.state().world_bounds(id).unwrap().unwrap();
    assert_eq!(a.min().to_array(),[-2.0,-0.5,0.0]);
    assert_eq!(a.max().to_array(),[2.0,0.5,1.0]);
    assert_eq!(b.min().to_array(),[8.0,19.5,30.0]);
    assert_eq!(b.max().to_array(),[12.0,20.5,31.0]);
}

#[test]
fn hierarchical_world_bounds_and_negative_zero_scale() {
    let mut s = scene();
    let parent = s.create_node("Parent",NodeKind::Empty,
        Transform::new(Vec3::new(10.0,0.0,0.0).unwrap(),Quaternion::IDENTITY,Vec3::new(-2.0,0.0,3.0).unwrap())).unwrap();
    let id = s.create_primitive("Box",translation(1.0,2.0,3.0),box_params(4.0)).unwrap();
    s.set_parent(id,Some(parent)).unwrap();
    let b = s.state().world_bounds(id).unwrap().unwrap();
    assert_eq!(b.min().to_array(),[4.0,0.0,9.0]);
    assert_eq!(b.max().to_array(),[12.0,0.0,12.0]);
    assert_eq!(s.state().world_bounds(parent).unwrap(),None);
}

#[test]
fn world_bounds_use_mesh_not_transformed_box() {
    let mut s = scene();
    let transform = Transform::new(Vec3::ZERO,Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_4).unwrap(),Vec3::ONE);
    let id = s.create_primitive("Sphere",transform,PrimitiveKind::Sphere.default_params()).unwrap();
    let local = s.state().local_bounds(id).unwrap().unwrap();
    let world = s.state().world_bounds(id).unwrap().unwrap();
    let enclosing = local.transformed(s.state().world_matrix(id).unwrap()).unwrap();
    assert!(world.max().x() < enclosing.max().x());
    for &p in s.state().node(id).unwrap().geometry().unwrap().mesh().vertices() {
        assert!(world.contains(transform.transform_point(p).unwrap()));
    }
}

#[test]
fn world_bounds_math_error_is_read_only() {
    let mut s = scene();
    let id = s.create_primitive("Box",Transform::new(Vec3::ZERO,Quaternion::IDENTITY,Vec3::new(f64::MAX,1.0,1.0).unwrap()),box_params(4.0)).unwrap();
    let before = s.state().clone();
    assert!(matches!(s.state().world_bounds(id),Err(SceneError::Math(_))));
    assert_eq!(s.state(),&before);
}

#[test]
fn immutable_snapshot_shares_payload_until_edit() {
    let mut s = scene();
    let id = s.create_primitive("Box",Transform::IDENTITY,box_params(1.0)).unwrap();
    let old = s.state().clone();
    assert!(std::ptr::eq(old.node(id).unwrap().geometry().unwrap(),s.state().node(id).unwrap().geometry().unwrap()));
    s.set_primitive_params(id,box_params(2.0)).unwrap();
    assert!(!std::ptr::eq(old.node(id).unwrap().geometry().unwrap(),s.state().node(id).unwrap().geometry().unwrap()));
    assert_eq!(old.node(id).unwrap().geometry().unwrap().params(),box_params(1.0));
}

#[test]
fn create_undo_redo_restores_identity() {
    let mut h = scene().into_history(8);
    let before = h.state().clone();
    let id = node(&mut h,box_params(1.0));
    let after = h.state().clone();
    assert_eq!(h.undo(),Some(create(box_params(1.0)).key()));
    assert_eq!(h.state(),&before);
    assert_eq!(h.next_node_raw(),Some(2));
    h.redo();
    assert_eq!(h.state(),&after);
    assert!(h.state().node(id).unwrap().geometry().is_some());
}

#[test]
fn edit_undo_redo_restores_geometry_and_selection() {
    let mut h = scene().into_history(8);
    let id = node(&mut h,box_params(1.0));
    h.execute(C::SelectNodes { mode:SelectionMode::Replace,ids:&[id] }).unwrap();
    let before = h.state().clone();
    h.execute(C::SetPrimitiveParams { id,params:box_params(3.0) }).unwrap();
    let after = h.state().clone();
    assert!(h.state().is_selected(id));
    h.undo();
    assert_eq!(h.state(),&before);
    h.redo();
    assert_eq!(h.state(),&after);
}

#[test]
fn attach_detach_undo_redo() {
    let mut s = scene();
    let id = s.create_node("Metadata",NodeKind::Geometry,Transform::IDENTITY).unwrap();
    let mut h = s.into_history(8);
    h.execute(C::AttachPrimitive { id,params:box_params(1.0) }).unwrap();
    let attached = h.state().clone();
    h.execute(C::DetachGeometry { id }).unwrap();
    assert!(h.state().node(id).unwrap().geometry().is_none());
    h.undo();
    assert_eq!(h.state(),&attached);
    h.undo();
    assert!(h.state().node(id).unwrap().geometry().is_none());
    h.redo();
    assert_eq!(h.state(),&attached);
    h.redo();
    assert!(h.state().node(id).unwrap().geometry().is_none());
}

#[test]
fn failed_history_create_consumes_reserved_id_only() {
    let mut h = scene().into_history(8);
    let before = h.state().clone();
    let c = create(box_params(0.0));
    assert_eq!(h.execute(c),Err(HistoryError::Rejected { index:0,command:c.key(),source:invalid() }));
    assert_eq!(h.state(),&before);
    assert_eq!(h.next_node_raw(),Some(2));
    assert_eq!(h.undo_len(),0);
    assert_eq!(node(&mut h,box_params(1.0)).get(),2);
}

#[test]
fn failed_edit_preserves_redo() {
    let mut h = scene().into_history(8);
    let id = node(&mut h,box_params(1.0));
    h.execute(C::SetPrimitiveParams { id,params:box_params(2.0) }).unwrap();
    h.undo();
    let before = h.state().clone();
    let c = C::SetPrimitiveParams { id,params:box_params(0.0) };
    assert_eq!(h.execute(c),Err(HistoryError::Rejected { index:0,command:c.key(),source:invalid() }));
    assert_eq!(h.state(),&before);
    assert_eq!(h.redo_len(),1);
    h.redo();
    assert_eq!(h.state().node(id).unwrap().geometry().unwrap().params(),box_params(2.0));
}

#[test]
fn group_rolls_back_geometry_and_metadata() {
    let mut h = scene().into_history(8);
    let id = node(&mut h,box_params(1.0));
    let before = h.state().clone();
    let bad = C::SetPrimitiveParams { id,params:box_params(0.0) };
    let commands = [C::SetPrimitiveParams { id,params:box_params(2.0) },C::RenameNode { id,name:"Changed" },bad,create(box_params(1.0))];
    let key = CommandKey::new("test.geometry_group").unwrap();
    assert_eq!(h.execute_group(key,&commands),Err(HistoryError::Rejected { index:2,command:bad.key(),source:invalid() }));
    assert_eq!(h.state(),&before);
    assert_eq!(h.next_node_raw(),Some(3));
    assert_eq!(h.undo_len(),1);
}

#[test]
fn group_commit_and_undo() {
    let mut h = scene().into_history(8);
    let id = node(&mut h,box_params(1.0));
    let before = h.state().clone();
    let key = CommandKey::new("test.geometry_group").unwrap();
    h.execute_group(key,&[C::SetPrimitiveParams { id,params:box_params(4.0) },C::SetNodeTransform { id,transform:translation(2.0,0.0,0.0) }]).unwrap();
    let after = h.state().clone();
    assert_eq!(h.undo(),Some(key));
    assert_eq!(h.state(),&before);
    h.redo();
    assert_eq!(h.state(),&after);
}

#[test]
fn removal_and_history_restore_payload() {
    let mut h = scene().into_history(8);
    let id = node(&mut h,box_params(2.0));
    let before = h.state().clone();
    h.execute(C::RemoveNode { id }).unwrap();
    assert!(h.state().node(id).is_none());
    h.undo();
    assert_eq!(h.state(),&before);
    h.redo();
    assert!(h.state().node(id).is_none());
}

#[test]
fn clear_undo_and_session_round_trip() {
    let mut h = scene().into_history(8);
    node(&mut h,box_params(1.0));
    node(&mut h,PrimitiveKind::Sphere.default_params());
    let before = h.state().clone();
    h.execute(C::ClearNodes).unwrap();
    assert!(h.state().is_empty());
    h.undo();
    let s = h.into_scene();
    assert_eq!(s.state(),&before);
    assert_eq!(s.next_node_raw(),Some(3));
}

#[test]
fn error_codes_and_sources() {
    let id = NodeId::from_raw(1).unwrap();
    for (error,key) in [(SceneError::GeometryRequiresNodeKind(id),"scene.geometry_requires_node_kind"),(SceneError::NodeAlreadyHasGeometry(id),"scene.node_already_has_geometry"),(SceneError::NodeHasNoGeometry(id),"scene.node_has_no_geometry"),(invalid(),"geometry.invalid_dimension")] {
        assert_eq!(error.code(),key);
    }
    assert!(std::error::Error::source(&invalid()).is_some());
}
