//! A polygon is an ordered, implicitly closed loop of distinct vertex indices.
//! Indices are local positions, not persistent document identities.

use crate::{GeometryError, GeometryResult, Topology};
use maxcraft_core::{Bounds, Vec3};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct VertexIndex(pub usize);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FaceIndex(pub usize);

/// A structurally validated mesh in local coordinates. Vec3 enforces finite
/// coordinates. Polygon shape, planarity and intersections are not certified.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    vertices: Vec<Vec3>,
    faces: Vec<Vec<VertexIndex>>,
}

impl Mesh {
    /// Preserve vertex order and face winding; reject malformed index loops.
    /// Empty meshes, loose vertices, open and non-manifold surfaces are allowed.
    pub fn new(vertices: Vec<Vec3>, faces: Vec<Vec<VertexIndex>>) -> GeometryResult<Self> {
        for (index, corners) in faces.iter().enumerate() {
            let face = FaceIndex(index);
            if corners.len() < 3 {
                return Err(GeometryError::FaceTooSmall {
                    face,
                    corners: corners.len(),
                });
            }
            let mut seen = BTreeSet::new();
            for &vertex in corners {
                if vertex.0 >= vertices.len() {
                    return Err(GeometryError::InvalidVertex { face, vertex });
                }
                if !seen.insert(vertex) {
                    return Err(GeometryError::RepeatedVertex { face, vertex });
                }
            }
        }
        Ok(Self { vertices, faces })
    }

    pub fn vertices(&self) -> &[Vec3] {
        &self.vertices
    }

    pub fn faces(&self) -> &[Vec<VertexIndex>] {
        &self.faces
    }

    pub fn vertex(&self, index: VertexIndex) -> Option<Vec3> {
        self.vertices.get(index.0).copied()
    }

    pub fn face(&self, index: FaceIndex) -> Option<&[VertexIndex]> {
        self.faces.get(index.0).map(Vec::as_slice)
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    /// Includes loose vertices. An empty mesh has no bounding box.
    pub fn bounds(&self) -> Option<Bounds> {
        Bounds::from_points(self.vertices.iter().copied())
    }

    /// Replace only a position; all connectivity and indices remain unchanged.
    /// A failed lookup leaves the mesh unchanged.
    pub fn set_vertex(&mut self, index: VertexIndex, position: Vec3) -> GeometryResult<()> {
        let vertex = self
            .vertices
            .get_mut(index.0)
            .ok_or(GeometryError::VertexNotFound { vertex: index })?;
        *vertex = position;
        Ok(())
    }

    /// Derive topology on demand. No stale topology cache is stored in Mesh.
    pub fn topology(&self) -> Topology {
        Topology::from_mesh(self)
    }
}
