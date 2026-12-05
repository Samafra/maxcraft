//! Closed spherical meshes. Generate unit directions first, then scale to
//! the requested radius. All vertices and face loops are mesh-local.

use crate::{Axis, GeometryError, GeometryResult, Mesh, VertexIndex, MAX_PRIMITIVE_FACES};
use maxcraft_core::Vec3;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// Latitude intervals include both poles. Longitude wraps without a duplicate
/// seam vertex. The sphere is centered at the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphereParams {
    pub radius: f64,
    pub longitude_segments: usize,
    pub latitude_segments: usize,
}

impl Default for SphereParams {
    fn default() -> Self {
        Self {
            radius: 1.0,
            longitude_segments: 32,
            latitude_segments: 16,
        }
    }
}

impl SphereParams {
    pub(crate) fn checked_face_count(self) -> GeometryResult<usize> {
        validate_radius(self.radius)?;
        let s = self.longitude_segments;
        let l = self.latitude_segments;
        if s < 3 {
            return Err(GeometryError::InvalidSides);
        }
        if l < 2 {
            return Err(GeometryError::InvalidLatitudeSegments);
        }
        bounded_product(s, l)
    }

    pub fn generate(self) -> GeometryResult<Mesh> {
        let count = self.checked_face_count()?;
        let (s, l) = (self.longitude_segments, self.latitude_segments);
        let mut points = Vec::new();
        let mut faces = Vec::new();
        reserve(&mut points, count - s + 2)?;
        reserve(&mut faces, count)?;

        // Store the two poles once. Interior latitude rings run south to north.
        points.push(Vec3::Z.try_scale(-1.0).map_err(|_| numeric())?);
        for j in 1..l {
            let latitude = PI * (j as f64 / l as f64 - 0.5);
            let (z, radial) = latitude.sin_cos();
            for i in 0..s {
                let (sin, cos) = (TAU * (i as f64 / s as f64)).sin_cos();
                let p = Vec3::new(radial * cos, radial * sin, z)
                    .map_err(|_| numeric())?
                    .normalized()
                    .map_err(|_| numeric())?;
                points.push(p);
            }
        }
        let north = VertexIndex(points.len());
        points.push(Vec3::Z);
        let at = |ring: usize, side: usize| VertexIndex(1 + ring * s + side % s);

        // A fan at each pole, quads between rings. Winding is outward.
        for i in 0..s {
            push_face(&mut faces, &[VertexIndex(0), at(0, i + 1), at(0, i)])?;
        }
        for j in 0..l - 2 {
            for i in 0..s {
                push_face(
                    &mut faces,
                    &[at(j, i), at(j, i + 1), at(j + 1, i + 1), at(j + 1, i)],
                )?;
            }
        }
        for i in 0..s {
            push_face(&mut faces, &[at(l - 2, i), at(l - 2, i + 1), north])?;
        }
        finish(points, faces, self.radius)
    }
}

/// Initial regular solid used for recursive geodesic subdivision.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GeoSphereBase {
    Tetrahedron,
    Octahedron,
    #[default]
    Icosahedron,
}

impl GeoSphereBase {
    pub const fn face_count(self) -> usize {
        match self {
            Self::Tetrahedron => 4,
            Self::Octahedron => 8,
            Self::Icosahedron => 20,
        }
    }
}

/// Subdivision level zero returns the inscribed base solid. Each subsequent
/// level replaces every triangle with four, projecting new edge midpoints
/// onto the unit sphere. Shared edges always share the same new vertex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeoSphereParams {
    pub radius: f64,
    pub base: GeoSphereBase,
    pub subdivisions: usize,
}

impl Default for GeoSphereParams {
    fn default() -> Self {
        Self {
            radius: 1.0,
            base: GeoSphereBase::Icosahedron,
            subdivisions: 1,
        }
    }
}

type Tri = [usize; 3];

impl GeoSphereParams {
    pub(crate) fn checked_face_count(self) -> GeometryResult<usize> {
        validate_radius(self.radius)?;
        // Fail early even for usize::MAX subdivisions; the count grows by four
        // and the workload cap is reached after only a few iterations.
        let mut count = self.base.face_count();
        for _ in 0..self.subdivisions {
            count = bounded_product(count, 4)?;
        }
        Ok(count)
    }

