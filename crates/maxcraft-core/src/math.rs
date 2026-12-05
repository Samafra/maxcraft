//! Checked, double-precision Cartesian vector operations.
//!
//! Vectors contain finite components. Arithmetic returns Result rather than
//! overloading operators that could silently introduce NaN or infinity.
//! Coordinates are unitless here; scene units and axis conventions belong
//! to the scene and transform contracts.

use crate::{CoreError, CoreResult};

pub(crate) fn finite_input(value: f64) -> CoreResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CoreError::NonFiniteInput)
    }
}

pub(crate) fn finite_result(value: f64) -> CoreResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CoreError::NonFiniteResult)
    }
}

pub(crate) fn check_components<const N: usize>(values: [f64; N]) -> CoreResult<[f64; N]> {
    for value in values {
        finite_input(value)?;
    }
    Ok(values)
}

pub(crate) fn check_result<const N: usize>(values: [f64; N]) -> CoreResult<[f64; N]> {
    for value in values {
        finite_result(value)?;
    }
    Ok(values)
}

/// Shared arithmetic for both vector dimensions. The private representation
/// and checked constructor keep the finite-component invariant intact.
macro_rules! vector {
    ($name:ident, $n:literal) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct $name([f64; $n]);

        impl $name {
            pub const ZERO: Self = Self([0.0; $n]);

            pub fn from_array(values: [f64; $n]) -> CoreResult<Self> {
                check_components(values).map(Self)
            }

            pub const fn to_array(self) -> [f64; $n] {
                self.0
            }

            pub fn try_add(self, other: Self) -> CoreResult<Self> {
                check_result(std::array::from_fn(|i| self.0[i] + other.0[i])).map(Self)
            }

            pub fn try_sub(self, other: Self) -> CoreResult<Self> {
                check_result(std::array::from_fn(|i| self.0[i] - other.0[i])).map(Self)
            }

            pub fn try_scale(self, factor: f64) -> CoreResult<Self> {
                finite_input(factor)?;
                check_result(self.0.map(|value| value * factor)).map(Self)
            }

            pub fn try_div(self, divisor: f64) -> CoreResult<Self> {
                finite_input(divisor)?;
                if divisor == 0.0 {
                    return Err(CoreError::DivisionByZero);
                }
                check_result(self.0.map(|value| value / divisor)).map(Self)
            }

            pub fn dot(self, other: Self) -> CoreResult<f64> {
                let value = self.0.iter().zip(other.0).map(|(a, b)| a * b).sum();
                finite_result(value)
            }

            pub fn distance(self, other: Self) -> CoreResult<f64> {
                self.try_sub(other)?.length()
            }

            /// Scale by the largest component first. This avoids intermediate
            /// overflow and underflow for very large or subnormal vectors.
            pub fn normalized(self) -> CoreResult<Self> {
                let largest = self.0.iter().map(|value| value.abs()).fold(0.0, f64::max);
                if largest == 0.0 {
                    return Err(CoreError::ZeroLength);
                }
                let scaled = self.try_div(largest)?;
                scaled.try_div(scaled.length()?)
            }
        }
    };
}

vector!(Vec2, 2);
vector!(Vec3, 3);

impl Vec2 {
    pub const X: Self = Self([1.0, 0.0]);
    pub const Y: Self = Self([0.0, 1.0]);

    pub fn new(x: f64, y: f64) -> CoreResult<Self> {
        Self::from_array([x, y])
    }

    pub const fn x(self) -> f64 {
        self.0[0]
    }

    pub const fn y(self) -> f64 {
        self.0[1]
    }

    /// Euclidean length using hypot to avoid avoidable intermediate overflow.
    pub fn length(self) -> CoreResult<f64> {
        finite_result(self.x().hypot(self.y()))
    }

    /// Signed 2D determinant: positive for counterclockwise orientation.
    pub fn perp_dot(self, other: Self) -> CoreResult<f64> {
        finite_result(self.x() * other.y() - self.y() * other.x())
    }
}

impl Vec3 {
    pub const X: Self = Self([1.0, 0.0, 0.0]);
    pub const Y: Self = Self([0.0, 1.0, 0.0]);
    pub const Z: Self = Self([0.0, 0.0, 1.0]);
    pub const ONE: Self = Self([1.0, 1.0, 1.0]);

    pub fn new(x: f64, y: f64, z: f64) -> CoreResult<Self> {
        Self::from_array([x, y, z])
    }

    pub const fn x(self) -> f64 {
        self.0[0]
    }

    pub const fn y(self) -> f64 {
        self.0[1]
    }

    pub const fn z(self) -> f64 {
        self.0[2]
    }

    pub fn length(self) -> CoreResult<f64> {
        finite_result(self.x().hypot(self.y()).hypot(self.z()))
    }

