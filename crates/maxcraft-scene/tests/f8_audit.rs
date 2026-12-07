//! F.8 consolidation: affected forest validation and bounded history.
use maxcraft_core::{NodeId,Quaternion,SceneId,Transform,Vec3};
use maxcraft_geometry::PrimitiveKind;
use maxcraft_scene::{PivotEdit,RootTransform as R,Scene,SceneCommand as C,SceneCommandOutcome,SceneHistory,SelectionMode};
fn v(x:f64,y:f64,z:f64)->Vec3 {Vec3::new(x,y,z).unwrap()}
fn at(x:f64,y:f64,z:f64)->Transform {Transform::new(v(x,y,z),Quaternion::IDENTITY,Vec3::ONE)}
fn history()->SceneHistory {Scene::new(SceneId::from_raw(1).unwrap(),"F8 audit").unwrap().into_history(4)}
fn create(h:&mut SceneHistory,transform:Transform)->NodeId {
    let SceneCommandOutcome::NodeCreated(id)=h.execute(C::CreatePrimitive {name:"Box",transform,params:PrimitiveKind::Box.default_params()}).unwrap() else {panic!("box");};
    id
}
fn select(h:&mut SceneHistory,ids:&[NodeId]) {h.execute(C::SelectNodes {mode:SelectionMode::Replace,ids}).unwrap();}
fn near(a:Vec3,b:Vec3) {assert!(a.distance(b).unwrap()<1e-8,"{a:?} != {b:?}");}

#[test]
fn f8_audit_many_roots_with_descendants_commit_once() {
    let mut h=history();
    let mut roots=Vec::new();
    let mut children=Vec::new();
    for i in 0..128 {
        let root=create(&mut h,at(f64::from(i)*3.,0.,0.));
        let child=create(&mut h,at(0.,2.,0.));
        h.execute(C::SetParent {id:child,parent:Some(root)}).unwrap();
        roots.push(root);
        children.push(child);
    }
    let untouched=create(&mut h,at(0.,0.,20.));
    let mut selection=roots.clone();
    selection.extend(&children);
    select(&mut h,&selection);
    let before=h.state().clone();
    assert_eq!(before.selected_transform_roots().unwrap(),roots);
    let ops:Vec<_>=roots.iter().enumerate().map(|(i,&id)|(id,R::Move {
        displacement:if i%2==0 {Vec3::X} else {Vec3::Y},
    })).collect();
    let (preview,changes)=before.preview_root_transforms(&ops).unwrap();
    assert_eq!(changes.len(),128);
    for (i,(&root,&child)) in roots.iter().zip(&children).enumerate() {
        let delta=if i%2==0 {Vec3::X} else {Vec3::Y};
        for id in [root,child] {
            let old=before.geometry_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap();
            let new=preview.geometry_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap();
            near(new.try_sub(old).unwrap(),delta);
        }
        assert_eq!(preview.node(child),before.node(child));
    }
    assert_eq!(preview.node(untouched),before.node(untouched));
    assert!(h.transform_selection_roots(&ops).unwrap());
    assert_eq!(h.state(),&preview);
    h.undo();
    assert_eq!(h.state(),&before);
    h.redo();
    assert_eq!(h.state(),&preview);
}

#[test]
fn f8_audit_compensated_descendant_geometry_and_links_preserve_world_delta() {
    let mut h=history();
    let root=create(&mut h,at(4.,0.,0.));
    let child=create(&mut h,at(1.,2.,0.));
    let grandchild=create(&mut h,at(0.,3.,1.));
    let other=create(&mut h,at(-3.,0.,0.));
    h.execute(C::SetParent {id:child,parent:Some(root)}).unwrap();
    h.execute(C::SetParent {id:grandchild,parent:Some(child)}).unwrap();
    let rotated=Transform::new(v(5.,1.,0.),Quaternion::from_axis_angle(Vec3::Z,0.4).unwrap(),Vec3::ONE);
    h.execute(C::EditPivot {id:root,transform:rotated,edit:PivotEdit::PivotOnly}).unwrap();
    h.execute(C::EditPivot {id:child,transform:at(2.,2.,1.),edit:PivotEdit::PivotOnly}).unwrap();
    select(&mut h,&[root,other,grandchild]);
    let before=h.state().clone();
    let delta=v(3.,-4.,2.);
    let (preview,changes)=before.preview_selection_move(delta).unwrap();
    assert_eq!(changes.len(),2);
    for id in [root,child,grandchild,other] {
        let old=before.geometry_matrix(id).unwrap();
        let new=preview.geometry_matrix(id).unwrap();
        near(new.transform_point(Vec3::ZERO).unwrap(),old.transform_point(Vec3::ZERO).unwrap().try_add(delta).unwrap());
        for axis in [Vec3::X,Vec3::Y,Vec3::Z] {
            near(new.transform_direction(axis).unwrap(),old.transform_direction(axis).unwrap());
        }
        assert_eq!(preview.node(id).unwrap().child_offset(),before.node(id).unwrap().child_offset());
    }
    assert_eq!(preview.node(child),before.node(child));
    assert_eq!(preview.node(grandchild),before.node(grandchild));
}

#[test]
fn f8_audit_descendant_overflow_rejects_complete_batch_and_keeps_redo() {
    let mut h=history();
    let a=create(&mut h,at(0.,0.,0.));
    let b=create(&mut h,Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(1e150,1.,1.)));
    let child=create(&mut h,Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(1e155,1.,1.)));
    h.execute(C::SetParent {id:child,parent:Some(b)}).unwrap();
    select(&mut h,&[a,b]);
    h.execute(C::RenameNode {id:a,name:"Temporary"}).unwrap();
    h.undo();
    let before=h.state().clone();
    assert!(before.geometry_matrix(child).is_ok());
    let counts=(h.undo_len(),h.redo_len());
    let scale=R::Scale {axes:[Vec3::X,Vec3::Y,Vec3::Z],factors:[1e4,1.,1.],center:None};
    let ops=[(a,scale),(b,scale)];
    // The local scales are finite; only the affected child world frame
    // overflows. The earlier valid root must not be committed.
    assert!(before.preview_root_transforms(&ops).is_err());
    assert!(h.transform_selection_roots(&ops).is_err());
    assert!(h.scale_selection_world([Vec3::X,Vec3::Y,Vec3::Z],[1e4,1.,1.],None).is_err());
    assert_eq!(h.state(),&before);
    assert_eq!((h.undo_len(),h.redo_len()),counts);
}
