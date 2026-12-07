//! Read-only rectangular, circular and simple polygon region queries. Independent of GUI and scene history.
use crate::{project_surface, project_wireframe, ViewProjection, ViewportError, ViewportResult, MAX_SURFACE_VERTICES};
use maxcraft_core::{Matrix4, Vec2};
use maxcraft_geometry::Mesh;
use crate::{SelectionPolygon, MAX_POLYGON_REGION_WORK};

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

/// Inclusive disk in viewport-local logical pixels, with an isotropic
/// radius (a circle even in a wide or tall viewport).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionCircle {
    center: Vec2,
    radius: f64,
}

impl SelectionCircle {
    pub fn new(center: Vec2, radius: f64) -> ViewportResult<Self> {
        if center.x() < 0.0 || center.y() < 0.0 || !radius.is_finite() || radius <= 0.0 {
            return Err(ViewportError::CoordinateRange);
        }
        Ok(Self { center, radius })
    }

    fn contains(self, point: Vec2) -> bool {
        (point.x() - self.center.x()).hypot(point.y() - self.center.y()) <= self.radius
    }
}

/// Real selection regions use the same clipped-surface and original-vertex
/// contract. Rectangles and disks are convex, so all source vertices inside
/// the region imply all source faces inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectionRegion<'a> {
    Rectangle(SelectionRect),
    Circle(SelectionCircle),
    Polygon(&'a SelectionPolygon),
}

impl SelectionRegion<'_> {
    fn contains(self, point: Vec2) -> bool {
        match self {
            Self::Rectangle(rect) => rect.contains(point),
            Self::Circle(circle) => circle.contains(point),
            Self::Polygon(polygon) => polygon.contains(point),
        }
    }

    fn validate(self, view: ViewProjection) -> ViewportResult<()> {
        let size = view.size();
        let valid = match self {
            Self::Rectangle(rect) => rect.max.x() <= size.width() && rect.max.y() <= size.height(),
            Self::Circle(circle) => circle.center.x() <= size.width() && circle.center.y() <= size.height(),
            Self::Polygon(polygon) => polygon.size() == size,
        };
        if !valid { return Err(ViewportError::CoordinateRange); }
        Ok(())
    }

    fn intersects(self, points: &[Vec2], view: ViewProjection) -> bool {
        let size = view.size();
        match self {
            Self::Rectangle(rect) => {
                let normalize = |p: Vec2| [p.x() / size.width(), p.y() / size.height()];
                let [x0, y0] = normalize(rect.min);
                let [x1, y1] = normalize(rect.max);
                let mut normalized = [[0.0; 2]; 3];
                for (target, &point) in normalized.iter_mut().zip(points) {
                    *target = normalize(point);
                }
                intersects(&normalized[..points.len()], [x0, y0, x1, y1])
            }
            Self::Circle(circle) => {
                // A common scale preserves Euclidean distances. Including
                // the radius also bounds products for very large disks.
                let scale = size.width().max(size.height()).max(circle.radius);
                let normalize = |p: Vec2| [(p.x() - circle.center.x()) / scale, (p.y() - circle.center.y()) / scale];
                let mut normalized = [[0.0; 2]; 3];
                for (target, &point) in normalized.iter_mut().zip(points) {
                    *target = normalize(point);
                }
                disk_intersects(&normalized[..points.len()], circle.radius / scale)
            }
            Self::Polygon(polygon) => polygon.intersects_shape(points),
        }
    }
}

