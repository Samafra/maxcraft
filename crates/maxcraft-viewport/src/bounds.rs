//! Constant-size proxy geometry from cached local bounds.
use crate::{ViewProjection, ViewportError, ViewportResult, WireEdge};
use maxcraft_core::{Bounds, Matrix4, Vec3};
use maxcraft_geometry::{EdgeKey, VertexIndex};

pub const BOUNDS_VERTEX_COUNT: usize = 8;
pub const BOUNDS_EDGE_COUNT: usize = 12;

// Bits 0/1/2 select maximum X/Y/Z. Each edge differs in one bit.
const EDGES: [[usize; 2]; BOUNDS_EDGE_COUNT] = [
    [0, 1], [0, 2], [0, 4], [1, 3], [1, 5], [2, 3],
    [2, 6], [3, 7], [4, 5], [4, 6], [5, 7], [6, 7],
];

/// Project the affine image of a local AABB, not a world-axis AABB.
/// Preserves hierarchy, reflection, nonuniform scaling and shear.
/// WireEdge keys are synthetic box-corner IDs, NOT mesh vertex IDs.
/// Exact coincident world edges are deduplicated; a collapsed point
/// produces one point segment if visible. No mesh traversal or depth test.
pub fn project_bounds(bounds: Bounds, model: Matrix4, view: ViewProjection) -> ViewportResult<Vec<WireEdge>> {
    if !model.is_affine() {
        return Err(ViewportError::NonAffineModel);
    }
    let min = bounds.min().to_array();
    let max = bounds.max().to_array();
    let mut world = [Vec3::ZERO; BOUNDS_VERTEX_COUNT];
    for (index, point) in world.iter_mut().enumerate() {
        let local = Vec3::from_array(std::array::from_fn(|axis| {
            if index & (1 << axis) == 0 { min[axis] } else { max[axis] }
        }))?;
        *point = model.transform_point(local)?;
    }
    let mut clips = [view.world_to_clip(world[0])?; BOUNDS_VERTEX_COUNT];
    for (clip, &point) in clips.iter_mut().zip(&world).skip(1) {
        *clip = view.world_to_clip(point)?;
    }
    let mut result = Vec::new();
    result.try_reserve_exact(BOUNDS_EDGE_COUNT).map_err(|_| ViewportError::AllocationFailed)?;
    let mut has_extent = false;
    for (index, [a, b]) in EDGES.into_iter().enumerate() {
        if world[a] == world[b] { continue; }
        has_extent = true;
        if EDGES[..index].iter().any(|&[c, d]| {
            (world[a] == world[c] && world[b] == world[d])
                || (world[a] == world[d] && world[b] == world[c])
        }) { continue; }
        if let Some(segment) = view.project_clip_segment(clips[a], clips[b])? {
            let edge = EdgeKey::new(VertexIndex(a), VertexIndex(b)).expect("distinct box corners");
            result.push(WireEdge { edge, segment });
        }
    }
    if has_extent { return Ok(result); }
    if let Some(segment) = view.project_clip_segment(clips[0], clips[0])? {
        let edge = EdgeKey::new(VertexIndex(0), VertexIndex(1)).expect("distinct box corners");
        result.push(WireEdge { edge, segment });
    }
    Ok(result)
}
