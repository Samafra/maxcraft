//! Common typed contract for the ten initial primitive generators.
//! Stable kind keys are identifiers, not localized labels or file formats.

use crate::{
    BoxParams, ConeParams, CylinderParams, GeoSphereParams, GeometryError, GeometryResult,
    Mesh, PlaneParams, PyramidParams, SphereParams, TeapotParams, TorusParams, TubeParams,
};
use maxcraft_core::Bounds;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum PrimitiveKind {
    Box,
    Plane,
    Cylinder,
    Cone,
    Sphere,
    GeoSphere,
    Tube,
    Torus,
    Pyramid,
    Teapot,
}

impl PrimitiveKind {
    pub const ALL: [Self; 10] = [
        Self::Box, Self::Plane, Self::Cylinder, Self::Cone, Self::Sphere,
        Self::GeoSphere, Self::Tube, Self::Torus, Self::Pyramid, Self::Teapot,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Box => "primitive.box",
            Self::Plane => "primitive.plane",
            Self::Cylinder => "primitive.cylinder",
            Self::Cone => "primitive.cone",
            Self::Sphere => "primitive.sphere",
            Self::GeoSphere => "primitive.geosphere",
            Self::Tube => "primitive.tube",
            Self::Torus => "primitive.torus",
            Self::Pyramid => "primitive.pyramid",
            Self::Teapot => "primitive.teapot",
        }
    }

    /// Exact, case-sensitive stable identifier lookup. No localized dispatch.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// Delegate defaults to the original typed generator; one source of truth.
    pub fn default_params(self) -> PrimitiveParams {
        match self {
            Self::Box => BoxParams::default().into(),
            Self::Plane => PlaneParams::default().into(),
            Self::Cylinder => CylinderParams::default().into(),
            Self::Cone => ConeParams::default().into(),
            Self::Sphere => SphereParams::default().into(),
            Self::GeoSphere => GeoSphereParams::default().into(),
            Self::Tube => TubeParams::default().into(),
            Self::Torus => TorusParams::default().into(),
            Self::Pyramid => PyramidParams::default().into(),
            Self::Teapot => TeapotParams::default().into(),
        }
    }
}

/// A value descriptor, independent of document IDs, transforms and rendering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrimitiveParams {
    Box(BoxParams),
    Plane(PlaneParams),
    Cylinder(CylinderParams),
    Cone(ConeParams),
    Sphere(SphereParams),
    GeoSphere(GeoSphereParams),
    Tube(TubeParams),
    Torus(TorusParams),
    Pyramid(PyramidParams),
    Teapot(TeapotParams),
}

macro_rules! from_params {
    ($($variant:ident($ty:ty)),+ $(,)?) => {
        $(impl From<$ty> for PrimitiveParams {
            fn from(value: $ty) -> Self {
                Self::$variant(value)
            }
        })+
    };
}

from_params!(
    Box(BoxParams), Plane(PlaneParams), Cylinder(CylinderParams), Cone(ConeParams),
    Sphere(SphereParams), GeoSphere(GeoSphereParams), Tube(TubeParams),
    Torus(TorusParams), Pyramid(PyramidParams), Teapot(TeapotParams),
);

/// Exact combinatorial counts for a successful generation. Not a memory-byte
/// estimate or certificate of numerical representability, manifoldness or
/// absence of intersections. All arithmetic follows a bounded face preflight.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PrimitiveEstimate {
    pub vertices: usize,
    pub edges: usize,
    pub faces: usize,
    pub triangle_faces: usize,
    pub quad_faces: usize,
    pub triangulated_faces: usize,
    pub boundary_edges: usize,
    pub components: usize,
}

impl PrimitiveEstimate {
    fn new(vertices: usize, edges: usize, faces: usize, triangle_faces: usize,
        boundary_edges: usize, components: usize) -> Self {
        let quad_faces = faces - triangle_faces;
        Self {
            vertices, edges, faces, triangle_faces, quad_faces,
            triangulated_faces: triangle_faces + 2 * quad_faces,
            boundary_edges, components,
        }
    }

    /// Closed triangle/quad shells: 2E=3T+4Q, V=E-F+Euler.
    fn closed(faces: usize, triangles: usize, euler: usize, components: usize) -> Self {
        let edges = 2 * faces - triangles / 2;
        Self::new(edges - faces + euler, edges, faces, triangles, 0, components)
    }
}

impl PrimitiveParams {
    pub const fn kind(self) -> PrimitiveKind {
        match self {
            Self::Box(_) => PrimitiveKind::Box,
            Self::Plane(_) => PrimitiveKind::Plane,
            Self::Cylinder(_) => PrimitiveKind::Cylinder,
            Self::Cone(_) => PrimitiveKind::Cone,
            Self::Sphere(_) => PrimitiveKind::Sphere,
            Self::GeoSphere(_) => PrimitiveKind::GeoSphere,
            Self::Tube(_) => PrimitiveKind::Tube,
            Self::Torus(_) => PrimitiveKind::Torus,
            Self::Pyramid(_) => PrimitiveKind::Pyramid,
            Self::Teapot(_) => PrimitiveKind::Teapot,
        }
    }