    /// Right-handed cross product. X cross Y equals Z.
    pub fn cross(self, other: Self) -> CoreResult<Self> {
        check_result([
            self.y() * other.z() - self.z() * other.y(),
            self.z() * other.x() - self.x() * other.z(),
            self.x() * other.y() - self.y() * other.x(),
        ])
        .map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-12, "{a} != {b}");
    }

    #[test]
    fn constructors_reject_all_non_finite_components() {
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(Vec2::new(invalid, 0.0), Err(CoreError::NonFiniteInput));
            assert_eq!(Vec2::new(0.0, invalid), Err(CoreError::NonFiniteInput));
            assert_eq!(Vec3::new(invalid, 0.0, 0.0), Err(CoreError::NonFiniteInput));
            assert_eq!(Vec3::new(0.0, invalid, 0.0), Err(CoreError::NonFiniteInput));
            assert_eq!(Vec3::new(0.0, 0.0, invalid), Err(CoreError::NonFiniteInput));
        }
    }

    #[test]
    fn vec2_arithmetic_and_distance() {
        let a = Vec2::new(3.0, 4.0).unwrap();
        assert_eq!(a.to_array(), [3.0, 4.0]);
        assert_eq!(a.try_add(Vec2::X).unwrap().to_array(), [4.0, 4.0]);
        assert_eq!(a.try_sub(Vec2::Y).unwrap().to_array(), [3.0, 3.0]);
        assert_eq!(a.try_scale(2.0).unwrap().to_array(), [6.0, 8.0]);
        assert_eq!(a.try_div(2.0).unwrap().to_array(), [1.5, 2.0]);
        near(a.length().unwrap(), 5.0);
        near(a.distance(Vec2::ZERO).unwrap(), 5.0);
        near(a.dot(Vec2::Y).unwrap(), 4.0);
        near(Vec2::X.perp_dot(Vec2::Y).unwrap(), 1.0);
        near(Vec2::Y.perp_dot(Vec2::X).unwrap(), -1.0);
    }

    #[test]
    fn vec3_arithmetic_and_distance() {
        let a = Vec3::new(2.0, 3.0, 6.0).unwrap();
        assert_eq!(a.try_add(Vec3::X).unwrap().to_array(), [3.0, 3.0, 6.0]);
        assert_eq!(a.try_sub(Vec3::Z).unwrap().to_array(), [2.0, 3.0, 5.0]);
        assert_eq!(a.try_scale(-2.0).unwrap().to_array(), [-4.0, -6.0, -12.0]);
        assert_eq!(a.try_div(2.0).unwrap().to_array(), [1.0, 1.5, 3.0]);
        near(a.length().unwrap(), 7.0);
        near(a.distance(Vec3::ZERO).unwrap(), 7.0);
        near(a.dot(Vec3::Y).unwrap(), 3.0);
    }

    #[test]
    fn cross_product_orientation_and_orthogonality() {
        assert_eq!(Vec3::X.cross(Vec3::Y).unwrap(), Vec3::Z);
        assert_eq!(Vec3::Y.cross(Vec3::X).unwrap(), Vec3::Z.try_scale(-1.0).unwrap());
        let a = Vec3::new(1.0, 2.0, 3.0).unwrap();
        let b = Vec3::new(4.0, 5.0, 6.0).unwrap();
        let c = a.cross(b).unwrap();
        assert_eq!(c.to_array(), [-3.0, 6.0, -3.0]);
        near(c.dot(a).unwrap(), 0.0);
        near(c.dot(b).unwrap(), 0.0);
        assert_eq!(a.cross(a).unwrap(), Vec3::ZERO);
    }

    #[test]
    fn normalization_handles_large_and_subnormal_vectors() {
        let tiny = f64::from_bits(1);
        for value in [f64::MAX, tiny, 1.0] {
            let v2 = Vec2::new(value, value).unwrap().normalized().unwrap();
            near(v2.length().unwrap(), 1.0);
            near(v2.x(), std::f64::consts::FRAC_1_SQRT_2);
            let v3 = Vec3::new(value, -value, value).unwrap().normalized().unwrap();
            near(v3.length().unwrap(), 1.0);
            near(v3.y(), -1.0 / 3.0_f64.sqrt());
        }
    }

    #[test]
    fn zero_and_invalid_scalar_operations_are_rejected() {
        assert_eq!(Vec2::ZERO.normalized(), Err(CoreError::ZeroLength));
        assert_eq!(Vec3::ZERO.normalized(), Err(CoreError::ZeroLength));
        assert_eq!(Vec3::X.try_div(-0.0), Err(CoreError::DivisionByZero));
        assert_eq!(Vec2::X.try_div(0.0), Err(CoreError::DivisionByZero));
        assert_eq!(Vec2::X.try_scale(f64::NAN), Err(CoreError::NonFiniteInput));
        assert_eq!(Vec3::X.try_div(f64::INFINITY), Err(CoreError::NonFiniteInput));
    }

    #[test]
    fn overflow_never_returns_non_finite_vectors_or_scalars() {
        let huge = Vec3::new(f64::MAX, f64::MAX, 0.0).unwrap();
        assert_eq!(huge.try_add(huge), Err(CoreError::NonFiniteResult));
        assert_eq!(huge.try_scale(2.0), Err(CoreError::NonFiniteResult));
        assert_eq!(huge.try_div(0.5), Err(CoreError::NonFiniteResult));
        assert_eq!(huge.dot(huge), Err(CoreError::NonFiniteResult));
        assert_eq!(huge.length(), Err(CoreError::NonFiniteResult));
        assert_eq!(huge.distance(huge.try_scale(-1.0).unwrap()), Err(CoreError::NonFiniteResult));
        let big = Vec2::new(f64::MAX, 0.0).unwrap();
        assert_eq!(big.perp_dot(Vec2::new(0.0, 2.0).unwrap()), Err(CoreError::NonFiniteResult));
        assert_eq!(huge.cross(Vec3::new(0.0, 0.0, 2.0).unwrap()), Err(CoreError::NonFiniteResult));
    }

    #[test]
    fn default_vectors_are_zero_and_unit_axes_are_normalized() {
        assert_eq!(Vec2::default(), Vec2::ZERO);
        assert_eq!(Vec3::default(), Vec3::ZERO);
        assert_eq!(Vec2::Y.normalized().unwrap(), Vec2::Y);
        assert_eq!(Vec3::Z.normalized().unwrap(), Vec3::Z);
    }
}
