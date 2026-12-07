use maxcraft_core::{Vec2, Vec3};
use maxcraft_viewport::{
    axis_delta, axis_parameter, axis_scale_factor, gizmo_world_length, plane_delta,
    project_gizmo, project_scale_feedback, rotation_delta, uniform_scale_factor, Camera, GizmoAxis, GizmoFrame,
    GizmoHandle, GizmoMode, GizmoPlane, Projection, ViewProjection, ViewportSize,
    GIZMO_RING_SEGMENTS,
};

fn v(x:f64,y:f64,z:f64) -> Vec3 { Vec3::new(x,y,z).unwrap() }
fn p(x:f64,y:f64) -> Vec2 { Vec2::new(x,y).unwrap() }
fn close(a:f64,b:f64) { assert!((a-b).abs()<1e-8,"{a} != {b}"); }
fn close_vec(a:Vec3,b:Vec3) {
    for (a,b) in a.to_array().into_iter().zip(b.to_array()) { close(a,b); }
}
fn camera(lens:Projection) -> ViewProjection {
    Camera::look_at(Vec3::ZERO,v(0.,0.,-1.),Vec3::Y,lens,1.,101.).unwrap()
        .prepare(ViewportSize::new(800.,400.).unwrap()).unwrap()
}
fn ortho() -> ViewProjection { camera(Projection::Orthographic {height:20.}) }
fn perspective() -> ViewProjection { camera(Projection::Perspective {fov_y:std::f64::consts::FRAC_PI_2}) }
fn frame() -> GizmoFrame { GizmoFrame::world(v(0.,0.,-10.)) }
fn screen(view:ViewProjection,point:Vec3) -> Vec2 { view.project(point).unwrap().unwrap().position() }

#[test]
fn gizmo_frame_normalizes_and_preserves_a_rotated_basis() {
    let f=GizmoFrame::new(v(1.,2.,3.),v(0.,2.,0.),v(-3.,0.,0.),v(0.,0.,4.)).unwrap();
    assert_eq!(f.pivot(),v(1.,2.,3.));
    assert_eq!(f.axis(GizmoAxis::X),Vec3::Y);
    assert_eq!(f.axis(GizmoAxis::Y),v(-1.,0.,0.));
    assert_eq!(f.axis(GizmoAxis::Z),Vec3::Z);
}

#[test]
fn gizmo_frame_rejects_zero_shear_and_reflection() {
    for axes in [[Vec3::ZERO,Vec3::Y,Vec3::Z],[Vec3::X,v(1.,1.,0.),Vec3::Z],
        [Vec3::X,Vec3::Y,v(0.,0.,-1.)],[Vec3::X,Vec3::X,Vec3::Z]] {
        assert!(GizmoFrame::new(Vec3::ZERO,axes[0],axes[1],axes[2]).is_err());
    }
}

#[test]
fn gizmo_world_length_orthographic_is_independent_of_depth() {
    let view=ortho();
    for depth in [-5.,-20.,-50.] {
        close(gizmo_world_length(view,v(0.,0.,depth),60.).unwrap().unwrap(),3.);
    }
}

#[test]
fn gizmo_world_length_perspective_tracks_depth() {
    let view=perspective();
    for depth in [5.,10.,20.] {
        let pivot=v(0.,0.,-depth);
        let length=gizmo_world_length(view,pivot,60.).unwrap().unwrap();
        close(length,depth*0.3);
        close(screen(view,pivot).distance(screen(view,pivot.try_add(Vec3::X.try_scale(length).unwrap()).unwrap())).unwrap(),60.);
    }
}

#[test]
fn gizmo_world_length_tracks_screen_transform() {
    let view=ortho().with_screen_transform(2.,p(10.,-5.)).unwrap();
    close(gizmo_world_length(view,frame().pivot(),60.).unwrap().unwrap(),1.5);
}

#[test]
fn gizmo_world_length_rejects_invalid_size_and_invisible_pivot() {
    let view=ortho();
    for size in [0.,-1.,f64::NAN,f64::INFINITY] {
        assert!(gizmo_world_length(view,frame().pivot(),size).is_err());
    }
    for pivot in [v(0.,0.,1.),v(0.,0.,-102.),v(50.,0.,-10.)] {
        assert!(project_gizmo(view,GizmoFrame::world(pivot),GizmoMode::Move,60.).unwrap().is_none());
    }
}

