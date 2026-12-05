//! Local translation, unit-quaternion rotation and nonuniform scale.
//! The canonical mapping is p' = T * R * S * p (scale, rotate, translate).

use crate::{CoreResult, Matrix4, Quaternion, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    translation: Vec3,
    rotation: Quaternion,
    scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quaternion::IDENTITY,
        scale: Vec3::ONE,
    };

    /// Zero and negative scales are legitimate forward transforms. Zero scale
    /// is singular and cannot be inverted. All fields are validated types.
    pub const fn new(translation: Vec3, rotation: Quaternion, scale: Vec3) -> Self {
        Self { translation, rotation, scale }
    }

    pub const fn translation(self) -> Vec3 {
        self.translation
    }

    pub const fn rotation(self) -> Quaternion {
        self.rotation
    }

    pub const fn scale(self) -> Vec3 {
        self.scale
    }

    pub fn to_matrix(self) -> CoreResult<Matrix4> {
        Matrix4::translation(self.translation)
            .try_mul(Matrix4::rotation(self.rotation))?
            .try_mul(Matrix4::scaling(self.scale))
    }

    pub fn transform_point(self, point: Vec3) -> CoreResult<Vec3> {
        self.to_matrix()?.transform_point(point)
    }

    pub fn transform_direction(self, direction: Vec3) -> CoreResult<Vec3> {
        self.to_matrix()?.transform_direction(direction)
    }

    /// General composition may introduce shear. Return a matrix instead of
    /// silently approximating the result by another translation/rotation/scale.
    pub fn compose(self, local: Self) -> CoreResult<Matrix4> {
        self.to_matrix()?.try_mul(local.to_matrix()?)
    }

    pub fn inverse_matrix(self) -> CoreResult<Matrix4> {
        self.to_matrix()?.inverse()
    }
}
