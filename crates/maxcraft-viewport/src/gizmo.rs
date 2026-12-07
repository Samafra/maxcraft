//! Read-only transform-gizmo geometry and drag math. No GUI or scene
//! history dependencies. All positions use viewport-local logical pixels.
use crate::{ScreenPoint, ScreenSegment, ViewProjection, ViewportError, ViewportResult};
use maxcraft_core::{Vec2, Vec3};

const BASIS_EPS: f64 = 1e-8;
const PARALLEL_EPS: f64 = 1e-6;
const MIN_SCREEN_SPAN: f64 = 1.0;
pub const GIZMO_RING_SEGMENTS: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GizmoAxis { X, Y, Z }

impl GizmoAxis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    const fn index(self) -> usize {
        match self { Self::X => 0, Self::Y => 1, Self::Z => 2 }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GizmoPlane { XY, XZ, YZ }

impl GizmoPlane {
    pub const ALL: [Self; 3] = [Self::XY, Self::XZ, Self::YZ];

    pub const fn axes(self) -> [GizmoAxis; 2] {
        use GizmoAxis::{X,Y,Z};
        match self { Self::XY => [X,Y], Self::XZ => [X,Z], Self::YZ => [Y,Z] }
    }

    pub const fn normal_axis(self) -> GizmoAxis {
        match self { Self::XY => GizmoAxis::Z, Self::XZ => GizmoAxis::Y, Self::YZ => GizmoAxis::X }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GizmoMode { Move, Rotate, Scale }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GizmoHandle {
    Axis(GizmoAxis),
    Plane(GizmoPlane),
    Ring(GizmoAxis),
    Uniform,
}

/// A pivot and right-handed orthonormal reference basis in world space.
/// Scaled direction inputs are accepted, but shear, reflection and nearly
/// parallel basis axes are rejected rather than silently orthogonalized.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoFrame {
    pivot: Vec3,
    axes: [Vec3; 3],
    rotation_only: bool,
}

impl GizmoFrame {
    pub const fn world(pivot: Vec3) -> Self {
        Self { pivot, axes: [Vec3::X,Vec3::Y,Vec3::Z], rotation_only:false }
    }

    pub fn new(pivot: Vec3, x: Vec3, y: Vec3, z: Vec3) -> ViewportResult<Self> {
        let (x,y,z) = (x.normalized()?, y.normalized()?, z.normalized()?);
        if x.dot(y)?.abs() > BASIS_EPS || x.dot(z)?.abs() > BASIS_EPS
            || y.dot(z)?.abs() > BASIS_EPS || x.cross(y)?.distance(z)? > BASIS_EPS {
            return Err(ViewportError::CoordinateRange);
        }
        Ok(Self { pivot, axes: [x,y,z], rotation_only:false })
    }

    /// Euler gimbal axes are independent unit rotation normals, not a
    /// translation/scale basis. Coincident normals at gimbal lock are
    /// valid; projection must never use these axes for Move or Scale.
    pub fn rotation_axes(pivot:Vec3,axes:[Vec3;3]) -> ViewportResult<Self> {
        let [x,y,z]=axes;
        Ok(Self {pivot,axes:[x.normalized()?,y.normalized()?,z.normalized()?],rotation_only:true})
    }

    pub const fn with_pivot(self,pivot:Vec3) -> Self { Self {pivot,..self} }
    pub const fn pivot(self) -> Vec3 { self.pivot }
    pub const fn axis(self, axis: GizmoAxis) -> Vec3 { self.axes[axis.index()] }

