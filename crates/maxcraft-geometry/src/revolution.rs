//! Closed surfaces of revolution with shared circular seams and single poles.
//! All faces are planar triangles or quads; the result is a polygonal mesh,
//! not an analytic curved surface.

use crate::{Axis, GeometryError, GeometryResult, Mesh, VertexIndex, MAX_PRIMITIVE_FACES};
use maxcraft_core::Vec3;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RadiusEnd {
    Bottom,
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CylinderParams {
    pub radius: f64,
    pub height: f64,
    pub sides: usize,
    pub height_segments: usize,
    pub cap_segments: usize,
}

impl Default for CylinderParams {
    fn default() -> Self {
        Self {
            radius: 1.0,
            height: 1.0,
            sides: 18,
            height_segments: 1,
            cap_segments: 1,
        }
    }
}

impl CylinderParams {
    fn as_cone(self) -> GeometryResult<ConeParams> {
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err(GeometryError::InvalidRadius {
                end: RadiusEnd::Bottom,
            });
        }
        Ok(ConeParams {
            bottom_radius: self.radius,
            top_radius: self.radius,
            height: self.height,
            sides: self.sides,
            height_segments: self.height_segments,
            cap_segments: self.cap_segments,
        })
    }

    pub(crate) fn checked_face_count(self) -> GeometryResult<usize> {
        self.as_cone()?.checked_face_count()
    }

    /// A cylinder is the equal-radius case of the same generator.
    pub fn generate(self) -> GeometryResult<Mesh> {
        self.as_cone()?.generate()
    }
}

/// A full cone, inverted cone or frustum. The base is at Z=0 and the
/// revolution axis is positive Z. Exactly one zero radius is permitted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConeParams {
    pub bottom_radius: f64,
    pub top_radius: f64,
    pub height: f64,
    pub sides: usize,
    pub height_segments: usize,
    pub cap_segments: usize,
}

impl Default for ConeParams {
    fn default() -> Self {
        Self {
            bottom_radius: 1.0,
            top_radius: 0.0,
            height: 1.0,
            sides: 18,
            height_segments: 1,
            cap_segments: 1,
        }
    }
}

impl ConeParams {
    pub(crate) fn checked_face_count(self) -> GeometryResult<usize> {
        self.validate()?;
        // Each nonzero end has cap_segments rows of faces, including
        // a triangle fan. A pointed end has no separate cap.
        let caps = if self.bottom_radius == 0.0 || self.top_radius == 0.0 {
            1
        } else {
            2
        };
        self.cap_segments
            .checked_mul(caps)
            .and_then(|n| n.checked_add(self.height_segments))
            .and_then(|n| n.checked_mul(self.sides))
            .filter(|&n| n <= MAX_PRIMITIVE_FACES)
            .ok_or(GeometryError::PrimitiveLimitExceeded)
    }

    pub fn generate(self) -> GeometryResult<Mesh> {
        let faces = self.checked_face_count()?;
        let mut builder = Builder::new(self.sides, faces)?;
        let mut previous = None;
        let mut bottom = None;
        let mut previous_z = -1.0;
        for i in 0..=self.height_segments {
            let t = i as f64 / self.height_segments as f64;
            let z = self.height * t;
            if z <= previous_z {
                return Err(GeometryError::PrimitiveCoordinateRange { axis: Axis::Z });
            }
            previous_z = z;
            // Convex interpolation with exact endpoints, no extrapolation.
            let radius = if i == 0 {
                self.bottom_radius
            } else if i == self.height_segments {
                self.top_radius
            } else {
                self.bottom_radius + (self.top_radius - self.bottom_radius) * t
            };
            let pole = (i == 0 && self.bottom_radius == 0.0)
                || (i == self.height_segments && self.top_radius == 0.0);
            let ring = if pole {
                Ring::Pole(builder.point(0.0, 0.0, z)?)
            } else {
                Ring::Circle(builder.circle(radius, z)?)
            };
            if let Some(lower) = previous {
                builder.join(lower, ring)?;
            } else {
                bottom = Some(ring);
            }
            previous = Some(ring);
        }

        if let Some(Ring::Circle(start)) = bottom {
            builder.cap(start, self.bottom_radius, 0.0, self.cap_segments, true)?;
        }
        if let Some(Ring::Circle(start)) = previous {
            builder.cap(start, self.top_radius, self.height, self.cap_segments, false)?;
        }
        let mesh = Mesh::new(builder.vertices, builder.faces)?;
        // Reuse the same geometric policy as Box and Plane. A successful
        // generation also guarantees representable face and total areas.
        mesh.surface_area()?;
        Ok(mesh)
    }