#[test]
fn gizmo_move_projects_visible_axes_and_plane() {
    let view=ortho();
    let g=project_gizmo(view,frame(),GizmoMode::Move,60.).unwrap().unwrap();
    assert_eq!(g.pivot().position(),p(400.,200.));
    assert_eq!(g.segments().len(),2);
    assert_eq!(g.planes().len(),1);
    assert_eq!(g.planes()[0].plane,GizmoPlane::XY);
    assert_eq!(g.uniform_center(),None);
    for line in g.segments() {
        close(line.segment.start.position().distance(line.segment.end.position()).unwrap(),60.);
    }
}

#[test]
fn gizmo_move_clips_axes_and_omits_partial_planes() {
    let view=ortho();
    let f=GizmoFrame::world(v(19.5,0.,-10.));
    let g=project_gizmo(view,f,GizmoMode::Move,60.).unwrap().unwrap();
    let x=g.segments().iter().find(|line|line.handle==GizmoHandle::Axis(GizmoAxis::X)).unwrap();
    close(x.segment.end.position().x(),800.);
    assert!(g.planes().is_empty());
}

#[test]
fn gizmo_hit_test_uses_segment_distance_and_plane_interior() {
    let g=project_gizmo(ortho(),frame(),GizmoMode::Move,60.).unwrap().unwrap();
    assert_eq!(g.hit_test(p(450.,202.),4.).unwrap().unwrap().handle,GizmoHandle::Axis(GizmoAxis::X));
    assert_eq!(g.hit_test(p(402.,150.),4.).unwrap().unwrap().handle,GizmoHandle::Axis(GizmoAxis::Y));
    assert_eq!(g.hit_test(p(418.,182.),4.).unwrap().unwrap().handle,GizmoHandle::Plane(GizmoPlane::XY));
    assert!(g.hit_test(p(450.,207.),4.).unwrap().is_none());
    assert!(g.hit_test(p(801.,200.),100.).unwrap().is_none());
    assert!(g.hit_test(p(400.,200.),0.).is_err());
    assert!(g.hit_test(p(400.,200.),f64::NAN).is_err());
}

#[test]
fn gizmo_hit_test_stable_tie_and_uniform_priority() {
    let g=project_gizmo(ortho(),frame(),GizmoMode::Move,60.).unwrap().unwrap();
    assert_eq!(g.hit_test(p(400.,200.),4.).unwrap().unwrap().handle,GizmoHandle::Axis(GizmoAxis::X));
    let g=project_gizmo(ortho(),frame(),GizmoMode::Scale,60.).unwrap().unwrap();
    assert_eq!(g.uniform_center(),Some(g.pivot()));
    assert_eq!(g.hit_test(p(402.,200.),4.).unwrap().unwrap().handle,GizmoHandle::Uniform);
}

#[test]
fn gizmo_rotate_ring_is_closed_and_pickable() {
    let g=project_gizmo(ortho(),frame(),GizmoMode::Rotate,60.).unwrap().unwrap();
    assert!(g.planes().is_empty());
    assert!(g.uniform_center().is_none());
    let ring:Vec<_>=g.segments().iter().filter(|line|line.handle==GizmoHandle::Ring(GizmoAxis::Z)).collect();
    assert_eq!(ring.len(),GIZMO_RING_SEGMENTS);
    for pair in ring.windows(2) {
        close(pair[0].segment.end.position().distance(pair[1].segment.start.position()).unwrap(),0.);
    }
    close(ring[0].segment.start.position().distance(ring.last().unwrap().segment.end.position()).unwrap(),0.);
    let diagonal=60./2_f64.sqrt();
    assert_eq!(g.hit_test(p(400.+diagonal,200.-diagonal),2.).unwrap().unwrap().handle,GizmoHandle::Ring(GizmoAxis::Z));
}

