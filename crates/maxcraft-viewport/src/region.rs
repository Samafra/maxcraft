//! Read-only rectangular object-region queries. Independent of GUI and scene history.
use crate::{project_surface, project_wireframe, ViewProjection, ViewportError, ViewportResult, MAX_SURFACE_VERTICES};
use maxcraft_core::{Matrix4, Vec2};
use maxcraft_geometry::Mesh;

/// Inclusive rectangle in viewport-local logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionRect {
    min: Vec2,
    max: Vec2,
}

impl SelectionRect {
    pub fn new(min: Vec2, max: Vec2) -> ViewportResult<Self> {
        if min.x() < 0.0 || min.y() < 0.0 || max.x() <= min.x() || max.y() <= min.y() {
            return Err(ViewportError::CoordinateRange);
        }
        Ok(Self { min, max })
    }

    fn contains(self, point: Vec2) -> bool {
        point.x() >= self.min.x() && point.x() <= self.max.x()
            && point.y() >= self.min.y() && point.y() <= self.max.y()
    }
}

// Convex polygon/segment versus rectangle via separating axes. Normalize
// viewport coordinates before products; inclusive contact counts as crossing.
fn intersects(points: &[[f64; 2]], bounds: [f64; 4]) -> bool {
    let [x0, y0, x1, y1] = bounds;
    let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let overlaps = |axis: [f64; 2]| {
        let interval = |vertices: &[[f64; 2]]| {
            vertices.iter().map(|p| p[0] * axis[0] + p[1] * axis[1])
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), value| (lo.min(value), hi.max(value)))
        };
        let (a, b) = interval(points);
        let (c, d) = interval(&corners);
        a <= d && c <= b
    };
    overlaps([1.0, 0.0]) && overlaps([0.0, 1.0])
        && points.iter().zip(points.iter().cycle().skip(1)).all(|(a, b)| {
            overlaps([a[1] - b[1], b[0] - a[0]])
        })
}

/// Window requires every original mesh vertex inside both the frustum and
/// the rectangle (no selection of partially offscreen objects). Crossing
/// tests clipped polygon interiors and original edges, including edge-on
/// geometry. Neither mode performs depth/occlusion filtering or uses AABBs.
pub fn region_matches(mesh: &Mesh, model: Matrix4, view: ViewProjection, region: SelectionRect, crossing: bool) -> ViewportResult<bool> {
    let size = view.size();
    if region.max.x() > size.width() || region.max.y() > size.height() {
        return Err(ViewportError::CoordinateRange);
    }
    if !model.is_affine() { return Err(ViewportError::NonAffineModel); }
    if mesh.vertex_count() > MAX_SURFACE_VERTICES { return Err(ViewportError::WorkLimitExceeded); }
    if mesh.face_count() == 0 { return Ok(false); }
    if !crossing {
        let mut inside = true;
        for &vertex in mesh.vertices() {
            let projected = view.project(model.transform_point(vertex)?)?;
            inside &= projected.is_some_and(|p| region.contains(p.position()));
        }
        return Ok(inside);
    }
    let normalize = |p: Vec2| [p.x() / size.width(), p.y() / size.height()];
    let [x0, y0] = normalize(region.min);
    let [x1, y1] = normalize(region.max);
    let bounds = [x0, y0, x1, y1];
    let triangles = project_surface(mesh, model, view)?;
    if triangles.iter().any(|surface| {
        let points = surface.triangle.vertices().map(|vertex| normalize(vertex.point().position()));
        intersects(&points, bounds)
    }) {
        return Ok(true);
    }
    // Surface projection intentionally discards zero-area triangles. Use
    // clipped real edges as well so an edge-on plane can still be selected.
    let edges = project_wireframe(mesh, model, view)?;
    Ok(edges.iter().any(|edge| intersects(&[
        normalize(edge.segment.start.position()), normalize(edge.segment.end.position()),
    ], bounds)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangular_region_intersection_includes_interior_and_boundary() {
        let bounds = [0.4, 0.4, 0.6, 0.6];
        assert!(intersects(&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]], bounds));
        assert!(intersects(&[[0.0, 0.5], [1.0, 0.5]], bounds));
        assert!(intersects(&[[0.1, 0.4], [0.4, 0.4]], bounds));
        assert!(intersects(&[[0.5, 0.5], [0.5, 0.5]], bounds));
        assert!(!intersects(&[[0.0, 0.0], [0.7, 0.0], [0.0, 0.7]], bounds));
        assert!(!intersects(&[[0.0, 0.1], [1.0, 0.1]], bounds));
        assert!(!intersects(&[[0.0, 0.0], [0.3, 0.3]], bounds));
    }

    #[test]
    fn rectangular_region_rejects_empty_or_reversed_bounds() {
        let a = Vec2::new(1.0, 1.0).unwrap();
        let b = Vec2::new(2.0, 2.0).unwrap();
        assert!(SelectionRect::new(a, b).is_ok());
        assert!(SelectionRect::new(a, a).is_err());
        assert!(SelectionRect::new(b, a).is_err());
        assert!(SelectionRect::new(Vec2::new(-1.0, 0.0).unwrap(), b).is_err());
    }
}
