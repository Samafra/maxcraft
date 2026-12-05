use maxcraft_core::{Vec2, Vec3};
use maxcraft_viewport::{orbit_direction, target_plane_offset, Camera, Projection, ViewportError, ViewportSize};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z).unwrap()
}

fn near(a: Vec3, b: Vec3) {
    for (x, y) in a.to_array().into_iter().zip(b.to_array()) {
        assert!((x - y).abs() < 1e-10, "{x} != {y}");
    }
}

fn camera(projection: Projection) -> Camera {
    Camera::look_at(v(0.0, 0.0, 10.0), Vec3::ZERO, Vec3::Y, projection, 0.1, 100.0).unwrap()
}

#[test]
fn orthographic_screen_offset_is_in_world_units() {
    let size = ViewportSize::new(800.0, 400.0).unwrap();
    let c = camera(Projection::Orthographic { height: 8.0 });
    near(target_plane_offset(c, size, Vec3::ZERO, Vec2::new(100.0, 50.0).unwrap()).unwrap(), v(2.0, -1.0, 0.0));
}

#[test]
fn perspective_offset_matches_target_plane() {
    let size = ViewportSize::new(800.0, 400.0).unwrap();
    let c = camera(Projection::Perspective { fov_y: std::f64::consts::FRAC_PI_2 });
    near(target_plane_offset(c, size, Vec3::ZERO, Vec2::new(100.0, 50.0).unwrap()).unwrap(), v(5.0, -2.5, 0.0));
    near(target_plane_offset(c, size, v(0.0, 0.0, 5.0), Vec2::new(100.0, 50.0).unwrap()).unwrap(), v(2.5, -1.25, 0.0));
    assert_eq!(target_plane_offset(c, size, v(0.0, 0.0, 11.0), Vec2::ZERO), Err(ViewportError::InvalidProjection));
}

#[test]
fn orbit_azimuth_preserves_elevation_and_unit_length() {
    let start = v(1.0, 0.0, 1.0).normalized().unwrap();
    let result = orbit_direction(start, std::f64::consts::FRAC_PI_2, 0.0).unwrap();
    near(result, v(0.0, 1.0, 1.0).normalized().unwrap());
}

#[test]
fn orbit_elevation_preserves_azimuth() {
    near(orbit_direction(Vec3::X, 0.0, std::f64::consts::FRAC_PI_4).unwrap(), v(1.0, 0.0, 1.0).normalized().unwrap());
}

#[test]
fn orbit_at_poles_is_finite_and_not_parallel_to_up() {
    for direction in [Vec3::Z, v(0.0, 0.0, -1.0)] {
        let result = orbit_direction(direction, 0.2, 0.0).unwrap();
        assert!(result.z().abs() < 1.0);
        assert!(result.x().hypot(result.y()) > 0.0);
    }
}

#[test]
fn orbit_rejects_nonfinite_delta_and_zero_direction() {
    assert_eq!(orbit_direction(Vec3::X, f64::NAN, 0.0), Err(ViewportError::CoordinateRange));
    assert!(orbit_direction(Vec3::ZERO, 0.0, 0.0).is_err());
}
