use maxcraft_core::{Matrix4,NodeId,Vec2,Vec3};
use maxcraft_geometry::{Mesh,VertexIndex};
use maxcraft_viewport::{face_feature,raycast,Camera,PlacementTarget,Projection,RayMesh,ViewProjection,ViewportSize};

fn v(x:f64,y:f64,z:f64)->Vec3 {Vec3::new(x,y,z).unwrap()}
fn screen(x:f64,y:f64)->Vec2 {Vec2::new(x,y).unwrap()}
fn camera(projection:Projection)->ViewProjection {
    Camera::look_at(Vec3::ZERO,v(0.,0.,-1.),Vec3::Y,projection,1.,11.).unwrap()
        .prepare(ViewportSize::new(200.,100.).unwrap()).unwrap()
}
fn quad()->Mesh {
    Mesh::new(vec![v(-1.,-1.,-4.),v(1.,-1.,-4.),v(1.,1.,-4.),v(-1.,1.,-4.)],
        vec![(0..4).map(VertexIndex).collect()]).unwrap()
}
fn pick(mesh:&Mesh,model:Matrix4,view:ViewProjection,cursor:Vec2,target:PlacementTarget,radius:f64)->Option<Vec3> {
    let hit=raycast(view.ray_query(cursor).unwrap(),&[RayMesh {node:NodeId::from_raw(1).unwrap(),mesh,model}]).unwrap().unwrap();
    face_feature(mesh,model,hit,view,cursor,radius,target).unwrap()
}
fn near(a:Vec3,b:Vec3) {assert!(a.distance(b).unwrap()<1e-8,"{a:?} != {b:?}");}

#[test]
fn f9d2b3_vertex_uses_original_corners_and_radius() {
    let mesh=quad();
    let view=camera(Projection::Orthographic {height:4.});
    near(pick(&mesh,Matrix4::IDENTITY,view,screen(77.,27.),PlacementTarget::Vertex,7.).unwrap(),v(-1.,1.,-4.));
    assert!(pick(&mesh,Matrix4::IDENTITY,view,screen(100.,50.),PlacementTarget::Vertex,7.).is_none());
}
#[test]
fn f9d2b3_edge_excludes_triangulation_diagonal() {
    let mesh=quad();
    let view=camera(Projection::Orthographic {height:4.});
    assert!(pick(&mesh,Matrix4::IDENTITY,view,screen(100.,50.),PlacementTarget::Edge,7.).is_none());
    near(pick(&mesh,Matrix4::IDENTITY,view,screen(108.,27.),PlacementTarget::Edge,7.).unwrap(),v(0.32,1.,-4.));
}
#[test]
fn f9d2b3_edge_is_perspective_correct() {
    let mesh=Mesh::new(vec![v(-1.,-1.,-3.),v(1.,-1.,-5.),v(1.,1.,-5.),v(-1.,1.,-3.)],
        vec![(0..4).map(VertexIndex).collect()]).unwrap();
    let view=camera(Projection::Perspective {fov_y:1.0});
    let target=v(0.4,1.,-4.4);
    let p=view.project(target).unwrap().unwrap().position();
    // Query precisely on the edge; the original ray intersection is valid.
    near(pick(&mesh,Matrix4::IDENTITY,view,p,PlacementTarget::Edge,7.).unwrap(),target);
}
#[test]
fn f9d2b3_face_center_is_area_weighted_not_triangle_or_corner_mean() {
    let mesh=Mesh::new(vec![v(0.,0.,-4.),v(2.,0.,-4.),v(1.,1.,-4.),v(0.,1.,-4.)],
        vec![(0..4).map(VertexIndex).collect()]).unwrap();
    let view=camera(Projection::Orthographic {height:4.});
    let p=view.project(v(0.2,0.2,-4.)).unwrap().unwrap().position();
    near(pick(&mesh,Matrix4::IDENTITY,view,p,PlacementTarget::FaceCenter,7.).unwrap(),v(7./9.,4./9.,-4.));
}
#[test]
fn f9d2b3_feature_uses_world_model_and_clip() {
    let mesh=quad();
    let view=camera(Projection::Orthographic {height:4.});
    let model=Matrix4::translation(v(0.5,0.5,0.))
        .try_mul(Matrix4::scaling(v(0.5,1.5,1.))).unwrap();
    let p=view.project(v(0.5,0.5,-4.)).unwrap().unwrap().position();
    near(pick(&mesh,model,view,p,PlacementTarget::FaceCenter,7.).unwrap(),v(0.5,0.5,-4.));
}

fn global_object(mesh:&Mesh,id:u64,model:Matrix4)->RayMesh<'_> {
    RayMesh {node:NodeId::from_raw(id).unwrap(),mesh,model}
}

#[test]
fn f9d2b3b_outside_silhouette_vertex_and_edge() {
    use maxcraft_viewport::pick_feature;
    let mesh=quad();
    let view=camera(Projection::Orthographic {height:4.});
    let objects=[global_object(&mesh,1,Matrix4::IDENTITY)];
    for (cursor,target,expected) in [
        (screen(72.,22.),PlacementTarget::Vertex,v(-1.,1.,-4.)),
        (screen(108.,21.),PlacementTarget::Edge,v(0.32,1.,-4.)),
    ] {
        assert!(raycast(view.ray_query(cursor).unwrap(),&objects).unwrap().is_none());
        let hit=pick_feature(&objects,view,cursor,7.,target,|_|true).unwrap().unwrap();
        near(hit.point,expected);
    }
    assert!(pick_feature(&objects,view,screen(65.,15.),7.,PlacementTarget::Vertex,|_|true).unwrap().is_none());
}

