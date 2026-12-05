use maxcraft_core::{CoreError, Matrix4, Vec2, Vec3};
use maxcraft_geometry::{BoxParams, Mesh, PlaneParams, PrimitiveKind, VertexIndex};
use maxcraft_viewport::*;

fn v(x: f64,y: f64,z: f64) -> Vec3 { Vec3::new(x,y,z).unwrap() }
fn p(x: f64,y: f64) -> Vec2 { Vec2::new(x,y).unwrap() }
fn near(a: f64,b: f64) { assert!((a-b).abs() <= 1e-9*b.abs().max(1.0), "{a} != {b}"); }
fn near3(a: Vec3,b: Vec3) { for (a,b) in a.to_array().into_iter().zip(b.to_array()) { near(a,b); } }
fn screen(a: ScreenPoint,x: f64,y: f64,depth: f64) {
    near(a.position().x(),x); near(a.position().y(),y); near(a.depth(),depth);
}
fn size() -> ViewportSize { ViewportSize::new(800.0,400.0).unwrap() }
fn camera(projection: Projection) -> Camera {
    Camera::look_at(Vec3::ZERO,v(0.0,0.0,-1.0),Vec3::Y,projection,1.0,11.0).unwrap()
}
fn ortho() -> ViewProjection { camera(Projection::Orthographic { height:4.0 }).prepare(size()).unwrap() }
fn perspective() -> ViewProjection {
    camera(Projection::Perspective { fov_y:std::f64::consts::FRAC_PI_2 }).prepare(size()).unwrap()
}
fn clip(x:f64,y:f64,z:f64,w:f64) -> ClipPoint { ClipPoint::from_array([x,y,z,w]).unwrap() }

