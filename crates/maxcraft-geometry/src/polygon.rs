//! Geometric evaluation is deliberately separate from structural mesh validity.
//! All predicates operate in face-relative, scaled coordinates.

use crate::{FaceIndex, GeometryError, GeometryResult, Mesh, VertexIndex};
use maxcraft_core::Vec3;

// Relative thresholds in normalized coordinates. These are explicit modeling
// policy, not exact arithmetic predicates or a world-space weld tolerance.
const LENGTH_EPS: f64 = 1e-10;
const AREA_EPS: f64 = 1e-12;

type Point = [f64; 2];

/// A triangle references the original mesh vertices in the face's winding.
pub type Triangle = [VertexIndex; 3];

/// An owned evaluation of a face at the time of the query.
/// Re-evaluate after editing vertex positions.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceEvaluation {
    normal: Vec3,
    area: f64,
    triangles: Vec<Triangle>,
}

impl FaceEvaluation {
    pub const fn normal(&self) -> Vec3 {
        self.normal
    }

    pub const fn area(&self) -> f64 {
        self.area
    }

    pub fn triangles(&self) -> &[Triangle] {
        &self.triangles
    }
}

impl Mesh {
    /// Evaluate one simple, approximately planar polygon. No mesh mutation.
    /// Holes and nearly collinear consecutive corners are not supported.
    pub fn evaluate_face(&self, face: FaceIndex) -> GeometryResult<FaceEvaluation> {
        let corners = self
            .face(face)
            .ok_or(GeometryError::FaceNotFound { face })?;
        let origin = self.vertices()[corners[0].0];
        let numeric = GeometryError::NumericRange { face };
        let degenerate = GeometryError::DegenerateFace { face };

        // Translation first avoids loss of precision for distant small faces.
        // Reject unrepresentable coordinate differences instead of returning NaN.
        let mut points = Vec::with_capacity(corners.len());
        let mut scale: f64 = 0.0;
        for &index in corners {
            let p = self.vertices()[index.0]
                .try_sub(origin)
                .map_err(|_| numeric)?;
            for component in p.to_array() {
                scale = scale.max(component.abs());
            }
            points.push(p);
        }
        if scale == 0.0 {
            return Err(degenerate);
        }
        for point in &mut points {
            *point = point.try_div(scale).map_err(|_| numeric)?;
        }

        // Coincident or nearly coincident corners, including nonadjacent ones.
        // Do not weld them: their identities belong to the editable mesh.
        for (i, &a) in points.iter().enumerate() {
            for &b in &points[i + 1..] {
                if a.distance(b).map_err(|_| numeric)? <= LENGTH_EPS {
                    return Err(degenerate);
                }
            }
        }

        // Find a stable reference plane before computing signed area. This
        // also lets a bow-tie with cancelling signed area be diagnosed.
        let mut axis = Vec3::ZERO;
        let mut axis_length = 0.0;
        for &p in &points {
            let length = p.length().map_err(|_| numeric)?;
            if length > axis_length {
                axis = p;
                axis_length = length;
            }
        }
        let mut cross = Vec3::ZERO;
        let mut cross_length = 0.0;
        for &p in &points {
            let candidate = axis.cross(p).map_err(|_| numeric)?;
            let length = candidate.length().map_err(|_| numeric)?;
            if length > cross_length {
                cross = candidate;
                cross_length = length;
            }
        }
        if cross_length <= AREA_EPS {
            return Err(degenerate);
        }
        let plane = cross.normalized().map_err(|_| numeric)?;
        for &p in &points {
            if p.dot(plane).map_err(|_| numeric)?.abs() > LENGTH_EPS {
                return Err(GeometryError::NonPlanarFace { face });
            }
        }

        // Drop the dominant normal coordinate. Cyclic projection preserves
        // the sign of the corresponding component of the area vector.
        let components = plane.to_array();
        let mut drop_axis = 0;
        for (i, component) in components.iter().enumerate().skip(1) {
            if component.abs() > components[drop_axis].abs() {
                drop_axis = i;
            }
        }
        let projected: Vec<Point> = points
            .iter()
            .map(|p| {
                let v = p.to_array();
                [v[(drop_axis + 1) % 3], v[(drop_axis + 2) % 3]]
            })
            .collect();

        let n = projected.len();
        // Adjacent edges share a corner by design. Nonadjacent edges must
        // not cross, overlap or touch, even at a different vertex identity.
        for i in 0..n {
            let next_i = (i + 1) % n;
            for j in i + 1..n {
                let next_j = (j + 1) % n;
                if next_i == j || next_j == i {
                    continue;
                }
                if segments_intersect(
                    projected[i],
                    projected[next_i],
                    projected[j],
                    projected[next_j],
                ) {
                    return Err(GeometryError::SelfIntersectingFace { face });
                }
            }
        }
        for i in 0..n {
            if orient(projected[(i + n - 1) % n], projected[i], projected[(i + 1) % n])
                .abs()
                <= AREA_EPS
            {
                return Err(degenerate);
            }
        }

        // Compensated sum reduces cancellation for long concave loops.
        let mut twice_area = 0.0;
        let mut correction = 0.0;
        for i in 0..n {
            let a = projected[i];
            let b = projected[(i + 1) % n];
            let term = a[0] * b[1] - a[1] * b[0];
            let adjusted = term - correction;
            let next = twice_area + adjusted;
            correction = (next - twice_area) - adjusted;
            twice_area = next;
        }
        if twice_area.abs() <= AREA_EPS {
            return Err(degenerate);
        }
        let winding = twice_area.signum();
        let normal = plane
            .try_scale(winding * components[drop_axis].signum())
            .map_err(|_| numeric)?;
        // Restore square units without squaring scale as an intermediate.
        let area = (0.5 * twice_area.abs() / components[drop_axis].abs() * scale) * scale;
        if !area.is_finite() || area == 0.0 {
            return Err(numeric);
        }
        let triangles = triangulate(&projected, corners, winding, face)?;
        Ok(FaceEvaluation {
            normal,
            area,
            triangles,
        })
    }

