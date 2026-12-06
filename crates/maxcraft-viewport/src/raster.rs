//! Bounded, single-sample CPU visibility rasterizer. No UI, colors, scene
//! traversal, lighting, texture sampling or platform dependencies.
//! Screen coordinates are Y-down, pixels are sampled at their centers.
use crate::{SurfaceTriangle, ViewportError, ViewportResult, ViewportSize};
use maxcraft_core::NodeId;
use maxcraft_geometry::FaceIndex;

pub const MAX_RASTER_DIMENSION: u32 = 8192;
pub const MAX_RASTER_PIXELS: usize = 4_194_304;
pub const MAX_RASTER_TRIANGLES: usize = 262_144;
pub const MAX_RASTER_PIXEL_TESTS: usize = 64_000_000;
pub const RASTER_SUBPIXEL_BITS: u32 = 8;
const SUBPIXEL: i64 = 1 << RASTER_SUBPIXEL_BITS;
const HALF: i64 = SUBPIXEL / 2;

/// Integer output resolution, independent of logical viewport dimensions.
/// Both axes and the total number of pixels are bounded before allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RasterSize {
    width: u32,
    height: u32,
}

impl RasterSize {
    pub fn new(width: u32, height: u32) -> ViewportResult<Self> {
        if width == 0 || height == 0 || width > MAX_RASTER_DIMENSION || height > MAX_RASTER_DIMENSION {
            return Err(ViewportError::InvalidRasterSize);
        }
        let count = u64::from(width) * u64::from(height);
        if count > MAX_RASTER_PIXELS as u64 {
            return Err(ViewportError::WorkLimitExceeded);
        }
        Ok(Self { width, height })
    }

    pub const fn width(self) -> u32 { self.width }
    pub const fn height(self) -> u32 { self.height }
    pub fn pixel_count(self) -> usize { self.width as usize * self.height as usize }
}

/// Frame-local provenance. Node identity is scoped to the caller's document;
/// the engine neither resolves nor validates document membership.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SurfaceId {
    pub node: NodeId,
    pub face: FaceIndex,
    pub source_triangle: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RasterTriangle {
    pub node: NodeId,
    pub surface: SurfaceTriangle,
}

