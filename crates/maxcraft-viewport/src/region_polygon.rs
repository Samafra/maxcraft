//! Simple polygon selection in normalized screen coordinates, without GUI dependencies.
use crate::{ViewportError, ViewportResult, ViewportSize};
use maxcraft_core::Vec2;

pub const MAX_POLYGON_REGION_POINTS: usize = 64;
pub const MAX_POLYGON_REGION_WORK: usize = 128_000_000;
type Point = [f64; 2];

fn cross(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn on_segment(a: Point, b: Point, p: Point) -> bool {
    cross(a,b,p) == 0.0 && (0..2).all(|i| p[i] >= a[i].min(b[i]) && p[i] <= a[i].max(b[i]))
}

fn opposite(a: f64, b: f64) -> bool {
    (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0)
}

fn segments_intersect(a: Point, b: Point, c: Point, d: Point) -> bool {
    (opposite(cross(a,b,c),cross(a,b,d)) && opposite(cross(c,d,a),cross(c,d,b)))
        || on_segment(a,b,c) || on_segment(a,b,d) || on_segment(c,d,a) || on_segment(c,d,b)
}

fn edges(points: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    points.iter().copied().zip(points.iter().copied().cycle().skip(1))
}

/// Validated simple polygon without holes. Normalization bounds products
/// while preserving incidence and containment in non-square viewports.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionPolygon {
    points: Vec<Point>,
    size: ViewportSize,
}

impl SelectionPolygon {
    pub fn new(points: &[Vec2], size: ViewportSize) -> ViewportResult<Self> {
        if points.len() > MAX_POLYGON_REGION_POINTS { return Err(ViewportError::WorkLimitExceeded); }
        if points.len() < 3 { return Err(ViewportError::CoordinateRange); }
        let mut normalized = Vec::new();
        normalized.try_reserve_exact(points.len()).map_err(|_| ViewportError::AllocationFailed)?;
        for point in points {
            if point.x() < 0.0 || point.y() < 0.0 || point.x() > size.width() || point.y() > size.height() {
                return Err(ViewportError::CoordinateRange);
            }
            normalized.push([point.x()/size.width(),point.y()/size.height()]);
        }
        let n = normalized.len();
        // Reject repeated vertices, reversing adjacent edges and all
        // non-adjacent boundary contacts, including self-intersections.
        for i in 0..n {
            if normalized[..i].contains(&normalized[i]) { return Err(ViewportError::CoordinateRange); }
            let a = normalized[(i+n-1)%n];
            let b = normalized[i];
            let c = normalized[(i+1)%n];
            if cross(a,b,c) == 0.0 && (on_segment(a,b,c) || on_segment(b,c,a)) {
                return Err(ViewportError::CoordinateRange);
            }
            for j in i+1..n {
                if j == i+1 || (i == 0 && j == n-1) { continue; }
                if segments_intersect(b,c,normalized[j],normalized[(j+1)%n]) {
                    return Err(ViewportError::CoordinateRange);
                }
            }
        }
        let area: f64 = edges(&normalized).map(|(a,b)| a[0]*b[1]-a[1]*b[0]).sum();
        if area.abs() <= 1e-14 { return Err(ViewportError::CoordinateRange); }
        Ok(Self { points: normalized, size })
    }

    pub fn point_count(&self) -> usize { self.points.len() }
    pub(crate) fn size(&self) -> ViewportSize { self.size }

    fn normalize(&self, p: Vec2) -> Point {
        [p.x()/self.size.width(),p.y()/self.size.height()]
    }

