//! Finite 4x4 matrices, row-major storage, column-vector multiplication.
//! a.try_mul(b) applies b before a. Translation is in the last column.

use crate::math::{check_result, finite_input, finite_result};
use crate::{CoreError, CoreResult, Quaternion, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix4([[f64; 4]; 4]);

impl Default for Matrix4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Matrix4 {
    pub const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    pub fn from_rows(rows: [[f64; 4]; 4]) -> CoreResult<Self> {
        for value in rows.iter().flatten() {
            finite_input(*value)?;
        }
        Ok(Self(rows))
    }

    pub const fn to_rows(self) -> [[f64; 4]; 4] {
        self.0
    }

    pub fn translation(value: Vec3) -> Self {
        let mut result = Self::IDENTITY;
        for (row, component) in result.0.iter_mut().zip(value.to_array()) {
            row[3] = component;
        }
        result
    }

    pub fn scaling(value: Vec3) -> Self {
        let mut result = Self::IDENTITY;
        for (i, component) in value.to_array().into_iter().enumerate() {
            result.0[i][i] = component;
        }
        result
    }

    /// A unit quaternion has bounded components; this formula cannot overflow.
    pub fn rotation(value: Quaternion) -> Self {
        let [x, y, z, w] = value.to_array();
        Self([
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w), 0.0],
            [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w), 0.0],
            [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y), 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    pub fn transpose(self) -> Self {
        Self(std::array::from_fn(|i| std::array::from_fn(|j| self.0[j][i])))
    }

    pub fn try_mul(self, rhs: Self) -> CoreResult<Self> {
        let columns = rhs.transpose().0;
        let mut rows = [[0.0; 4]; 4];
        for (out, left) in rows.iter_mut().zip(self.0) {
            for (value, right) in out.iter_mut().zip(columns) {
                *value = finite_result(left.iter().zip(right).map(|(a, b)| a * b).sum())?;
            }
        }
        Ok(Self(rows))
    }

    /// Exact affine bottom-row convention. Projective matrices are supported
    /// for points, but not for direction or bounding-box transforms.
    pub fn is_affine(self) -> bool {
        self.0[3] == [0.0, 0.0, 0.0, 1.0]
    }

    fn homogeneous(self, value: [f64; 4]) -> CoreResult<[f64; 4]> {
        check_result(self.0.map(|row| row.iter().zip(value).map(|(a, b)| a * b).sum()))
    }

    pub fn transform_point(self, point: Vec3) -> CoreResult<Vec3> {
        let [x, y, z, w] = self.homogeneous([point.x(), point.y(), point.z(), 1.0])?;
        if w == 0.0 {
            return Err(CoreError::DivisionByZero);
        }
        Vec3::from_array(check_result([x / w, y / w, z / w])?)
    }

    /// Transform a displacement without applying translation. Normals require
    /// the inverse transpose of the linear transform, not this method.
    pub fn transform_direction(self, direction: Vec3) -> CoreResult<Vec3> {
        if !self.is_affine() {
            return Err(CoreError::NonAffineMatrix);
        }
        let [x, y, z, _] = self.homogeneous([direction.x(), direction.y(), direction.z(), 0.0])?;
        Vec3::new(x, y, z)
    }

    /// Gauss-Jordan elimination with partial pivoting. A zero pivot is
    /// singular; non-finite intermediate values are rejected. No condition
    /// number estimate or arbitrary absolute epsilon is used.
    pub fn inverse(self) -> CoreResult<Self> {
        let affine = self.is_affine();
        let mut augmented = [[0.0; 8]; 4];
        for (i, (row, source)) in augmented.iter_mut().zip(self.0).enumerate() {
            row[..4].copy_from_slice(&source);
            row[4 + i] = 1.0;
        }
        for column in 0..4 {
            let pivot = (column..4)
                .max_by(|&a, &b| augmented[a][column].abs().total_cmp(&augmented[b][column].abs()))
                .ok_or(CoreError::SingularMatrix)?;
            let divisor = augmented[pivot][column];
            if divisor == 0.0 {
                return Err(CoreError::SingularMatrix);
            }
            augmented.swap(column, pivot);
            for value in &mut augmented[column] {
                *value = finite_result(*value / divisor)?;
            }
            let normalized = augmented[column];
            for (i, row) in augmented.iter_mut().enumerate() {
                if i == column {
                    continue;
                }
                let factor = row[column];
                for (value, source) in row.iter_mut().zip(normalized) {
                    *value = finite_result(*value - factor * source)?;
                }
            }
        }
        let mut rows = [[0.0; 4]; 4];
        for (out, row) in rows.iter_mut().zip(augmented) {
            out.copy_from_slice(&row[4..]);
        }
        // Preserve the exact affine invariant even after elimination roundoff.
        if affine {
            rows[3] = [0.0, 0.0, 0.0, 1.0];
        }
        Ok(Self(rows))
    }
}
