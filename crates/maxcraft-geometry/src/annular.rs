//! Closed annular meshes with two periodic index directions.
//! A profile in the radial/Z plane is revolved about positive Z.
//! No coincident seam vertices, center vertices, or interior faces.

use crate::{Axis, GeometryError, GeometryResult, Mesh, VertexIndex, MAX_PRIMITIVE_FACES};
use maxcraft_core::Vec3;
use std::f64::consts::TAU;

/// A polygonal tube centered in XY, with bottom at Z=0.
/// Both radii are strictly positive; the outer radius exceeds the inner.
/// Height and cap segments count intervals along the respective surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TubeParams {
    pub outer_radius: f64,
    pub inner_radius: f64,
    pub height: f64,
    pub sides: usize,
    pub height_segments: usize,
    pub cap_segments: usize,
}

impl Default for TubeParams {
    fn default() -> Self {
        Self {
            outer_radius: 1.0,
            inner_radius: 0.5,
            height: 1.0,
            sides: 18,
            height_segments: 1,
            cap_segments: 1,
        }
    }
}

impl TubeParams {
    pub(crate) fn checked_face_count(self) -> GeometryResult<(usize, usize)> {
        validate_radii(self.outer_radius, self.inner_radius)?;
        if !self.height.is_finite() || self.height <= 0.0 {
            return Err(GeometryError::InvalidDimension { axis: Axis::Z });
        }
        validate_sides(self.sides)?;
        if self.height_segments == 0 {
            return Err(GeometryError::InvalidSegments { axis: Axis::Z });
        }
        if self.cap_segments == 0 {
            return Err(GeometryError::InvalidCapSegments);
        }

        // Check the total shell workload, including both annular caps,
        // before allocating profile or mesh data.
        let rings = self
            .height_segments
            .checked_add(self.cap_segments)
            .and_then(|n| n.checked_mul(2))
            .ok_or(GeometryError::PrimitiveLimitExceeded)?;
        let count = bounded_product(self.sides, rings)?;
        Ok((count, rings))
    }

    pub fn generate(self) -> GeometryResult<Mesh> {
        let (count, rings) = self.checked_face_count()?;
        let mut profile = Vec::new();
        reserve(&mut profile, rings)?;

        // Counterclockwise traversal in the radial/Z plane:
        // outer wall upwards, top inward, inner wall downwards, bottom
        // outward. Each edge contributes its start but not its endpoint,
        // so all four surface boundaries are shared by identity.
        let h = self.height_segments;
        let c = self.cap_segments;
        let width = self.outer_radius - self.inner_radius;
        for i in 0..h {
            profile.push((self.outer_radius, self.height * fraction(i, h)));
        }
        for i in 0..c {
            profile.push((self.outer_radius - width * fraction(i, c), self.height));
        }
        for i in 0..h {
            profile.push((self.inner_radius, self.height * fraction(h - i, h)));
        }
        for i in 0..c {
            profile.push((self.inner_radius + width * fraction(i, c), 0.0));
        }

        // Consecutive samples must differ in at least one component.
        // Check expected monotonicity on each wall and cap explicitly,
        // including the shared corner at the end of each run.
        check_monotonic(&profile, 0, h, false, true)?;
        check_monotonic(&profile, h, c, true, false)?;
        check_monotonic(&profile, h + c, h, false, false)?;
        check_monotonic(&profile, 2 * h + c, c, true, true)?;
        revolve(&profile, self.sides, count)
    }
}

/// Ring torus centered at the origin. Major radius is the distance from
/// the axis to the tube centerline; minor radius is the section radius.
/// Only ring tori (major > minor > 0) are supported.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TorusParams {
    pub major_radius: f64,
    pub minor_radius: f64,
    pub major_segments: usize,
    pub minor_segments: usize,
}

impl Default for TorusParams {
    fn default() -> Self {
        Self {
            major_radius: 2.0,
            minor_radius: 0.5,
            major_segments: 24,
            minor_segments: 12,
        }
    }
}

