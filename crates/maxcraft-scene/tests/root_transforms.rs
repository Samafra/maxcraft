//! Heterogeneous selected-root batches without a viewport or camera.
use maxcraft_core::{NodeId,Quaternion,SceneId,Transform,Vec3};
use maxcraft_geometry::PrimitiveKind;
use maxcraft_scene::{RootTransform as R,Scene,SceneCommand as C,SceneCommandOutcome,SceneError,SceneHistory,SelectionMode};
const AXES:[Vec3;3]=[Vec3::X,Vec3::Y,Vec3::Z];
const ANGLE:f64=std::f64::consts::FRAC_PI_2;
fn v(x:f64,y:f64,z:f64)->Vec3 {Vec3::new(x,y,z).unwrap()}
fn at(x:f64,y:f64,z:f64)->Transform {Transform::new(v(x,y,z),Quaternion::IDENTITY,Vec3::ONE)}
fn history()->SceneHistory {Scene::new(SceneId::from_raw(1).unwrap(),"Root transforms").unwrap().into_history(64)}
fn create(h:&mut SceneHistory,transform:Transform)->NodeId {
    let SceneCommandOutcome::NodeCreated(id)=h.execute(C::CreatePrimitive {name:"Box",transform,params:PrimitiveKind::Box.default_params()}).unwrap() else {panic!("box");};
    id
}
fn select(h:&mut SceneHistory,ids:&[NodeId]) {h.execute(C::SelectNodes {mode:SelectionMode::Replace,ids}).unwrap();}
fn near(a:Vec3,b:Vec3) {assert!(a.distance(b).unwrap()<1e-8,"{a:?} != {b:?}");}
fn move_by(displacement:Vec3)->R {R::Move {displacement}}
#[test]
fn different_world_displacements_through_parent_frames_and_locked_history() {
    let mut h=history();
    let p=create(&mut h,Transform::new(v(4.,2.,0.),Quaternion::from_axis_angle(Vec3::Z,ANGLE).unwrap(),v(2.,2.,2.)));
    let a=create(&mut h,at(2.,0.,0.));
    let b=create(&mut h,at(-2.,0.,0.));
    let child=create(&mut h,at(1.,0.,0.));
    h.execute(C::SetParent {id:b,parent:Some(p)}).unwrap();
    h.execute(C::SetParent {id:child,parent:Some(b)}).unwrap();
    select(&mut h,&[a,b,child]);
    h.execute(C::SetSelectionLocked {locked:true}).unwrap();
    let before=h.state().clone();
    let count=h.undo_len();
    let ops=[(a,move_by(Vec3::X)),(b,move_by(Vec3::Y))];
    let (preview,changes)=before.preview_root_transforms(&ops).unwrap();
    assert_eq!(changes.len(),2);
    for (id,d) in [(a,Vec3::X),(b,Vec3::Y),(child,Vec3::Y)] {
        let old=before.geometry_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap();
        let new=preview.geometry_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap();
        near(new.try_sub(old).unwrap(),d);
    }
    assert_eq!(preview.node(child),before.node(child));
    assert_eq!(preview.node(p),before.node(p));
    assert_eq!(h.state(),&before);
    assert!(h.transform_selection_roots(&ops).unwrap());
    assert_eq!(h.state(),&preview);
    assert_eq!(h.undo_len(),count+1);
    h.undo();
    assert_eq!(h.state(),&before);
    h.redo();
    assert_eq!(h.state(),&preview);
}
#[test]
fn different_rotation_axes_and_centers() {
    let mut h=history();
    let a=create(&mut h,at(2.,0.,0.));
    let b=create(&mut h,at(0.,2.,0.));
    select(&mut h,&[a,b]);
    let before=h.state().clone();
    let ops=[
        (a,R::Rotate {axis:Vec3::Z,radians:ANGLE,center:Some(Vec3::ZERO)}),
        (b,R::Rotate {axis:Vec3::X,radians:ANGLE,center:Some(Vec3::Y)}),
    ];
    let (preview,changes)=before.preview_root_transforms(&ops).unwrap();
    assert_eq!(changes.len(),2);
    let ta=preview.node(a).unwrap().local_transform();
    let tb=preview.node(b).unwrap().local_transform();
    near(ta.translation(),v(0.,2.,0.));
    near(tb.translation(),v(0.,1.,1.));
    near(ta.rotation().rotate(Vec3::X).unwrap(),Vec3::Y);
    near(tb.rotation().rotate(Vec3::Y).unwrap(),Vec3::Z);
    assert!(h.transform_selection_roots(&ops).unwrap());
    assert_eq!(h.state(),&preview);
    h.undo();
    assert_eq!(h.state(),&before);
}
#[test]
fn distinct_scale_bases_preserve_local_rotation_and_squash_volume() {
    let mut h=history();
    let a=create(&mut h,at(2.,0.,0.));
    let q=Quaternion::from_axis_angle(Vec3::Z,ANGLE).unwrap();
    let b=create(&mut h,Transform::new(v(0.,2.,0.),q,v(-2.,3.,4.)));
    select(&mut h,&[a,b]);
    let before=h.state().clone();
    let axes=[q.rotate(Vec3::X).unwrap(),q.rotate(Vec3::Y).unwrap(),q.rotate(Vec3::Z).unwrap()];
    let f=[4.,0.5,0.5];
    let ops=[
        (a,R::Scale {axes:AXES,factors:f,center:None}),
        (b,R::Scale {axes,factors:f,center:Some(Vec3::Y)}),
    ];
    let (preview,changes)=before.preview_root_transforms(&ops).unwrap();
    assert_eq!(changes.len(),2);
    let ta=preview.node(a).unwrap().local_transform();
    let tb=preview.node(b).unwrap().local_transform();
    near(ta.translation(),v(2.,0.,0.));
    near(tb.translation(),v(0.,5.,0.));
    near(ta.scale(),v(4.,0.5,0.5));
    near(tb.scale(),v(-8.,1.5,2.));
    assert_eq!(tb.rotation(),q);
    assert!((tb.scale().to_array().iter().product::<f64>()+24.).abs()<1e-8);
    assert!(h.transform_selection_roots(&ops).unwrap());
    assert_eq!(h.state(),&preview);
    h.undo();
    assert_eq!(h.state(),&before);
}
#[test]
fn batch_rejects_missing_extra_duplicate_unsorted_descendant_and_mixed_kind() {
    let mut h=history();
    let a=create(&mut h,at(0.,0.,0.));
    let b=create(&mut h,at(2.,0.,0.));
    let child=create(&mut h,at(1.,0.,0.));
    h.execute(C::SetParent {id:child,parent:Some(a)}).unwrap();
    select(&mut h,&[a,b,child]);
    let before=h.state().clone();
    let counts=(h.undo_len(),h.redo_len());
    let m=move_by(Vec3::X);
    let r=R::Rotate {axis:Vec3::Z,radians:ANGLE,center:None};
    for ops in [
        vec![],vec![(a,m)],vec![(a,m),(a,m)],vec![(b,m),(a,m)],
        vec![(a,m),(child,m)],vec![(a,m),(b,m),(child,m)],vec![(a,m),(b,r)],
    ] {
        assert_eq!(before.preview_root_transforms(&ops),Err(SceneError::InvalidSelectionTransformBatch));
        assert!(h.transform_selection_roots(&ops).is_err());
    }
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
}
#[test]
fn invalid_second_root_and_exact_noop_preserve_redo() {
    let mut h=history();
    let a=create(&mut h,at(2.,0.,0.));
    let b=create(&mut h,Transform::new(v(-2.,0.,0.),Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_4).unwrap(),Vec3::ONE));
    select(&mut h,&[a,b]);
    h.execute(C::RenameNode {id:a,name:"Temporary"}).unwrap();
    h.undo();
    let before=h.state().clone();
    let counts=(h.undo_len(),h.redo_len());
    let scale=R::Scale {axes:AXES,factors:[2.,1.,1.],center:None};
    let ops=[(a,scale),(b,scale)];
    assert_eq!(before.preview_root_transforms(&ops),Err(SceneError::IncompatibleSelectionScale(b)));
    assert!(h.transform_selection_roots(&ops).is_err());
    let ops=[(a,R::Rotate {axis:Vec3::Z,radians:ANGLE,center:None}),(b,R::Rotate {axis:Vec3::X,radians:f64::NAN,center:None})];
    assert!(h.transform_selection_roots(&ops).is_err());
    let zero=move_by(Vec3::ZERO);
    assert!(!h.transform_selection_roots(&[(a,zero),(b,zero)]).unwrap());
    let turns=[(a,R::Rotate {axis:Vec3::Z,radians:std::f64::consts::TAU,center:None}),(b,R::Rotate {axis:Vec3::X,radians:-std::f64::consts::TAU,center:None})];
    assert!(!h.transform_selection_roots(&turns).unwrap());
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
}
#[test]
fn common_and_batch_solvers_agree_including_empty_selection() {
    let mut h=history();
    assert!(!h.transform_selection_roots(&[]).unwrap());
    let a=create(&mut h,at(2.,0.,0.));
    let b=create(&mut h,at(-2.,0.,0.));
    select(&mut h,&[a,b]);
    let s=h.state();
    let d=v(1.,2.,3.);
    let m=move_by(d);
    assert_eq!(s.preview_root_transforms(&[(a,m),(b,m)]).unwrap(),s.preview_selection_move(d).unwrap());
    let r=R::Rotate {axis:Vec3::Z,radians:ANGLE,center:Some(Vec3::X)};
    assert_eq!(s.preview_root_transforms(&[(a,r),(b,r)]).unwrap(),s.preview_selection_rotate(Vec3::Z,ANGLE,Some(Vec3::X)).unwrap());
    let f=[2.,3.,4.];
    let op=R::Scale {axes:AXES,factors:f,center:Some(Vec3::X)};
    assert_eq!(s.preview_root_transforms(&[(a,op),(b,op)]).unwrap(),s.preview_selection_scale(AXES,f,Some(Vec3::X)).unwrap());
}
