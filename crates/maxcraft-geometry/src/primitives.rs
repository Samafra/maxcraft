//! Independent parametric quad generators. Coordinates and connectivity use
//! the same contracts as editable meshes. No scene IDs or rendering state.

use crate::{GeometryError, GeometryResult, Mesh, VertexIndex};
use maxcraft_core::Vec3;
use std::collections::BTreeMap;

/// Limit the number of generated faces before any grid allocation. This is
/// a workload cap, not a guarantee of available memory on every platform.
pub const MAX_PRIMITIVE_FACES: usize = 65_536;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// A rectangular XY grid centered on the origin, facing positive Z.
/// Segment counts specify intervals, not vertex counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneParams {
    pub width: f64,
    pub length: f64,
    pub x_segments: usize,
    pub y_segments: usize,
}

impl Default for PlaneParams {
    fn default() -> Self {
        Self {
            width: 1.0,
            length: 1.0,
            x_segments: 1,
            y_segments: 1,
        }
    }
}

impl PlaneParams {
    /// Generate a new mesh; neither parameters nor an existing mesh change.
    pub fn generate(self) -> GeometryResult<Mesh> {
        validate_axis(self.width, self.x_segments, Axis::X)?;
        validate_axis(self.length, self.y_segments, Axis::Y)?;
        let faces = product(self.x_segments, self.y_segments)?;
        check_limit(faces)?;
        let vertices = product(self.x_segments + 1, self.y_segments + 1)?;
        let coordinates = [
            coordinates(self.width, self.x_segments, Axis::X, true)?,
            coordinates(self.length, self.y_segments, Axis::Y, true)?,
            vec![0.0],
        ];
        let mut builder = Builder::new(coordinates, vertices, faces)?;
        builder.grid(0, 1, 2, 0, false)?;
        builder.finish()
    }
}

/// A rectangular solid centered in XY, with its bottom at Z=0.
/// The boundary is welded by integer lattice identity, not a distance test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxParams {
    pub width: f64,
    pub length: f64,
    pub height: f64,
    pub x_segments: usize,
    pub y_segments: usize,
    pub z_segments: usize,
}

impl Default for BoxParams {
    fn default() -> Self {
        Self {
            width: 1.0,
            length: 1.0,
            height: 1.0,
            x_segments: 1,
            y_segments: 1,
            z_segments: 1,
        }
    }
}

impl BoxParams {
    pub fn generate(self) -> GeometryResult<Mesh> {
        let (x, y, z) = (self.x_segments, self.y_segments, self.z_segments);
        validate_axis(self.width, x, Axis::X)?;
        validate_axis(self.length, y, Axis::Y)?;
        validate_axis(self.height, z, Axis::Z)?;
        let xy = product(x, y)?;
        let xz = product(x, z)?;
        let yz = product(y, z)?;
        let half_faces = xy
            .checked_add(xz)
            .and_then(|n| n.checked_add(yz))
            .ok_or(GeometryError::PrimitiveLimitExceeded)?;
        let faces = product(2, half_faces)?;
        check_limit(faces)?;

        // A subdivided closed box has V = F + 2. Interior lattice vertices
        // are never created: only the six exterior grids are visited.
        let coordinates = [
            coordinates(self.width, x, Axis::X, true)?,
            coordinates(self.length, y, Axis::Y, true)?,
            coordinates(self.height, z, Axis::Z, false)?,
        ];
        let mut builder = Builder::new(coordinates, faces + 2, faces)?;
        // The ordered axes determine the right-handed normal. Reverse the
        // loop on the opposite side to obtain consistent outward winding.
        builder.grid(0, 1, 2, 0, true)?; // bottom -Z
        builder.grid(0, 1, 2, z, false)?; // top +Z
        builder.grid(0, 2, 1, 0, false)?; // front -Y
        builder.grid(0, 2, 1, y, true)?; // back +Y
        builder.grid(1, 2, 0, 0, true)?; // left -X
        builder.grid(1, 2, 0, x, false)?; // right +X
        builder.finish()
    }
}

