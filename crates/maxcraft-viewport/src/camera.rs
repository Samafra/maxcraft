//! Camera basis, checked matrices and viewport-local pixel/point mapping.
use crate::{clip_segment, ClipPoint, ViewportError, ViewportResult};
use maxcraft_core::{Matrix4, Vec2, Vec3};
use std::f64::consts::PI;

/// Logical viewport dimensions; origin is its upper-left corner.
/// Device pixel ratio and the panel's window offset belong to the UI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportSize {
    width: f64,
    height: f64,
}

impl ViewportSize {
    pub fn new(width: f64, height: f64) -> ViewportResult<Self> {
        let aspect = width / height;
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0
            || !aspect.is_finite() || aspect <= 0.0
        {
            return Err(ViewportError::InvalidViewportSize);
        }
        Ok(Self { width, height })
    }

    pub const fn width(self) -> f64 { self.width }
    pub const fn height(self) -> f64 { self.height }
    pub fn aspect(self) -> f64 { self.width / self.height }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Vertical visible span in scene units; horizontal span follows aspect.
    Orthographic { height: f64 },
    /// Vertical field of view in radians, strictly between zero and pi.
    Perspective { fov_y: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    eye: Vec3,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
    projection: Projection,
    near: f64,
    far: f64,
    view: Matrix4,
}

impl Camera {
    pub fn look_at(
        eye: Vec3,
        target: Vec3,
        up_hint: Vec3,
        projection: Projection,
        near: f64,
        far: f64,
    ) -> ViewportResult<Self> {
        if !near.is_finite() || !far.is_finite() || near <= 0.0 || far <= near {
            return Err(ViewportError::InvalidDepthRange);
        }
        match projection {
            Projection::Orthographic { height } if height.is_finite() && height > 0.0 => {}
            Projection::Perspective { fov_y } if fov_y.is_finite() && fov_y > 0.0 && fov_y < PI => {}
            _ => return Err(ViewportError::InvalidProjection),
        }
        let offset = target.try_sub(eye)?;
        if offset == Vec3::ZERO || up_hint == Vec3::ZERO {
            return Err(ViewportError::DegenerateCamera);
        }
        let forward = offset.normalized()?;
        let right = forward.cross(up_hint.normalized()?)?;
        // Near-collinear direction/up hints are numerically unstable.
        if right.length()? <= 1e-12 {
            return Err(ViewportError::DegenerateCamera);
        }
        let right = right.normalized()?;
        let up = right.cross(forward)?.normalized()?;
        let back = forward.try_scale(-1.0)?;
        let row = |axis: Vec3| -> ViewportResult<[f64; 4]> {
            Ok([axis.x(), axis.y(), axis.z(), -axis.dot(eye)?])
        };
        let view = Matrix4::from_rows([row(right)?, row(up)?, row(back)?, [0.0, 0.0, 0.0, 1.0]])?;
        Ok(Self { eye, right, up, forward, projection, near, far, view })
    }

    pub const fn eye(self) -> Vec3 { self.eye }
    pub const fn right(self) -> Vec3 { self.right }
    pub const fn up(self) -> Vec3 { self.up }
    pub const fn forward(self) -> Vec3 { self.forward }
    pub const fn projection(self) -> Projection { self.projection }
    pub const fn near(self) -> f64 { self.near }
    pub const fn far(self) -> f64 { self.far }
    pub const fn view_matrix(self) -> Matrix4 { self.view }

    pub fn projection_matrix(self, size: ViewportSize) -> ViewportResult<Matrix4> {
        let delta = self.far - self.near;
        let depth_offset = 1.0 + 2.0 * (self.near / delta);
        let (sx, sy, sz, tz, last) = match self.projection {
            Projection::Orthographic { height } => {
                let sy = 2.0 / height;
                (sy / size.aspect(), sy, -2.0 / delta, -depth_offset, [0.0, 0.0, 0.0, 1.0])
            }
            Projection::Perspective { fov_y } => {
                let sy = 1.0 / (fov_y * 0.5).tan();
                (sy / size.aspect(), sy, -depth_offset, -2.0 * self.near * (self.far / delta), [0.0, 0.0, -1.0, 0.0])
            }
        };
        if ![sx, sy, sz, tz].iter().all(|v| v.is_finite() && *v != 0.0) {
            return Err(ViewportError::CoordinateRange);
        }
        // At extreme near/far ratios the perspective far plane can collapse
        // into the asymptote; reject an indistinguishable finite far plane.
        if matches!(self.projection, Projection::Perspective { .. }) && depth_offset == 1.0 {
            return Err(ViewportError::CoordinateRange);
        }
        Ok(Matrix4::from_rows([
            [sx, 0.0, 0.0, 0.0],
            [0.0, sy, 0.0, 0.0],
            [0.0, 0.0, sz, tz],
            last,
        ])?)
    }

    /// Build a consistent immutable snapshot for one viewport size.
    pub fn prepare(self, size: ViewportSize) -> ViewportResult<ViewProjection> {
        let projection = self.projection_matrix(size)?;
        let combined = projection.try_mul(self.view)?;
        let inverse = combined.inverse()?;
        Ok(ViewProjection { size, view: self.view, projection, combined, inverse })
    }
}

/// Viewport-local coordinates and normalized depth (near=0, far=1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenPoint {
    position: Vec2,
    depth: f64,
}