    fn validate(self) -> GeometryResult<()> {
        for (radius, end) in [
            (self.bottom_radius, RadiusEnd::Bottom),
            (self.top_radius, RadiusEnd::Top),
        ] {
            if !radius.is_finite() || radius < 0.0 {
                return Err(GeometryError::InvalidRadius { end });
            }
        }
        if self.bottom_radius == 0.0 && self.top_radius == 0.0 {
            return Err(GeometryError::ZeroRadii);
        }
        if !self.height.is_finite() || self.height <= 0.0 {
            return Err(GeometryError::InvalidDimension { axis: Axis::Z });
        }
        if self.sides < 3 {
            return Err(GeometryError::InvalidSides);
        }
        if self.height_segments == 0 {
            return Err(GeometryError::InvalidSegments { axis: Axis::Z });
        }
        if self.cap_segments == 0 {
            return Err(GeometryError::InvalidCapSegments);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Ring {
    Circle(usize),
    Pole(VertexIndex),
}

struct Builder {
    sides: usize,
    directions: Vec<(f64, f64)>,
    vertices: Vec<Vec3>,
    faces: Vec<Vec<VertexIndex>>,
}

fn reserve<T>(vector: &mut Vec<T>, count: usize) -> GeometryResult<()> {
    vector
        .try_reserve_exact(count)
        .map_err(|_| GeometryError::PrimitiveAllocationFailed)
}

impl Builder {
    fn new(sides: usize, faces: usize) -> GeometryResult<Self> {
        let mut directions = Vec::new();
        let mut vertices = Vec::new();
        let mut loops = Vec::new();
        reserve(&mut directions, sides)?;
        // Closed triangle/quad shells have V <= F+2.
        reserve(&mut vertices, faces + 2)?;
        reserve(&mut loops, faces)?;
        for i in 0..sides {
            let angle = TAU * (i as f64 / sides as f64);
            let (sin, cos) = angle.sin_cos();
            directions.push((cos, sin));
        }
        Ok(Self {
            sides,
            directions,
            vertices,
            faces: loops,
        })
    }

    fn point(&mut self, x: f64, y: f64, z: f64) -> GeometryResult<VertexIndex> {
        let position = Vec3::new(x, y, z)
            .map_err(|_| GeometryError::PrimitiveCoordinateRange { axis: Axis::X })?;
        let index = VertexIndex(self.vertices.len());
        self.vertices.push(position);
        Ok(index)
    }

    /// The final direction wraps by index, never by duplicating angle 2pi.
    fn circle(&mut self, radius: f64, z: f64) -> GeometryResult<usize> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err(GeometryError::PrimitiveCoordinateRange { axis: Axis::X });
        }
        let start = self.vertices.len();
        for i in 0..self.sides {
            let (x, y) = self.directions[i];
            self.point(radius * x, radius * y, z)?;
        }
        Ok(start)
    }

    fn index(&self, start: usize, side: usize) -> VertexIndex {
        VertexIndex(start + side % self.sides)
    }

    fn face(&mut self, corners: &[VertexIndex], reverse: bool) -> GeometryResult<()> {
        let mut face = Vec::new();
        reserve(&mut face, corners.len())?;
        face.extend_from_slice(corners);
        if reverse {
            face.reverse();
        }
        self.faces.push(face);
        Ok(())
    }

    /// Connect consecutive levels with outward winding. A pole receives a
    /// fan of triangles rather than quads containing repeated identities.
    fn join(&mut self, lower: Ring, upper: Ring) -> GeometryResult<()> {
        for i in 0..self.sides {
            let j = i + 1;
            match (lower, upper) {
                (Ring::Circle(a), Ring::Circle(b)) => self.face(
                    &[self.index(a, i), self.index(a, j), self.index(b, j), self.index(b, i)],
                    false,
                )?,
                (Ring::Pole(p), Ring::Circle(b)) => {
                    self.face(&[p, self.index(b, j), self.index(b, i)], false)?;
                }
                (Ring::Circle(a), Ring::Pole(p)) => {
                    self.face(&[self.index(a, i), self.index(a, j), p], false)?;
                }
                (Ring::Pole(_), Ring::Pole(_)) => return Err(GeometryError::ZeroRadii),
            }
        }
        Ok(())
    }

    /// Concentric cap rings reuse the lateral boundary. Each cap ends in one
    /// center vertex. Reverse bottom cap faces to point along negative Z.
    fn cap(
        &mut self,
        boundary: usize,
        radius: f64,
        z: f64,
        segments: usize,
        reverse: bool,
    ) -> GeometryResult<()> {
        let mut outer = boundary;
        for step in (1..segments).rev() {
            let inner = self.circle(radius * (step as f64 / segments as f64), z)?;
            for i in 0..self.sides {
                let j = i + 1;
                self.face(
                    &[self.index(outer, i), self.index(outer, j), self.index(inner, j), self.index(inner, i)],
                    reverse,
                )?;
            }
            outer = inner;
        }
        let center = self.point(0.0, 0.0, z)?;
        for i in 0..self.sides {
            self.face(&[self.index(outer, i), self.index(outer, i + 1), center], reverse)?;
        }
        Ok(())
    }
}
