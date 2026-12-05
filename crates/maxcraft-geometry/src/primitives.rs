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
    pub(crate) fn checked_face_count(self) -> GeometryResult<usize> {
        validate_axis(self.width, self.x_segments, Axis::X)?;
        validate_axis(self.length, self.y_segments, Axis::Y)?;
        let faces = product(self.x_segments, self.y_segments)?;
        check_limit(faces)?;
        Ok(faces)
    }

    /// Generate a new mesh; neither parameters nor an existing mesh change.
    pub fn generate(self) -> GeometryResult<Mesh> {
        let faces = self.checked_face_count()?;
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
    pub(crate) fn checked_face_count(self) -> GeometryResult<usize> {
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
        Ok(faces)
    }

    pub fn generate(self) -> GeometryResult<Mesh> {
        let faces = self.checked_face_count()?;
        let (x, y, z) = (self.x_segments, self.y_segments, self.z_segments);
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

/// A closed rectangular pyramid centered in XY, with base Z=0 and apex
/// Z=height. Segment counts are independent intervals along each axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PyramidParams {
    pub width: f64,
    pub length: f64,
    pub height: f64,
    pub x_segments: usize,
    pub y_segments: usize,
    pub z_segments: usize,
}

impl Default for PyramidParams {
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

impl PyramidParams {
    pub(crate) fn checked_face_count(self) -> GeometryResult<(usize, usize)> {
        let (x, y, z) = (self.x_segments, self.y_segments, self.z_segments);
        validate_axis(self.width, x, Axis::X)?;
        validate_axis(self.length, y, Axis::Y)?;
        validate_axis(self.height, z, Axis::Z)?;

        // Check all face counts before allocating. The final level is a
        // triangle fan, so it has the same face count as any other level.
        let base_faces = product(x, y)?;
        let perimeter = x
            .checked_add(y)
            .and_then(|n| n.checked_mul(2))
            .ok_or(GeometryError::PrimitiveLimitExceeded)?;
        let faces = base_faces
            .checked_add(product(perimeter, z)?)
            .ok_or(GeometryError::PrimitiveLimitExceeded)?;
        check_limit(faces)?;
        Ok((faces, perimeter))
    }

    /// Generate a fresh mesh, sharing the base perimeter, every lateral
    /// corner and the unique apex by index rather than positional welding.
    pub fn generate(self) -> GeometryResult<Mesh> {
        let (faces, perimeter) = self.checked_face_count()?;
        let (x, y, z) = (self.x_segments, self.y_segments, self.z_segments);
        // All remaining arithmetic is bounded by the checked face budget.
        // Euler: V = F - perimeter/2 + 2 for this closed triangle/quad shell.
        let mut points = Vec::new();
        let mut loops = Vec::new();
        reserve(&mut points, faces - perimeter / 2 + 2)?;
        reserve(&mut loops, faces)?;
        let xs = coordinates(self.width, x, Axis::X, true)?;
        let ys = coordinates(self.length, y, Axis::Y, true)?;
        let zs = coordinates(self.height, z, Axis::Z, false)?;
        let base = |i, j| VertexIndex(j * (x + 1) + i);

        // A complete XY grid exists only on the bottom surface.
        for &py in &ys {
            for &px in &xs {
                points.push(pyramid_point(px, py, 0.0)?);
            }
        }
        for j in 0..y {
            for i in 0..x {
                pyramid_face(
                    &mut loops,
                    &[base(i, j), base(i, j + 1), base(i + 1, j + 1), base(i + 1, j)],
                )?;
            }
        }

        // Trace the counterclockwise base boundary without repeating
        // corners. Each upper ring has exactly the same ordering.
        let mut boundary = Vec::new();
        reserve(&mut boundary, perimeter)?;
        for i in 0..x {
            boundary.push(base(i, 0));
        }
        for j in 0..y {
            boundary.push(base(x, j));
        }
        for i in (1..=x).rev() {
            boundary.push(base(i, y));
        }
        for j in (1..=y).rev() {
            boundary.push(base(0, j));
        }

        let mut lower = Vec::new();
        reserve(&mut lower, perimeter)?;
        lower.extend_from_slice(&boundary);
        for (level, &pz) in zs.iter().enumerate().take(z).skip(1) {
            // Derive every ring from the original base, not from the
            // preceding ring, to avoid accumulating coordinate error.
            let scale = (z - level) as f64 / z as f64;
            let mut upper = Vec::new();
            reserve(&mut upper, perimeter)?;
            for &index in &boundary {
                let p = points[index.0];
                upper.push(VertexIndex(points.len()));
                points.push(pyramid_point(p.x() * scale, p.y() * scale, pz)?);
            }
            for i in 0..perimeter {
                let j = (i + 1) % perimeter;
                pyramid_face(&mut loops, &[lower[i], lower[j], upper[j], upper[i]])?;
            }
            lower = upper;
        }

        // The last ring terminates in one apex, not a collapsed row of quads.
        let apex = VertexIndex(points.len());
        points.push(pyramid_point(0.0, 0.0, self.height)?);
        for i in 0..perimeter {
            pyramid_face(&mut loops, &[lower[i], lower[(i + 1) % perimeter], apex])?;
        }
        let mesh = Mesh::new(points, loops)?;
        // Reuse the established numerical and geometric validation policy.
        mesh.surface_area()?;
        Ok(mesh)
    }
}

fn pyramid_point(x: f64, y: f64, z: f64) -> GeometryResult<Vec3> {
    Vec3::new(x, y, z).map_err(|_| GeometryError::PrimitiveCoordinateRange { axis: Axis::Z })
}

fn pyramid_face(faces: &mut Vec<Vec<VertexIndex>>, indices: &[VertexIndex]) -> GeometryResult<()> {
    let mut face = Vec::new();
    reserve(&mut face, indices.len())?;
    face.extend_from_slice(indices);
    faces.push(face);
    Ok(())
}
