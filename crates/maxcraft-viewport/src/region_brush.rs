//! CPU-only continuous circular brush selection, independent of the GUI.
use crate::{project_surface, project_wireframe, ViewProjection, ViewportError, ViewportResult, ViewportSize, MAX_SURFACE_VERTICES};
use maxcraft_core::{Matrix4, Vec2};
use maxcraft_geometry::Mesh;

pub const MAX_BRUSH_POINTS: usize = 4096;
pub const MAX_BRUSH_WORK: usize = 128_000_000;
type Point = [f64; 2];

fn sub(a: Point, b: Point) -> Point { [a[0]-b[0],a[1]-b[1]] }
fn dot(a: Point, b: Point) -> f64 { a[0]*b[0]+a[1]*b[1] }
fn cross(a: Point,b: Point,c: Point) -> f64 {
    let u = sub(b,a);
    let v = sub(c,a);
    u[0]*v[1]-u[1]*v[0]
}
fn length(a: Point) -> f64 { a[0].hypot(a[1]) }
fn on_segment(a: Point,b: Point,p: Point) -> bool {
    cross(a,b,p) == 0.0 && (0..2).all(|i| p[i]>=a[i].min(b[i]) && p[i]<=a[i].max(b[i]))
}
fn opposite(a:f64,b:f64) -> bool { (a<0.0 && b>0.0)||(a>0.0 && b<0.0) }
fn segments_intersect(a:Point,b:Point,c:Point,d:Point) -> bool {
    (opposite(cross(a,b,c),cross(a,b,d)) && opposite(cross(c,d,a),cross(c,d,b)))
        || on_segment(a,b,c)||on_segment(a,b,d)||on_segment(c,d,a)||on_segment(c,d,b)
}
fn distance_to_segment(p:Point,a:Point,b:Point) -> f64 {
    let delta = sub(b,a);
    let span = length(delta);
    if span == 0.0 { return length(sub(p,a)); }
    let unit = [delta[0]/span,delta[1]/span];
    let offset = sub(p,a);
    let t = dot(offset,unit).clamp(0.0,span);
    length([offset[0]-t*unit[0],offset[1]-t*unit[1]])
}
fn edges(points:&[Point]) -> impl Iterator<Item=(Point,Point)>+'_ {
    points.iter().copied().zip(points.iter().copied().cycle().skip(1))
}

/// A swept disk along a finite, bounded polyline in logical pixels.
/// The common scale preserves circles in non-square viewports.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionBrush {
    points: Vec<Point>,
    radius: f64,
    scale: f64,
    size: ViewportSize,
}

impl SelectionBrush {
    pub fn new(points:&[Vec2],radius:f64,size:ViewportSize) -> ViewportResult<Self> {
        if points.len()>MAX_BRUSH_POINTS { return Err(ViewportError::WorkLimitExceeded); }
        if points.is_empty() || !radius.is_finite() || radius<=0.0 { return Err(ViewportError::CoordinateRange); }
        let scale = size.width().max(size.height()).max(radius);
        let mut normalized = Vec::new();
        normalized.try_reserve_exact(points.len()).map_err(|_| ViewportError::AllocationFailed)?;
        for p in points {
            if p.x()<0.0 || p.y()<0.0 || p.x()>size.width() || p.y()>size.height() {
                return Err(ViewportError::CoordinateRange);
            }
            let point = [p.x()/scale,p.y()/scale];
            if normalized.last()!=Some(&point) { normalized.push(point); }
        }
        Ok(Self { points:normalized,radius:radius/scale,scale,size })
    }

    pub fn segment_count(&self) -> usize { self.points.len().saturating_sub(1).max(1) }

    fn normalize(&self,p:Vec2) -> Point { [p.x()/self.scale,p.y()/self.scale] }

    // One point is a valid stationary dab. Otherwise do not join the
    // endpoints: unlike Lasso a brush stroke is an open polyline.
    fn segments(&self) -> impl Iterator<Item=(Point,Point)>+'_ {
        let single = (self.points.len()==1).then(|| (self.points[0],self.points[0]));
        single.into_iter().chain(self.points.windows(2).map(|p|(p[0],p[1])))
    }

    fn crosses(&self,shape:&[Point]) -> bool {
        self.segments().any(|(a,b)| capsule_intersects(a,b,self.radius,shape))
    }

    fn encompasses(&self,vertices:&[Point]) -> bool {
        self.segments().any(|(a,b)| disk_can_encompass(a,b,self.radius,vertices))
    }
}

// Crossing: distance between the centerline and a closed triangle/edge.
// Include interior contact and endpoint/edge distance, not just vertices.
fn capsule_intersects(a:Point,b:Point,radius:f64,shape:&[Point]) -> bool {
    if shape.iter().any(|&p| distance_to_segment(p,a,b)<=radius) { return true; }
    if edges(shape).any(|(u,v)| segments_intersect(a,b,u,v)
        || distance_to_segment(a,u,v)<=radius || distance_to_segment(b,u,v)<=radius) { return true; }
    if let [u,v,w] = shape {
        let area = cross(*u,*v,*w);
        if area!=0.0 {
            return [a,b].iter().any(|&p| edges(shape).all(|(x,y)| {
                let side=cross(x,y,p);
                if area>0.0 {side>=0.0} else {side<=0.0}
            }));
        }
    }
    false
}