impl TorusParams {
    pub(crate) fn checked_face_count(self) -> GeometryResult<usize> {
        validate_radii(self.major_radius, self.minor_radius)?;
        validate_sides(self.major_segments)?;
        if self.minor_segments < 3 {
            return Err(GeometryError::InvalidSectionSegments);
        }
        let count = bounded_product(self.major_segments, self.minor_segments)?;
        let outer = self.major_radius + self.minor_radius;
        let inner = self.major_radius - self.minor_radius;
        // Reject unrepresentable or completely collapsed radial thickness.
        if !outer.is_finite() || outer <= self.major_radius || inner >= self.major_radius {
            return Err(GeometryError::AnnularCoordinateRange);
        }
        Ok(count)
    }

    pub fn generate(self) -> GeometryResult<Mesh> {
        let count = self.checked_face_count()?;
        let mut profile = Vec::new();
        reserve(&mut profile, self.minor_segments)?;
        for i in 0..self.minor_segments {
            let angle = TAU * fraction(i, self.minor_segments);
            let (sin, cos) = angle.sin_cos();
            profile.push((
                self.major_radius + self.minor_radius * cos,
                self.minor_radius * sin,
            ));
        }
        revolve(&profile, self.major_segments, count)
    }
}

fn fraction(i: usize, n: usize) -> f64 {
    i as f64 / n as f64
}

fn validate_radii(outer: f64, inner: f64) -> GeometryResult<()> {
    if !outer.is_finite() || !inner.is_finite() || inner <= 0.0 || outer <= inner {
        return Err(GeometryError::InvalidAnnularRadii);
    }
    Ok(())
}

fn validate_sides(sides: usize) -> GeometryResult<()> {
    if sides < 3 {
        return Err(GeometryError::InvalidSides);
    }
    Ok(())
}

fn bounded_product(a: usize, b: usize) -> GeometryResult<usize> {
    a.checked_mul(b)
        .filter(|&n| n <= MAX_PRIMITIVE_FACES)
        .ok_or(GeometryError::PrimitiveLimitExceeded)
}

fn reserve<T>(vector: &mut Vec<T>, count: usize) -> GeometryResult<()> {
    vector
        .try_reserve_exact(count)
        .map_err(|_| GeometryError::PrimitiveAllocationFailed)
}

fn check_monotonic(
    profile: &[(f64, f64)],
    start: usize,
    length: usize,
    radial: bool,
    increasing: bool,
) -> GeometryResult<()> {
    let coordinate = |i: usize| {
        let p = profile[i % profile.len()];
        if radial { p.0 } else { p.1 }
    };
    for i in start..start + length {
        let (a, b) = (coordinate(i), coordinate(i + 1));
        if (increasing && b <= a) || (!increasing && b >= a) {
            return Err(GeometryError::AnnularCoordinateRange);
        }
    }
    Ok(())
}

/// Revolve a closed, positive-radius profile. Each profile interval and
/// angular interval produces one quad. Angular and profile seams wrap
/// by index, and the same winding points out of the solid at every surface.
/// Quads are planar (opposite angular chords are parallel), up to rounding.
fn revolve(profile: &[(f64, f64)], sides: usize, count: usize) -> GeometryResult<Mesh> {
    let mut vertices = Vec::new();
    let mut faces = Vec::new();
    let mut directions = Vec::new();
    reserve(&mut vertices, count)?;
    reserve(&mut faces, count)?;
    reserve(&mut directions, sides)?;
    for i in 0..sides {
        let (sin, cos) = (TAU * fraction(i, sides)).sin_cos();
        directions.push((cos, sin));
    }
    for &(radius, z) in profile {
        if !radius.is_finite() || radius <= 0.0 || !z.is_finite() {
            return Err(GeometryError::AnnularCoordinateRange);
        }
        for &(x, y) in &directions {
            vertices.push(
                Vec3::new(radius * x, radius * y, z)
                    .map_err(|_| GeometryError::AnnularCoordinateRange)?,
            );
        }
    }
    let at = |ring: usize, side: usize| {
        VertexIndex((ring % profile.len()) * sides + side % sides)
    };
    for j in 0..profile.len() {
        for i in 0..sides {
            let mut face = Vec::new();
            reserve(&mut face, 4)?;
            face.extend_from_slice(&[
                at(j, i),
                at(j, i + 1),
                at(j + 1, i + 1),
                at(j + 1, i),
            ]);
            faces.push(face);
        }
    }

    let mesh = Mesh::new(vertices, faces)?;
    // The existing face evaluator rejects collapsed or ill-conditioned
    // polygons, nonplanarity, intersections and unrepresentable areas.
    mesh.surface_area()?;
    Ok(mesh)
}