impl ScreenPoint {
    pub fn new(position: Vec2, depth: f64) -> ViewportResult<Self> {
        if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
            return Err(ViewportError::InvalidScreenPoint);
        }
        Ok(Self { position, depth })
    }

    pub const fn position(self) -> Vec2 { self.position }
    pub const fn depth(self) -> f64 { self.depth }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSegment {
    pub start: ScreenPoint,
    pub end: ScreenPoint,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRay {
    /// Point on the near plane, for both projection types.
    pub origin: Vec3,
    pub direction: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewProjection {
    size: ViewportSize,
    view: Matrix4,
    projection: Matrix4,
    combined: Matrix4,
    inverse: Matrix4,
}

impl ViewProjection {
    pub const fn size(self) -> ViewportSize { self.size }
    pub const fn view_matrix(self) -> Matrix4 { self.view }
    pub const fn projection_matrix(self) -> Matrix4 { self.projection }
    pub const fn view_projection_matrix(self) -> Matrix4 { self.combined }
    pub const fn inverse_view_projection_matrix(self) -> Matrix4 { self.inverse }

    /// Replace the post-optical screen transform, in logical viewport units.
    /// The optical view and projection matrices stay unchanged. Compose an
    /// affine NDC transform in homogeneous clip space BEFORE clipping: this
    /// is algebraically identical to scaling/translating after division,
    /// but also reveals geometry outside the original lateral frustum.
    /// Z and W are unchanged, preserving near/far and normalized depth.
    /// The effective combined matrix and inverse include the screen transform.
    pub fn with_screen_transform(self, scale: f64, offset: Vec2) -> ViewportResult<Self> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(ViewportError::InvalidProjection);
        }
        let tx = 2.0 * (offset.x() / self.size.width());
        let ty = -2.0 * (offset.y() / self.size.height());
        let screen = Matrix4::from_rows([
            [scale, 0.0, 0.0, tx],
            [0.0, scale, 0.0, ty],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])?;
        let combined = screen.try_mul(self.projection)?.try_mul(self.view)?;
        let inverse = combined.inverse()?;
        Ok(Self { combined, inverse, ..self })
    }

    pub fn world_to_view(self, point: Vec3) -> ViewportResult<Vec3> {
        Ok(self.view.transform_point(point)?)
    }

    /// Preserve w for clipping; Matrix4::transform_point would divide by w.
    pub fn world_to_clip(self, point: Vec3) -> ViewportResult<ClipPoint> {
        let v = [point.x(), point.y(), point.z(), 1.0];
        ClipPoint::from_array(self.combined.to_rows().map(|row| row.iter().zip(v).map(|(a,b)| a*b).sum()))
    }

    pub fn project(self, point: Vec3) -> ViewportResult<Option<ScreenPoint>> {
        let clip = self.world_to_clip(point)?;
        self.project_clip(clip)
    }

    pub fn project_clip(self, clip: ClipPoint) -> ViewportResult<Option<ScreenPoint>> {
        if !clip.is_inside() {
            return Ok(None);
        }
        self.to_screen(clip).map(Some)
    }

    pub(crate) fn to_screen(self, clip: ClipPoint) -> ViewportResult<ScreenPoint> {
        let [x,y,z,w] = clip.to_array();
        if w <= 0.0 {
            return Err(ViewportError::CoordinateRange);
        }
        let ndc = [x/w,y/w,z/w];
        // Clip interpolation can move a boundary by a few ulps. Only a
        // small normalized-coordinate tolerance is accepted; larger
        // violations are reported, never hidden by arbitrary clamping.
        if ndc.iter().any(|v| !v.is_finite() || v.abs() > 1.0 + 1e-10) {
            return Err(ViewportError::CoordinateRange);
        }
        let [x,y,z] = ndc.map(|v| v.clamp(-1.0,1.0));
        ScreenPoint::new(Vec2::new((x*0.5+0.5)*self.size.width, (0.5-y*0.5)*self.size.height)?, z*0.5+0.5)
    }

    /// Recovers a world point from a viewport-local coordinate and depth.
    /// Perspective depth is nonlinear; a screen point alone is ambiguous.
    pub fn unproject(self, point: ScreenPoint) -> ViewportResult<Vec3> {
        let p = point.position();
        if p.x() < 0.0 || p.x() > self.size.width || p.y() < 0.0 || p.y() > self.size.height {
            return Err(ViewportError::InvalidScreenPoint);
        }
        let ndc = Vec3::new(2.0*(p.x()/self.size.width)-1.0, 1.0-2.0*(p.y()/self.size.height), 2.0*point.depth()-1.0)?;
        Ok(self.inverse.transform_point(ndc)?)
    }

    /// Near-to-far ray with unit direction, useful for subsequent picking.
    pub fn screen_ray(self, position: Vec2) -> ViewportResult<ScreenRay> {
        let origin = self.unproject(ScreenPoint::new(position,0.0)?)?;
        let end = self.unproject(ScreenPoint::new(position,1.0)?)?;
        Ok(ScreenRay { origin, direction: end.try_sub(origin)?.normalized()? })
    }

    pub fn project_segment(self, start: Vec3, end: Vec3) -> ViewportResult<Option<ScreenSegment>> {
        self.project_clip_segment(self.world_to_clip(start)?, self.world_to_clip(end)?)
    }

    pub fn project_clip_segment(self, start: ClipPoint, end: ClipPoint) -> ViewportResult<Option<ScreenSegment>> {
        let Some([a,b]) = clip_segment(start,end)? else { return Ok(None); };
        Ok(Some(ScreenSegment { start: self.to_screen(a)?, end: self.to_screen(b)? }))
    }
}