    /// Validate input domains and face budget without allocating a mesh.
    /// The original generator's preflight is reused to preserve error order.
    /// Sampled coordinates and geometric evaluation can still fail later.
    pub fn estimate(self) -> GeometryResult<PrimitiveEstimate> {
        Ok(match self {
            Self::Box(p) => PrimitiveEstimate::closed(p.checked_face_count()?, 0, 2, 1),
            Self::Plane(p) => {
                let f = p.checked_face_count()?;
                let (x, y) = (p.x_segments, p.y_segments);
                PrimitiveEstimate::new((x+1)*(y+1), 2*f+x+y, f, 0, 2*(x+y), 1)
            }
            Self::Cylinder(p) => PrimitiveEstimate::closed(p.checked_face_count()?, 2*p.sides, 2, 1),
            Self::Cone(p) => PrimitiveEstimate::closed(p.checked_face_count()?, 2*p.sides, 2, 1),
            Self::Sphere(p) => PrimitiveEstimate::closed(p.checked_face_count()?, 2*p.longitude_segments, 2, 1),
            Self::GeoSphere(p) => {
                let f = p.checked_face_count()?;
                PrimitiveEstimate::closed(f, f, 2, 1)
            }
            Self::Tube(p) => PrimitiveEstimate::closed(p.checked_face_count()?.0, 0, 0, 1),
            Self::Torus(p) => PrimitiveEstimate::closed(p.checked_face_count()?, 0, 0, 1),
            Self::Pyramid(p) => {
                let (f, perimeter) = p.checked_face_count()?;
                PrimitiveEstimate::closed(f, perimeter, 2, 1)
            }
            Self::Teapot(p) => {
                let f = p.face_count()?;
                let spheres = [p.parts.body, p.parts.lid, p.parts.handle].into_iter().filter(|&enabled| enabled).count();
                let components = spheres + if p.parts.spout { 1 } else { 0 };
                PrimitiveEstimate::closed(f, f, 2*spheres, components)
            }
        })
    }

    /// Dispatch through the existing generators, retaining their full
    /// geometric validation and errors. No conversion of scene samples.
    pub fn generate(self) -> GeometryResult<Mesh> {
        match self {
            Self::Box(p) => p.generate(),
            Self::Plane(p) => p.generate(),
            Self::Cylinder(p) => p.generate(),
            Self::Cone(p) => p.generate(),
            Self::Sphere(p) => p.generate(),
            Self::GeoSphere(p) => p.generate(),
            Self::Tube(p) => p.generate(),
            Self::Torus(p) => p.generate(),
            Self::Pyramid(p) => p.generate(),
            Self::Teapot(p) => p.generate(),
        }
    }

    /// Keep a consistent immutable snapshot of descriptor and evaluated mesh.
    pub fn evaluate(self) -> GeometryResult<EvaluatedPrimitive> {
        let estimate = self.estimate()?;
        let mesh = self.generate()?;
        let triangles = mesh.faces().iter().filter(|face| face.len() == 3).count();
        let quads = mesh.faces().iter().filter(|face| face.len() == 4).count();
        let topology = mesh.topology();
        if mesh.vertex_count() != estimate.vertices
            || mesh.face_count() != estimate.faces
            || triangles != estimate.triangle_faces
            || quads != estimate.quad_faces
            || topology.edge_count() != estimate.edges
            || topology.boundary_edge_count() != estimate.boundary_edges
            || topology.non_manifold_edge_count() != 0
            || topology.winding_conflict_count() != 0
            || topology.isolated_vertices().next().is_some()
        {
            return Err(GeometryError::PrimitiveEstimateMismatch);
        }
        let bounds = mesh.bounds().ok_or(GeometryError::PrimitiveEstimateMismatch)?;
        let area = mesh.surface_area()?;
        Ok(EvaluatedPrimitive { params: self, mesh, estimate, bounds, area })
    }
}

/// Evaluated geometry and its source descriptor cannot diverge through this
/// API. Vertex editing requires consuming the snapshot into a separate Mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct EvaluatedPrimitive {
    params: PrimitiveParams,
    mesh: Mesh,
    estimate: PrimitiveEstimate,
    bounds: Bounds,
    area: f64,
}

impl EvaluatedPrimitive {
    pub const fn params(&self) -> PrimitiveParams { self.params }
    pub const fn kind(&self) -> PrimitiveKind { self.params.kind() }
    pub const fn mesh(&self) -> &Mesh { &self.mesh }
    pub const fn estimate(&self) -> PrimitiveEstimate { self.estimate }
    pub const fn bounds(&self) -> &Bounds { &self.bounds }
    pub const fn surface_area(&self) -> f64 { self.area }

    pub fn into_mesh(self) -> Mesh { self.mesh }

    /// Same-kind replacement only. Evaluate first and commit last, leaving
    /// every field unchanged on failure. Scene-level Undo/Redo is separate.
    pub fn regenerate(&mut self, params: PrimitiveParams) -> GeometryResult<()> {
        if self.kind() != params.kind() {
            return Err(GeometryError::PrimitiveKindMismatch);
        }
        let replacement = params.evaluate()?;
        *self = replacement;
        Ok(())
    }
}