// Window: intersect the intervals of center positions that place each
// vertex within the SAME disk. Covering vertices in different positions
// is not sufficient. Convexity of the disk then contains the whole mesh.
fn disk_can_encompass(a:Point,b:Point,radius:f64,vertices:&[Point]) -> bool {
    let delta=sub(b,a);
    let span=length(delta);
    if span==0.0 { return vertices.iter().all(|&p| length(sub(p,a))<=radius); }
    let unit=[delta[0]/span,delta[1]/span];
    let (mut lo,mut hi)=(0.0_f64,span);
    for &p in vertices {
        let offset=sub(p,a);
        let along=dot(offset,unit);
        let perpendicular=(offset[0]*unit[1]-offset[1]*unit[0]).abs();
        if perpendicular>radius { return false; }
        let reach=((radius-perpendicular)*(radius+perpendicular)).max(0.0).sqrt();
        lo=lo.max(along-reach);
        hi=hi.min(along+reach);
        if lo>hi { return false; }
    }
    true
}

/// Read-only bounded brush query. Crossing uses clipped real surfaces
/// and edges; Window requires all original vertices inside the frustum
/// and one common brush position. Occlusion is intentionally irrelevant.
pub fn brush_matches(mesh:&Mesh,model:Matrix4,view:ViewProjection,brush:&SelectionBrush,crossing:bool) -> ViewportResult<bool> {
    if brush.size!=view.size() { return Err(ViewportError::CoordinateRange); }
    if !model.is_affine() { return Err(ViewportError::NonAffineModel); }
    if mesh.vertex_count()>MAX_SURFACE_VERTICES { return Err(ViewportError::WorkLimitExceeded); }
    if mesh.face_count()==0 { return Ok(false); }
    let corners=mesh.faces().iter().try_fold(0_usize,|sum,face|sum.checked_add(face.len())).ok_or(ViewportError::WorkLimitExceeded)?;
    let work=corners.checked_mul(32).and_then(|n|n.checked_add(mesh.vertex_count()))
        .and_then(|n|n.checked_mul(brush.segment_count())).ok_or(ViewportError::WorkLimitExceeded)?;
    if work>MAX_BRUSH_WORK { return Err(ViewportError::WorkLimitExceeded); }
    if !crossing {
        let mut vertices=Vec::new();
        vertices.try_reserve_exact(mesh.vertex_count()).map_err(|_|ViewportError::AllocationFailed)?;
        for &vertex in mesh.vertices() {
            let Some(point)=view.project(model.transform_point(vertex)?)? else { return Ok(false); };
            vertices.push(brush.normalize(point.position()));
        }
        return Ok(brush.encompasses(&vertices));
    }
    let triangles=project_surface(mesh,model,view)?;
    if triangles.iter().any(|surface| {
        let points=surface.triangle.vertices().map(|vertex|brush.normalize(vertex.point().position()));
        brush.crosses(&points)
    }) { return Ok(true); }
    let edges=project_wireframe(mesh,model,view)?;
    Ok(edges.iter().any(|edge|brush.crosses(&[
        brush.normalize(edge.segment.start.position()),brush.normalize(edge.segment.end.position()),
    ])))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paint_brush_crossing_covers_fast_segments_and_face_interiors() {
        assert!(capsule_intersects([0.,0.],[10.,0.],1.,&[[5.,0.5],[5.,2.]]));
        assert!(capsule_intersects([0.,0.],[10.,0.],1.,&[[5.,1.],[5.,2.]]));
        assert!(!capsule_intersects([0.,0.],[10.,0.],1.,&[[5.,1.1],[5.,2.]]));
        assert!(capsule_intersects([5.,5.],[5.,5.],0.1,&[[0.,0.],[10.,0.],[5.,10.]]));
        assert!(capsule_intersects([0.,0.],[10.,0.],0.1,&[[5.,-2.],[5.,2.]]));
        assert!(!capsule_intersects([0.,0.],[10.,0.],1.,&[[11.,1.],[12.,1.]]));
    }

    #[test]
    fn paint_brush_window_requires_one_common_disk_position() {
        assert!(disk_can_encompass([0.,0.],[10.,0.],1.,&[[4.,0.],[6.,0.]]));
        assert!(!disk_can_encompass([0.,0.],[10.,0.],1.,&[[2.,0.],[8.,0.]]));
        assert!(disk_can_encompass([0.,0.],[10.,0.],1.,&[[5.,1.],[5.,-1.]]));
        assert!(!disk_can_encompass([0.,0.],[10.,0.],1.,&[[5.,1.1]]));
        assert!(disk_can_encompass([5.,0.],[5.,0.],1.,&[[4.,0.],[6.,0.]]));
        assert!(!disk_can_encompass([0.,0.],[1.,0.],1.,&[[3.,0.]]));
    }

    #[test]
    fn paint_brush_validates_path_and_does_not_close_stroke() {
        let size=ViewportSize::new(100.,100.).unwrap();
        let p=|x,y|Vec2::new(x,y).unwrap();
        let brush=SelectionBrush::new(&[p(10.,10.),p(90.,10.),p(90.,90.)],2.,size).unwrap();
        assert_eq!(brush.segment_count(),2);
        assert!(brush.crosses(&[[0.5,0.1],[0.5,0.11]]));
        assert!(!brush.crosses(&[[0.5,0.5],[0.5,0.51]]));
        assert!(SelectionBrush::new(&[],2.,size).is_err());
        assert!(SelectionBrush::new(&[p(10.,10.)],0.,size).is_err());
        assert!(SelectionBrush::new(&[p(101.,10.)],2.,size).is_err());
        assert!(SelectionBrush::new(&[p(10.,10.);MAX_BRUSH_POINTS+1],2.,size).is_err());
    }
}
