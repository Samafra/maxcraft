//! Independent selected-forest rotation contracts.
use maxcraft_core::{NodeId,Quaternion,SceneId,Transform,Vec3};
use maxcraft_geometry::PrimitiveKind;
use maxcraft_scene::{Scene,SceneCommand as C,SceneCommandOutcome,SceneHistory,SelectionMode};
fn v(x:f64,y:f64,z:f64)->Vec3 {Vec3::new(x,y,z).unwrap()}
fn at(x:f64,y:f64,z:f64)->Transform {Transform::new(v(x,y,z),Quaternion::IDENTITY,Vec3::ONE)}
fn history()->SceneHistory {Scene::new(SceneId::from_raw(1).unwrap(),"Rotate").unwrap().into_history(64)}
fn create(h:&mut SceneHistory,transform:Transform)->NodeId {
    let SceneCommandOutcome::NodeCreated(id)=h.execute(C::CreatePrimitive {name:"Box",transform,params:PrimitiveKind::Box.default_params()}).unwrap() else {panic!("box");};
    id
}
fn select(h:&mut SceneHistory,ids:&[NodeId]) {h.execute(C::SelectNodes {mode:SelectionMode::Replace,ids}).unwrap();}
fn near(a:Vec3,b:Vec3) {assert!(a.distance(b).unwrap()<1e-8,"{a:?} != {b:?}");}
const ANGLE:f64=std::f64::consts::FRAC_PI_2;
#[test]
fn individual_and_shared_centers_preserve_scale_and_history() {
    let mut h=history();
    let a=create(&mut h,Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,v(2.,3.,4.)));
    let b=create(&mut h,at(2.,0.,0.));
    select(&mut h,&[a,b]);
    h.execute(C::SetSelectionLocked {locked:true}).unwrap();
    let before=h.state().clone();
    let count=h.undo_len();
    for center in [None,Some(Vec3::ZERO),Some(Vec3::X)] {
        let (preview,changes)=before.preview_selection_rotate(Vec3::Z,ANGLE,center).unwrap();
        assert_eq!(changes.len(),2);
        for id in [a,b] {
            let old=before.node(id).unwrap().local_transform();
            let new=preview.node(id).unwrap().local_transform();
            let expected=if let Some(c)=center {
                c.try_add(Quaternion::from_axis_angle(Vec3::Z,ANGLE).unwrap().rotate(old.translation().try_sub(c).unwrap()).unwrap()).unwrap()
            } else {old.translation()};
            near(new.translation(),expected);
            near(new.rotation().rotate(Vec3::X).unwrap(),Vec3::Y);
            assert_eq!(new.scale(),old.scale());
        }
        assert_eq!(h.state(),&before);
        assert!(h.rotate_selection_world(Vec3::Z,ANGLE,center).unwrap());
        assert_eq!(h.state(),&preview);
        assert_eq!(h.undo_len(),count+1);
        h.undo();
        assert_eq!(h.state(),&before);
        h.redo();
        assert_eq!(h.state(),&preview);
        h.undo();
    }
}
#[test]
fn hierarchy_rotates_once_through_effective_parent() {
    let mut h=history();
    let parent=create(&mut h,Transform::new(v(4.,2.,0.),Quaternion::from_axis_angle(Vec3::X,0.5).unwrap(),v(2.,2.,2.)));
    let root=create(&mut h,at(2.,0.,0.));
    let child=create(&mut h,at(1.,0.,0.));
    h.execute(C::SetParent {id:root,parent:Some(parent)}).unwrap();
    h.execute(C::SetParent {id:child,parent:Some(root)}).unwrap();
    select(&mut h,&[root,child]);
    let before=h.state().clone();
    let (preview,changes)=before.preview_selection_rotate(Vec3::Z,ANGLE,Some(Vec3::ZERO)).unwrap();
    assert_eq!(changes.len(),1);
    let q=Quaternion::from_axis_angle(Vec3::Z,ANGLE).unwrap();
    for id in [root,child] {
        let old=before.geometry_matrix(id).unwrap();
        let new=preview.geometry_matrix(id).unwrap();
        near(new.transform_point(Vec3::ZERO).unwrap(),q.rotate(old.transform_point(Vec3::ZERO).unwrap()).unwrap());
        for axis in [Vec3::X,Vec3::Y,Vec3::Z] {
            near(new.transform_direction(axis).unwrap(),q.rotate(old.transform_direction(axis).unwrap()).unwrap());
        }
    }
    assert_eq!(preview.node(child),before.node(child));
    assert_eq!(preview.node(parent),before.node(parent));
}
#[test]
fn incompatible_parent_and_full_turn_preserve_redo() {
    let mut h=history();
    let a=create(&mut h,at(2.,0.,0.));
    let p=create(&mut h,Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(2.,1.,1.)));
    let b=create(&mut h,at(3.,0.,0.));
    h.execute(C::SetParent {id:b,parent:Some(p)}).unwrap();
    select(&mut h,&[a,b]);
    h.execute(C::RenameNode {id:a,name:"Temporary"}).unwrap();
    h.undo();
    let before=h.state().clone();
    let counts=(h.undo_len(),h.redo_len());
    assert!(!before.selection_rotation_supported().unwrap());
    assert!(h.rotate_selection_world(Vec3::Z,ANGLE,None).is_err());
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
    select(&mut h,&[a]);
    h.execute(C::RenameNode {id:a,name:"Temporary"}).unwrap();
    h.undo();
    let before=h.state().clone();
    let counts=(h.undo_len(),h.redo_len());
    assert!(!h.rotate_selection_world(Vec3::Z,std::f64::consts::TAU,None).unwrap());
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
}