    fn ring_basis(self, axis: GizmoAxis) -> ViewportResult<[Vec3;2]> {
        use GizmoAxis::{X,Y,Z};
        if self.rotation_only {
            let normal=self.axis(axis);
            let seed=if normal.dot(Vec3::X)?.abs()<0.8 {Vec3::X} else {Vec3::Y};
            let u=seed.try_sub(normal.try_scale(seed.dot(normal)?)?)?.normalized()?;
            return Ok([u,normal.cross(u)?.normalized()?]);
        }
        Ok(match axis {
            X => [self.axis(Y),self.axis(Z)],
            Y => [self.axis(Z),self.axis(X)],
            Z => [self.axis(X),self.axis(Y)],
        })
    }
}

/// A finite visible part of an axis or ring. Draw and hit-test the same
/// geometry, so a clipped segment cannot be picked outside the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoSegment {
    pub handle: GizmoHandle,
    pub segment: ScreenSegment,
}

/// Fully visible, nondegenerate projected quadrilateral for a plane handle.
/// Partially clipped plane handles are intentionally omitted for now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoQuad {
    pub plane: GizmoPlane,
    pub corners: [ScreenPoint;4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoHit {
    pub handle: GizmoHandle,
    pub distance: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedGizmo {
    view: ViewProjection,
    uniform: bool,
    pivot: ScreenPoint,
    world_length: f64,
    segments: Vec<GizmoSegment>,
    planes: Vec<GizmoQuad>,
}

impl ProjectedGizmo {
    pub const fn pivot(&self) -> ScreenPoint { self.pivot }
    pub const fn world_length(&self) -> f64 { self.world_length }
    pub fn segments(&self) -> &[GizmoSegment] { &self.segments }
    pub fn planes(&self) -> &[GizmoQuad] { &self.planes }
    /// Scale exposes a uniform handle centered on the pivot.
    pub const fn uniform_center(&self) -> Option<ScreenPoint> {
        if self.uniform { Some(self.pivot) } else { None }
    }

    /// Remove unsupported controls from BOTH rendering and picking. A UI
    /// can use this to prevent interactions that its transform model
    /// cannot express, without altering the underlying projection math.
    pub fn retain_handles(&mut self, mut allowed: impl FnMut(GizmoHandle) -> bool) {
        self.uniform = self.uniform && allowed(GizmoHandle::Uniform);
        self.segments.retain(|line| allowed(line.handle));
        self.planes.retain(|quad| allowed(GizmoHandle::Plane(quad.plane)));
    }

    /// Priority: uniform center, then plane interior, then nearest visible
    /// axis/ring segment. Exact distance ties keep stable insertion order.
    /// The caller chooses a hit radius in logical pixels.
    pub fn hit_test(&self, cursor: Vec2, tolerance: f64) -> ViewportResult<Option<GizmoHit>> {
        if !tolerance.is_finite() || tolerance <= 0.0 { return Err(ViewportError::CoordinateRange); }
        let size = self.view.size();
        if cursor.x() < 0.0 || cursor.y() < 0.0 || cursor.x() > size.width() || cursor.y() > size.height() {
            return Ok(None);
        }
        if let Some(center) = self.uniform_center() {
            let distance = cursor.distance(center.position())?;
            if distance <= tolerance { return Ok(Some(GizmoHit { handle: GizmoHandle::Uniform, distance })); }
        }
        for quad in &self.planes {
            if inside_quad(cursor,quad.corners.map(ScreenPoint::position))? {
                return Ok(Some(GizmoHit { handle: GizmoHandle::Plane(quad.plane),distance:0.0 }));
            }
        }
        let mut best: Option<GizmoHit> = None;
        for line in &self.segments {
            let distance = segment_distance(cursor,line.segment.start.position(),line.segment.end.position())?;
            if distance <= tolerance && best.is_none_or(|hit| distance < hit.distance) {
                best = Some(GizmoHit { handle:line.handle,distance });
            }
        }
        Ok(best)
    }
}

/// World length corresponding to a logical-pixel span in the camera plane
/// at the pivot depth. Works with perspective, orthographic and the existing
/// post-optical screen transform. Foreshortened axes retain their real 3D
/// orientation; their projected lengths are not independently stretched.
pub fn gizmo_world_length(view: ViewProjection, pivot: Vec3, pixels: f64) -> ViewportResult<Option<f64>> {
    if !pixels.is_finite() || pixels <= 0.0 { return Err(ViewportError::CoordinateRange); }
    let Some(center) = view.project(pivot)? else { return Ok(None); };
    let p = center.position();
    let width = view.size().width();
    let step = (width*0.5).min(1.0);
    if step <= 0.0 { return Err(ViewportError::CoordinateRange); }
    let x = if p.x() <= width*0.5 { p.x()+step } else { p.x()-step };
    let other = view.unproject(ScreenPoint::new(Vec2::new(x,p.y())?,center.depth())?)?;
    let origin = view.unproject(center)?;
    let length = origin.distance(other)? * (pixels / step);
    if !length.is_finite() || length <= 0.0 { return Err(ViewportError::CoordinateRange); }
    Ok(Some(length))
}

fn segment_distance(p: Vec2,a: Vec2,b: Vec2) -> ViewportResult<f64> {
    let edge = b.try_sub(a)?;
    let length = edge.length()?;
    if length == 0.0 { return Ok(p.distance(a)?); }
    let unit = edge.try_div(length)?;
    let t = p.try_sub(a)?.dot(unit)?.clamp(0.0,length);
    Ok(p.distance(a.try_add(unit.try_scale(t)?)?)?)
}

fn quad_area(corners: [Vec2;4]) -> ViewportResult<f64> {
    // Triangle fan about the first vertex avoids a large screen-origin term.
    let a = corners[1].try_sub(corners[0])?;
    let b = corners[2].try_sub(corners[0])?;
    let c = corners[3].try_sub(corners[0])?;
    let area = (a.perp_dot(b)? + b.perp_dot(c)?) * 0.5;
    if !area.is_finite() { return Err(ViewportError::CoordinateRange); }
    Ok(area)
}

fn inside_quad(p: Vec2,corners: [Vec2;4]) -> ViewportResult<bool> {
    let area = quad_area(corners)?;
    if area.abs() < MIN_SCREEN_SPAN { return Ok(false); }
    for (&a,&b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let side = b.try_sub(a)?.perp_dot(p.try_sub(a)?)?;
        if (area > 0.0 && side < 0.0) || (area < 0.0 && side > 0.0) { return Ok(false); }
    }
    Ok(true)
}

/// Project the shared geometric skeleton. Axis and ring lines are clipped
/// against all six frustum planes. The pivot itself must be visible.
pub fn project_gizmo(view: ViewProjection, frame: GizmoFrame, mode: GizmoMode, pixels: f64) -> ViewportResult<Option<ProjectedGizmo>> {
    project_gizmo_with_factors(view,frame,mode,pixels,[1.0;3])
}

/// Visual feedback for a captured Scale gesture, using the same frustum
/// clipping as the unscaled skeleton. The UI keeps press hit testing
/// anchored to the original geometry; this projection is display-only.
pub fn project_scale_feedback(view:ViewProjection,frame:GizmoFrame,pixels:f64,factors:[f64;3]) -> ViewportResult<Option<ProjectedGizmo>> {
    if factors.iter().any(|f|!f.is_finite() || *f<=0.0) {
        return Err(ViewportError::CoordinateRange);
    }
    project_gizmo_with_factors(view,frame,GizmoMode::Scale,pixels,factors)
}

fn project_gizmo_with_factors(view:ViewProjection,frame:GizmoFrame,mode:GizmoMode,pixels:f64,factors:[f64;3]) -> ViewportResult<Option<ProjectedGizmo>> {
    if frame.rotation_only && mode!=GizmoMode::Rotate {return Err(ViewportError::CoordinateRange);}
    let Some(world_length) = gizmo_world_length(view,frame.pivot(),pixels)? else { return Ok(None); };
    let Some(pivot) = view.project(frame.pivot())? else { return Ok(None); };
    let mut segments = Vec::new();
    let mut planes = Vec::new();
    let mut add = |handle,a,b| -> ViewportResult<()> {
        if let Some(segment) = view.project_segment(a,b)? {
            let span = segment.start.position().distance(segment.end.position())?;
            // Keep short ring chords so small rings are not perforated.
            // A collapsed axis, in contrast, is not a useful line handle.
            let visible = match handle {
                GizmoHandle::Ring(_) => span > 1e-10,
                _ => span >= MIN_SCREEN_SPAN,
            };
            if visible {
                segments.push(GizmoSegment { handle,segment });
            }
        }
        Ok(())
    };
    if mode == GizmoMode::Rotate {
        for axis in GizmoAxis::ALL {
            let [u,v] = frame.ring_basis(axis)?;
            let point = |index:usize| -> ViewportResult<Vec3> {
                let angle = std::f64::consts::TAU * (index%GIZMO_RING_SEGMENTS) as f64 / GIZMO_RING_SEGMENTS as f64;
                let (sin,cos) = angle.sin_cos();
                Ok(frame.pivot().try_add(u.try_scale(cos*world_length)?)?.try_add(v.try_scale(sin*world_length)?)?)
            };
            for i in 0..GIZMO_RING_SEGMENTS {
                add(GizmoHandle::Ring(axis),point(i)?,point(i+1)?)?;
            }
        }
    } else {
        for axis in GizmoAxis::ALL {
            let end = frame.pivot().try_add(frame.axis(axis).try_scale(world_length*factors[axis.index()])?)?;
            add(GizmoHandle::Axis(axis),frame.pivot(),end)?;
        }
        for plane in GizmoPlane::ALL {
            let [axis_a,axis_b] = plane.axes();
            let [a,b] = [frame.axis(axis_a),frame.axis(axis_b)];
            let point = |u:f64,v:f64| -> ViewportResult<Option<ScreenPoint>> {
                let p = frame.pivot().try_add(a.try_scale(u*world_length*factors[axis_a.index()])?)?
                    .try_add(b.try_scale(v*world_length*factors[axis_b.index()])?)?;
                view.project(p)
            };
            if let (Some(a),Some(b),Some(c),Some(d)) = (point(0.20,0.20)?,point(0.40,0.20)?,point(0.40,0.40)?,point(0.20,0.40)?) {
                let corners = [a,b,c,d];
                if quad_area(corners.map(ScreenPoint::position))?.abs() >= MIN_SCREEN_SPAN {
                    planes.push(GizmoQuad {plane,corners});
                }
            }
        }
    }
    Ok(Some(ProjectedGizmo { view,uniform:mode==GizmoMode::Scale,pivot,world_length,segments,planes }))
}

/// Solve the nearest points on a finite screen ray and an infinite gizmo
/// axis. A near-parallel ray or a closest point beyond the ray is unusable.
pub fn axis_parameter(view: ViewProjection, frame: GizmoFrame, axis: GizmoAxis, cursor: Vec2) -> ViewportResult<Option<f64>> {
    if frame.rotation_only {return Err(ViewportError::CoordinateRange);}
    let ray = view.ray_query(cursor)?;
    let a = frame.axis(axis);
    let d = ray.direction();
    let w = ray.origin().try_sub(frame.pivot())?;
    let c = a.dot(d)?;
    let sin = a.cross(d)?.length()?;
    if sin <= PARALLEL_EPS { return Ok(None); }
    let along = (w.dot(a)? - c*w.dot(d)?) / (sin*sin);
    let t = c*along - w.dot(d)?;
    if !along.is_finite() || !t.is_finite() { return Err(ViewportError::CoordinateRange); }
    if t < 0.0 || t > ray.max_distance() { return Ok(None); }
    Ok(Some(along))
}

/// Signed world-space displacement along a reference axis, from a frozen
/// press snapshot to a current pointer. No incremental scene mutation.
pub fn axis_delta(view: ViewProjection,frame: GizmoFrame,axis: GizmoAxis,start: Vec2,end: Vec2) -> ViewportResult<Option<Vec3>> {
    let (Some(a),Some(b)) = (axis_parameter(view,frame,axis,start)?,axis_parameter(view,frame,axis,end)?) else { return Ok(None); };
    Ok(Some(frame.axis(axis).try_scale(b-a)?))
}

fn plane_point(view: ViewProjection,pivot: Vec3,normal: Vec3,cursor: Vec2) -> ViewportResult<Option<Vec3>> {
    let ray = view.ray_query(cursor)?;
    let denominator = normal.dot(ray.direction())?;
    if denominator.abs() <= PARALLEL_EPS { return Ok(None); }
    let t = pivot.try_sub(ray.origin())?.dot(normal)? / denominator;
    if !t.is_finite() { return Err(ViewportError::CoordinateRange); }
    if t < 0.0 || t > ray.max_distance() { return Ok(None); }
    Ok(Some(ray.point_at(t)?))
}

/// Translation in the selected reference plane, with its normal component
/// explicitly removed to suppress numerical drift.
pub fn plane_delta(view: ViewProjection,frame: GizmoFrame,plane: GizmoPlane,start: Vec2,end: Vec2) -> ViewportResult<Option<Vec3>> {
    if frame.rotation_only {return Err(ViewportError::CoordinateRange);}
    let normal = frame.axis(plane.normal_axis());
    let (Some(a),Some(b)) = (plane_point(view,frame.pivot(),normal,start)?,plane_point(view,frame.pivot(),normal,end)?) else { return Ok(None); };
    let delta = b.try_sub(a)?;
    Ok(Some(delta.try_sub(normal.try_scale(delta.dot(normal)?)?)?))
}

/// Principal signed angle in [-pi,pi] about a world-space reference axis.
/// Multi-turn accumulation and edge-on screen fallback belong to later UI
/// integration, not this stateless solver.
pub fn rotation_delta(view: ViewProjection,frame: GizmoFrame,axis: GizmoAxis,start: Vec2,end: Vec2) -> ViewportResult<Option<f64>> {
    let normal = frame.axis(axis);
    let (Some(a),Some(b)) = (plane_point(view,frame.pivot(),normal,start)?,plane_point(view,frame.pivot(),normal,end)?) else { return Ok(None); };
    let a = a.try_sub(frame.pivot())?;
    let b = b.try_sub(frame.pivot())?;
    if a.length()? <= 1e-10 || b.length()? <= 1e-10 { return Ok(None); }
    let (a,b) = (a.normalized()?,b.normalized()?);
    Ok(Some(normal.dot(a.cross(b)?)?.atan2(a.dot(b)?)))
}

/// Positive scale ratio along an axis. A singular or sign-changing drag is
/// rejected; negative/mirrored scale policy will be decided in Scale Gizmo.
pub fn axis_scale_factor(view: ViewProjection,frame: GizmoFrame,axis: GizmoAxis,start: Vec2,end: Vec2) -> ViewportResult<Option<f64>> {
    let (Some(a),Some(b)) = (axis_parameter(view,frame,axis,start)?,axis_parameter(view,frame,axis,end)?) else { return Ok(None); };
    if a.abs() <= 1e-10 { return Ok(None); }
    let factor = b/a;
    if !factor.is_finite() || factor <= 0.0 { return Ok(None); }
    Ok(Some(factor))
}

/// Positive radial scale ratio in logical pixels about the projected pivot.
/// A press at the pivot or a zero target radius is singular.
pub fn uniform_scale_factor(pivot: Vec2,start: Vec2,end: Vec2) -> ViewportResult<Option<f64>> {
    let a = start.distance(pivot)?;
    let b = end.distance(pivot)?;
    if a <= 1e-10 || b <= 1e-10 { return Ok(None); }
    let factor = b/a;
    if !factor.is_finite() || factor <= 0.0 { return Ok(None); }
    Ok(Some(factor))
}
