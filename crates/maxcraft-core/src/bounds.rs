//! Nonempty axis-aligned bounding boxes in three dimensions.
//! Empty sets are represented by Option<Bounds>, never infinite sentinels.

use crate::{CoreError, CoreResult, Matrix4, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    pub fn new(min: Vec3, max: Vec3) -> CoreResult<Self> {
        if min.to_array().iter().zip(max.to_array()).any(|(a, b)| *a > b) {
            return Err(CoreError::InvalidBounds);
        }
        Ok(Self { min, max })
    }

    pub const fn from_point(point: Vec3) -> Self {
        Self { min: point, max: point }
    }

    pub fn from_points(points: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        let mut points = points.into_iter();
        let first = Self::from_point(points.next()?);
        Some(points.fold(first, |bounds, point| bounds.include(point)))
    }

    pub const fn min(self) -> Vec3 {
        self.min
    }

    pub const fn max(self) -> Vec3 {
        self.max
    }

    /// Component midpoint avoids overflow and unnecessary underflow.
    pub fn center(self) -> CoreResult<Vec3> {
        Vec3::new(
            self.min.x().midpoint(self.max.x()),
            self.min.y().midpoint(self.max.y()),
            self.min.z().midpoint(self.max.z()),
        )
    }

    pub fn dimensions(self) -> CoreResult<Vec3> {
        self.max.try_sub(self.min)
    }

    pub fn contains(self, point: Vec3) -> bool {
        point.to_array().iter().zip(self.min.to_array().iter().zip(self.max.to_array()))
            .all(|(p, (min, max))| *min <= *p && *p <= max)
    }

    pub fn include(self, point: Vec3) -> Self {
        self.union(Self::from_point(point))
    }

    pub fn union(self, rhs: Self) -> Self {
        // min/max select existing finite values. Construction cannot fail.
        let min = self.min.to_array();
        let max = self.max.to_array();
        let other_min = rhs.min.to_array();
        let other_max = rhs.max.to_array();
        Self {
            min: Vec3::from_array(std::array::from_fn(|i| min[i].min(other_min[i]))).expect("finite endpoints"),
            max: Vec3::from_array(std::array::from_fn(|i| max[i].max(other_max[i]))).expect("finite endpoints"),
        }
    }

    /// Inclusive intersection: touching faces, edges or points count.
    pub fn intersection(self, rhs: Self) -> Option<Self> {
        let min = self.min.to_array();
        let max = self.max.to_array();
        let other_min = rhs.min.to_array();
        let other_max = rhs.max.to_array();
        let min = Vec3::from_array(std::array::from_fn(|i| min[i].max(other_min[i]))).ok()?;
        let max = Vec3::from_array(std::array::from_fn(|i| max[i].min(other_max[i]))).ok()?;
        Self::new(min, max).ok()
    }

    pub fn intersects(self, rhs: Self) -> bool {
        self.intersection(rhs).is_some()
    }

    /// An affine image of a box is enclosed by the transformed eight corners.
    /// A projective image may cross w=0 and is deliberately unsupported here.
    pub fn transformed(self, matrix: Matrix4) -> CoreResult<Self> {
        if !matrix.is_affine() {
            return Err(CoreError::NonAffineMatrix);
        }
        let mut result = Self::from_point(matrix.transform_point(self.min)?);
        for x in [self.min.x(), self.max.x()] {
            for y in [self.min.y(), self.max.y()] {
                for z in [self.min.z(), self.max.z()] {
                    result = result.include(matrix.transform_point(Vec3::new(x, y, z)?)?);
                }
            }
        }
        Ok(result)
    }
}
