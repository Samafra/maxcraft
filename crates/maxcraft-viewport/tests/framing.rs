use maxcraft_core::{Bounds, Vec3};
use maxcraft_viewport::{Framing, ViewportError, MIN_FRAME_SPAN};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z).unwrap()
}

#[test]
fn cube_fit_uses_center_and_four_radii() {
    let b = Bounds::new(v(-1.0, -2.0, -2.0), v(1.0, 2.0, 2.0)).unwrap();
    let f = Framing::from_bounds(b).unwrap();
    assert_eq!(f.center(), Vec3::ZERO);
    assert!((f.span() - 12.0).abs() < 1e-12);
}

#[test]
fn translated_bounds_preserve_size() {
    let b = Bounds::new(v(999.0, 998.0, 998.0), v(1001.0, 1002.0, 1002.0)).unwrap();
    let f = Framing::from_bounds(b).unwrap();
    assert_eq!(f.center(), v(1000.0, 1000.0, 1000.0));
    assert!((f.span() - 12.0).abs() < 1e-12);
}

#[test]
fn degenerate_bounds_have_positive_span() {
    let f = Framing::from_bounds(Bounds::from_point(Vec3::ZERO)).unwrap();
    assert_eq!(f.span(), MIN_FRAME_SPAN);
}

#[test]
fn flat_bounds_are_supported() {
    let f = Framing::from_bounds(Bounds::new(Vec3::ZERO, v(0.0, 4.0, 0.0)).unwrap()).unwrap();
    assert_eq!(f.center(), v(0.0, 2.0, 0.0));
    assert_eq!(f.span(), 8.0);
}

#[test]
fn large_coordinate_floor() {
    let f = Framing::from_bounds(Bounds::from_point(v(1e14, 0.0, 0.0))).unwrap();
    assert!(f.span() >= 10_000.0);
}

#[test]
fn invalid_spans_are_rejected() {
    for span in [0.0, -1.0, f64::NAN, f64::INFINITY, MIN_FRAME_SPAN / 2.0] {
        assert_eq!(Framing::new(Vec3::ZERO, span), Err(ViewportError::InvalidProjection));
    }
}

#[test]
fn overflowing_bounds_are_rejected() {
    let b = Bounds::new(v(-f64::MAX, 0.0, 0.0), v(f64::MAX, 0.0, 0.0)).unwrap();
    assert!(Framing::from_bounds(b).is_err());
}