    pub fn generate(self) -> GeometryResult<Mesh> {
        let count = self.checked_face_count()?;
        let (raw, mut triangles) = seed(self.base);
        let mut points = Vec::new();
        reserve(&mut points, count / 2 + 2)?;
        for p in raw {
            points.push(Vec3::from_array(p).map_err(|_| numeric())?.normalized().map_err(|_| numeric())?);
        }
        // Establish outward winding once on the base solid. Child triangles
        // inherit the parent's ordering without an independent flip.
        for tri in &mut triangles {
            let [a, b, c] = tri.map(|i| points[i]);
            let cross = b.try_sub(a).and_then(|ab| ab.cross(c.try_sub(a)?)).map_err(|_| numeric())?;
            if cross.dot(a).map_err(|_| numeric())? < 0.0 {
                tri.swap(1, 2);
            }
        }

        for _ in 0..self.subdivisions {
            let mut next = Vec::new();
            reserve(&mut next, triangles.len() * 4)?;
            let mut shared = BTreeMap::new();
            for [a, b, c] in triangles {
                let ab = midpoint(a, b, &mut points, &mut shared)?;
                let bc = midpoint(b, c, &mut points, &mut shared)?;
                let ca = midpoint(c, a, &mut points, &mut shared)?;
                next.extend_from_slice(&[[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            }
            triangles = next;
        }
        let mut faces = Vec::new();
        reserve(&mut faces, count)?;
        for tri in triangles {
            push_face(&mut faces, &tri.map(VertexIndex))?;
        }
        finish(points, faces, self.radius)
    }
}

/// Cache by unordered edge identities, not approximate coordinate equality.
fn midpoint(
    a: usize,
    b: usize,
    points: &mut Vec<Vec3>,
    shared: &mut BTreeMap<(usize, usize), usize>,
) -> GeometryResult<usize> {
    let key = (a.min(b), a.max(b));
    if let Some(&index) = shared.get(&key) {
        return Ok(index);
    }
    let p = points[a]
        .try_add(points[b])
        .and_then(Vec3::normalized)
        .map_err(|_| numeric())?;
    let index = points.len();
    points.push(p);
    shared.insert(key, index);
    Ok(index)
}

/// Original regular-solid coordinates and connectivity. Unit normalization
/// and winding correction are shared by all three choices.
fn seed(base: GeoSphereBase) -> (Vec<[f64; 3]>, Vec<Tri>) {
    match base {
        GeoSphereBase::Tetrahedron => (
            vec![[1., 1., 1.], [-1., -1., 1.], [-1., 1., -1.], [1., -1., -1.]],
            vec![[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]],
        ),
        GeoSphereBase::Octahedron => (
            vec![[1., 0., 0.], [0., 1., 0.], [-1., 0., 0.], [0., -1., 0.], [0., 0., 1.], [0., 0., -1.]],
            vec![[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4], [0, 1, 5], [1, 2, 5], [2, 3, 5], [3, 0, 5]],
        ),
        GeoSphereBase::Icosahedron => {
            let g = (1.0 + 5.0_f64.sqrt()) * 0.5;
            (
                vec![
                    [-1., g, 0.], [1., g, 0.], [-1., -g, 0.], [1., -g, 0.],
                    [0., -1., g], [0., 1., g], [0., -1., -g], [0., 1., -g],
                    [g, 0., -1.], [g, 0., 1.], [-g, 0., -1.], [-g, 0., 1.],
                ],
                vec![
                    [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
                    [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
                    [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
                    [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
                ],
            )
        }
    }
}

fn validate_radius(radius: f64) -> GeometryResult<()> {
    if !radius.is_finite() || radius <= 0.0 {
        return Err(GeometryError::InvalidSphereRadius);
    }
    Ok(())
}

fn bounded_product(a: usize, b: usize) -> GeometryResult<usize> {
    a.checked_mul(b)
        .filter(|&n| n <= MAX_PRIMITIVE_FACES)
        .ok_or(GeometryError::PrimitiveLimitExceeded)
}

fn numeric() -> GeometryError {
    GeometryError::PrimitiveCoordinateRange { axis: Axis::X }
}

fn reserve<T>(vector: &mut Vec<T>, count: usize) -> GeometryResult<()> {
    vector.try_reserve_exact(count).map_err(|_| GeometryError::PrimitiveAllocationFailed)
}

fn push_face(faces: &mut Vec<Vec<VertexIndex>>, indices: &[VertexIndex]) -> GeometryResult<()> {
    let mut face = Vec::new();
    reserve(&mut face, indices.len())?;
    face.extend_from_slice(indices);
    faces.push(face);
    Ok(())
}

fn finish(
    mut points: Vec<Vec3>,
    faces: Vec<Vec<VertexIndex>>,
    radius: f64,
) -> GeometryResult<Mesh> {
    for p in &mut points {
        *p = p.try_scale(radius).map_err(|_| numeric())?;
    }
    let mesh = Mesh::new(points, faces)?;
    // Reject collapsed, ill-conditioned or nonrepresentable faces, just as
    // earlier primitive generators do. No mutation of a caller-owned mesh.
    mesh.surface_area()?;
    Ok(mesh)
}
