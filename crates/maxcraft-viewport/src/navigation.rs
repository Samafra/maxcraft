//! Camera navigation in world coordinates, independent of input devices.
use crate::{Camera, Projection, ViewportError, ViewportResult, ViewportSize};
use maxcraft_core::{Vec2, Vec3};

/// Convert a screen displacement into a world-space displacement on the
/// plane through target perpendicular to the optical axis. Screen Y is down.
/// This is exact on that plane, not at every depth in perspective.
pub fn target_plane_offset(camera: Camera, size: ViewportSize, target: Vec3, delta: Vec2) -> ViewportResult<Vec3> {
    let height = match camera.projection() {
        Projection::Orthographic { height } => height,
        Projection::Perspective { fov_y } => {
            let depth = target.try_sub(camera.eye())?.dot(camera.forward())?;
            if depth <= 0.0 {
                return Err(ViewportError::InvalidProjection);
            }
            2.0 * depth * (fov_y * 0.5).tan()
        }
    };
    let units = height / size.height();
    if !units.is_finite() || units <= 0.0 {
        return Err(ViewportError::CoordinateRange);
    }
    Ok(camera.right().try_scale(delta.x() * units)?
        .try_add(camera.up().try_scale(-delta.y() * units)?)?)
}

/// Rotate an eye-from-target direction in world azimuth/elevation. Preserve
/// the target independently; clamp elevation short of the Z poles to keep
/// the Z-up look-at basis valid. Positive elevation raises the eye.
pub fn orbit_direction(direction: Vec3, azimuth: f64, elevation: f64) -> ViewportResult<Vec3> {
    if !azimuth.is_finite() || !elevation.is_finite() {
        return Err(ViewportError::CoordinateRange);
    }
    let [x, y, z] = direction.normalized()?.to_array();
    let horizontal = x.hypot(y);
    let yaw = if horizontal < 1e-12 { -std::f64::consts::FRAC_PI_2 } else { y.atan2(x) };
    let yaw = (yaw + azimuth).rem_euclid(std::f64::consts::TAU);
    let limit = 89.5_f64.to_radians();
    let pitch = (z.atan2(horizontal) + elevation).clamp(-limit, limit);
    let (sin, cos) = yaw.sin_cos();
    let (z, radial) = pitch.sin_cos();
    Ok(Vec3::new(radial * cos, radial * sin, z)?.normalized()?)
}
