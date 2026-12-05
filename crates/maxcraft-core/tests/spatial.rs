//! Public API integration tests: independent of the GUI and native graphics.
use maxcraft_core::{Bounds, CoreError, Matrix4, Quaternion, Transform, Vec3};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z).unwrap()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-10, "{a} != {b}");
}

fn near_vec(a: Vec3, b: Vec3) {
    for (x, y) in a.to_array().into_iter().zip(b.to_array()) {
        near(x, y);
    }
}

fn near_matrix(a: Matrix4, b: Matrix4) {
    for (left, right) in a.to_rows().into_iter().zip(b.to_rows()) {
        for (x, y) in left.into_iter().zip(right) {
            near(x, y);
        }
    }
}

fn quarter_turn() -> Quaternion {
    Quaternion::from_axis_angle(Vec3::Z, FRAC_PI_2).unwrap()
}

fn projective() -> Matrix4 {
    Matrix4::from_rows([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0, 1.0],
    ]).unwrap()
}

#[test]
fn quaternion_identity_and_right_handed_axis_rotation() {
    assert_eq!(Quaternion::default(), Quaternion::IDENTITY);
    assert_eq!(Quaternion::IDENTITY.rotate(Vec3::X).unwrap(), Vec3::X);
    near_vec(quarter_turn().rotate(Vec3::X).unwrap(), Vec3::Y);
    let q = Quaternion::from_axis_angle(Vec3::X, FRAC_PI_2).unwrap();
    near_vec(q.rotate(Vec3::Y).unwrap(), Vec3::Z);
    near_vec(q.rotate(Vec3::Z).unwrap(), v(0.0, -1.0, 0.0));
}

#[test]
fn quaternion_normalization_handles_extreme_inputs() {
    for component in [f64::MAX, f64::from_bits(1), 1.0] {
        let q = Quaternion::from_array([component; 4]).unwrap();
        for value in q.to_array() {
            near(value, 0.5);
        }
        near(q.rotate(v(3.0, 4.0, 5.0)).unwrap().length().unwrap(), 50.0_f64.sqrt());
    }
}

#[test]
fn quaternion_invalid_inputs_are_rejected() {
    assert_eq!(Quaternion::from_array([0.0; 4]), Err(CoreError::ZeroLength));
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(Quaternion::from_array([0.0, 0.0, invalid, 1.0]), Err(CoreError::NonFiniteInput));
        assert_eq!(Quaternion::from_axis_angle(Vec3::Z, invalid), Err(CoreError::NonFiniteInput));
    }
    assert_eq!(Quaternion::from_axis_angle(Vec3::ZERO, 1.0), Err(CoreError::ZeroLength));
}

#[test]
fn quaternion_composition_applies_right_operand_first() {
    let a = quarter_turn();
    let b = Quaternion::from_axis_angle(Vec3::X, FRAC_PI_2).unwrap();
    let point = v(1.0, 2.0, 3.0);
    near_vec(a.try_mul(b).unwrap().rotate(point).unwrap(), a.rotate(b.rotate(point).unwrap()).unwrap());
    near_matrix(Matrix4::rotation(a.try_mul(b).unwrap()), Matrix4::rotation(a).try_mul(Matrix4::rotation(b)).unwrap());
}

#[test]
fn quaternion_inverse_restores_vector() {
    let q = Quaternion::from_axis_angle(v(1.0, 2.0, 3.0), 0.78).unwrap();
    let point = v(4.0, -5.0, 6.0);
    near_vec(q.inverse().rotate(q.rotate(point).unwrap()).unwrap(), point);
    near_matrix(Matrix4::rotation(q.try_mul(q.inverse()).unwrap()), Matrix4::IDENTITY);
}