impl RasterTriangle {
    pub fn id(&self) -> SurfaceId {
        SurfaceId { node: self.node, face: self.surface.face, source_triangle: self.surface.source_triangle }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RasterSample {
    pub depth: f64,
    pub surface: SurfaceId,
}

// Store a compact 1-based reference to the immutable frame provenance
// table. Zero means background, so a real fragment at depth 1 is valid.
#[derive(Clone, Copy, Debug)]
struct Pixel {
    depth: f64,
    owner: u32,
}

impl Pixel {
    const EMPTY: Self = Self { depth: 1.0, owner: 0 };
}

/// Completed visibility buffer. No public mutable storage or incremental
/// draw calls: failed work never exposes a partially rasterized frame.
#[derive(Debug)]
pub struct RasterFrame {
    size: RasterSize,
    pixels: Vec<Pixel>,
    sources: Vec<SurfaceId>,
    pixel_tests: usize,
}

impl RasterFrame {
    pub const fn size(&self) -> RasterSize { self.size }

    /// Conservative number of candidate pixel centers examined, including
    /// uncovered and occluded candidates, across all submitted triangles.
    pub const fn pixel_tests(&self) -> usize { self.pixel_tests }

    fn resolve(&self, pixel: &Pixel) -> Option<RasterSample> {
        let index = pixel.owner.checked_sub(1)? as usize;
        Some(RasterSample { depth: pixel.depth, surface: self.sources[index] })
    }

    /// None for background or coordinates outside the output rectangle.
    pub fn sample(&self, x: u32, y: u32) -> Option<RasterSample> {
        if x >= self.size.width || y >= self.size.height { return None; }
        self.resolve(&self.pixels[y as usize * self.size.width as usize + x as usize])
    }

    // Submitted triangle index, not public scene identity. The color pass
    // uses the exact winning raster input without a per-pixel map lookup.
    pub(crate) fn owners(&self) -> impl ExactSizeIterator<Item = Option<usize>> + '_ {
        self.pixels.iter().map(|pixel| pixel.owner.checked_sub(1).map(|index| index as usize))
    }

    /// Read all pixels in row-major order (top-left first).
    pub fn samples(&self) -> impl ExactSizeIterator<Item = Option<RasterSample>> + '_ {
        self.pixels.iter().map(|pixel| self.resolve(pixel))
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    x: i64,
    y: i64,
    depth: f64,
}

fn edge(a: Vertex, b: Vertex, x: i64, y: i64) -> i64 {
    // At most 8192*256 per axis. The sum of two products is well
    // inside i64, even on wasm32. Integer edge tests have no epsilon.
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

// Interior is the positive side after winding normalization. For Y-down
// coordinates the top edge runs right, and the left edge runs upward.
fn inclusive(a: Vertex, b: Vertex) -> bool {
    b.y < a.y || (b.y == a.y && b.x > a.x)
}

fn covered(value: i64, include_zero: bool) -> bool {
    value > 0 || (value == 0 && include_zero)
}

struct Prepared {
    vertices: [Vertex; 3],
    area: i64,
    inclusive: [bool; 3],
    // Conservative pixel rectangle, upper bounds exclusive.
    bounds: [u32; 4],
    owner: u32,
}

impl Prepared {
    fn new(input: &RasterTriangle, viewport: ViewportSize, size: RasterSize, owner: u32) -> ViewportResult<Option<Self>> {
        let mut vertices = [Vertex { x: 0, y: 0, depth: 0.0 }; 3];
        for (out, vertex) in vertices.iter_mut().zip(input.surface.triangle.vertices()) {
            let point = vertex.point();
            let position = point.position();
            let x = position.x() / viewport.width();
            let y = position.y() / viewport.height();
            if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                return Err(ViewportError::InvalidScreenPoint);
            }
            // Quantize once in output-pixel coordinates. Shared identical
            // endpoints snap identically, even for reversed winding.
            *out = Vertex {
                x: (x * f64::from(size.width) * SUBPIXEL as f64).round() as i64,
                y: (y * f64::from(size.height) * SUBPIXEL as f64).round() as i64,
                depth: point.depth(),
            };
        }
        let mut area = edge(vertices[0], vertices[1], vertices[2].x, vertices[2].y);
        if area == 0 { return Ok(None); }
        if area < 0 {
            vertices.swap(1, 2);
            area = -area;
        }
        // Rotate to a canonical first vertex so cyclic permutations of
        // identical geometry use the same floating-point depth expression.
        let first = (0..3).min_by_key(|&i| (vertices[i].x, vertices[i].y)).unwrap_or(0);
        vertices.rotate_left(first);
        let [a, b, c] = vertices;
        let min_x = a.x.min(b.x).min(c.x);
        let max_x = a.x.max(b.x).max(c.x);
        let min_y = a.y.min(b.y).min(c.y);
        let max_y = a.y.max(b.y).max(c.y);
        // Pixel centers satisfy min <= x*S+S/2 <= max. Inclusive
        // bbox limits are conservative; the top-left rule decides edges.
        let lower = |value: i64| (-(HALF - value).div_euclid(SUBPIXEL)).max(0);
        let upper = |value: i64| ((value - HALF).div_euclid(SUBPIXEL) + 1).max(0);
        let x0 = (lower(min_x) as u32).min(size.width);
        let y0 = (lower(min_y) as u32).min(size.height);
        let x1 = (upper(max_x) as u32).min(size.width);
        let y1 = (upper(max_y) as u32).min(size.height);
        if x0 >= x1 || y0 >= y1 { return Ok(None); }
        Ok(Some(Self {
            vertices, area, inclusive: [inclusive(b, c), inclusive(c, a), inclusive(a, b)],
            bounds: [x0, y0, x1, y1], owner,
        }))
    }

    fn work(&self) -> usize {
        let [x0, y0, x1, y1] = self.bounds;
        (x1 - x0) as usize * (y1 - y0) as usize
    }

    fn draw(&self, frame: &mut RasterFrame) {
        let [a, b, c] = self.vertices;
        let [x0, y0, x1, y1] = self.bounds;
        let id = frame.sources[self.owner as usize - 1];
        // Affine integer edge equations: one initial evaluation per
        // edge, then exact additions along columns and rows. The bounded
        // raster dimensions keep even the one-past-last values in i64.
        let pairs = [(b, c), (c, a), (a, b)];
        let sx = i64::from(x0) * SUBPIXEL + HALF;
        let sy = i64::from(y0) * SUBPIXEL + HALF;
        let mut row_values = pairs.map(|(p, q)| edge(p, q, sx, sy));
        let dx = pairs.map(|(p, q)| (p.y - q.y) * SUBPIXEL);
        let dy = pairs.map(|(p, q)| (q.x - p.x) * SUBPIXEL);
        for y in y0..y1 {
            let row = y as usize * frame.size.width as usize;
            let mut values = row_values;
            row_values = std::array::from_fn(|i| row_values[i] + dy[i]);
            for x in x0..x1 {
                let current = values;
                values = std::array::from_fn(|i| values[i] + dx[i]);
                if !current.into_iter().zip(self.inclusive).all(|(value, include)| covered(value, include)) {
                    continue;
                }
                // NDC depth (already divided by w) is affine in screen
                // barycentrics. Do NOT perspective-correct depth again.
                // Use snapped positions consistently for coverage and weights.
                // Difference form preserves exactly constant depth values.
                let wb = current[1] as f64 / self.area as f64;
                let wc = current[2] as f64 / self.area as f64;
                let depth = (a.depth + (b.depth - a.depth) * wb + (c.depth - a.depth) * wc).clamp(0.0, 1.0);
                let pixel = &mut frame.pixels[row + x as usize];
                // Smaller depth is closer. Exact ties choose the stable
                // lowest provenance, not the last submitted triangle.
                if pixel.owner == 0 || depth < pixel.depth ||
                    (depth == pixel.depth && id < frame.sources[pixel.owner as usize - 1])
                {
                    *pixel = Pixel { depth, owner: self.owner };
                }
            }
        }
    }
}

/// Rasterize an immutable batch of projected surfaces from one viewport.
/// All source triangles must use the supplied logical viewport coordinates
/// and a common camera/depth mapping. Output size may differ from logical
/// size (e.g. downsampled CPU preview). Both windings are drawn; no back-face
/// culling or blending. Equal depth uses the smallest (node, face, triangle)
/// ID; near-equal depths are not collapsed by an arbitrary tolerance.
/// Positions and depth interpolation share a 1/256-pixel snapped grid.
/// The complete work budget is checked before allocating the pixel buffer.
pub fn rasterize(
    viewport: ViewportSize,
    size: RasterSize,
    triangles: &[RasterTriangle],
) -> ViewportResult<RasterFrame> {
    rasterize_inputs(viewport, size, triangles.iter().copied(), MAX_RASTER_TRIANGLES, MAX_RASTER_PIXEL_TESTS)
}

// Accept an exact-size iterator so color rendering need not copy an
// entire batch of RasterTriangle values into an intermediate vector.
pub(crate) fn rasterize_inputs(
    viewport: ViewportSize,
    size: RasterSize,
    triangles: impl ExactSizeIterator<Item = RasterTriangle>,
    triangle_limit: usize,
    work_limit: usize,
) -> ViewportResult<RasterFrame> {
    if triangles.len() > triangle_limit {
        return Err(ViewportError::WorkLimitExceeded);
    }
    let mut prepared = Vec::new();
    prepared.try_reserve_exact(triangles.len()).map_err(|_| ViewportError::AllocationFailed)?;
    let mut sources = Vec::new();
    sources.try_reserve_exact(triangles.len()).map_err(|_| ViewportError::AllocationFailed)?;
    let mut pixel_tests = 0_usize;
    for (index, triangle) in triangles.enumerate() {
        sources.push(triangle.id());
        let owner = u32::try_from(index + 1).map_err(|_| ViewportError::WorkLimitExceeded)?;
        if let Some(item) = Prepared::new(&triangle, viewport, size, owner)? {
            pixel_tests = pixel_tests.checked_add(item.work()).ok_or(ViewportError::WorkLimitExceeded)?;
            if pixel_tests > work_limit {
                return Err(ViewportError::WorkLimitExceeded);
            }
            prepared.push(item);
        }
    }
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(size.pixel_count()).map_err(|_| ViewportError::AllocationFailed)?;
    pixels.resize(size.pixel_count(), Pixel::EMPTY);
    let mut frame = RasterFrame { size, pixels, sources, pixel_tests };
    for triangle in prepared {
        triangle.draw(&mut frame);
    }
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, Projection};
    use maxcraft_core::Vec3;

