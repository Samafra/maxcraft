use maxcraft_core::{Vec2, Vec3};
use maxcraft_viewport::{project_wireframe, Camera, Projection, ViewProjection, ViewportError, ViewportSize};
use maxcraft_geometry::{BoxParams, Mesh, VertexIndex};
use maxcraft_core::Matrix4;

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn p(x: f64, y: f64) -> Vec2 { Vec2::new(x, y).unwrap() }
fn near(a: f64, b: f64) { assert!((a - b).abs() < 1e-8, "{a} != {b}"); }
fn projection(perspective: bool) -> ViewProjection {
    let lens = if perspective { Projection::Perspective { fov_y: std::f64::consts::FRAC_PI_2 } } else { Projection::Orthographic { height: 4.0 } };
    Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y, lens, 1.0, 11.0).unwrap()
        .prepare(ViewportSize::new(800.0, 400.0).unwrap()).unwrap()
}

#[test]
fn post_projection_transform_preserves_optical_matrices_and_depth() {
    for perspective in [false, true] {
        let optical = projection(perspective);
        let mapped = optical.with_screen_transform(1.5, p(30.0, -20.0)).unwrap();
        assert_eq!(mapped.view_matrix(), optical.view_matrix());
        assert_eq!(mapped.projection_matrix(), optical.projection_matrix());
        for point in [v(0.5, 0.25, -2.0), v(0.5, 0.25, -5.0), v(-0.5, 0.5, -8.0)] {
            let a = optical.project(point).unwrap().unwrap();
            let b = mapped.project(point).unwrap().unwrap();
            near(b.position().x(), 400.0 + (a.position().x() - 400.0) * 1.5 + 30.0);
            near(b.position().y(), 200.0 + (a.position().y() - 200.0) * 1.5 - 20.0);
            near(a.depth(), b.depth());
        }
    }
}

#[test]
fn transform_can_reveal_previously_outside_points() {
    for perspective in [false, true] {
        let optical = projection(perspective);
        let point = v(5.0, 0.0, -2.0);
        assert!(optical.project(point).unwrap().is_none());
        let mapped = optical.with_screen_transform(0.5, Vec2::ZERO).unwrap();
        assert!(mapped.project(point).unwrap().is_some());
    }
}

#[test]
fn final_clipping_and_near_far_remain_active() {
    for perspective in [false, true] {
        let mapped = projection(perspective).with_screen_transform(2.0, p(20.0, 30.0)).unwrap();
        for point in [v(0.0, 0.0, -0.5), v(0.0, 0.0, -12.0), v(0.0, 0.0, 1.0)] {
            assert!(mapped.project(point).unwrap().is_none());
        }
        let segment = mapped.project_segment(v(-100.0, 0.0, -5.0), v(100.0, 0.0, -5.0)).unwrap().unwrap();
        near(segment.start.position().x(), 0.0);
        near(segment.end.position().x(), 800.0);
        near(segment.start.position().y(), 230.0);
        near(segment.end.position().y(), 230.0);
    }
}

#[test]
fn transformed_unprojection_recovers_world_point() {
    for perspective in [false, true] {
        let view = projection(perspective).with_screen_transform(0.75, p(50.0, 20.0)).unwrap();
        let point = v(0.5, -0.25, -5.0);
        let recovered = view.unproject(view.project(point).unwrap().unwrap()).unwrap();
        for (a, b) in recovered.to_array().into_iter().zip(point.to_array()) { near(a, b); }
    }
}

#[test]
fn screen_ray_matches_inverse_screen_mapping() {
    for perspective in [false, true] {
        let optical = projection(perspective);
        let mapped = optical.with_screen_transform(2.0, p(40.0, -20.0)).unwrap();
        let a = mapped.screen_ray(p(540.0, 220.0)).unwrap();
        let b = optical.screen_ray(p(450.0, 220.0)).unwrap();
        for (x, y) in a.origin.to_array().into_iter().zip(b.origin.to_array()) { near(x, y); }
        for (x, y) in a.direction.to_array().into_iter().zip(b.direction.to_array()) { near(x, y); }
    }
}

#[test]
fn transform_replacement_and_identity_reset() {
    let optical = projection(true);
    let changed = optical.with_screen_transform(2.0, p(100.0, 50.0)).unwrap();
    let reset = changed.with_screen_transform(1.0, Vec2::ZERO).unwrap();
    assert_eq!(reset, optical);
    assert_eq!(changed.with_screen_transform(0.5, Vec2::ZERO).unwrap(),
        optical.with_screen_transform(0.5, Vec2::ZERO).unwrap());
}

#[test]
fn invalid_scales_and_overflow_rejected() {
    let optical = projection(false);
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(optical.with_screen_transform(scale, Vec2::ZERO), Err(ViewportError::InvalidProjection));
    }
    assert!(optical.with_screen_transform(f64::from_bits(1), Vec2::ZERO).is_err());
}

#[test]
fn wireframe_uses_final_frustum_not_initial_frustum() {
    let optical = projection(false);
    let mesh = Mesh::new(vec![v(5.0, -0.5, -5.0), v(6.0, -0.5, -5.0), v(6.0, 0.5, -5.0), v(5.0, 0.5, -5.0)],
        vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2), VertexIndex(3)]]).unwrap();
    assert!(project_wireframe(&mesh, Matrix4::IDENTITY, optical).unwrap().is_empty());
    let mapped = optical.with_screen_transform(0.5, Vec2::ZERO).unwrap();
    assert_eq!(project_wireframe(&mesh, Matrix4::IDENTITY, mapped).unwrap().len(), 4);
}

#[test]
fn screen_zoom_keeps_all_depths_proportional() {
    let optical = projection(true);
    let mapped = optical.with_screen_transform(2.0, Vec2::ZERO).unwrap();
    let mesh = BoxParams::default().generate().unwrap();
    let model = Matrix4::translation(v(0.0, 0.0, -5.0));
    let before = project_wireframe(&mesh, model, optical).unwrap();
    let after = project_wireframe(&mesh, model, mapped).unwrap();
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(after.iter()) {
        assert_eq!(a.edge, b.edge);
        for (a, b) in [(a.segment.start, b.segment.start), (a.segment.end, b.segment.end)] {
            near(b.position().x() - 400.0, 2.0 * (a.position().x() - 400.0));
            near(b.position().y() - 200.0, 2.0 * (a.position().y() - 200.0));
            near(a.depth(), b.depth());
        }
    }
}