// Points are translated so the disk is centered at the origin and scaled
// isotropically. Check distance to every edge, or whether the center lies
// inside a nondegenerate triangle. This detects disk-in-face intersections,
// tangencies and edge-only geometry without a bounding-box approximation.
fn disk_intersects(points: &[[f64; 2]], radius: f64) -> bool {
    let edge_pairs = || points.iter().zip(points.iter().cycle().skip(1));
    if edge_pairs().any(|(a, b)| {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let length = dx.hypot(dy);
        if length == 0.0 {
            return a[0].hypot(a[1]) <= radius;
        }
        let ux = dx / length;
        let uy = dy / length;
        let distance = (-a[0] * ux - a[1] * uy).clamp(0.0, length);
        (a[0] + distance * ux).hypot(a[1] + distance * uy) <= radius
    }) {
        return true;
    }
    if let [a, b, c] = points {
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area != 0.0 {
            return edge_pairs().all(|(p, q)| {
                let side = p[0] * q[1] - p[1] * q[0];
                if area > 0.0 { side >= 0.0 } else { side <= 0.0 }
            });
        }
    }
    false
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

/// Backward-compatible rectangular query entry point.
pub fn region_matches(mesh: &Mesh, model: Matrix4, view: ViewProjection, region: SelectionRect, crossing: bool) -> ViewportResult<bool> {
    selection_region_matches(mesh, model, view, SelectionRegion::Rectangle(region), crossing)
}

/// Window requires every original mesh vertex inside both the frustum and
/// the region (no selection of partially offscreen objects). Crossing
/// tests clipped polygon interiors and original edges, including edge-on
/// geometry. Neither mode performs depth/occlusion filtering or uses AABBs.
pub fn selection_region_matches(mesh: &Mesh, model: Matrix4, view: ViewProjection, region: SelectionRegion<'_>, crossing: bool) -> ViewportResult<bool> {
    region.validate(view)?;
    if !model.is_affine() { return Err(ViewportError::NonAffineModel); }
    if mesh.vertex_count() > MAX_SURFACE_VERTICES { return Err(ViewportError::WorkLimitExceeded); }
    if mesh.face_count() == 0 { return Ok(false); }
    if let SelectionRegion::Polygon(polygon) = region {
        let n = polygon.point_count();
        let corners = mesh.faces().iter().try_fold(0_usize, |sum, face| sum.checked_add(face.len())).ok_or(ViewportError::WorkLimitExceeded)?;
        let work = corners.checked_mul(n * n * 24).ok_or(ViewportError::WorkLimitExceeded)?;
        if work > MAX_POLYGON_REGION_WORK { return Err(ViewportError::WorkLimitExceeded); }
    }
    if !crossing {
        let mut inside = true;
        for &vertex in mesh.vertices() {
            let projected = view.project(model.transform_point(vertex)?)?;
            inside &= projected.is_some_and(|p| region.contains(p.position()));
        }
        if !inside { return Ok(false); }
        // Concave regions require edge and triangle containment, not just vertices.
        if let SelectionRegion::Polygon(polygon) = region {
            let triangles = project_surface(mesh, model, view)?;
            if !triangles.iter().all(|surface| {
                let points = surface.triangle.vertices().map(|vertex| vertex.point().position());
                polygon.contains_shape(&points)
            }) { return Ok(false); }
            let edges = project_wireframe(mesh, model, view)?;
            return Ok(edges.iter().all(|edge| polygon.contains_shape(&[
                edge.segment.start.position(), edge.segment.end.position(),
            ])));
        }
        return Ok(true);
    }
    let triangles = project_surface(mesh, model, view)?;
    if triangles.iter().any(|surface| {
        let points = surface.triangle.vertices().map(|vertex| vertex.point().position());
        region.intersects(&points, view)
    }) {
        return Ok(true);
    }
    // Surface projection intentionally discards zero-area triangles. Use
    // clipped real edges as well so an edge-on plane can still be selected.
    let edges = project_wireframe(mesh, model, view)?;
    Ok(edges.iter().any(|edge| region.intersects(&[
        edge.segment.start.position(), edge.segment.end.position(),
    ], view)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circular_region_intersection_handles_faces_edges_and_tangency() {
        assert!(disk_intersects(&[[-3.0, -2.0], [3.0, -2.0], [0.0, 3.0]], 0.5));
        assert!(disk_intersects(&[[0.0, 3.0], [3.0, -2.0], [-3.0, -2.0]], 0.5));
        assert!(disk_intersects(&[[-2.0, 1.0], [2.0, 1.0]], 1.0));
        assert!(!disk_intersects(&[[-2.0, 1.1], [2.0, 1.1]], 1.0));
        assert!(!disk_intersects(&[[0.9, 0.9], [1.1, 0.9], [0.9, 1.1]], 1.0));
        assert!(disk_intersects(&[[0.5, 0.5], [0.5, 0.5]], 1.0));
        assert!(!disk_intersects(&[[2.0, 2.0], [2.0, 2.0]], 1.0));
        assert!(!disk_intersects(&[[2.0, 0.0], [3.0, 0.0], [4.0, 0.0]], 1.0));
        assert!(disk_intersects(&[[-2.0, 0.0], [2.0, 0.0], [3.0, 0.0]], 1.0));
    }

    #[test]
    fn circular_region_validates_radius_and_inclusive_containment() {
        let center = Vec2::new(10.0, 20.0).unwrap();
        let circle = SelectionCircle::new(center, 5.0).unwrap();
        assert!(circle.contains(center));
        assert!(circle.contains(Vec2::new(13.0, 24.0).unwrap()));
        assert!(!circle.contains(Vec2::new(15.0, 25.0).unwrap()));
        for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(SelectionCircle::new(center, invalid).is_err());
        }
        assert!(SelectionCircle::new(Vec2::new(-1.0, 0.0).unwrap(), 1.0).is_err());
    }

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