    #[test]
    fn incremental_raster_matches_direct_edge_reference_bit_for_bit() {
        let size = RasterSize::new(31, 23).unwrap();
        let viewport = ViewportSize::new(31.0, 23.0).unwrap();
        let view = Camera::look_at(Vec3::ZERO, Vec3::Z, Vec3::Y,
            Projection::Orthographic { height: 8.0 }, 1.0, 11.0).unwrap().prepare(viewport).unwrap();
        let mut seed = 0x94fe1_u32;
        let mut random = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(seed) / 4_294_967_296.0
        };
        let mut compared = 0;
        for i in 0..256 {
            let points = std::array::from_fn(|_| crate::ClipPoint::from_array([
                2.0 * random() - 1.0, 2.0 * random() - 1.0, 2.0 * random() - 1.0, 1.0,
            ]).unwrap());
            for triangle in view.project_clip_triangle(points).unwrap() {
                let input = RasterTriangle { node: NodeId::from_raw(1).unwrap(),
                    surface: SurfaceTriangle { face: FaceIndex(i), source_triangle: 0, triangle } };
                let actual = rasterize(viewport, size, &[input]).unwrap();
                let Some(prepared) = Prepared::new(&input, viewport, size, 1).unwrap() else { continue; };
                let [a, b, c] = prepared.vertices;
                // Deliberately use the old direct equation for every pixel,
                // including outside the bounding rectangle.
                for y in 0..size.height() {
                    for x in 0..size.width() {
                        let sx = i64::from(x) * SUBPIXEL + HALF;
                        let sy = i64::from(y) * SUBPIXEL + HALF;
                        let values = [edge(b, c, sx, sy), edge(c, a, sx, sy), edge(a, b, sx, sy)];
                        let expected = values.into_iter().zip(prepared.inclusive)
                            .all(|(value, include)| covered(value, include));
                        let sample = actual.sample(x, y);
                        assert_eq!(sample.is_some(), expected);
                        if let Some(sample) = sample {
                            let wb = values[1] as f64 / prepared.area as f64;
                            let wc = values[2] as f64 / prepared.area as f64;
                            let depth = (a.depth + (b.depth - a.depth) * wb + (c.depth - a.depth) * wc).clamp(0.0, 1.0);
                            assert_eq!(sample.depth.to_bits(), depth.to_bits());
                            assert_eq!(sample.surface, input.id());
                        }
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 100_000);
    }

    #[test]
    fn work_and_triangle_limits_reject_entire_frame_before_drawing() {
        let viewport = ViewportSize::new(8.0, 8.0).unwrap();
        let size = RasterSize::new(8, 8).unwrap();
        let view = Camera::look_at(Vec3::ZERO, Vec3::Z, Vec3::Y, Projection::Orthographic { height: 8.0 }, 1.0, 11.0).unwrap().prepare(viewport).unwrap();
        let triangle = view.project_triangle([
            Vec3::new(4.0, 4.0, 5.0).unwrap(),
            Vec3::new(-4.0, 4.0, 5.0).unwrap(),
            Vec3::new(4.0, -4.0, 5.0).unwrap(),
        ]).unwrap()[0];
        let input = RasterTriangle { node: NodeId::from_raw(1).unwrap(), surface: SurfaceTriangle { face: FaceIndex(0), source_triangle: 0, triangle } };
        assert_eq!(rasterize_inputs(viewport, size, [input].into_iter(), 0, 64).unwrap_err(), ViewportError::WorkLimitExceeded);
        assert_eq!(rasterize_inputs(viewport, size, [input].into_iter(), 1, 63).unwrap_err(), ViewportError::WorkLimitExceeded);
        assert_eq!(rasterize_inputs(viewport, size, [input, input].into_iter(), 2, 127).unwrap_err(), ViewportError::WorkLimitExceeded);
        assert_eq!(rasterize_inputs(viewport, size, [input, input].into_iter(), 2, 128).unwrap().pixel_tests(), 128);
        assert_eq!(rasterize_inputs(viewport, size, [input].into_iter(), 1, 64).unwrap().pixel_tests(), 64);
    }
}
