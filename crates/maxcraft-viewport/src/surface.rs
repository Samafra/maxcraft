//! Surface projection without rasterization, lighting or visibility sorting.
//! Local polygon evaluation belongs to maxcraft-geometry; homogeneous
//! clipping and screen-space winding belong to this independent engine.
use crate::{clip_triangle, ClipPoint, ScreenPoint, ViewProjection, ViewportError, ViewportResult};
use maxcraft_core::{Matrix4, Vec3};
use maxcraft_geometry::{FaceEvaluation, FaceIndex, Mesh};

// Separate source and output limits account for triangulation and expansion
// by clipping. These are work limits, not guarantees of available memory.
pub const MAX_SURFACE_VERTICES: usize = 262_144;
pub const MAX_SURFACE_CORNERS: usize = 262_144;
pub const MAX_SURFACE_FACE_CORNERS: usize = 128;
pub const MAX_SURFACE_INPUT_TRIANGLES: usize = 131_072;
pub const MAX_SURFACE_OUTPUT_TRIANGLES: usize = 262_144;
// Ear clipping can be cubic. Sum n^3 over source faces before evaluation.
pub const MAX_SURFACE_TRIANGULATION_WORK: usize = 32_000_000;

// Normalized doubled area relative to viewport width * height. Ignore
// collapsed and numerically negligible triangles, not entire valid faces.
const AREA_EPSILON: f64 = 1e-14;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenVertex {
    point: ScreenPoint,
    reciprocal_w: f64,
}

impl ScreenVertex {
    pub const fn point(self) -> ScreenPoint {
        self.point
    }

