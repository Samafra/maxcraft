//! Conservative, orientation-independent framing of finite world bounds.
use crate::{ViewportError, ViewportResult};
use maxcraft_core::{Bounds, Vec3};

/// Avoid a zero-sized lens for point or very small bounds.
pub const MIN_FRAME_SPAN: f64 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    center: Vec3,
    span: f64,
}

impl Framing {
    /// Span is the world-space width of the shorter viewport dimension
    /// at the target plane, before subsequent zoom.
    pub fn new(center: Vec3, span: f64) -> ViewportResult<Self> {
        if !span.is_finite() || span < MIN_FRAME_SPAN {
            return Err(ViewportError::InvalidProjection);
        }
        Ok(Self { center, span })
    }

    /// Enclose the world AABB in a sphere. Four radii leave a conservative
    /// margin in orthographic and perspective views (vertical FOV <= 100
    /// degrees with distance derived from the target-plane span).
    /// The scale floor at large coordinates reduces cancellation when
    /// constructing the camera eye and view matrix.
    pub fn from_bounds(bounds: Bounds) -> ViewportResult<Self> {
        let center = bounds.center()?;
        let half = bounds.dimensions()?.try_scale(0.5)?;
        let radius = half.length()?;
        let magnitude = center.to_array().into_iter().map(f64::abs).fold(0.0, f64::max);
        Self::new(center, (4.0 * radius).max(MIN_FRAME_SPAN).max(magnitude * 1e-10))
    }

    pub const fn center(self) -> Vec3 { self.center }
    pub const fn span(self) -> f64 { self.span }
}