#[test]
fn quaternion_slerp_endpoints_midpoint_and_shortest_arc() {
    let identity = Quaternion::IDENTITY;
    let q = quarter_turn();
    assert_eq!(identity.slerp(q, 0.0).unwrap(), identity);
    assert_eq!(identity.slerp(q, 1.0).unwrap(), q);
    near_vec(identity.slerp(q, 0.5).unwrap().rotate(Vec3::X).unwrap(), v(FRAC_PI_4.cos(), FRAC_PI_4.sin(), 0.0));
    let opposite_sign = Quaternion::from_array(q.to_array().map(|x| -x)).unwrap();
    near_vec(identity.slerp(opposite_sign, 0.5).unwrap().rotate(Vec3::X).unwrap(), identity.slerp(q, 0.5).unwrap().rotate(Vec3::X).unwrap());
    near_vec(q.slerp(opposite_sign, 0.5).unwrap().rotate(Vec3::X).unwrap(), Vec3::Y);
}

#[test]
fn quaternion_slerp_nearly_parallel_and_invalid_parameters() {
    let q = Quaternion::from_axis_angle(Vec3::Z, 0.0001).unwrap();
    near_vec(Quaternion::IDENTITY.slerp(q, 0.5).unwrap().rotate(Vec3::X).unwrap(), v(0.00005_f64.cos(), 0.00005_f64.sin(), 0.0));
    for t in [-0.1, 1.1] {
        assert_eq!(q.slerp(q, t), Err(CoreError::InvalidInterpolation));
    }
    assert_eq!(q.slerp(q, f64::NAN), Err(CoreError::NonFiniteInput));
}

#[test]
fn matrix_identity_storage_transpose_and_invalid_values() {
    assert_eq!(Matrix4::default(), Matrix4::IDENTITY);
    let translation = Matrix4::translation(v(2.0, 3.0, 4.0));
    assert_eq!(translation.to_rows()[0], [1.0, 0.0, 0.0, 2.0]);
    assert_eq!(translation.transpose().to_rows()[3], [2.0, 3.0, 4.0, 1.0]);
    assert_eq!(translation.transpose().transpose(), translation);
    assert_eq!(Matrix4::from_rows(translation.to_rows()).unwrap(), translation);
    assert_eq!(Matrix4::from_rows([[f64::NAN; 4]; 4]), Err(CoreError::NonFiniteInput));
    assert_eq!(Matrix4::from_rows([[f64::INFINITY; 4]; 4]), Err(CoreError::NonFiniteInput));
}

#[test]
fn matrix_translation_distinguishes_point_and_direction() {
    let m = Matrix4::translation(v(2.0, 3.0, 4.0));
    assert!(m.is_affine());
    assert_eq!(m.transform_point(Vec3::X).unwrap(), v(3.0, 3.0, 4.0));
    assert_eq!(m.transform_direction(Vec3::X).unwrap(), Vec3::X);
}

#[test]
fn matrix_multiplication_order_and_inverse() {
    let m = Matrix4::translation(v(3.0, -4.0, 8.0))
        .try_mul(Matrix4::rotation(quarter_turn())).unwrap()
        .try_mul(Matrix4::scaling(v(2.0, -3.0, 0.5))).unwrap();
    let point = v(1.0, 2.0, 4.0);
    near_vec(m.transform_point(point).unwrap(), v(9.0, -2.0, 10.0));
    let inverse = m.inverse().unwrap();
    assert!(inverse.is_affine());
    near_matrix(m.try_mul(inverse).unwrap(), Matrix4::IDENTITY);
    near_matrix(inverse.try_mul(m).unwrap(), Matrix4::IDENTITY);
    near_vec(inverse.transform_point(m.transform_point(point).unwrap()).unwrap(), point);
}

#[test]
fn matrix_pivoting_handles_zero_diagonal_and_small_scale() {
    let permutation = Matrix4::from_rows([
        [0.0, 1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 0.0],
    ]).unwrap();
    assert_eq!(permutation.inverse().unwrap(), permutation);
    let tiny = Matrix4::scaling(v(1e-100, 1e100, 2.0));
    near_matrix(tiny.try_mul(tiny.inverse().unwrap()).unwrap(), Matrix4::IDENTITY);
}