#[test]
fn gizmo_axis_delta_orthographic_is_signed_and_constrained() {
    let view=ortho();
    let start=p(420.,200.);
    close(axis_parameter(view,frame(),GizmoAxis::X,start).unwrap().unwrap(),1.);
    close_vec(axis_delta(view,frame(),GizmoAxis::X,start,p(460.,180.)).unwrap().unwrap(),v(2.,0.,0.));
    close_vec(axis_delta(view,frame(),GizmoAxis::X,start,p(380.,180.)).unwrap().unwrap(),v(-2.,0.,0.));
    close_vec(axis_delta(view,frame(),GizmoAxis::X,start,start).unwrap().unwrap(),Vec3::ZERO);
    assert!(axis_parameter(view,frame(),GizmoAxis::Z,start).unwrap().is_none());
}

#[test]
fn gizmo_axis_delta_perspective_uses_world_ray_not_pixel_ratio() {
    let view=perspective();
    let start=screen(view,v(1.,0.,-10.));
    let end=screen(view,v(3.,0.,-10.));
    close_vec(axis_delta(view,frame(),GizmoAxis::X,start,end).unwrap().unwrap(),v(2.,0.,0.));
}

#[test]
fn gizmo_axis_delta_respects_rotated_basis() {
    let view=ortho();
    let f=GizmoFrame::new(frame().pivot(),Vec3::Y,v(-1.,0.,0.),Vec3::Z).unwrap();
    close_vec(axis_delta(view,f,GizmoAxis::X,p(400.,180.),p(410.,140.)).unwrap().unwrap(),v(0.,2.,0.));
}

#[test]
fn gizmo_plane_delta_uses_world_plane_and_rejects_parallel() {
    let view=ortho();
    close_vec(plane_delta(view,frame(),GizmoPlane::XY,p(400.,200.),p(440.,160.)).unwrap().unwrap(),v(2.,2.,0.));
    assert!(plane_delta(view,frame(),GizmoPlane::XZ,p(400.,200.),p(440.,160.)).unwrap().is_none());
    assert!(plane_delta(view,GizmoFrame::world(v(0.,0.,1.)),GizmoPlane::XY,p(400.,200.),p(440.,160.)).unwrap().is_none());
}

#[test]
fn gizmo_plane_delta_perspective_preserves_plane_constraint() {
    let view=perspective();
    let a=screen(view,v(1.,1.,-10.));
    let b=screen(view,v(3.,-2.,-10.));
    close_vec(plane_delta(view,frame(),GizmoPlane::XY,a,b).unwrap().unwrap(),v(2.,-3.,0.));
}

#[test]
fn gizmo_rotation_delta_is_signed_in_world_space() {
    let view=ortho();
    let a=p(440.,200.);
    let up=p(400.,160.);
    let down=p(400.,240.);
    close(rotation_delta(view,frame(),GizmoAxis::Z,a,up).unwrap().unwrap(),std::f64::consts::FRAC_PI_2);
    close(rotation_delta(view,frame(),GizmoAxis::Z,a,down).unwrap().unwrap(),-std::f64::consts::FRAC_PI_2);
    close(rotation_delta(view,frame(),GizmoAxis::Z,a,a).unwrap().unwrap(),0.);
    assert!(rotation_delta(view,frame(),GizmoAxis::Z,a,p(400.,200.)).unwrap().is_none());
    assert!(rotation_delta(view,frame(),GizmoAxis::X,a,up).unwrap().is_none());
}

#[test]
fn gizmo_scale_factors_are_positive_and_reject_singular_drags() {
    let view=ortho();
    let a=p(440.,200.);
    close(axis_scale_factor(view,frame(),GizmoAxis::X,a,p(480.,200.)).unwrap().unwrap(),2.);
    close(axis_scale_factor(view,frame(),GizmoAxis::X,a,p(420.,200.)).unwrap().unwrap(),0.5);
    assert!(axis_scale_factor(view,frame(),GizmoAxis::X,a,p(360.,200.)).unwrap().is_none());
    assert!(axis_scale_factor(view,frame(),GizmoAxis::X,p(400.,200.),a).unwrap().is_none());
    assert!(axis_scale_factor(view,frame(),GizmoAxis::X,a,p(400.,200.)).unwrap().is_none());
    let center=p(400.,200.);
    close(uniform_scale_factor(center,a,p(400.,120.)).unwrap().unwrap(),2.);
    close(uniform_scale_factor(center,a,p(400.,180.)).unwrap().unwrap(),0.5);
    assert!(uniform_scale_factor(center,center,a).unwrap().is_none());
    assert!(uniform_scale_factor(center,a,center).unwrap().is_none());
}

