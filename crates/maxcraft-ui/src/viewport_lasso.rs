//! Bounded freehand trace for real viewport selection.
//! The polygon engine validates the final simplified boundary. This module
//! owns only logical-pixel sampling, never scene state or selection history.
use eframe::egui::{Pos2, Rect};
use maxcraft_viewport::MAX_POLYGON_REGION_POINTS;

const MAX_TRACE_POINTS: usize = 4096;
const TOLERANCE: f32 = 1.0;

/// One trace, restricted to the viewport in which the press originated.
pub(crate) struct Trace {
    rect: Rect,
    points: Vec<Pos2>,
}

impl Trace {
    pub(crate) fn new(rect: Rect, start: Pos2) -> Self {
        Self { rect, points: vec![start] }
    }

    /// Keep the latest pointer position as well as the sampled path.
    /// Excessive input is rejected rather than silently dropping a corner.
    pub(crate) fn push(&mut self, point: Pos2) -> bool {
        if !point.x.is_finite() || !point.y.is_finite() { return false; }
        let point = Pos2::new(point.x.clamp(self.rect.left(), self.rect.right()),
            point.y.clamp(self.rect.top(), self.rect.bottom()));
        if self.points.last() == Some(&point) { return true; }
        if self.points.len() >= MAX_TRACE_POINTS { return false; }
        self.points.push(point);
        true
    }

    pub(crate) fn points(&self) -> &[Pos2] { &self.points }

    /// Simplify the open trace before implicitly closing it. Remove a
    /// terminal point within one logical pixel of the initial point.
    /// Never increase the tolerance to force a complex shape under budget.
    pub(crate) fn finish(mut self) -> Option<Vec<Pos2>> {
        if self.points.len() < 3 { return None; }
        if self.points[0].distance(*self.points.last()?) <= TOLERANCE {
            self.points.pop();
        }
        if self.points.len() < 3 { return None; }
        let result = simplify(&self.points);
        if result.len() < 3 || result.len() > MAX_POLYGON_REGION_POINTS { return None; }
        let mut bounds = Rect::from_min_max(result[0],result[0]);
        for &p in &result {
            bounds.min.x = bounds.min.x.min(p.x);
            bounds.min.y = bounds.min.y.min(p.y);
            bounds.max.x = bounds.max.x.max(p.x);
            bounds.max.y = bounds.max.y.max(p.y);
        }
        if bounds.width() <= maxcraft_theme::VIEW_REGION_MIN || bounds.height() <= maxcraft_theme::VIEW_REGION_MIN {
            return None;
        }
        Some(result)
    }
}

/// Distance to the finite segment, rather than its infinite supporting line.
fn distance_to_segment(point: Pos2, a: Pos2, b: Pos2) -> f32 {
    let edge = b-a;
    let length = edge.length_sq();
    if length == 0.0 { return point.distance(a); }
    let t = ((point-a).dot(edge)/length).clamp(0.0,1.0);
    point.distance(a+edge*t)
}

/// Iterative Ramer–Douglas–Peucker, preserving endpoints and ordering.
/// The bounded input also bounds the worst-case quadratic work.
fn simplify(points: &[Pos2]) -> Vec<Pos2> {
    let last = points.len()-1;
    let mut keep = vec![false;points.len()];
    keep[0] = true;
    keep[last] = true;
    let mut pending = vec![(0,last)];
    while let Some((a,b)) = pending.pop() {
        let mut farthest = None;
        let mut max_distance = TOLERANCE;
        for (offset,&point) in points[a+1..b].iter().enumerate() {
            let distance = distance_to_segment(point,points[a],points[b]);
            if distance > max_distance {
                max_distance = distance;
                farthest = Some(a+1+offset);
            }
        }
        if let Some(i) = farthest {
            keep[i] = true;
            pending.push((a,i));
            pending.push((i,b));
        }
    }
    points.iter().copied().zip(keep).filter_map(|(p,keep)| keep.then_some(p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(x:f32,y:f32) -> Pos2 { Pos2::new(x,y) }
    fn rect() -> Rect { Rect::from_min_max(p(0.,0.),p(100.,100.)) }

    #[test]
    fn lasso_trace_preserves_corners_and_drops_redundant_samples() {
        let mut trace = Trace::new(rect(),p(10.,10.));
        for point in [p(20.,10.2),p(50.,10.),p(50.,50.),p(10.,50.),p(10.,10.)] {
            assert!(trace.push(point));
        }
        assert_eq!(trace.finish().unwrap(),vec![p(10.,10.),p(50.,10.),p(50.,50.),p(10.,50.)]);
    }

    #[test]
    fn lasso_trace_clamps_to_origin_viewport_and_rejects_nonfinite() {
        let mut trace = Trace::new(rect(),p(10.,10.));
        assert!(trace.push(p(120.,-20.)));
        assert_eq!(trace.points().last(),Some(&p(100.,0.)));
        assert!(!trace.push(p(f32::NAN,0.)));
    }

    #[test]
    fn lasso_trace_rejects_tiny_and_overcomplex_regions() {
        let mut tiny = Trace::new(rect(),p(10.,10.));
        tiny.push(p(10.2,10.));
        tiny.push(p(10.2,10.2));
        assert!(tiny.finish().is_none());
        let mut complex = Trace::new(rect(),p(1.,10.));
        for i in 2..80 { assert!(complex.push(p(i as f32,if i%2==0 {80.} else {10.}))); }
        assert!(complex.finish().is_none());
        let mut bounded = Trace::new(rect(),p(1.,1.));
        for i in 1..MAX_TRACE_POINTS {
            assert!(bounded.push(p(if i%2==0 {1.} else {2.},1.)));
        }
        assert!(!bounded.push(p(3.,1.)));
    }
}