#[test]
fn size_and_aspect() {
    assert_eq!(size().width(),800.0);
    assert_eq!(size().height(),400.0);
    assert_eq!(size().aspect(),2.0);
}
#[test]
fn invalid_sizes() {
    for bad in [0.0,-1.0,f64::NAN,f64::INFINITY] {
        assert_eq!(ViewportSize::new(bad,1.0),Err(ViewportError::InvalidViewportSize));
        assert_eq!(ViewportSize::new(1.0,bad),Err(ViewportError::InvalidViewportSize));
    }
    assert!(ViewportSize::new(f64::MAX,f64::MIN_POSITIVE).is_err());
}
#[test]
fn invalid_depth_ranges() {
    for (n,f) in [(0.0,10.0),(-1.0,10.0),(1.0,1.0),(2.0,1.0),(f64::NAN,10.0),(1.0,f64::INFINITY)] {
        assert_eq!(Camera::look_at(Vec3::ZERO,Vec3::Z,Vec3::Y,Projection::Orthographic{height:2.0},n,f),Err(ViewportError::InvalidDepthRange));
    }
}
#[test]
fn invalid_lenses() {
    for projection in [
        Projection::Orthographic{height:0.0},Projection::Orthographic{height:f64::NAN},
        Projection::Perspective{fov_y:0.0},Projection::Perspective{fov_y:std::f64::consts::PI},
        Projection::Perspective{fov_y:f64::INFINITY},
    ] {
        assert_eq!(Camera::look_at(Vec3::ZERO,Vec3::Z,Vec3::Y,projection,1.0,10.0),Err(ViewportError::InvalidProjection));
    }
}
#[test]
fn degenerate_camera_basis() {
    for (target,up) in [(Vec3::ZERO,Vec3::Y),(Vec3::Z,Vec3::ZERO),(Vec3::Z,Vec3::Z),(Vec3::Z,v(1e-14,0.0,1.0))] {
        assert_eq!(Camera::look_at(Vec3::ZERO,target,up,Projection::Orthographic{height:2.0},1.0,10.0),Err(ViewportError::DegenerateCamera));
    }
}
#[test]
fn view_basis_is_orthonormal_and_right_handed() {
    let c=Camera::look_at(v(3.0,4.0,5.0),Vec3::ZERO,Vec3::Z,Projection::Orthographic{height:4.0},1.0,20.0).unwrap();
    for a in [c.right(),c.up(),c.forward()] { near(a.length().unwrap(),1.0); }
    near(c.right().dot(c.up()).unwrap(),0.0);
    near(c.right().dot(c.forward()).unwrap(),0.0);
    near(c.up().dot(c.forward()).unwrap(),0.0);
    near3(c.right().cross(c.up()).unwrap(),c.forward().try_scale(-1.0).unwrap());
    near3(c.view_matrix().transform_point(c.eye()).unwrap(),Vec3::ZERO);
    let target=c.view_matrix().transform_point(Vec3::ZERO).unwrap();
    near(target.x(),0.0); near(target.y(),0.0); assert!(target.z()<0.0);
}
#[test]
fn canonical_top_front_left_axes() {
    for (eye,up,right,forward) in [
        (v(0.0,0.0,5.0),Vec3::Y,Vec3::X,v(0.0,0.0,-1.0)),
        (v(0.0,-5.0,0.0),Vec3::Z,Vec3::X,Vec3::Y),
        (v(-5.0,0.0,0.0),Vec3::Z,v(0.0,-1.0,0.0),Vec3::X),
    ] {
        let c=Camera::look_at(eye,Vec3::ZERO,up,Projection::Orthographic{height:4.0},1.0,20.0).unwrap();
        near3(c.right(),right); near3(c.forward(),forward);
        screen(c.prepare(size()).unwrap().project(Vec3::ZERO).unwrap().unwrap(),400.0,200.0,4.0/19.0);
    }
}
#[test]
fn orthographic_center_and_y_down() {
    screen(ortho().project(v(0.0,0.0,-6.0)).unwrap().unwrap(),400.0,200.0,0.5);
    screen(ortho().project(v(2.0,1.0,-6.0)).unwrap().unwrap(),600.0,100.0,0.5);
}
#[test]
fn orthographic_depth_does_not_change_size() {
    let a=ortho().project(v(1.0,1.0,-2.0)).unwrap().unwrap();
    let b=ortho().project(v(1.0,1.0,-10.0)).unwrap().unwrap();
    assert_eq!(a.position(),b.position());
}
#[test]
fn perspective_foreshortening() {
    screen(perspective().project(v(1.0,0.0,-2.0)).unwrap().unwrap(),500.0,200.0,0.55);
    screen(perspective().project(v(1.0,0.0,-4.0)).unwrap().unwrap(),450.0,200.0,0.825);
}
#[test]
fn orthographic_near_far_mapping() {
    let a=ortho().world_to_clip(v(0.0,0.0,-1.0)).unwrap().to_array();
    let b=ortho().world_to_clip(v(0.0,0.0,-11.0)).unwrap().to_array();
    near(a[2]/a[3],-1.0); near(b[2]/b[3],1.0);
}
#[test]
fn perspective_near_far_mapping_and_w() {
    let a=perspective().world_to_clip(v(0.0,0.0,-1.0)).unwrap().to_array();
    let b=perspective().world_to_clip(v(0.0,0.0,-11.0)).unwrap().to_array();
    near(a[2]/a[3],-1.0); near(b[2]/b[3],1.0);
    near(a[3],1.0); near(b[3],11.0);
}
#[test]
fn six_plane_point_rejection() {
    for view in [ortho(),perspective()] {
        for point in [v(100.0,0.0,-5.0),v(-100.0,0.0,-5.0),v(0.0,100.0,-5.0),v(0.0,-100.0,-5.0),v(0.0,0.0,-0.5),v(0.0,0.0,-12.0),Vec3::ZERO,v(0.0,0.0,5.0)] {
            assert_eq!(view.project(point).unwrap(),None);
        }
    }
}
#[test]
fn clip_boundaries_are_inclusive() {
    for q in [clip(-1.0,0.0,0.0,1.0),clip(1.0,0.0,0.0,1.0),clip(0.0,-1.0,0.0,1.0),clip(0.0,1.0,0.0,1.0),clip(0.0,0.0,-1.0,1.0),clip(0.0,0.0,1.0,1.0)] {
        assert!(q.is_inside());
        assert!(ortho().project_clip(q).unwrap().is_some());
    }
    assert!(!clip(0.0,0.0,0.0,0.0).is_inside());
    assert!(!clip(0.0,0.0,0.0,-1.0).is_inside());
}
#[test]
fn projection_resize_preserves_aspect() {
    let c=camera(Projection::Orthographic{height:4.0});
    let a=c.prepare(size()).unwrap();
    let b=c.prepare(ViewportSize::new(400.0,400.0).unwrap()).unwrap();
    let q=v(1.0,1.0,-5.0);
    screen(a.project(q).unwrap().unwrap(),500.0,100.0,0.4);
    screen(b.project(q).unwrap().unwrap(),300.0,100.0,0.4);
}
#[test]
fn project_unproject_round_trip() {
    for view in [ortho(),perspective()] {
        for q in [v(0.0,0.0,-2.0),v(1.0,0.5,-5.0),v(-0.4,-0.8,-7.0)] {
            near3(view.unproject(view.project(q).unwrap().unwrap()).unwrap(),q);
        }
    }
}
#[test]
fn translated_rotated_camera_round_trip() {
    let c=Camera::look_at(v(3.0,4.0,5.0),Vec3::ZERO,Vec3::Z,Projection::Perspective{fov_y:1.0},0.1,100.0).unwrap();
    let view=c.prepare(size()).unwrap();
    near3(view.unproject(view.project(Vec3::ZERO).unwrap().unwrap()).unwrap(),Vec3::ZERO);
}
#[test]
fn inverse_matrix_is_consistent() {
    for view in [ortho(),perspective()] {
        let m=view.view_projection_matrix().try_mul(view.inverse_view_projection_matrix()).unwrap();
        for (a,b) in m.to_rows().into_iter().flatten().zip(Matrix4::IDENTITY.to_rows().into_iter().flatten()) { near(a,b); }
    }
}
#[test]
fn invalid_screen_inputs() {
    for depth in [-0.1,1.1,f64::NAN,f64::INFINITY] { assert_eq!(ScreenPoint::new(Vec2::ZERO,depth),Err(ViewportError::InvalidScreenPoint)); }
    for q in [p(-1.0,0.0),p(801.0,0.0),p(0.0,-1.0),p(0.0,401.0)] {
        assert_eq!(ortho().unproject(ScreenPoint::new(q,0.5).unwrap()),Err(ViewportError::InvalidScreenPoint));
    }
}
#[test]
fn orthographic_rays_are_parallel() {
    let a=ortho().screen_ray(p(400.0,200.0)).unwrap();
    let b=ortho().screen_ray(p(500.0,100.0)).unwrap();
    near3(a.origin,v(0.0,0.0,-1.0)); near3(b.origin,v(1.0,1.0,-1.0));
    near3(a.direction,v(0.0,0.0,-1.0)); near3(a.direction,b.direction);
}
#[test]
fn perspective_rays_diverge() {
    let a=perspective().screen_ray(p(400.0,200.0)).unwrap();
    let b=perspective().screen_ray(p(600.0,200.0)).unwrap();
    near3(a.direction,v(0.0,0.0,-1.0));
    near3(b.direction,v(1.0,0.0,-1.0).normalized().unwrap());
    near3(b.origin,v(1.0,0.0,-1.0));
}
#[test]
fn clip_inside_segment_unchanged() {
    let a=clip(-0.5,0.0,0.0,1.0); let b=clip(0.5,0.0,0.0,1.0);
    assert_eq!(clip_segment(a,b).unwrap(),Some([a,b]));
}
#[test]
fn clip_rejects_same_outside_halfspace() {
    for axis in 0..3 {
        for sign in [-1.0,1.0] {
            let mut a=[0.0,0.0,0.0,1.0]; a[axis]=sign*2.0;
            let mut b=a; b[(axis+1)%3]=0.5;
            assert_eq!(clip_segment(ClipPoint::from_array(a).unwrap(),ClipPoint::from_array(b).unwrap()).unwrap(),None);
        }
    }
}
#[test]
fn clip_crosses_all_six_planes() {
    for axis in 0..3 {
        let mut a = [0.0, 0.0, 0.0, 1.0];
        a[axis] = -2.0;
        let mut b=a; b[axis]=2.0;
        let [x,y]=clip_segment(ClipPoint::from_array(a).unwrap(),ClipPoint::from_array(b).unwrap()).unwrap().unwrap();
        near(x.to_array()[axis],-1.0); near(y.to_array()[axis],1.0);
    }
}
#[test]
fn clip_reversed_and_tangent() {
    let a=clip(-2.0,0.0,0.0,1.0); let b=clip(2.0,0.0,0.0,1.0);
    let [x,y]=clip_segment(a,b).unwrap().unwrap();
    assert_eq!(clip_segment(b,a).unwrap(),Some([y,x]));
    let c=clip(-1.0,1.0,0.0,1.0);
    assert_eq!(clip_segment(clip(-2.0,2.0,0.0,1.0),c).unwrap(),Some([c,c]));
}
#[test]
fn clip_disjoint_intervals_rejected() {
    assert_eq!(clip_segment(clip(-3.0,0.5,0.0,1.0),clip(0.5,3.0,0.0,1.0)).unwrap(),None);
}
#[test]
fn perspective_segment_crossing_eye_and_near() {
    let s=perspective().project_segment(v(0.0,0.0,2.0),v(0.0,0.0,-6.0)).unwrap().unwrap();
    screen(s.start,400.0,200.0,0.0);
    near(s.end.depth(),11.0/12.0);
}
#[test]
fn segment_crossing_viewport_edges() {
    let s=ortho().project_segment(v(-8.0,0.0,-6.0),v(8.0,0.0,-6.0)).unwrap().unwrap();
    screen(s.start,0.0,200.0,0.5); screen(s.end,800.0,200.0,0.5);
}
#[test]
fn segment_crossing_far_plane() {
    let s=perspective().project_segment(v(0.0,0.0,-5.0),v(0.0,0.0,-20.0)).unwrap().unwrap();
    near(s.end.depth(),1.0);
}
#[test]
fn clip_nonfinite_and_overflow_rejected() {
    assert_eq!(ClipPoint::from_array([f64::NAN,0.0,0.0,1.0]),Err(ViewportError::CoordinateRange));
    assert_eq!(clip_segment(clip(f64::MAX,0.0,0.0,f64::MAX),clip(0.0,0.0,0.0,1.0)),Err(ViewportError::CoordinateRange));
}
#[test]
fn extreme_projection_rejected() {
    let c=camera(Projection::Orthographic{height:f64::from_bits(1)});
    assert!(c.prepare(size()).is_err());
    let c=Camera::look_at(Vec3::ZERO,v(0.0,0.0,-1.0),Vec3::Y,Projection::Perspective{fov_y:1.0},1e-100,1e100).unwrap();
    assert_eq!(c.prepare(size()),Err(ViewportError::CoordinateRange));
}
#[test]
fn box_wireframe_has_unique_polygon_edges() {
    let mesh=BoxParams::default().generate().unwrap();
    let model=Matrix4::translation(v(0.0,0.0,-5.0));
    let edges=project_wireframe(&mesh,model,perspective()).unwrap();
    assert_eq!(edges.len(),12);
    assert!(edges.windows(2).all(|pair|pair[0].edge<pair[1].edge));
    assert_eq!(edges,project_wireframe(&mesh,model,perspective()).unwrap());
}
#[test]
fn plane_has_no_triangulation_diagonal() {
    let mesh=PlaneParams::default().generate().unwrap();
    let edges=project_wireframe(&mesh,Matrix4::translation(v(0.0,0.0,-5.0)),ortho()).unwrap();
    assert_eq!(edges.len(),4);
}
#[test]
fn wireframe_all_ten_primitives() {
    let view=Camera::look_at(v(0.0,0.0,10.0),Vec3::ZERO,Vec3::Y,Projection::Orthographic{height:8.0},1.0,30.0).unwrap().prepare(size()).unwrap();
    for kind in PrimitiveKind::ALL {
        let mesh=kind.default_params().generate().unwrap();
        assert_eq!(project_wireframe(&mesh,Matrix4::IDENTITY,view).unwrap().len(),mesh.topology().edge_count());
    }
}
#[test]
fn wireframe_rejects_outside_mesh() {
    let mesh=BoxParams::default().generate().unwrap();
    assert!(project_wireframe(&mesh,Matrix4::translation(v(100.0,0.0,-5.0)),ortho()).unwrap().is_empty());
}
#[test]
fn wireframe_affine_reflection_and_zero_scale() {
    let mesh=BoxParams::default().generate().unwrap();
    let model=Matrix4::translation(v(0.0,0.0,-5.0)).try_mul(Matrix4::scaling(v(-2.0,0.0,1.0))).unwrap();
    assert_eq!(project_wireframe(&mesh,model,ortho()).unwrap().len(),12);
}
#[test]
fn wireframe_rejects_projective_model() {
    let mesh=BoxParams::default().generate().unwrap();
    assert_eq!(project_wireframe(&mesh,perspective().projection_matrix(),ortho()),Err(ViewportError::NonAffineModel));
}
#[test]
fn wireframe_empty_and_loose_vertices() {
    let mesh=Mesh::new(vec![Vec3::ZERO],vec![]).unwrap();
    assert!(project_wireframe(&mesh,Matrix4::IDENTITY,ortho()).unwrap().is_empty());
    assert!(project_wireframe(&Mesh::default(),Matrix4::IDENTITY,ortho()).unwrap().is_empty());
}
#[test]
fn wireframe_clips_crossing_polygon_edges() {
    let mesh=Mesh::new(vec![v(-8.0,-1.0,-5.0),v(8.0,-1.0,-5.0),v(8.0,1.0,-5.0),v(-8.0,1.0,-5.0)],
        vec![vec![VertexIndex(0),VertexIndex(1),VertexIndex(2),VertexIndex(3)]]).unwrap();
    let edges=project_wireframe(&mesh,Matrix4::IDENTITY,ortho()).unwrap();
    assert_eq!(edges.len(),2);
    for edge in edges { near(edge.segment.start.position().x().min(edge.segment.end.position().x()),0.0); near(edge.segment.start.position().x().max(edge.segment.end.position().x()),800.0); }
}
#[test]
fn wireframe_vertex_budget_checked() {
    let mesh=Mesh::new(vec![Vec3::ZERO;MAX_WIREFRAME_VERTICES+1],vec![]).unwrap();
    assert_eq!(project_wireframe(&mesh,Matrix4::IDENTITY,ortho()),Err(ViewportError::WorkLimitExceeded));
}
#[test]
fn wireframe_numerical_failure_is_not_culling() {
    let mesh=BoxParams{width:4.0,..BoxParams::default()}.generate().unwrap();
    assert!(matches!(project_wireframe(&mesh,Matrix4::scaling(v(f64::MAX,1.0,1.0)),ortho()),Err(ViewportError::Math(_))));
}
#[test]
fn stable_error_codes_and_sources() {
    for (error,key) in [
        (ViewportError::InvalidViewportSize,"viewport.invalid_size"),(ViewportError::InvalidDepthRange,"viewport.invalid_depth_range"),
        (ViewportError::InvalidProjection,"viewport.invalid_projection"),(ViewportError::DegenerateCamera,"viewport.degenerate_camera"),
        (ViewportError::InvalidScreenPoint,"viewport.invalid_screen_point"),(ViewportError::CoordinateRange,"viewport.coordinate_range"),
        (ViewportError::NonAffineModel,"viewport.non_affine_model"),(ViewportError::WorkLimitExceeded,"viewport.work_limit_exceeded"),
        (ViewportError::AllocationFailed,"viewport.allocation_failed"),(ViewportError::Math(CoreError::NonFiniteResult),"core.non_finite_result"),
    ] { assert_eq!(error.code(),key); assert_eq!(error.to_string(),key); }
    assert!(std::error::Error::source(&ViewportError::Math(CoreError::NonFiniteResult)).is_some());
}