fn validate_axis(dimension: f64, segments: usize, axis: Axis) -> GeometryResult<()> {
    if !dimension.is_finite() || dimension <= 0.0 {
        return Err(GeometryError::InvalidDimension { axis });
    }
    if segments == 0 {
        return Err(GeometryError::InvalidSegments { axis });
    }
    Ok(())
}

fn product(a: usize, b: usize) -> GeometryResult<usize> {
    a.checked_mul(b)
        .ok_or(GeometryError::PrimitiveLimitExceeded)
}

fn check_limit(faces: usize) -> GeometryResult<()> {
    if faces > MAX_PRIMITIVE_FACES {
        return Err(GeometryError::PrimitiveLimitExceeded);
    }
    Ok(())
}

/// Generate strictly increasing coordinates. Computing a normalized fraction
/// before multiplication avoids overflow from dimension * integer index.
fn coordinates(
    dimension: f64,
    segments: usize,
    axis: Axis,
    centered: bool,
) -> GeometryResult<Vec<f64>> {
    let mut result = Vec::new();
    reserve(&mut result, segments + 1)?;
    for i in 0..=segments {
        let fraction = i as f64 / segments as f64;
        let value = dimension * if centered { fraction - 0.5 } else { fraction };
        if !value.is_finite() || result.last().is_some_and(|last| value <= *last) {
            return Err(GeometryError::PrimitiveCoordinateRange { axis });
        }
        result.push(value);
    }
    Ok(result)
}

fn reserve<T>(vector: &mut Vec<T>, count: usize) -> GeometryResult<()> {
    vector
        .try_reserve_exact(count)
        .map_err(|_| GeometryError::PrimitiveAllocationFailed)
}

type Lattice = [usize; 3];

struct Builder {
    coordinates: [Vec<f64>; 3],
    indices: BTreeMap<Lattice, VertexIndex>,
    vertices: Vec<Vec3>,
    faces: Vec<Vec<VertexIndex>>,
}

impl Builder {
    fn new(
        coordinates: [Vec<f64>; 3],
        vertex_count: usize,
        face_count: usize,
    ) -> GeometryResult<Self> {
        let mut vertices = Vec::new();
        let mut faces = Vec::new();
        reserve(&mut vertices, vertex_count)?;
        reserve(&mut faces, face_count)?;
        Ok(Self {
            coordinates,
            indices: BTreeMap::new(),
            vertices,
            faces,
        })
    }

    /// Reuse a vertex at every shared lattice point, including box seams.
    fn vertex(&mut self, key: Lattice) -> VertexIndex {
        if let Some(&index) = self.indices.get(&key) {
            return index;
        }
        let position = Vec3::new(
            self.coordinates[0][key[0]],
            self.coordinates[1][key[1]],
            self.coordinates[2][key[2]],
        )
        .expect("validated finite coordinates");
        let index = VertexIndex(self.vertices.len());
        self.vertices.push(position);
        self.indices.insert(key, index);
        index
    }

    /// Visit each surface cell once. The quad follows the ordered grid axes.
    fn grid(
        &mut self,
        u: usize,
        v: usize,
        fixed: usize,
        level: usize,
        reverse: bool,
    ) -> GeometryResult<()> {
        for j in 0..self.coordinates[v].len() - 1 {
            for i in 0..self.coordinates[u].len() - 1 {
                let mut corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                if reverse {
                    corners.reverse();
                }
                let mut face = Vec::new();
                reserve(&mut face, 4)?;
                for (a, b) in corners {
                    let mut key = [0; 3];
                    key[u] = a;
                    key[v] = b;
                    key[fixed] = level;
                    face.push(self.vertex(key));
                }
                self.faces.push(face);
            }
        }
        Ok(())
    }

    fn finish(self) -> GeometryResult<Mesh> {
        let mesh = Mesh::new(self.vertices, self.faces)?;
        // Enforce the existing polygon evaluation policy and ensure the
        // total area is representable before returning a successful mesh.
        mesh.surface_area()?;
        Ok(mesh)
    }
}