#[test]
fn f9d2b3b_depth_tie_is_independent_of_submission_order() {
    use maxcraft_viewport::pick_feature;
    let mesh=quad();
    let view=camera(Projection::Orthographic {height:4.});
    let a=global_object(&mesh,9,Matrix4::IDENTITY);
    let b=global_object(&mesh,2,Matrix4::translation(v(0.,0.,1.)));
    for objects in [[a,b],[b,a]] {
        let hit=pick_feature(&objects,view,screen(72.,22.),7.,PlacementTarget::Vertex,|_|true).unwrap().unwrap();
        near(hit.point,v(-1.,1.,-3.));
        assert_eq!(hit.surface.surface.node,b.node);
    }
    let c=global_object(&mesh,1,Matrix4::IDENTITY);
    let hit=pick_feature(&[a,c],view,screen(72.,22.),7.,PlacementTarget::Vertex,|_|true).unwrap().unwrap();
    assert_eq!(hit.surface.surface.node,c.node);
}

#[test]
fn f9d2b3b_hidden_candidate_falls_back_to_next_visible_feature() {
    use maxcraft_viewport::pick_feature;
    let mesh=quad();
    let view=camera(Projection::Orthographic {height:4.});
    // Cover the closest corner with a small ineligible occluder. Its
    // footprint does not cover the cursor or the other eligible corner.
    let cover=Mesh::new(vec![v(-1.04,0.96,-3.),v(-0.96,0.96,-3.),v(-0.96,1.04,-3.),v(-1.04,1.04,-3.)],
        vec![(0..4).map(VertexIndex).collect()]).unwrap();
    let a=global_object(&mesh,1,Matrix4::IDENTITY);
    let b=global_object(&cover,2,Matrix4::IDENTITY);
    let c=global_object(&mesh,3,Matrix4::translation(v(-0.3,0.,0.)));
    let hit=pick_feature(&[a,b,c],view,screen(73.,25.),10.,PlacementTarget::Vertex,|id|id!=b.node).unwrap().unwrap();
    near(hit.point,v(-1.3,1.,-4.));
    assert_eq!(hit.surface.surface.node,c.node);
    assert!(pick_feature(&[a,b],view,screen(75.,25.),7.,PlacementTarget::Vertex,|id|id!=b.node).unwrap().is_none());
}

#[test]
fn f9d2b3b_no_diagonal_no_loose_vertex_and_invalid_radius() {
    use maxcraft_viewport::pick_feature;
    let mesh=Mesh::new(vec![v(-1.,-1.,-4.),v(1.,-1.,-4.),v(1.,1.,-4.),v(-1.,1.,-4.),v(0.,0.,-3.)],
        vec![(0..4).map(VertexIndex).collect()]).unwrap();
    let view=camera(Projection::Orthographic {height:4.});
    let objects=[global_object(&mesh,1,Matrix4::IDENTITY)];
    for target in [PlacementTarget::Vertex,PlacementTarget::Edge] {
        assert!(pick_feature(&objects,view,screen(100.,50.),7.,target,|_|true).unwrap().is_none());
        assert!(pick_feature(&objects,view,screen(100.,50.),f64::NAN,target,|_|true).is_err());
    }
}

#[test]
fn f9d2b3b_shared_edge_uses_incident_cursor_face() {
    use maxcraft_viewport::pick_feature;
    let mesh=Mesh::new(vec![v(-1.,-1.,-4.),v(0.,-1.,-4.),v(0.,1.,-4.),v(-1.,1.,-4.),
        v(1.,-1.,-5.),v(1.,1.,-5.)],
        vec![vec![VertexIndex(0),VertexIndex(1),VertexIndex(2),VertexIndex(3)],
            vec![VertexIndex(1),VertexIndex(4),VertexIndex(5),VertexIndex(2)]]).unwrap();
    let view=camera(Projection::Orthographic {height:4.});
    let objects=[global_object(&mesh,1,Matrix4::IDENTITY)];
    for (x,face) in [(97.,0),(103.,1)] {
        let hit=pick_feature(&objects,view,screen(x,50.),7.,PlacementTarget::Edge,|_|true).unwrap().unwrap();
        near(hit.point,v(0.,0.,-4.));
        assert_eq!(hit.surface.surface.face.0,face);
    }
}

#[test]
fn f9d2b3b_perspective_edge_outside_face() {
    use maxcraft_viewport::pick_feature;
    let mesh=Mesh::new(vec![v(-1.,-1.,-3.),v(1.,-1.,-5.),v(1.,1.,-5.),v(-1.,1.,-3.)],
        vec![(0..4).map(VertexIndex).collect()]).unwrap();
    let view=camera(Projection::Perspective {fov_y:1.0});
    let a=view.project(v(-1.,1.,-3.)).unwrap().unwrap().position();
    let b=view.project(v(1.,1.,-5.)).unwrap().unwrap().position();
    let mid=a.try_add(b).unwrap().try_div(2.).unwrap();
    let d=b.try_sub(a).unwrap().normalized().unwrap();
    let cursor=mid.try_add(screen(d.y(),-d.x()).try_scale(3.).unwrap()).unwrap();
    let objects=[global_object(&mesh,1,Matrix4::IDENTITY)];
    assert!(raycast(view.ray_query(cursor).unwrap(),&objects).unwrap().is_none());
    let hit=pick_feature(&objects,view,cursor,7.,PlacementTarget::Edge,|_|true).unwrap().unwrap();
    near(hit.point,v(-0.25,1.,-3.75));
}
