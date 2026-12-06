//! Deterministic CPU wireframe extraction from real polygon boundaries.
use crate::{ScreenSegment, ViewProjection, ViewportError, ViewportResult};
use maxcraft_core::Matrix4;
use maxcraft_geometry::{Edge, EdgeKey, FaceIndex, Mesh};

/// Conservative per-mesh budget, covering all currently supported
/// primitive meshes. Not a byte count or a guarantee of available RAM.
pub const MAX_WIREFRAME_CORNERS: usize = 262_144;
pub const MAX_WIREFRAME_VERTICES: usize = 262_144;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireEdge {
    pub edge: EdgeKey,
    pub segment: ScreenSegment,
}

/// Transform local vertices once into homogeneous clip coordinates, then
/// project each unique polygon edge. No triangulation diagonals are added.
/// Includes back-facing edges (no depth test or hidden-line removal).
/// An affine model matrix can include hierarchy, reflections and zero scale.
/// Any numeric failure rejects the whole result rather than hiding edges.
pub fn project_wireframe(
    mesh: &Mesh,
    model: Matrix4,
    view: ViewProjection,
) -> ViewportResult<Vec<WireEdge>> {
    project_edges(mesh, model, view, |wire, _| Ok(wire))
}

/// Project the same original polygon boundaries with their local face
/// incidence. These identities let the visibility pass distinguish a
/// surface sharing the edge from an unrelated occluder.
#[derive(Clone, Debug, PartialEq)]
pub struct DepthEdge {
    pub wire: WireEdge,
    incident_faces: Vec<FaceIndex>,
}

impl DepthEdge {
    pub fn incident_faces(&self) -> &[FaceIndex] { &self.incident_faces }
}

pub fn project_depth_edges(
    mesh: &Mesh,
    model: Matrix4,
    view: ViewProjection,
) -> ViewportResult<Vec<DepthEdge>> {
    project_edges(mesh, model, view, |wire, edge| {
        let mut incident_faces = Vec::new();
        incident_faces.try_reserve_exact(edge.uses().len()).map_err(|_| ViewportError::AllocationFailed)?;
        incident_faces.extend(edge.uses().iter().map(|usage| usage.face));
        Ok(DepthEdge { wire, incident_faces })
    })
}

fn project_edges<T>(
    mesh: &Mesh,
    model: Matrix4,
    view: ViewProjection,
    mut make: impl FnMut(WireEdge, &Edge) -> ViewportResult<T>,
) -> ViewportResult<Vec<T>> {
    if !model.is_affine() {
        return Err(ViewportError::NonAffineModel);
    }
    let mut corners = 0_usize;
    for face in mesh.faces() {
        corners = corners.checked_add(face.len()).ok_or(ViewportError::WorkLimitExceeded)?;
        if corners > MAX_WIREFRAME_CORNERS {
            return Err(ViewportError::WorkLimitExceeded);
        }
    }
    if mesh.vertex_count() > MAX_WIREFRAME_VERTICES {
        return Err(ViewportError::WorkLimitExceeded);
    }
    let mut points = Vec::new();
    points.try_reserve_exact(mesh.vertex_count()).map_err(|_| ViewportError::AllocationFailed)?;
    for &p in mesh.vertices() {
        points.push(view.world_to_clip(model.transform_point(p)?)?);
    }
    let topology = mesh.topology();
    let mut result = Vec::new();
    result.try_reserve_exact(topology.edge_count()).map_err(|_| ViewportError::AllocationFailed)?;
    for (&edge, incidence) in topology.edges() {
        let [a,b] = edge.endpoints();
        if let Some(segment) = view.project_clip_segment(points[a.0], points[b.0])? {
            result.push(make(WireEdge { edge, segment }, incidence)?);
        }
    }
    Ok(result)
}
