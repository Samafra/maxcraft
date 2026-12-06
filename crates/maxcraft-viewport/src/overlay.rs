//! Depth-aware one-pixel editor edges and visible selection silhouettes.
//! This pass reads the immutable surface depth buffer. It neither changes
//! surface provenance nor introduces edges from raster triangulation.
use crate::{ColorFrame, DepthEdge, RasterFrame, ViewportError, ViewportResult, ViewportSize};
use maxcraft_core::NodeId;
use std::collections::BTreeSet;

pub const MAX_OVERLAY_EDGES: usize = 262_144;
pub const MAX_OVERLAY_SAMPLES: usize = 16_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct EdgeInput {
    pub node: NodeId,
    pub edge: DepthEdge,
    pub color: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeOverlay {
    /// None preserves shaded colors; Some replaces covered surface pixels
    /// with a flat opaque backing for Hidden Line.
    pub surface_fill: Option<[u8; 3]>,
    pub selection_color: [u8; 3],
}

#[derive(Clone, Copy)]
struct Line {
    start: [f64; 3],
    end: [f64; 3],
    major: usize,
    first: u32,
    last: u32,
}

impl Line {
    fn new(input: &EdgeInput, viewport: ViewportSize, depth: &RasterFrame) -> ViewportResult<Self> {
        let size = depth.size();
        let mut points = [[0.0; 3]; 2];
        let segment = input.edge.wire.segment;
        for (out, point) in points.iter_mut().zip([segment.start, segment.end]) {
            let p = point.position();
            let x = p.x() / viewport.width();
            let y = p.y() / viewport.height();
            if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                return Err(ViewportError::InvalidScreenPoint);
            }
            *out = [x * f64::from(size.width()), y * f64::from(size.height()), point.depth()];
        }
        let major = if (points[1][1] - points[0][1]).abs() > (points[1][0] - points[0][0]).abs() { 1 } else { 0 };
        if points[0][major] > points[1][major]
            || (points[0][major] == points[1][major] && points[0][2] > points[1][2])
        {
            points.swap(0, 1);
        }
        let limit = if major == 0 { size.width() } else { size.height() };
        // Include endpoints, including exact right/bottom viewport limits.
        // Endpoint samples clamp to the segment rather than extrapolate.
        let first = (points[0][major].floor() as u32).min(limit - 1);
        let last = (points[1][major].floor() as u32).min(limit - 1);
        Ok(Self { start: points[0], end: points[1], major, first, last })
    }

    fn work(self) -> usize { (self.last - self.first + 1) as usize }

    fn samples(self, depth: &RasterFrame, mut visit: impl FnMut(u32, u32, f64)) {
        let minor = 1 - self.major;
        let delta = self.end[self.major] - self.start[self.major];
        let size = depth.size();
        let limit = if minor == 0 { size.width() } else { size.height() };
        for step in self.first..=self.last {
            let t = if delta == 0.0 { 0.0 } else {
                ((f64::from(step) + 0.5 - self.start[self.major]) / delta).clamp(0.0, 1.0)
            };
            let other = self.start[minor] + (self.end[minor] - self.start[minor]) * t;
            let other = (other.floor() as u32).min(limit - 1);
            let z = (self.start[2] + (self.end[2] - self.start[2]) * t).clamp(0.0, 1.0);
            let (x, y) = if self.major == 0 { (step, other) } else { (other, step) };
            visit(x, y, z);
        }
    }
}

fn visible(input: &EdgeInput, depth: &RasterFrame, x: u32, y: u32, z: f64) -> bool {
    let Some(sample) = depth.sample(x, y) else { return true; };
    // A pixel center is not necessarily on the edge. For a face sharing
    // this edge, accept the topology relationship rather than a global
    // depth offset that might reveal unrelated hidden edges. Face uses
    // produced by project_depth_edges are sorted by local face index.
    if sample.surface.node == input.node
        && input.edge.incident_faces().binary_search(&sample.surface.face).is_ok()
    {
        return true;
    }
    // Different faces/objects use a strict depth comparison. On an exact
    // tie follow the surface rasterizer's stable node ordering.
    z < sample.depth || (z == sample.depth && input.node <= sample.surface.node)
}

#[derive(Clone, Copy)]
struct Hit {
    depth: f64,
    owner: u32,
}

fn opaque([r, g, b]: [u8; 3]) -> [u8; 4] { [r, g, b, 255] }

