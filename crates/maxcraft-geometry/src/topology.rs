//! Undirected edge incidence, directed face uses and vertex-face adjacency.
//! Edge diagnostics alone do not prove manifoldness at vertices or watertightness.

use crate::{FaceIndex, Mesh, VertexIndex};
use std::collections::BTreeMap;

/// Canonical unordered edge key. Equal endpoints cannot form a key.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EdgeKey {
    first: VertexIndex,
    second: VertexIndex,
}

impl EdgeKey {
    pub fn new(a: VertexIndex, b: VertexIndex) -> Option<Self> {
        if a == b {
            return None;
        }
        Some(Self {
            first: a.min(b),
            second: a.max(b),
        })
    }

    pub const fn endpoints(self) -> [VertexIndex; 2] {
        [self.first, self.second]
    }
}

/// One directed use of an edge by a face, starting at its indicated corner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EdgeUse {
    pub face: FaceIndex,
    pub corner: usize,
    pub forward: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Edge {
    uses: Vec<EdgeUse>,
}

impl Edge {
    pub fn uses(&self) -> &[EdgeUse] {
        &self.uses
    }

    pub fn is_boundary(&self) -> bool {
        self.uses.len() == 1
    }

    pub fn is_two_sided(&self) -> bool {
        self.uses.len() == 2
    }

    pub fn is_non_manifold(&self) -> bool {
        self.uses.len() > 2
    }

    /// For an edge shared by exactly two faces, their winding must be opposite.
    pub fn has_winding_conflict(&self) -> bool {
        self.is_two_sided() && self.uses[0].forward == self.uses[1].forward
    }
}

/// An owned snapshot of connectivity. Edges are sorted by canonical key;
/// face uses and incident face lists are ordered by input face index.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Topology {
    edges: BTreeMap<EdgeKey, Edge>,
    vertex_faces: Vec<Vec<FaceIndex>>,
}

impl Topology {
    pub(crate) fn from_mesh(mesh: &Mesh) -> Self {
        let mut edges = BTreeMap::<EdgeKey, Edge>::new();
        let mut vertex_faces = vec![Vec::new(); mesh.vertex_count()];
        for (index, corners) in mesh.faces().iter().enumerate() {
            let face = FaceIndex(index);
            for (corner, &a) in corners.iter().enumerate() {
                let b = corners[(corner + 1) % corners.len()];
                vertex_faces[a.0].push(face);
                // Mesh validation guarantees distinct, in-range endpoints.
                let key = EdgeKey::new(a, b).expect("validated polygon edge");
                let edge_use = EdgeUse {
                    face,
                    corner,
                    forward: a == key.first,
                };
                edges
                    .entry(key)
                    .or_insert_with(|| Edge { uses: Vec::new() })
                    .uses
                    .push(edge_use);
            }
        }
        Self {
            edges,
            vertex_faces,
        }
    }

    pub fn edges(&self) -> &BTreeMap<EdgeKey, Edge> {
        &self.edges
    }

    pub fn edge(&self, key: EdgeKey) -> Option<&Edge> {
        self.edges.get(&key)
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn incident_faces(&self, vertex: VertexIndex) -> Option<&[FaceIndex]> {
        self.vertex_faces.get(vertex.0).map(Vec::as_slice)
    }

    pub fn isolated_vertices(&self) -> impl Iterator<Item = VertexIndex> + '_ {
        self.vertex_faces
            .iter()
            .enumerate()
            .filter(|(_, faces)| faces.is_empty())
            .map(|(index, _)| VertexIndex(index))
    }

    pub fn boundary_edge_count(&self) -> usize {
        self.edges.values().filter(|edge| edge.is_boundary()).count()
    }

    pub fn non_manifold_edge_count(&self) -> usize {
        self.edges
            .values()
            .filter(|edge| edge.is_non_manifold())
            .count()
    }

    pub fn winding_conflict_count(&self) -> usize {
        self.edges
            .values()
            .filter(|edge| edge.has_winding_conflict())
            .count()
    }
}
