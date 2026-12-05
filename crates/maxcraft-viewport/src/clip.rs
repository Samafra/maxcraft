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


/// A convex triangle gains at most one vertex for each of the six planes.
pub const MAX_CLIPPED_TRIANGLE_VERTICES: usize = 9;

/// Bounded, allocation-free polygon in original winding order.
/// Only the populated slice is exposed; no repeated closing vertex.
#[derive(Clone, Copy, Debug)]
pub struct ClippedPolygon {
    // One scratch slot permits a repeated closing vertex before deduplication.
    points: [ClipPoint; MAX_CLIPPED_TRIANGLE_VERTICES + 1],
    len: usize,
}

impl ClippedPolygon {
    fn empty() -> Self {
        Self {
            points: [ClipPoint([0.0; 4]); MAX_CLIPPED_TRIANGLE_VERTICES + 1],
            len: 0,
        }
    }

    pub fn vertices(&self) -> &[ClipPoint] {
        &self.points[..self.len]
    }

    fn push(&mut self, point: ClipPoint) -> ViewportResult<()> {
        if self.vertices().last() == Some(&point) {
            return Ok(());
        }
        let slot = self.points.get_mut(self.len).ok_or(ViewportError::CoordinateRange)?;
        *slot = point;
        self.len += 1;
        Ok(())
    }

    fn finish_plane(&mut self) -> ViewportResult<()> {
        if self.len > 1 && self.points[0] == self.points[self.len - 1] {
            self.len -= 1;
        }
        if self.len > MAX_CLIPPED_TRIANGLE_VERTICES {
            return Err(ViewportError::CoordinateRange);
        }
        Ok(())
    }
}

/// Compute a crossing in the same endpoint order for a shared edge traversed
/// in either direction. Start at the nearer endpoint for numerical stability,
/// and put the result exactly on the active plane to remove rounding residue.
/// Other planes still use the checked projection tolerance.
fn plane_crossing(
    inside: ClipPoint,
    outside: ClipPoint,
    di: f64,
    dout: f64,
    axis: usize,
    sign: f64,
) -> ViewportResult<ClipPoint> {
    let a = di.abs();
    let b = dout.abs();
    let scale = a.max(b);
    let sum = a / scale + b / scale;
    let mut point = if a <= b {
        inside.interpolate(outside, (a / scale) / sum)?
    } else {
        outside.interpolate(inside, (b / scale) / sum)?
    };
    point.0[axis] = -sign * point.0[3];
    Ok(point)
}

/// Clip an ordered triangle against all six inclusive homogeneous planes
/// using Sutherland-Hodgman. No perspective division, heap allocation or
/// back-face culling occurs here. Point/line contacts with fewer than three
/// distinct consecutive vertices return None; collinear polygons can still
/// occur and are filtered at projection. A surviving w<=0 is an error.
pub fn clip_triangle(triangle: [ClipPoint; 3]) -> ViewportResult<Option<ClippedPolygon>> {
    let mut polygon = ClippedPolygon::empty();
    for point in triangle {
        polygon.push(point)?;
    }
    polygon.finish_plane()?;
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            if polygon.len < 3 {
                return Ok(None);
            }
            let mut next = ClippedPolygon::empty();
            let mut previous = polygon.points[polygon.len - 1];
            let mut dp = previous.distance(axis, sign)?;
            for &current in polygon.vertices() {
                let dc = current.distance(axis, sign)?;
                // Exact boundary endpoints are already emitted as vertices.
                // Insert crossings only for strictly opposite signs.
                if dp > 0.0 && dc < 0.0 {
                    next.push(plane_crossing(previous, current, dp, dc, axis, sign)?)?;
                } else if dp < 0.0 && dc > 0.0 {
                    next.push(plane_crossing(current, previous, dc, dp, axis, sign)?)?;
                }
                if dc >= 0.0 {
                    next.push(current)?;
                }
                previous = current;
                dp = dc;
            }
            next.finish_plane()?;
            polygon = next;
        }
    }
    if polygon.len < 3 {
        return Ok(None);
    }
    if polygon.vertices().iter().any(|point| point.0[3] <= 0.0) {
        return Err(ViewportError::CoordinateRange);
    }
    Ok(Some(polygon))
}