    /// Retained for later perspective-correct interpolation of attributes.
    /// Depth in ScreenPoint already represents post-division Z.
    pub const fn reciprocal_w(self) -> f64 {
        self.reciprocal_w
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenTriangle {
    vertices: [ScreenVertex; 3],
    signed_double_area: f64,
}

impl ScreenTriangle {
    pub const fn vertices(&self) -> &[ScreenVertex; 3] {
        &self.vertices
    }

    /// Signed twice-area divided by viewport width * height, in Y-down
    /// coordinates. Negative means counterclockwise in mathematical NDC.
    pub const fn signed_double_area(self) -> f64 {
        self.signed_double_area
    }

    /// Front-facing for counterclockwise source winding. Mirrored models
    /// reverse winding naturally. Both orientations are retained.
    pub fn is_front_facing(self) -> bool {
        self.signed_double_area < 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceTriangle {
    pub face: FaceIndex,
    /// Index in the deterministic local triangulation of this face.
    /// Several clipped fan triangles can share this source index.
    pub source_triangle: usize,
    pub triangle: ScreenTriangle,
}

impl ViewProjection {
    fn surface_vertex(self, clip: ClipPoint) -> ViewportResult<ScreenVertex> {
        let point = self.to_screen(clip)?;
        let reciprocal_w = 1.0 / clip.to_array()[3];
        if !reciprocal_w.is_finite() || reciprocal_w <= 0.0 {
            return Err(ViewportError::CoordinateRange);
        }
        Ok(ScreenVertex { point, reciprocal_w })
    }

    /// Project a world-space triangle. Return zero or more clipped screen
    /// triangles; never sort, shade or drop triangles based on their facing.
    pub fn project_triangle(self, triangle: [Vec3; 3]) -> ViewportResult<Vec<ScreenTriangle>> {
        let [a, b, c] = triangle;
        self.project_clip_triangle([
            self.world_to_clip(a)?,
            self.world_to_clip(b)?,
            self.world_to_clip(c)?,
        ])
    }

    /// Clip in homogeneous coordinates before division. Triangulate the
    /// resulting convex polygon with a fan in the original winding order.
    /// The effective projection includes the optional 2D screen transform.
    pub fn project_clip_triangle(self, triangle: [ClipPoint; 3]) -> ViewportResult<Vec<ScreenTriangle>> {
        let mut result = Vec::new();
        self.visit_clip_triangle(triangle, |triangle| {
            result.try_reserve(1).map_err(|_| ViewportError::AllocationFailed)?;
            result.push(triangle);
            Ok(())
        })?;
        Ok(result)
    }

    // Stream the clipped fan directly into the caller's final output.
    // Avoid a heap allocation for every input triangle during mesh projection.
    fn visit_clip_triangle(self, triangle: [ClipPoint; 3], mut visit: impl FnMut(ScreenTriangle) -> ViewportResult<()>) -> ViewportResult<()> {
        let Some(polygon) = clip_triangle(triangle)? else {
            return Ok(());
        };
        let points = polygon.vertices();
        let first = self.surface_vertex(points[0])?;
        let mut previous = self.surface_vertex(points[1])?;
        for &clip in &points[2..] {
            let current = self.surface_vertex(clip)?;
            let [a, b, c] = [first, previous, current].map(|vertex| vertex.point().position());
            // Normalize differences before multiplication to avoid overflow
            // with large viewport dimensions, while preserving winding.
            let abx = (b.x() - a.x()) / self.size().width();
            let aby = (b.y() - a.y()) / self.size().height();
            let acx = (c.x() - a.x()) / self.size().width();
            let acy = (c.y() - a.y()) / self.size().height();
            let area = abx * acy - aby * acx;
            if !area.is_finite() {
                return Err(ViewportError::CoordinateRange);
            }
            if area.abs() > AREA_EPSILON {
                visit(ScreenTriangle {
                    vertices: [first, previous, current],
                    signed_double_area: area,
                })?;
            }
            previous = current;
        }
        Ok(())
    }
}

/// Reject excessive work before transforming vertices or evaluating a face.
fn preflight(mesh: &Mesh) -> ViewportResult<()> {
    if mesh.vertex_count() > MAX_SURFACE_VERTICES {
        return Err(ViewportError::WorkLimitExceeded);
    }
    let (mut corners, mut triangles, mut work) = (0_usize, 0_usize, 0_usize);
    for face in mesh.faces() {
        let n = face.len();
        if n > MAX_SURFACE_FACE_CORNERS {
            return Err(ViewportError::WorkLimitExceeded);
        }
        // Mesh guarantees n >= 3. n <= 128 also bounds n^3 on wasm32.
        corners = corners.checked_add(n).ok_or(ViewportError::WorkLimitExceeded)?;
        triangles = triangles.checked_add(n - 2).ok_or(ViewportError::WorkLimitExceeded)?;
        work = work.checked_add(n * n * n).ok_or(ViewportError::WorkLimitExceeded)?;
        if corners > MAX_SURFACE_CORNERS || triangles > MAX_SURFACE_INPUT_TRIANGLES || work > MAX_SURFACE_TRIANGULATION_WORK {
            return Err(ViewportError::WorkLimitExceeded);
        }
    }
    Ok(())
}

/// Project validated local polygon geometry through an affine model matrix
/// (including hierarchical transforms). Evaluate each local face before
/// clipping, so concave faces are triangulated by the geometry engine, not
/// incorrectly filled by a fan. Transform each source vertex once. Output
/// order is face, local triangle, clipped fan; no depth sorting/culling.
/// Singular affine transforms are allowed; collapsed projections are omitted.
/// A geometry, math, allocation or work-limit failure rejects the entire
/// result. Existing geometry evaluation may allocate internally.
pub fn project_surface(mesh: &Mesh, model: Matrix4, view: ViewProjection) -> ViewportResult<Vec<SurfaceTriangle>> {
    project_surfaces(mesh, model, view, MAX_SURFACE_OUTPUT_TRIANGLES, |surface, _| Ok(surface))
}

/// Reuse the evaluated face for callers needing attributes. The mapper
/// runs only for visible, nondegenerate projected triangles, in source
/// order. Nothing escapes on failure; callers must keep mapper state local.
pub(crate) fn project_surfaces<T>(
    mesh: &Mesh,
    model: Matrix4,
    view: ViewProjection,
    output_limit: usize,
    mut map: impl FnMut(SurfaceTriangle, &FaceEvaluation) -> ViewportResult<T>,
) -> ViewportResult<Vec<T>> {
    if !model.is_affine() {
        return Err(ViewportError::NonAffineModel);
    }
    preflight(mesh)?;
    let mut points = Vec::new();
    points.try_reserve_exact(mesh.vertex_count()).map_err(|_| ViewportError::AllocationFailed)?;
    for &point in mesh.vertices() {
        points.push(view.world_to_clip(model.transform_point(point)?)?);
    }
    let mut result = Vec::new();
    for index in 0..mesh.face_count() {
        let face = FaceIndex(index);
        let evaluated = mesh.evaluate_face(face)?;
        for (source_triangle, triangle) in evaluated.triangles().iter().enumerate() {
            view.visit_clip_triangle(triangle.map(|vertex| points[vertex.0]), |triangle| {
                if result.len() >= output_limit {
                    return Err(ViewportError::WorkLimitExceeded);
                }
                result.try_reserve(1).map_err(|_| ViewportError::AllocationFailed)?;
                result.push(map(SurfaceTriangle { face, source_triangle, triangle }, &evaluated)?);
                Ok(())
            })?;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, Projection, ViewportSize};
    use maxcraft_geometry::{PlaneParams, VertexIndex};

    #[test]
    fn streaming_projection_reuses_face_evaluation_for_clipped_fans() {
        let v = |x, y, z| Vec3::new(x, y, z).unwrap();
        let view = Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y,
            Projection::Orthographic { height: 4.0 }, 1.0, 11.0).unwrap()
            .prepare(ViewportSize::new(800.0, 400.0).unwrap()).unwrap();
        let mesh = Mesh::new(vec![v(-6.0, -0.5, -5.0), v(1.0, -0.5, -5.0), v(0.0, 1.0, -5.0)],
            vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)]]).unwrap();
        let mut first = None;
        let mapped = project_surfaces(&mesh, Matrix4::IDENTITY, view, 2, |surface, evaluated| {
            assert_eq!(evaluated.triangles().len(), 1);
            let address = std::ptr::from_ref(evaluated);
            if let Some(previous) = first { assert!(std::ptr::eq(previous, address)); }
            first = Some(address);
            Ok(surface)
        }).unwrap();
        assert_eq!(mapped.len(), 2);
        assert_eq!(mapped, project_surface(&mesh, Matrix4::IDENTITY, view).unwrap());
    }

    #[test]
    fn output_budget_rejects_complete_result_after_clipping() {
        let v = |x, y, z| Vec3::new(x, y, z).unwrap();
        let view = Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y,
            Projection::Orthographic { height: 4.0 }, 1.0, 11.0).unwrap()
            .prepare(ViewportSize::new(800.0, 400.0).unwrap()).unwrap();
        let mesh = Mesh::new(vec![v(-6.0, -0.5, -5.0), v(1.0, -0.5, -5.0), v(0.0, 1.0, -5.0)],
            vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)]]).unwrap();
        assert_eq!(project_surfaces(&mesh, Matrix4::IDENTITY, view, 1, |surface, _| Ok(surface)), Err(ViewportError::WorkLimitExceeded));
        assert_eq!(project_surfaces(&mesh, Matrix4::IDENTITY, view, 2, |surface, _| Ok(surface)).unwrap().len(), 2);

        // A limit exhausted between source triangles is also atomic.
        let plane = PlaneParams::default().generate().unwrap();
        let model = Matrix4::translation(v(0.0, 0.0, -5.0));
        assert_eq!(project_surfaces(&plane, model, view, 1, |surface, _| Ok(surface)), Err(ViewportError::WorkLimitExceeded));
        assert_eq!(project_surfaces(&plane, model, view, 2, |surface, _| Ok(surface)).unwrap().len(), 2);
    }
}
