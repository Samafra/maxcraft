//! Original procedural teapot, not a reproduction of proprietary patch data.
//! Four independently selectable shells. The components can overlap at
//! attachments; no Boolean union or fluid-container certification is implied.

use crate::{GeometryError, GeometryResult, Mesh, VertexIndex, MAX_PRIMITIVE_FACES};
use maxcraft_core::Vec3;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TeapotPart {
    Body,
    Lid,
    Handle,
    Spout,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TeapotParts {
    pub body: bool,
    pub lid: bool,
    pub handle: bool,
    pub spout: bool,
}

impl TeapotParts {
    pub const ALL: Self = Self { body: true, lid: true, handle: true, spout: true };
    pub const NONE: Self = Self { body: false, lid: false, handle: false, spout: false };

    pub const fn only(part: TeapotPart) -> Self {
        match part {
            TeapotPart::Body => Self { body: true, ..Self::NONE },
            TeapotPart::Lid => Self { lid: true, ..Self::NONE },
            TeapotPart::Handle => Self { handle: true, ..Self::NONE },
            TeapotPart::Spout => Self { spout: true, ..Self::NONE },
        }
    }

    pub const fn contains(self, part: TeapotPart) -> bool {
        match part {
            TeapotPart::Body => self.body,
            TeapotPart::Lid => self.lid,
            TeapotPart::Handle => self.handle,
            TeapotPart::Spout => self.spout,
        }
    }
}

impl Default for TeapotParts {
    fn default() -> Self {
        Self::ALL
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeapotParams {
    /// Uniform scale relative to the original body radius of one.
    pub radius: f64,
    /// Intervals per meridian patch; 4*segments angular and sweep intervals.
    pub segments: usize,
    pub parts: TeapotParts,
}

impl Default for TeapotParams {
    fn default() -> Self {
        Self { radius: 1.0, segments: 4, parts: TeapotParts::ALL }
    }
}

impl TeapotParams {
    /// Number of triangles, computed without allocating or sampling.
    /// This also validates parameters and the global primitive face budget.
    pub fn face_count(self) -> GeometryResult<usize> {
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err(GeometryError::InvalidTeapotRadius);
        }
        let s = self.segments;
        if s == 0 {
            return Err(GeometryError::InvalidTeapotSegments);
        }
        if self.parts == TeapotParts::NONE {
            return Err(GeometryError::NoTeapotParts);
        }
        // Every selected component is quadratic in s. Reject extreme
        // values early and use checked arithmetic for each count.
        let n = mul(4, s)?;
        let twice = mul(2, n)?;
        let mut count = 0_usize;
        for (enabled, patches, lathe, shells) in [
            (self.parts.body, BODY.len(), true, 1),
            (self.parts.lid, LID.len(), true, 1),
            (self.parts.handle, 4, false, 1),
            (self.parts.spout, 4, false, 2),
        ] {
            if enabled {
                let intervals = mul(patches, s)?;
                let rows = if lathe {
                    intervals - 1
                } else {
                    intervals.checked_add(1).ok_or(GeometryError::PrimitiveLimitExceeded)?
                };
                let faces = mul(mul(twice, rows)?, shells)?;
                count = count.checked_add(faces).ok_or(GeometryError::PrimitiveLimitExceeded)?;
            }
        }
        if count > MAX_PRIMITIVE_FACES {
            return Err(GeometryError::PrimitiveLimitExceeded);
        }
        Ok(count)
    }

    /// Generate a fresh mesh, in stable Body/Lid/Handle/Spout order.
    /// Each selected component uses independent vertex identities.
    pub fn generate(self) -> GeometryResult<Mesh> {
        let count = self.face_count()?;
        let n = 4 * self.segments;
        let mut b = Builder::new(n, count)?;
        if self.parts.body {
            b.lathe(&BODY, self.segments)?;
        }
        if self.parts.lid {
            b.lathe(&LID, self.segments)?;
        }
        if self.parts.handle {
            b.solid_sweep(HANDLE, n)?;
        }
        if self.parts.spout {
            b.hollow_sweep(SPOUT, n)?;
        }
        for p in &mut b.points {
            *p = p.try_scale(self.radius).map_err(|_| GeometryError::TeapotCoordinateRange)?;
        }
        let mesh = Mesh::new(b.points, b.faces)?;
        mesh.surface_area()?;
        Ok(mesh)
    }
}

// Original normalized radial/height profiles. Adjacent patches share an
// endpoint and are sampled only once there. First and last points are poles.
type Curve = [[f64; 2]; 4];

const BODY: [Curve; 4] = [
    [[0.0, 0.0], [0.22, 0.0], [0.48, 0.0], [0.63, 0.0]],
    [[0.63, 0.0], [0.83, 0.03], [1.0, 0.28], [1.0, 0.56]],
    [[1.0, 0.56], [1.0, 0.85], [0.91, 1.17], [0.72, 1.24]],
    [[0.72, 1.24], [0.48, 1.24], [0.24, 1.24], [0.0, 1.24]],
];

const LID: [Curve; 5] = [
    [[0.0, 1.235], [0.25, 1.235], [0.55, 1.235], [0.76, 1.235]],
    [[0.76, 1.235], [0.82, 1.26], [0.76, 1.34], [0.61, 1.36]],
    [[0.61, 1.36], [0.48, 1.41], [0.26, 1.49], [0.14, 1.49]],
    [[0.14, 1.49], [0.12, 1.51], [0.22, 1.56], [0.18, 1.62]],
    [[0.18, 1.62], [0.16, 1.67], [0.08, 1.68], [0.0, 1.68]],
];

#[derive(Clone, Copy)]
struct Sweep {
    curve: Curve,
    start_radius: f64,
    end_radius: f64,
}

const HANDLE: Sweep = Sweep {
    curve: [[-0.8, 1.02], [-2.0, 1.4], [-2.0, 0.0], [-0.83, 0.35]],
    start_radius: 0.105,
    end_radius: 0.105,
};

const SPOUT: Sweep = Sweep {
    curve: [[0.8, 0.58], [1.35, 0.58], [1.4, 1.36], [1.95, 1.45]],
    start_radius: 0.2,
    end_radius: 0.115,
};

fn bezier(p: Curve, t: f64) -> [f64; 2] {
    let u = 1.0 - t;
    let weights = [u*u*u, 3.0*u*u*t, 3.0*u*t*t, t*t*t];
    let mut result = [0.0; 2];
    for (point, weight) in p.into_iter().zip(weights) {
        result[0] += point[0] * weight;
        result[1] += point[1] * weight;
    }
    result
}

fn tangent(p: Curve, t: f64) -> [f64; 2] {
    let u = 1.0 - t;
    let weights = [3.0*u*u, 6.0*u*t, 3.0*t*t];
    let mut result = [0.0; 2];
    for (pair, weight) in p.windows(2).zip(weights) {
        result[0] += (pair[1][0] - pair[0][0]) * weight;
        result[1] += (pair[1][1] - pair[0][1]) * weight;
    }
    result
}

fn mul(a: usize, b: usize) -> GeometryResult<usize> {
    a.checked_mul(b).ok_or(GeometryError::PrimitiveLimitExceeded)
}

fn reserve<T>(vector: &mut Vec<T>, count: usize) -> GeometryResult<()> {
    vector.try_reserve_exact(count).map_err(|_| GeometryError::PrimitiveAllocationFailed)
}

struct Builder {
    n: usize,
    directions: Vec<(f64, f64)>,
    points: Vec<Vec3>,
    faces: Vec<Vec<VertexIndex>>,
}

impl Builder {
    fn new(n: usize, count: usize) -> GeometryResult<Self> {
        let mut directions = Vec::new();
        let mut points = Vec::new();
        let mut faces = Vec::new();
        reserve(&mut directions, n)?;
        // For four independent closed triangle shells V <= F/2+8.
        reserve(&mut points, count / 2 + 8)?;
        reserve(&mut faces, count)?;
        for i in 0..n {
            let (sin, cos) = (TAU * (i as f64 / n as f64)).sin_cos();
            directions.push((cos, sin));
        }
        Ok(Self { n, directions, points, faces })
    }

    fn point(&mut self, position: [f64; 3]) -> GeometryResult<VertexIndex> {
        let p = Vec3::from_array(position).map_err(|_| GeometryError::TeapotCoordinateRange)?;
        let index = VertexIndex(self.points.len());
        self.points.push(p);
        Ok(index)
    }

    fn ring(&mut self, sample: impl Fn(f64, f64) -> [f64; 3]) -> GeometryResult<usize> {
        let start = self.points.len();
        for i in 0..self.n {
            let (cos, sin) = self.directions[i];
            self.point(sample(cos, sin))?;
        }
        Ok(start)
    }

    fn at(&self, ring: usize, i: usize) -> VertexIndex {
        VertexIndex(ring + i % self.n)
    }

    fn triangle(&mut self, mut tri: [VertexIndex; 3], reverse: bool) -> GeometryResult<()> {
        if reverse {
            tri.swap(1, 2);
        }
        let mut face = Vec::new();
        reserve(&mut face, 3)?;
        face.extend_from_slice(&tri);
        self.faces.push(face);
        Ok(())
    }

    /// Split each sampled cell explicitly: swept cells need not be planar.
    fn join(&mut self, a: usize, b: usize, reverse: bool) -> GeometryResult<()> {
        for i in 0..self.n {
            let p = self.at(a, i);
            let q = self.at(a, i + 1);
            let r = self.at(b, i + 1);
            let s = self.at(b, i);
            self.triangle([p, q, r], reverse)?;
            self.triangle([p, r, s], reverse)?;
        }
        Ok(())
    }

    fn fan(&mut self, ring: usize, pole: VertexIndex, reverse: bool) -> GeometryResult<()> {
        for i in 0..self.n {
            self.triangle([self.at(ring, i), self.at(ring, i + 1), pole], reverse)?;
        }
        Ok(())
    }

    fn lathe(&mut self, patches: &[Curve], segments: usize) -> GeometryResult<()> {
        let bottom = self.point([0.0, 0.0, patches[0][0][1]])?;
        let mut previous = None;
        for (patch, &curve) in patches.iter().enumerate() {
            for j in 0..segments {
                if patch == 0 && j == 0 {
                    continue; // exact bottom pole already exists
                }
                let [r, z] = bezier(curve, j as f64 / segments as f64);
                let ring = self.ring(|cos, sin| [r*cos, r*sin, z])?;
                if let Some(lower) = previous {
                    self.join(lower, ring, false)?;
                } else {
                    self.fan(ring, bottom, true)?;
                }
                previous = Some(ring);
            }
        }
        let top = self.point([0.0, 0.0, patches[patches.len()-1][3][1]])?;
        // At least three interior rings exist for the fixed profiles.
        self.fan(previous.ok_or(GeometryError::TeapotCoordinateRange)?, top, false)?;
        Ok(())
    }

    /// The frame uses a constant Y axis and a perpendicular in the XZ
    /// plane. Its ordered axes have cross product along the path tangent.
    fn sweep_ring(&mut self, sweep: Sweep, t: f64, thickness: f64) -> GeometryResult<usize> {
        let [x, z] = bezier(sweep.curve, t);
        let [dx, dz] = tangent(sweep.curve, t);
        let length = dx.hypot(dz);
        if length == 0.0 || !length.is_finite() {
            return Err(GeometryError::TeapotCoordinateRange);
        }
        let r = (sweep.start_radius + (sweep.end_radius - sweep.start_radius)*t) * thickness;
        self.ring(|cos, sin| [x-r*sin*dz/length, r*cos, z+r*sin*dx/length])
    }

    fn solid_sweep(&mut self, sweep: Sweep, intervals: usize) -> GeometryResult<()> {
        let [x,z] = sweep.curve[0];
        let bottom = self.point([x,0.0,z])?;
        let mut previous = self.sweep_ring(sweep, 0.0, 1.0)?;
        self.fan(previous, bottom, true)?;
        for i in 1..=intervals {
            let ring = self.sweep_ring(sweep, i as f64 / intervals as f64, 1.0)?;
            self.join(previous, ring, false)?;
            previous = ring;
        }
        let [x,z] = sweep.curve[3];
        let top = self.point([x,0.0,z])?;
        self.fan(previous, top, false)
    }

    fn hollow_sweep(&mut self, sweep: Sweep, intervals: usize) -> GeometryResult<()> {
        let mut outer = self.sweep_ring(sweep, 0.0, 1.0)?;
        let mut inner = self.sweep_ring(sweep, 0.0, 0.65)?;
        // Annular ends connect both surfaces without obstructing the bore.
        self.join(inner, outer, false)?;
        for i in 1..=intervals {
            let t = i as f64 / intervals as f64;
            let next_outer = self.sweep_ring(sweep, t, 1.0)?;
            let next_inner = self.sweep_ring(sweep, t, 0.65)?;
            self.join(outer, next_outer, false)?;
            self.join(inner, next_inner, true)?;
            outer = next_outer;
            inner = next_inner;
        }
        self.join(outer, inner, false)
    }
}
