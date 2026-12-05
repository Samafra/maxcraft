//! Homogeneous clipping before perspective division. This preserves
//! segments crossing the near plane, even if an endpoint is behind the eye.
use crate::{ViewportError, ViewportResult};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipPoint([f64; 4]);

impl ClipPoint {
    pub fn from_array(values: [f64; 4]) -> ViewportResult<Self> {
        if values.iter().all(|v| v.is_finite()) {
            Ok(Self(values))
        } else {
            Err(ViewportError::CoordinateRange)
        }
    }

    pub const fn to_array(self) -> [f64; 4] {
        self.0
    }

    /// The six canonical half spaces, inclusive at their boundaries.
    /// The homogeneous origin (w=0) cannot be projected.
    pub fn is_inside(self) -> bool {
        let [x, y, z, w] = self.0;
        w > 0.0 && x.abs() <= w && y.abs() <= w && z.abs() <= w
    }

    fn interpolate(self, other: Self, t: f64) -> ViewportResult<Self> {
        if t == 0.0 {
            return Ok(self);
        }
        if t == 1.0 {
            return Ok(other);
        }
        Self::from_array(std::array::from_fn(|i| (1.0 - t) * self.0[i] + t * other.0[i]))
    }

    fn distance(self, axis: usize, sign: f64) -> ViewportResult<f64> {
        let d = self.0[3] + sign * self.0[axis];
        if d.is_finite() {
            Ok(d)
        } else {
            Err(ViewportError::CoordinateRange)
        }
    }
}

/// Clip a segment in its original direction against all six planes.
/// The output is still homogeneous. No division by w is performed here.
/// A tangent contact may return a zero-length segment; callers can decide
/// whether to draw it. Numeric overflow is an error, not invisible geometry.
pub fn clip_segment(a: ClipPoint, b: ClipPoint) -> ViewportResult<Option<[ClipPoint; 2]>> {
    let (mut enter, mut exit) = (0.0_f64, 1.0_f64);
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let da = a.distance(axis, sign)?;
            let db = b.distance(axis, sign)?;
            if da < 0.0 && db < 0.0 {
                return Ok(None);
            }
            if (da < 0.0) != (db < 0.0) {
                // Opposite signs: |da|/(|da|+|db|), scaled to avoid
                // overflowing a subtraction or the sum of magnitudes.
                let scale = da.abs().max(db.abs());
                let x = da.abs() / scale;
                let y = db.abs() / scale;
                let t = x / (x + y);
                if da < 0.0 {
                    enter = enter.max(t);
                } else {
                    exit = exit.min(t);
                }
                if enter > exit {
                    return Ok(None);
                }
            }
        }
    }
    let start = a.interpolate(b, enter)?;
    let end = a.interpolate(b, exit)?;
    // The apex of the homogeneous cone is not a projectable point.
    if start.0[3] <= 0.0 || end.0[3] <= 0.0 {
        return Err(ViewportError::CoordinateRange);
    }
    Ok(Some([start, end]))
}