/// Apply depth-tested original edges and an interior one-pixel outline
/// of visible selected nodes. All lines use the same logical viewport as
/// the frame. The line pass samples the major axis at pixel centers and
/// compares line depth against the closest raster pixel's surface depth.
/// This is a bounded discrete approximation, not exact vector visibility
/// or multisampled coverage. No depth bias is applied to unrelated faces.
/// Same-face incidence avoids many steep-face self-occlusion artifacts.
/// Work is validated before allocating edge winners. An error consumes
/// the input frame and never returns a partly modified image.
pub fn compose_edges(
    mut frame: ColorFrame,
    viewport: ViewportSize,
    inputs: &[EdgeInput],
    selected: &BTreeSet<NodeId>,
    style: EdgeOverlay,
) -> ViewportResult<ColorFrame> {
    if inputs.len() > MAX_OVERLAY_EDGES {
        return Err(ViewportError::WorkLimitExceeded);
    }
    let depth = frame.visibility();
    let size = depth.size();
    let mut lines = Vec::new();
    lines.try_reserve_exact(inputs.len()).map_err(|_| ViewportError::AllocationFailed)?;
    let mut work = 0_usize;
    for input in inputs {
        let line = Line::new(input, viewport, depth)?;
        work = work.checked_add(line.work()).ok_or(ViewportError::WorkLimitExceeded)?;
        if work > MAX_OVERLAY_SAMPLES { return Err(ViewportError::WorkLimitExceeded); }
        lines.push(line);
    }
    // Compact reference to winning line. No depth buffer mutation.
    let mut hits = Vec::new();
    if !inputs.is_empty() {
        hits.try_reserve_exact(size.pixel_count()).map_err(|_| ViewportError::AllocationFailed)?;
        hits.resize(size.pixel_count(), Hit { depth: 1.0, owner: 0 });
    }
    for (index, (input, line)) in inputs.iter().zip(lines).enumerate() {
        let owner = (index + 1) as u32;
        line.samples(depth, |x, y, z| {
            if !visible(input, depth, x, y, z) { return; }
            let hit = &mut hits[y as usize * size.width() as usize + x as usize];
            let key = |entry: &EdgeInput| (entry.node, entry.edge.wire.edge, entry.color);
            if hit.owner == 0 || z < hit.depth
                || (z == hit.depth && key(input) < key(&inputs[hit.owner as usize - 1]))
            {
                *hit = Hit { depth: z, owner };
            }
        });
    }
    // Derive outline pixels from unchanged surface identity, not from
    // wire overlays or background colors. Only the selected object's
    // visible side of a boundary is painted, never its hidden silhouette.
    let mut outline = Vec::new();
    if !selected.is_empty() {
        outline.try_reserve_exact(size.pixel_count()).map_err(|_| ViewportError::AllocationFailed)?;
        for y in 0..size.height() {
            for x in 0..size.width() {
                let active = depth.sample(x, y).is_some_and(|sample| {
                    let node = sample.surface.node;
                    if !selected.contains(&node) { return false; }
                    let index = y as usize * size.width() as usize + x as usize;
                    if hits.get(index).is_some_and(|hit| hit.owner != 0 && inputs[hit.owner as usize - 1].node != node) {
                        return false;
                    }
                    // Do not create artificial outlines along viewport
                    // clipping boundaries; only consider in-range neighbors.
                    let neighbors = [
                        x.checked_sub(1).map(|x| (x, y)),
                        (x + 1 < size.width()).then_some((x + 1, y)),
                        y.checked_sub(1).map(|y| (x, y)),
                        (y + 1 < size.height()).then_some((x, y + 1)),
                    ];
                    neighbors.into_iter().flatten().any(|(x, y)| {
                        depth.sample(x, y).is_none_or(|other| other.surface.node != node)
                    })
                });
                outline.push(active);
            }
        }
    }
    // The alpha of render_color is either zero (background) or 255
    // (covered surface). All edits happen only after successful preflight.
    for (index, pixel) in frame.pixels_mut().iter_mut().enumerate() {
        if let Some(fill) = style.surface_fill.filter(|_| pixel[3] != 0) {
            *pixel = opaque(fill);
        }
        if let Some(hit) = hits.get(index).filter(|hit| hit.owner != 0) {
            *pixel = opaque(inputs[hit.owner as usize - 1].color);
        }
        if outline.get(index).copied().unwrap_or(false) {
            *pixel = opaque(style.selection_color);
        }
    }
    Ok(frame)
}
