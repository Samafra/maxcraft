//! Unit quaternions for right-handed active rotations.
//! Storage order is [x, y, z, w]; angles are radians.
//! Multiplication a * b applies b first, then a.

use crate::math::{check_components, finite_input};
use crate::{CoreError, CoreResult, Matrix4, Vec3};

/// Private unit-length representation, up to ordinary f64 rounding.
/// Opposite signs describe the same rotation but are not equal components.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quaternion([f64; 4]);

impl Default for Quaternion {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Quaternion {
    pub const IDENTITY: Self = Self([0.0, 0.0, 0.0, 1.0]);

    /// Accept any finite nonzero quaternion and normalize without avoidable
    /// overflow or underflow, including subnormal inputs.
    pub fn from_array(values: [f64; 4]) -> CoreResult<Self> {
        let values = check_components(values)?;
        let largest = values.iter().map(|v| v.abs()).fold(0.0, f64::max);
        if largest == 0.0 {
            return Err(CoreError::ZeroLength);
        }
        let scaled = values.map(|v| v / largest);
        let norm = scaled.iter().map(|v| v * v).sum::<f64>().sqrt();
        Ok(Self(scaled.map(|v| v / norm)))
    }

    pub const fn to_array(self) -> [f64; 4] {
        self.0
    }

    pub fn from_axis_angle(axis: Vec3, radians: f64) -> CoreResult<Self> {
        finite_input(radians)?;
        let axis = axis.normalized()?;
        let (sin, cos) = (radians * 0.5).sin_cos();
        Self::from_array([axis.x() * sin, axis.y() * sin, axis.z() * sin, cos])
    }

    /// Hamilton product, renormalized to limit accumulated roundoff.
    pub fn try_mul(self, rhs: Self) -> CoreResult<Self> {
        let [x, y, z, w] = self.0;
        let [a, b, c, d] = rhs.0;
        Self::from_array([
            w * a + x * d + y * c - z * b,
            w * b - x * c + y * d + z * a,
            w * c + x * b - y * a + z * d,
            w * d - x * a - y * b - z * c,
        ])
    }

    /// The conjugate is the inverse of a unit quaternion.
    pub fn inverse(self) -> Self {
        let [x, y, z, w] = self.0;
        Self([-x, -y, -z, w])
    }

    pub fn rotate(self, vector: Vec3) -> CoreResult<Vec3> {
        Matrix4::rotation(self).transform_direction(vector)
    }

    /// Shortest-arc spherical interpolation for 0 <= t <= 1.
    /// Nearly parallel orientations use normalized linear interpolation.
    /// Antipodal components are flipped because q and -q rotate identically.
    pub fn slerp(self, rhs: Self, t: f64) -> CoreResult<Self> {
        finite_input(t)?;
        if !(0.0..=1.0).contains(&t) {
            return Err(CoreError::InvalidInterpolation);
        }
        if t == 0.0 {
            return Ok(self);
        }
        if t == 1.0 {
            return Ok(rhs);
        }
        let mut target = rhs.0;
        let mut dot: f64 = self.0.iter().zip(target).map(|(a, b)| a * b).sum();
        if dot < 0.0 {
            target = target.map(|v| -v);
            dot = -dot;
        }
        dot = dot.clamp(0.0, 1.0);
        let (a, b) = if dot > 0.9995 {
            (1.0 - t, t)
        } else {
            let angle = dot.acos();
            let denominator = angle.sin();
            (((1.0 - t) * angle).sin() / denominator, (t * angle).sin() / denominator)
        };
        Self::from_array(std::array::from_fn(|i| self.0[i] * a + target[i] * b))
    }
}