    /// Sum independently evaluated face areas, not enclosed volume or union
    /// area. Invalid faces stop the query; an empty mesh has area zero.
    pub fn surface_area(&self) -> GeometryResult<f64> {
        let mut sum = 0.0;
        let mut correction = 0.0;
        for i in 0..self.face_count() {
            let area = self.evaluate_face(FaceIndex(i))?.area();
            let adjusted = area - correction;
            let next = sum + adjusted;
            if !next.is_finite() {
                return Err(GeometryError::SurfaceAreaOverflow);
            }
            correction = (next - sum) - adjusted;
            sum = next;
        }
        Ok(sum)
    }
}

fn orient(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn on_segment(a: Point, b: Point, p: Point) -> bool {
    orient(a, b, p).abs() <= AREA_EPS
        && p[0] >= a[0].min(b[0]) - LENGTH_EPS
        && p[0] <= a[0].max(b[0]) + LENGTH_EPS
        && p[1] >= a[1].min(b[1]) - LENGTH_EPS
        && p[1] <= a[1].max(b[1]) + LENGTH_EPS
}

fn opposite(a: f64, b: f64) -> bool {
    (a > AREA_EPS && b < -AREA_EPS) || (a < -AREA_EPS && b > AREA_EPS)
}

fn segments_intersect(a: Point, b: Point, c: Point, d: Point) -> bool {
    (opposite(orient(a, b, c), orient(a, b, d))
        && opposite(orient(c, d, a), orient(c, d, b)))
        || on_segment(a, b, c)
        || on_segment(a, b, d)
        || on_segment(c, d, a)
        || on_segment(c, d, b)
}

fn inside_triangle(p: Point, a: Point, b: Point, c: Point, winding: f64) -> bool {
    winding * orient(a, b, p) >= -AREA_EPS
        && winding * orient(b, c, p) >= -AREA_EPS
        && winding * orient(c, a, p) >= -AREA_EPS
}

/// Deterministic ear clipping. Only convex, unoccupied ears are removed.
/// Points on the candidate triangle boundary block that ear as well.
fn triangulate(
    points: &[Point],
    corners: &[VertexIndex],
    winding: f64,
    face: FaceIndex,
) -> GeometryResult<Vec<Triangle>> {
    let mut remaining: Vec<usize> = (0..points.len()).collect();
    let mut triangles = Vec::with_capacity(points.len() - 2);
    while remaining.len() > 3 {
        let len = remaining.len();
        let mut ear = None;
        for (i, &b) in remaining.iter().enumerate() {
            let a = remaining[(i + len - 1) % len];
            let c = remaining[(i + 1) % len];
            if winding * orient(points[a], points[b], points[c]) <= AREA_EPS {
                continue;
            }
            if remaining.iter().copied().any(|p| {
                p != a
                    && p != b
                    && p != c
                    && inside_triangle(points[p], points[a], points[b], points[c], winding)
            }) {
                continue;
            }
            ear = Some((i, [corners[a], corners[b], corners[c]]));
            break;
        }
        let (index, triangle) = ear.ok_or(GeometryError::TriangulationFailed { face })?;
        triangles.push(triangle);
        remaining.remove(index);
    }
    let a = remaining[0];
    let b = remaining[1];
    let c = remaining[2];
    if winding * orient(points[a], points[b], points[c]) <= AREA_EPS {
        return Err(GeometryError::TriangulationFailed { face });
    }
    triangles.push([corners[a], corners[b], corners[c]]);
    Ok(triangles)
}
