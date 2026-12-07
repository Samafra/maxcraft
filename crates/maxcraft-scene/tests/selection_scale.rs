//! Selected-forest scale and squash contracts, independent of the UI.
use maxcraft_core::{NodeId,Quaternion,SceneId,Transform,Vec3};
use maxcraft_geometry::PrimitiveKind;
use maxcraft_scene::{Scene,SceneCommand as C,SceneCommandOutcome,SceneHistory,SelectionMode};
const AXES:[Vec3;3]=[Vec3::X,Vec3::Y,Vec3::Z];
fn v(x:f64,y:f64,z:f64)->Vec3 {Vec3::new(x,y,z).unwrap()}
fn at(x:f64,y:f64,z:f64)->Transform {Transform::new(v(x,y,z),Quaternion::IDENTITY,Vec3::ONE)}
fn history()->SceneHistory {Scene::new(SceneId::from_raw(1).unwrap(),"Scale").unwrap().into_history(64)}
fn create(h:&mut SceneHistory,transform:Transform)->NodeId {
    let SceneCommandOutcome::NodeCreated(id)=h.execute(C::CreatePrimitive {name:"Box",transform,params:PrimitiveKind::Box.default_params()}).unwrap() else {panic!("box");};
    id
}
fn select(h:&mut SceneHistory,ids:&[NodeId]) {h.execute(C::SelectNodes {mode:SelectionMode::Replace,ids}).unwrap();}
fn near(a:Vec3,b:Vec3) {assert!(a.distance(b).unwrap()<1e-8,"{a:?} != {b:?}");}
fn scaled(p:Vec3,f:[f64;3])->Vec3 {Vec3::from_array(std::array::from_fn(|i|p.to_array()[i]*f[i])).unwrap()}
#[test]
fn shared_and_individual_scale_preserve_rotation_and_signs() {
    let mut h=history();
    let a=create(&mut h,Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,v(-2.,3.,4.)));
    let b=create(&mut h,at(2.,0.,0.));
    select(&mut h,&[a,b]);
    h.execute(C::SetSelectionLocked {locked:true}).unwrap();
    let before=h.state().clone();
    let count=h.undo_len();
    for center in [None,Some(Vec3::ZERO),Some(Vec3::X)] {
        let f=[2.,3.,1.];
        let (preview,changes)=before.preview_selection_scale(AXES,f,center).unwrap();
        assert_eq!(changes.len(),2);
        for id in [a,b] {
            let old=before.node(id).unwrap().local_transform();
            let new=preview.node(id).unwrap().local_transform();
            let expected=if let Some(c)=center {
                c.try_add(scaled(old.translation().try_sub(c).unwrap(),f)).unwrap()
            } else {old.translation()};
            near(new.translation(),expected);
            near(new.scale(),scaled(old.scale(),f));
            assert_eq!(new.rotation(),old.rotation());
        }
        assert_eq!(h.state(),&before);
        assert!(h.scale_selection_world(AXES,f,center).unwrap());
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
fn uniform_hierarchy_scale_inherits_once_through_nonuniform_parent() {
    let mut h=history();
    let p=create(&mut h,Transform::new(v(3.,1.,0.),Quaternion::from_axis_angle(Vec3::Z,0.3).unwrap(),v(2.,3.,1.)));
    let a=create(&mut h,at(2.,0.,0.));
    let b=create(&mut h,at(1.,0.,0.));
    h.execute(C::SetParent {id:a,parent:Some(p)}).unwrap();
    h.execute(C::SetParent {id:b,parent:Some(a)}).unwrap();
    select(&mut h,&[a,b]);
    let before=h.state().clone();
    let (preview,changes)=before.preview_selection_scale(AXES,[2.;3],Some(Vec3::ZERO)).unwrap();
    assert_eq!(changes.len(),1);
    for id in [a,b] {
        let old=before.geometry_matrix(id).unwrap();
        let new=preview.geometry_matrix(id).unwrap();
        near(new.transform_point(Vec3::ZERO).unwrap(),old.transform_point(Vec3::ZERO).unwrap().try_scale(2.).unwrap());
        for axis in AXES {
            near(new.transform_direction(axis).unwrap(),old.transform_direction(axis).unwrap().try_scale(2.).unwrap());
        }
    }
    assert_eq!(preview.node(b),before.node(b));
    assert_eq!(preview.node(p),before.node(p));
}
#[test]
fn unequal_factors_reject_mixed_columns_but_squash_plane_is_compatible() {
    let mut h=history();
    let a=create(&mut h,at(2.,0.,0.));
    let b=create(&mut h,Transform::new(v(-2.,0.,0.),Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_4).unwrap(),v(2.,3.,4.)));
    select(&mut h,&[a,b]);
    let before=h.state().clone();
    let counts=(h.undo_len(),h.redo_len());
    assert!(!before.selection_scale_supported(AXES,[2.,1.,1.]).unwrap());
    assert!(h.scale_selection_world(AXES,[2.,1.,1.],None).is_err());
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
    let f=[2.,2.,0.25];
    assert!(before.selection_scale_supported(AXES,f).unwrap());
    let (preview,_)=before.preview_selection_scale(AXES,f,None).unwrap();
    for id in [a,b] {
        let old=before.node(id).unwrap().local_transform().scale().to_array();
        let new=preview.node(id).unwrap().local_transform().scale().to_array();
        assert!((old.iter().product::<f64>()-new.iter().product::<f64>()).abs()<1e-8);
    }
}
#[test]
fn invalid_inputs_and_identity_preserve_redo() {
    let mut h=history();
    let a=create(&mut h,at(2.,0.,0.));
    select(&mut h,&[a]);
    h.execute(C::RenameNode {id:a,name:"Temporary"}).unwrap();
    h.undo();
    let before=h.state().clone();
    let counts=(h.undo_len(),h.redo_len());
    for f in [[0.,1.,1.],[-1.,1.,1.],[1e5,1.,1.],[f64::NAN,1.,1.]] {
        assert!(h.scale_selection_world(AXES,f,None).is_err());
    }
    assert!(h.scale_selection_world([Vec3::X,Vec3::X,Vec3::Z],[2.;3],None).is_err());
    assert!(!h.scale_selection_world(AXES,[1.;3],None).unwrap());
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
}