#[test]
fn gizmo_ray_solvers_reject_out_of_viewport_coordinates() {
    let view=ortho();
    assert!(axis_parameter(view,frame(),GizmoAxis::X,p(-1.,200.)).is_err());
    assert!(plane_delta(view,frame(),GizmoPlane::XY,p(400.,200.),p(801.,200.)).is_err());
    assert!(rotation_delta(view,frame(),GizmoAxis::Z,p(400.,-1.),p(400.,200.)).is_err());
}

#[test]
fn gizmo_scale_feedback_stretches_and_filters_projected_handles() {
    let mut g=project_scale_feedback(ortho(),frame(),60.,[2.,0.5,1.]).unwrap().unwrap();
    let x=g.segments().iter().find(|line|line.handle==GizmoHandle::Axis(GizmoAxis::X)).unwrap();
    close(x.segment.start.position().distance(x.segment.end.position()).unwrap(),120.);
    let y=g.segments().iter().find(|line|line.handle==GizmoHandle::Axis(GizmoAxis::Y)).unwrap();
    close(y.segment.start.position().distance(y.segment.end.position()).unwrap(),30.);
    assert!(g.uniform_center().is_some());
    g.retain_handles(|handle|handle==GizmoHandle::Axis(GizmoAxis::Y));
    assert!(g.uniform_center().is_none());
    assert!(g.planes().is_empty());
    assert_eq!(g.segments().len(),1);
    assert!(g.hit_test(p(500.,200.),4.).unwrap().is_none());
    assert_eq!(g.hit_test(p(400.,180.),4.).unwrap().unwrap().handle,GizmoHandle::Axis(GizmoAxis::Y));
    assert!(project_scale_feedback(ortho(),frame(),60.,[0.,1.,1.]).is_err());
    assert!(project_scale_feedback(ortho(),frame(),60.,[1.,f64::NAN,1.]).is_err());
}

#[test]
fn gizmo_gimbal_axes_allow_nonorthogonal_and_coincident_rings_only() {
    let view=ortho();
    let pivot=frame().pivot();
    let gimbal=GizmoFrame::rotation_axes(pivot,[v(1.,0.,1.),Vec3::Y,Vec3::Z]).unwrap();
    close(gimbal.axis(GizmoAxis::X).dot(gimbal.axis(GizmoAxis::Z)).unwrap(),0.5_f64.sqrt());
    let projected=project_gizmo(view,gimbal,GizmoMode::Rotate,60.).unwrap().unwrap();
    for axis in GizmoAxis::ALL {
        assert!(projected.segments().iter().any(|line|line.handle==GizmoHandle::Ring(axis)));
    }
    assert!(project_gizmo(view,gimbal,GizmoMode::Move,60.).is_err());
    assert!(project_gizmo(view,gimbal,GizmoMode::Scale,60.).is_err());
    assert!(axis_parameter(view,gimbal,GizmoAxis::X,p(430.,200.)).is_err());
    assert!(plane_delta(view,gimbal,GizmoPlane::XY,p(400.,200.),p(430.,210.)).is_err());
    let locked=GizmoFrame::rotation_axes(pivot,[Vec3::Z,Vec3::Y,Vec3::Z]).unwrap();
    assert!(project_gizmo(view,locked,GizmoMode::Rotate,60.).unwrap().is_some());
    assert!(GizmoFrame::rotation_axes(pivot,[Vec3::ZERO,Vec3::Y,Vec3::Z]).is_err());
    assert_eq!(gimbal.with_pivot(Vec3::X).pivot(),Vec3::X);
    assert_eq!(gimbal.with_pivot(Vec3::X).axis(GizmoAxis::X),gimbal.axis(GizmoAxis::X));
}