    fn contains_normalized(&self, p: Point) -> bool {
        let mut inside = false;
        for (a,b) in edges(&self.points) {
            if on_segment(a,b,p) { return true; }
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let x = a[0]+(p[1]-a[1])*(b[0]-a[0])/(b[1]-a[1]);
                if p[0] < x { inside = !inside; }
            }
        }
        inside
    }

    pub(crate) fn contains(&self, p: Vec2) -> bool { self.contains_normalized(self.normalize(p)) }

    // Endpoints alone are insufficient for a concave region. Reject
    // proper crossings; split at boundary contacts and test open intervals.
    fn contains_segment(&self, a: Point, b: Point) -> bool {
        if !self.contains_normalized(a) || !self.contains_normalized(b) { return false; }
        if a == b { return true; }
        let delta = [b[0]-a[0],b[1]-a[1]];
        let axis = usize::from(delta[1].abs() > delta[0].abs());
        let mut cuts = [0.0;MAX_POLYGON_REGION_POINTS+2];
        cuts[1] = 1.0;
        let mut count = 2;
        for (c,d) in edges(&self.points) {
            if opposite(cross(a,b,c),cross(a,b,d)) && opposite(cross(c,d,a),cross(c,d,b)) {
                return false;
            }
            if on_segment(a,b,c) {
                let t = (c[axis]-a[axis])/delta[axis];
                if t > 0.0 && t < 1.0 {
                    cuts[count] = t;
                    count += 1;
                }
            }
        }
        cuts[..count].sort_unstable_by(f64::total_cmp);
        cuts[..count].windows(2).all(|pair| {
            let t = (pair[0]+pair[1])*0.5;
            self.contains_normalized([a[0]+t*delta[0],a[1]+t*delta[1]])
        })
    }

    // With no holes, contained triangle boundaries imply contained interiors.
    pub(crate) fn contains_shape(&self, points: &[Vec2]) -> bool {
        let mut normalized = [[0.0;2];3];
        for (target,&p) in normalized.iter_mut().zip(points) { *target = self.normalize(p); }
        // Bind the iterator so it is dropped before its borrowed array.
        let mut boundary = edges(&normalized[..points.len()]);
        boundary.all(|(a,b)| self.contains_segment(a,b))
    }

    pub(crate) fn intersects_shape(&self, points: &[Vec2]) -> bool {
        let mut normalized = [[0.0;2];3];
        for (target,&p) in normalized.iter_mut().zip(points) { *target = self.normalize(p); }
        let shape = &normalized[..points.len()];
        if shape.iter().any(|&p| self.contains_normalized(p)) { return true; }
        if edges(shape).any(|(a,b)| edges(&self.points).any(|(c,d)| segments_intersect(a,b,c,d))) { return true; }
        if let [a,b,c] = shape {
            let area = cross(*a,*b,*c);
            if area != 0.0 {
                return self.points.iter().any(|&p| edges(shape).all(|(u,v)| {
                    let side = cross(u,v,p);
                    if area > 0.0 { side >= 0.0 } else { side <= 0.0 }
                }));
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(x:f64,y:f64) -> Vec2 { Vec2::new(x,y).unwrap() }
    fn polygon(points:&[(f64,f64)]) -> ViewportResult<SelectionPolygon> {
        let points: Vec<_> = points.iter().map(|&(x,y)| p(x,y)).collect();
        SelectionPolygon::new(&points,ViewportSize::new(100.0,100.0).unwrap())
    }

    #[test]
    fn fence_polygon_rejects_self_intersections_duplicates_and_degenerate_shapes() {
        assert!(polygon(&[(10.,10.),(90.,90.),(10.,90.),(90.,10.)]).is_err());
        assert!(polygon(&[(10.,10.),(90.,10.),(90.,90.),(10.,10.)]).is_err());
        assert!(polygon(&[(10.,10.),(90.,10.),(50.,10.)]).is_err());
        assert!(polygon(&[(10.,10.),(90.,10.),(50.,10.),(50.,90.)]).is_err());
        assert!(polygon(&[(10.,10.),(50.,10.),(90.,10.),(90.,90.),(10.,90.)]).is_ok());
        assert!(polygon(&[(10.,10.),(101.,10.),(50.,90.)]).is_err());
        assert!(polygon(&[(10.,10.),(90.,10.)]).is_err());
        assert!(polygon(&[(10.,10.);MAX_POLYGON_REGION_POINTS+1]).is_err());
    }

    #[test]
    fn fence_polygon_concave_window_checks_edges_not_just_vertices() {
        let fence = polygon(&[(10.,10.),(90.,10.),(90.,90.),(65.,90.),(65.,35.),(35.,35.),(35.,90.),(10.,90.)]).unwrap();
        assert!(fence.contains(p(20.,80.)) && fence.contains(p(80.,80.)));
        assert!(!fence.contains(p(50.,80.)));
        assert!(!fence.contains_shape(&[p(20.,80.),p(80.,80.)]));
        assert!(!fence.contains_shape(&[p(20.,80.),p(80.,80.),p(50.,20.)]));
        assert!(fence.contains_shape(&[p(20.,20.),p(80.,20.),p(50.,30.)]));
        assert!(fence.contains_shape(&[p(35.,35.),p(65.,35.)]));
        assert!(!fence.contains_shape(&[p(35.,90.),p(65.,90.)]));
    }

    #[test]
    fn fence_polygon_crossing_handles_interior_boundary_and_concave_notch() {
        let fence = polygon(&[(10.,10.),(90.,10.),(90.,90.),(65.,90.),(65.,35.),(35.,35.),(35.,90.),(10.,90.)]).unwrap();
        assert!(fence.intersects_shape(&[p(0.,0.),p(100.,0.),p(50.,100.)]));
        assert!(fence.intersects_shape(&[p(0.,20.),p(100.,20.)]));
        assert!(fence.intersects_shape(&[p(35.,50.),p(50.,50.)]));
        assert!(!fence.intersects_shape(&[p(40.,50.),p(60.,50.),p(50.,80.)]));
        assert!(!fence.intersects_shape(&[p(0.,0.),p(5.,5.)]));
        let small = polygon(&[(45.,45.),(55.,45.),(50.,55.)]).unwrap();
        assert!(small.intersects_shape(&[p(0.,0.),p(100.,0.),p(50.,100.)]));
    }
}
