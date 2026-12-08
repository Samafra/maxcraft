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