#[test]
fn matrix_singular_and_overflow_errors() {
    assert_eq!(Matrix4::scaling(v(1.0, 0.0, 1.0)).inverse(), Err(CoreError::SingularMatrix));
    let repeated = Matrix4::from_rows([
        [1.0, 2.0, 3.0, 4.0],
        [1.0, 2.0, 3.0, 4.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]).unwrap();
    assert_eq!(repeated.inverse(), Err(CoreError::SingularMatrix));
    let huge = Matrix4::scaling(v(f64::MAX, 1.0, 1.0));
    assert_eq!(huge.try_mul(huge), Err(CoreError::NonFiniteResult));
    assert_eq!(huge.transform_point(v(2.0, 0.0, 0.0)), Err(CoreError::NonFiniteResult));
    let subnormal = Matrix4::scaling(v(f64::from_bits(1), 1.0, 1.0));
    assert_eq!(subnormal.inverse(), Err(CoreError::NonFiniteResult));
}

#[test]
fn matrix_projective_points_and_zero_homogeneous_coordinate() {
    let m = projective();
    assert!(!m.is_affine());
    near_vec(m.transform_point(v(2.0, 4.0, 1.0)).unwrap(), v(1.0, 2.0, 0.5));
    assert_eq!(m.transform_point(v(1.0, 1.0, -1.0)), Err(CoreError::DivisionByZero));
    assert_eq!(m.transform_direction(Vec3::X), Err(CoreError::NonAffineMatrix));
    near_matrix(m.try_mul(m.inverse().unwrap()).unwrap(), Matrix4::IDENTITY);
    near_vec(m.inverse().unwrap().transform_point(m.transform_point(v(2.0, 4.0, 1.0)).unwrap()).unwrap(), v(2.0, 4.0, 1.0));
}

#[test]
fn transform_identity_and_trs_order() {
    assert_eq!(Transform::default(), Transform::IDENTITY);
    let t = Transform::new(v(3.0, 4.0, 5.0), quarter_turn(), v(2.0, 3.0, 4.0));
    assert_eq!(t.translation(), v(3.0, 4.0, 5.0));
    assert_eq!(t.rotation(), quarter_turn());
    assert_eq!(t.scale(), v(2.0, 3.0, 4.0));
    near_vec(t.transform_point(Vec3::X).unwrap(), v(3.0, 6.0, 5.0));
    near_vec(t.transform_direction(Vec3::X).unwrap(), v(0.0, 2.0, 0.0));
    near_matrix(Transform::IDENTITY.to_matrix().unwrap(), Matrix4::IDENTITY);
}

#[test]
fn transform_composition_retains_shear() {
    let parent = Transform::new(v(4.0, 0.0, 0.0), Quaternion::IDENTITY, v(2.0, 1.0, 1.0));
    let child = Transform::new(Vec3::Y, Quaternion::from_axis_angle(Vec3::Z, FRAC_PI_4).unwrap(), Vec3::ONE);
    let composed = parent.compose(child).unwrap();
    let point = v(2.0, 3.0, 4.0);
    near_vec(composed.transform_point(point).unwrap(), parent.transform_point(child.transform_point(point).unwrap()).unwrap());
    let x = composed.transform_direction(Vec3::X).unwrap();
    let y = composed.transform_direction(Vec3::Y).unwrap();
    // Sheared basis vectors are not orthogonal, so a plain TRS would lose data.
    assert!(x.dot(y).unwrap().abs() > 0.5);
}

#[test]
fn transform_negative_and_zero_scale_and_inverse() {
    let mirror = Transform::new(Vec3::ZERO, Quaternion::IDENTITY, v(-1.0, 2.0, 3.0));
    let point = v(1.0, 2.0, 3.0);
    assert_eq!(mirror.transform_point(point).unwrap(), v(-1.0, 4.0, 9.0));
    near_vec(mirror.inverse_matrix().unwrap().transform_point(mirror.transform_point(point).unwrap()).unwrap(), point);
    let flat = Transform::new(Vec3::ZERO, Quaternion::IDENTITY, v(0.0, 1.0, 1.0));
    assert_eq!(flat.transform_point(point).unwrap(), v(0.0, 2.0, 3.0));
    assert_eq!(flat.inverse_matrix(), Err(CoreError::SingularMatrix));
}

#[test]
fn bounds_construction_empty_and_invalid_ranges() {
    assert_eq!(Bounds::from_points([]), None);
    assert_eq!(Bounds::new(Vec3::X, Vec3::ZERO), Err(CoreError::InvalidBounds));
    let b = Bounds::from_points([v(-1.0, 2.0, 4.0), v(3.0, -2.0, 0.0)]).unwrap();
    assert_eq!(b.min(), v(-1.0, -2.0, 0.0));
    assert_eq!(b.max(), v(3.0, 2.0, 4.0));
    assert_eq!(b.dimensions().unwrap(), v(4.0, 4.0, 4.0));
    assert_eq!(b.center().unwrap(), v(1.0, 0.0, 2.0));
    assert!(b.contains(b.min()) && b.contains(b.max()));
    assert!(!b.contains(v(3.1, 0.0, 0.0)));
}

#[test]
fn bounds_union_intersection_and_touching_are_inclusive() {
    let a = Bounds::new(Vec3::ZERO, Vec3::ONE).unwrap();
    let b = Bounds::new(Vec3::X, v(2.0, 2.0, 2.0)).unwrap();
    let intersection = a.intersection(b).unwrap();
    assert_eq!(intersection.min(), Vec3::X);
    assert_eq!(intersection.max(), Vec3::ONE);
    assert!(a.intersects(b));
    assert_eq!(a.union(b).max(), v(2.0, 2.0, 2.0));
    assert_eq!(a.intersection(Bounds::from_point(v(3.0, 0.0, 0.0))), None);
    assert!(a.include(v(-2.0, 0.0, 0.0)).contains(v(-2.0, 0.0, 0.0)));
}

#[test]
fn bounds_midpoint_extremes_and_dimension_overflow() {
    let a = Bounds::new(v(-f64::MAX, 0.0, 0.0), v(f64::MAX, 0.0, 0.0)).unwrap();
    assert_eq!(a.center().unwrap(), Vec3::ZERO);
    assert_eq!(a.dimensions(), Err(CoreError::NonFiniteResult));
    let point = v(f64::from_bits(1), f64::MAX, 1.0);
    assert_eq!(Bounds::from_point(point).center().unwrap(), point);
}

#[test]
fn bounds_transform_checks_all_corners_and_rejects_projection() {
    let a = Bounds::new(Vec3::ZERO, v(2.0, 3.0, 1.0)).unwrap();
    let m = Transform::new(v(5.0, 6.0, 7.0), quarter_turn(), v(-1.0, 2.0, 1.0)).to_matrix().unwrap();
    let b = a.transformed(m).unwrap();
    near_vec(b.min(), v(-1.0, 4.0, 7.0));
    near_vec(b.max(), v(5.0, 6.0, 8.0));
    for x in [0.0, 2.0] {
        for y in [0.0, 3.0] {
            for z in [0.0, 1.0] {
                assert!(b.contains(m.transform_point(v(x, y, z)).unwrap()));
            }
        }
    }
    assert_eq!(a.transformed(projective()), Err(CoreError::NonAffineMatrix));
    assert_eq!(a.transformed(Matrix4::scaling(v(f64::MAX, 1.0, 1.0))), Err(CoreError::NonFiniteResult));
}

#[test]
fn quaternion_half_turn_keeps_axis_and_vector_length() {
    let q = Quaternion::from_axis_angle(Vec3::Z, PI).unwrap();
    near_vec(q.rotate(v(1.0, 2.0, 3.0)).unwrap(), v(-1.0, -2.0, 3.0));
    near_vec(q.rotate(Vec3::Z).unwrap(), Vec3::Z);
}
