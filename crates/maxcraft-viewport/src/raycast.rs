//! Bounded, read-only spatial queries in world coordinates. No UI, scene
//! visibility policy, raster resolution dependency or inverse model required.
use crate::{
    ScreenPoint, SurfaceId, ViewProjection, ViewportError, ViewportResult,
    MAX_SURFACE_CORNERS, MAX_SURFACE_FACE_CORNERS, MAX_SURFACE_INPUT_TRIANGLES,
    MAX_SURFACE_TRIANGULATION_WORK, MAX_SURFACE_VERTICES,
};
use maxcraft_core::{Bounds, Matrix4, NodeId, Vec2, Vec3};
use maxcraft_geometry::{FaceIndex, Mesh, Triangle};

pub const MAX_RAY_OBJECTS: usize = 4096;
// Dimensionless tolerance only for barycentric boundary roundoff. No
// world-unit distance bias or determinant epsilon that rejects small faces.
const EDGE_TOLERANCE: f64 = 32.0 * f64::EPSILON;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayQuery {
    origin: Vec3,
    direction: Vec3,
    max_distance: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayInterval {
    pub enter: f64,
    pub exit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriangleHit {
    /// World distance along the unit direction, measured from ray origin.
    pub distance: f64,
    pub point: Vec3,
    /// Weights for the three supplied vertices, in the supplied order.
    pub barycentric: [f64; 3],
    /// Geometric orientation relative to the ray, not a culling policy.
    pub front_facing: bool,
}

impl RayQuery {
    /// Finite inclusive interval [0, max_distance], in world units.
    /// Direction is normalized with the checked core vector operations.
    pub fn new(origin: Vec3, direction: Vec3, max_distance: f64) -> ViewportResult<Self> {
        if !max_distance.is_finite() || max_distance < 0.0 {
            return Err(ViewportError::InvalidRayRange);
        }
        let direction = direction.normalized()?;
        // Reject ranges whose endpoint cannot be represented.
        origin.try_add(direction.try_scale(max_distance)?)?;
        Ok(Self { origin, direction, max_distance })
    }

    pub const fn origin(self) -> Vec3 { self.origin }
    pub const fn direction(self) -> Vec3 { self.direction }
    pub const fn max_distance(self) -> f64 { self.max_distance }

    pub fn point_at(self, distance: f64) -> ViewportResult<Vec3> {
        if !(0.0..=self.max_distance).contains(&distance) {
            return Err(ViewportError::InvalidRayRange);
        }
        Ok(self.origin.try_add(self.direction.try_scale(distance)?)?)
    }

    /// Inclusive slab intersection, including flat/line/point boxes.
    /// Parallel axes are handled without reciprocal infinities or 0*inf.
    /// A finite difference divided by a tiny nonzero direction may be
    /// infinite: it is outside the finite ray range, not a candidate point.
    pub fn intersect_bounds(self, bounds: Bounds) -> ViewportResult<Option<RayInterval>> {
        let origin = self.origin.to_array();
        let direction = self.direction.to_array();
        let lo = bounds.min().to_array();
        let hi = bounds.max().to_array();
        let mut enter = 0.0_f64;
        let mut exit = self.max_distance;
        for axis in 0..3 {
            if direction[axis] == 0.0 {
                if origin[axis] < lo[axis] || origin[axis] > hi[axis] { return Ok(None); }
                continue;
            }
            let a = lo[axis] - origin[axis];
            let b = hi[axis] - origin[axis];
            if !a.is_finite() || !b.is_finite() { return Err(ViewportError::CoordinateRange); }
            let a = a / direction[axis];
            let b = b / direction[axis];
            enter = enter.max(a.min(b));
            exit = exit.min(a.max(b));
            if enter > exit { return Ok(None); }
        }
        Ok(Some(RayInterval { enter, exit }))
    }

    /// Two-sided Moller-Trumbore intersection, with local edge scaling.
    /// Parallel, coplanar and degenerate triangles have no unique hit.
    /// No inverse transform, no fixed absolute determinant epsilon.
    /// Floating-point boundary tolerance is dimensionless; this is not
    /// an exact arithmetic or universally watertight intersection routine.
    pub fn intersect_triangle(self, vertices: [Vec3; 3]) -> ViewportResult<Option<TriangleHit>> {
        self.intersect_triangle_with_tolerance(vertices, EDGE_TOLERANCE)
    }

    fn intersect_triangle_with_tolerance(self, vertices: [Vec3; 3], tolerance:f64) -> ViewportResult<Option<TriangleHit>> {
        let [a, b, c] = vertices;
        let ab = b.try_sub(a)?;
        let ac = c.try_sub(a)?;
        let scale = ab.to_array().into_iter().chain(ac.to_array()).map(f64::abs).fold(0.0, f64::max);
        if scale == 0.0 { return Ok(None); }
        let u_edge = ab.try_div(scale)?;
        let v_edge = ac.try_div(scale)?;
        let p = self.direction.cross(v_edge)?;
        let determinant = u_edge.dot(p)?;
        if determinant == 0.0 { return Ok(None); }
        let offset = self.origin.try_sub(a)?.try_div(scale)?;
        let u = offset.dot(p)? / determinant;
        if !u.is_finite() { return Err(ViewportError::CoordinateRange); }
        if !(-tolerance..=1.0 + tolerance).contains(&u) { return Ok(None); }
        let q = offset.cross(u_edge)?;
        let v = self.direction.dot(q)? / determinant;
        if !v.is_finite() { return Err(ViewportError::CoordinateRange); }
        let w = 1.0 - u - v;
        if !(-tolerance..=1.0 + tolerance).contains(&v)
            || !(-tolerance..=1.0 + tolerance).contains(&w)
        {
            return Ok(None);
        }
        let distance = (v_edge.dot(q)? / determinant) * scale;
        if !distance.is_finite() { return Err(ViewportError::CoordinateRange); }
        if !(0.0..=self.max_distance).contains(&distance) { return Ok(None); }
        // Clamp only tiny boundary residues and normalize the weights.
        let weights = [w, u, v].map(|value| value.clamp(0.0, 1.0));
        let sum: f64 = weights.iter().sum();
        Ok(Some(TriangleHit {
            distance, point: self.point_at(distance)?,
            barycentric: weights.map(|value| value / sum),
            front_facing: determinant > 0.0,
        }))
    }
}

impl ViewProjection {
    /// Restrict a picking query to the same effective Near/Far endpoints
    /// as the rendered camera, including optional 2D screen framing.
    pub fn ray_query(self, position: Vec2) -> ViewportResult<RayQuery> {
        let origin = self.unproject(ScreenPoint::new(position, 0.0)?)?;
        let end = self.unproject(ScreenPoint::new(position, 1.0)?)?;
        let delta = end.try_sub(origin)?;
        RayQuery::new(origin, delta, delta.length()?)
    }
}

/// Caller-provided eligible object. The caller owns hidden/frozen/filter
/// policy and must use one unique node ID per object in a single document.
#[derive(Clone, Copy, Debug)]
pub struct RayMesh<'a> {
    pub node: NodeId,
    pub mesh: &'a Mesh,
    pub model: Matrix4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceHit {
    pub surface: SurfaceId,
    pub vertices: Triangle,
    pub intersection: TriangleHit,
}

impl SurfaceHit {
    /// Unit geometric normal of the intersected triangle in world space.
    /// Use the same geometry matrix as raycast (including offsets and
    /// hierarchy). The transformed winding determines the sign even for
    /// mirrored models; the camera and shading normals do not affect it.
    /// The caller must supply the mesh and model used for this hit.
    pub fn geometric_normal(self, mesh: &Mesh, model: Matrix4) -> ViewportResult<Vec3> {
        if !model.is_affine() {
            return Err(ViewportError::NonAffineModel);
        }
        let point = |index: maxcraft_geometry::VertexIndex| -> ViewportResult<Vec3> {
            let vertex = mesh.vertices().get(index.0).ok_or(ViewportError::CoordinateRange)?;
            Ok(model.transform_point(*vertex)?)
        };
        let [a, b, c] = self.vertices;
        let a = point(a)?;
        // Normalize the edges separately before the cross product to
        // avoid intermediate overflow/underflow due to world unit scale.
        let ab = point(b)?.try_sub(a)?.normalized()?;
        let ac = point(c)?.try_sub(a)?.normalized()?;
        Ok(ab.cross(ac)?.normalized()?)
    }
}

// Total budget across the submitted batch, not merely each mesh. Check
// even excluded objects before allocating transformed vertex storage.
#[derive(Default)]
struct Budget {
    vertices: usize,
    corners: usize,
    triangles: usize,
    work: usize,
}

impl Budget {
    fn add(&mut self, mesh: &Mesh) -> ViewportResult<()> {
        self.vertices = self.vertices.checked_add(mesh.vertex_count()).ok_or(ViewportError::WorkLimitExceeded)?;
        if self.vertices > MAX_SURFACE_VERTICES { return Err(ViewportError::WorkLimitExceeded); }
        for face in mesh.faces() {
            let n = face.len();
            if n > MAX_SURFACE_FACE_CORNERS { return Err(ViewportError::WorkLimitExceeded); }
            self.corners = self.corners.checked_add(n).ok_or(ViewportError::WorkLimitExceeded)?;
            self.triangles = self.triangles.checked_add(n - 2).ok_or(ViewportError::WorkLimitExceeded)?;
            self.work = self.work.checked_add(n * n * n).ok_or(ViewportError::WorkLimitExceeded)?;
            if self.corners > MAX_SURFACE_CORNERS || self.triangles > MAX_SURFACE_INPUT_TRIANGLES
                || self.work > MAX_SURFACE_TRIANGULATION_WORK
            {
                return Err(ViewportError::WorkLimitExceeded);
            }
        }
        Ok(())
    }
}

/// Pad broad-phase world bounds conservatively to accommodate the
/// triangle boundary tolerance and floating coordinate roundoff. Unlike
/// intersect_bounds, this internal test is only a rejection accelerator.
/// If padding or slab arithmetic cannot be represented, skip rejection.
fn might_intersect(ray: RayQuery, bounds: Bounds, tolerance:f64) -> bool {
    let lo = bounds.min().to_array();
    let hi = bounds.max().to_array();
    let origin = ray.origin.to_array();
    let magnitude = lo.into_iter().chain(hi).chain(origin).map(f64::abs).fold(ray.max_distance, f64::max);
    let margin = magnitude * (8.0 * tolerance);
    let expanded = Vec3::from_array(lo.map(|x| x - margin))
        .and_then(|min| Vec3::from_array(hi.map(|x| x + margin)).and_then(|max| Bounds::new(min, max)));
    expanded.ok().and_then(|bounds| ray.intersect_bounds(bounds).ok()).is_none_or(|hit| hit.is_some())
}

/// Find the nearest eligible world-space surface. Transforms each vertex
/// once, builds a world AABB, and skips face evaluation for broad-phase
/// misses. Triangulate candidate polygons using the existing geometry
/// engine (concave faces supported). Full affine model, including singular
/// transforms: collapsed triangles do not hit. No culling or pixel sampling.
/// Exact equal distances choose the smallest (node, face, source triangle).
/// A detected error rejects the query; never return a partial closest hit.
/// This is a linear bounded scan, not a BVH. Invalid polygon shape in an
/// excluded AABB is not evaluated. No mesh/scene mutation or retained cache.
pub fn raycast(ray: RayQuery, objects: &[RayMesh<'_>]) -> ViewportResult<Option<SurfaceHit>> {
    validate_ray_objects(objects)?;
    raycast_validated(ray,objects,EDGE_TOLERANCE)
}

/// Shared aggregate preflight. Returns an upper bound on the work of one
/// visibility scan, also used to budget repeated feature visibility rays.
pub(crate) fn validate_ray_objects(objects:&[RayMesh<'_>])->ViewportResult<usize> {
    if objects.len() > MAX_RAY_OBJECTS { return Err(ViewportError::WorkLimitExceeded); }
    let mut ids = Vec::new();
    ids.try_reserve_exact(objects.len()).map_err(|_| ViewportError::AllocationFailed)?;
    let mut budget = Budget::default();
    for object in objects {
        if !object.model.is_affine() { return Err(ViewportError::NonAffineModel); }
        budget.add(object.mesh)?;
        ids.push(object.node);
    }
    ids.sort_unstable();
    if ids.windows(2).any(|pair| pair[0] == pair[1]) { return Err(ViewportError::DuplicateRayNode); }
    Ok(budget.work + budget.vertices + budget.corners + objects.len())
}

/// The caller must preflight the identical immutable object batch. A
/// relaxed boundary tolerance is used only for projected feature rays.
pub(crate) fn raycast_validated(ray:RayQuery,objects:&[RayMesh<'_>],tolerance:f64)->ViewportResult<Option<SurfaceHit>> {
    let mut best: Option<SurfaceHit> = None;
    for object in objects {
        if object.mesh.face_count() == 0 { continue; }
        let mut points = Vec::new();
        points.try_reserve_exact(object.mesh.vertex_count()).map_err(|_| ViewportError::AllocationFailed)?;
        for &point in object.mesh.vertices() {
            points.push(object.model.transform_point(point)?);
        }
        let Some(bounds) = Bounds::from_points(points.iter().copied()) else { continue; };
        if !might_intersect(ray, bounds, tolerance) { continue; }
        for index in 0..object.mesh.face_count() {
            let face = FaceIndex(index);
            let evaluated = object.mesh.evaluate_face(face)?;
            for (source_triangle, &vertices) in evaluated.triangles().iter().enumerate() {
                let Some(intersection) = ray.intersect_triangle_with_tolerance(vertices.map(|index| points[index.0]), tolerance)? else { continue; };
                let surface = SurfaceId { node: object.node, face, source_triangle };
                if best.is_none_or(|old| intersection.distance < old.intersection.distance
                    || (intersection.distance == old.intersection.distance && surface < old.surface))
                {
                    best = Some(SurfaceHit { surface, vertices, intersection });
                }
            }
        }
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_geometry::VertexIndex;

    #[test]
    fn aggregate_corner_triangle_and_triangulation_budgets_are_checked() {
        let mesh = Mesh::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)]]).unwrap();
        for mut budget in [
            Budget { corners: MAX_SURFACE_CORNERS - 2, ..Budget::default() },
            Budget { triangles: MAX_SURFACE_INPUT_TRIANGLES, ..Budget::default() },
            Budget { work: MAX_SURFACE_TRIANGULATION_WORK - 26, ..Budget::default() },
        ] {
            assert_eq!(budget.add(&mesh), Err(ViewportError::WorkLimitExceeded));
        }
        let mut budget = Budget {
            corners: MAX_SURFACE_CORNERS - 3,
            triangles: MAX_SURFACE_INPUT_TRIANGLES - 1,
            work: MAX_SURFACE_TRIANGULATION_WORK - 27,
            vertices: MAX_SURFACE_VERTICES - 3,
        };
        budget.add(&mesh).unwrap();
        assert_eq!(budget.corners, MAX_SURFACE_CORNERS);
        assert_eq!(budget.triangles, MAX_SURFACE_INPUT_TRIANGLES);
        assert_eq!(budget.work, MAX_SURFACE_TRIANGULATION_WORK);
        assert_eq!(budget.vertices, MAX_SURFACE_VERTICES);
    }
}
