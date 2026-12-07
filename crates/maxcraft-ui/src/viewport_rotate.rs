//! Rotation gesture math shared with the real transform preview.
//! Accumulate signed increments, then apply one quaternion to the original
//! orientation. No scene mutations or incremental quaternion drift.
use maxcraft_core::Vec2;
use maxcraft_viewport::{rotation_delta, GizmoAxis, GizmoFrame, GizmoHandle, ProjectedGizmo, ViewProjection, ViewportError, ViewportResult};

const MIN_PLANE_COS: f64 = 0.15;
const MIN_RADIUS: f64 = 2.0;
const ANGLE_EPS: f64 = 1e-10;

enum Solver {
    Plane,
    // At shallow viewing angles a plane intersection is ill-conditioned.
    // Freeze the positive tangent of the nearest projected ring chord.
    Tangent { direction: Vec2, pixels: f64 },
}

pub(crate) struct Rotation {
    view: ViewProjection,
    frame: GizmoFrame,
    axis: GizmoAxis,
    center: Vec2,
    solver: Solver,
    last: Vec2,
    angle: f64,
    failed: bool,
}

impl Rotation {
    pub(crate) fn new(view: ViewProjection,frame: GizmoFrame,axis: GizmoAxis,start: Vec2,
        gizmo: &ProjectedGizmo,pixels: f64) -> ViewportResult<Option<Self>> {
        let center = gizmo.pivot().position();
        let ray = view.ray_query(start)?;
        let facing = frame.axis(axis).dot(ray.direction())?.abs();
        let solver = if facing >= MIN_PLANE_COS && start.distance(center)? >= MIN_RADIUS
            && rotation_delta(view,frame,axis,start,start)?.is_some() {
            Solver::Plane
        } else {
            // Ordered chords follow positive world rotation. For overlapping
            // front/back chords prefer the nearer depth at equal distance.
            let mut best: Option<(f64,f64,Vec2)> = None;
            for line in gizmo.segments().iter().filter(|line|line.handle == GizmoHandle::Ring(axis)) {
                let a = line.segment.start.position();
                let b = line.segment.end.position();
                let edge = b.try_sub(a)?;
                let length = edge.length()?;
                if length < 1e-8 { continue; }
                let unit = edge.try_div(length)?;
                let t = start.try_sub(a)?.dot(unit)?.clamp(0.0,length);
                let distance = start.distance(a.try_add(unit.try_scale(t)?)?)?;
                let depth = line.segment.start.depth() + (t/length)*(line.segment.end.depth()-line.segment.start.depth());
                if best.is_none_or(|(d,z,_)| distance < d-1e-8 || ((distance-d).abs() <= 1e-8 && depth < z)) {
                    best = Some((distance,depth,unit));
                }
            }
            let Some((_,_,direction)) = best else { return Ok(None); };
            if !pixels.is_finite() || pixels <= 0.0 { return Err(ViewportError::CoordinateRange); }
            Solver::Tangent { direction,pixels }
        };
        Ok(Some(Self { view,frame,axis,center,solver,last:start,angle:0.0,failed:false }))
    }

    /// The caller feeds every available pointer sample in temporal order.
    /// No sampled method can infer an unobserved rotation of half a turn
    /// or more between samples. Reject the exactly ambiguous half-turn.
    pub(crate) fn sample(&mut self,end: Vec2) -> ViewportResult<Option<f64>> {
        if self.failed { return Ok(None); }
        let size = self.view.size();
        if end.x()<0.0 || end.y()<0.0 || end.x()>size.width() || end.y()>size.height() {
            self.failed = true;
            return Ok(None);
        }
        let step = match self.solver {
            Solver::Plane => {
                if end.distance(self.center)? < MIN_RADIUS {
                    self.failed = true;
                    return Ok(None);
                }
                let ray = self.view.ray_query(end)?;
                if self.frame.axis(self.axis).dot(ray.direction())?.abs() < MIN_PLANE_COS {
                    self.failed = true;
                    return Ok(None);
                }
                let Some(step) = rotation_delta(self.view,self.frame,self.axis,self.last,end)? else {
                    self.failed = true;
                    return Ok(None);
                };
                if (step.abs()-std::f64::consts::PI).abs() <= ANGLE_EPS {
                    self.failed = true;
                    return Ok(None);
                }
                step
            }
            Solver::Tangent {direction,pixels} => end.try_sub(self.last)?.dot(direction)?/pixels,
        };
        let next = self.angle+step;
        if !next.is_finite() { self.failed = true; return Err(ViewportError::CoordinateRange); }
        self.angle = next;
        self.last = end;
        Ok(Some(next))
    }

    pub(crate) fn angle(&self) -> Option<f64> { (!self.failed).then_some(self.angle) }
    pub(crate) fn invalidate(&mut self) { self.failed = true; }
}

/// Equivalent full turns must preserve the exact baseline quaternion so
/// a 360-degree gesture does not invalidate Redo or create a history entry.
pub(crate) fn reduced_angle(angle:f64) -> f64 {
    let tau = std::f64::consts::TAU;
    let reduced = angle%tau;
    let principal = if reduced > std::f64::consts::PI {reduced-tau}
        else if reduced < -std::f64::consts::PI {reduced+tau} else {reduced};
    if principal.abs() <= ANGLE_EPS {0.0} else {principal}
}
