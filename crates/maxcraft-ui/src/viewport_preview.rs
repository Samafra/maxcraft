//! Static 2D workspace illustration; not a camera or geometry engine.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_theme as theme;
use crate::viewport_navigation::Pose;
use crate::viewport_precision::GridSettings;
use crate::viewport_reference::Settings;

fn axes(index: usize) -> [(&'static str, egui::Color32); 2] {
    match index {
        0 | 4 => [("X", theme::AXIS_X), ("Y", theme::AXIS_YZ)],
        2 | 6 => [("Y", theme::AXIS_YZ), ("Z", theme::AXIS_Z)],
        _ => [("X", theme::AXIS_X), ("Z", theme::AXIS_Z)],
    }
}

// Bounded projected plane for a visual preview only. All coordinates are
// logical points relative to the viewport. No scene data is consumed.
fn project(rect: Rect, x: f32, y: f32, pose: Pose, perspective: bool) -> Pos2 {
    let (sin, cos) = pose.angle().sin_cos();
    let (x, y) = (x * cos - y * sin, x * sin + y * cos);
    let extent = rect.width().min(rect.height());
    let scale = extent * theme::GRID_PREVIEW_SCALE * pose.scale();
    let depth = if perspective { (1.0 + (x + y) * theme::GRID_PREVIEW_DEPTH * pose.depth()).max(0.15) } else { 1.0 };
    let center = rect.center() + pose.offset(extent);
    Pos2::new(
        center.x + (x - y) * scale / depth,
        center.y + (x + y) * scale * pose.tilt() / depth,
    )
}

fn grid_stroke(i: i32, color: egui::Color32, custom: Option<egui::Color32>, major: i32) -> Stroke {
    if i == 0 {
        Stroke::new(theme::GRID_AXIS_STROKE, color)
    } else if i % major == 0 {
        Stroke::new(theme::GRID_MAJOR_STROKE, custom.unwrap_or(theme::GRID_MAJOR))
    } else {
        Stroke::new(theme::GRID_STROKE, custom.unwrap_or(theme::GRID))
    }
}

// Coarsen overly dense lines. Inhibit hides minor subdivisions at low zoom;
// a further adaptive stride bounds work even at extreme user spacing values.
fn stride(step: f32, major: i32, inhibit: bool) -> i32 {
    let minimum = (theme::GRID_MIN_LINE_DISTANCE/step.max(0.000001)).ceil() as i32;
    if minimum<=1 { return 1; }
    if inhibit { ((minimum.saturating_add(major-1))/major).max(1).saturating_mul(major) }
    else { minimum }
}

pub(crate) fn draw_grid(painter: &egui::Painter, rect: Rect, index: usize, pose: Pose,
    custom: Option<egui::Color32>, settings: (GridSettings,Settings)) {
    let (grid,reference) = settings;
    let (frame,spacing) = reference.view_grid(grid.spacing);
    let factor = spacing/10.0;
    let major = grid.major.max(1);
    let shifted = frame.point(rect)-rect.center();
    if index == 3 || index == 7 {
        let n = grid.extent.clamp(1,1000);
        let step = rect.width().min(rect.height())*theme::GRID_PREVIEW_SCALE*pose.scale()*factor;
        let stride = stride(step,major,grid.inhibit).max((n as u32).div_ceil(128) as i32);
        let edge = n as f32*factor;
        let project_point = |x,y| {
            let p = frame.rotate(Vec2::new(x,y));
            project(rect,p.x,p.y,pose,index==3)+shifted
        };
        let mut indices = (0..=n/stride).flat_map(|i| {
            let v=i*stride;
            if v==0 { [Some(0),None] } else { [Some(-v),Some(v)] }
        }).flatten().collect::<Vec<_>>();
        if n%stride!=0 { indices.extend([-n,n]); }
        for i in indices {
            let v=i as f32*factor;
            painter.line_segment([project_point(-edge,v),project_point(edge,v)],grid_stroke(i,theme::AXIS_X,custom,major));
            painter.line_segment([project_point(v,-edge),project_point(v,edge)],grid_stroke(i,theme::AXIS_YZ,custom,major));
        }
    } else {
        let center = rect.center()+pose.offset(rect.width().min(rect.height()))+shifted;
        let [(_,horizontal),(_,vertical)] = axes(index);
        let step = (theme::GRID_STEP*pose.scale()*factor).max(0.000001);
        let stride = stride(step,major,grid.inhibit);
        // Inverse-rotate viewport corners to obtain visible bounds in the grid frame.
        let local = [rect.left_top(),rect.right_top(),rect.right_bottom(),rect.left_bottom()].map(|p| frame.inverse(p-center));
        let min = local.iter().fold(Vec2::splat(f32::INFINITY),|a,b|Vec2::new(a.x.min(b.x),a.y.min(b.y)));
        let max = local.iter().fold(Vec2::splat(f32::NEG_INFINITY),|a,b|Vec2::new(a.x.max(b.x),a.y.max(b.y)));
        let point = |x,y| center+frame.rotate(Vec2::new(x,y));
        for axis in 0..2 {
            let (lo,hi) = if axis==0 {(min.x,max.x)} else {(min.y,max.y)};
            let effective = step*stride as f32;
            let first=(lo/effective).ceil() as i32;
            let last=(hi/effective).floor() as i32;
            for k in first..=last.min(first.saturating_add(2048)) {
                let v=k as f32*effective;
                let i=k.saturating_mul(stride);
                let (a,b,color)=if axis==0 {(point(v,min.y),point(v,max.y),vertical)}
                    else {(point(min.x,v),point(max.x,v),horizontal)};
                painter.line_segment([a,b],grid_stroke(i,color,custom,major));
            }
        }
    }
}

pub(crate) fn draw_axes(painter: &egui::Painter, rect: Rect, index: usize) {
    let origin = if matches!(index, 5 | 6) { rect.right_bottom() + Vec2::new(-theme::AXIS_INSET, -theme::AXIS_INSET) } else { rect.left_bottom() + Vec2::new(theme::AXIS_INSET, -theme::AXIS_INSET) };
    let length = theme::AXIS_LENGTH;
    let [horizontal, vertical] = axes(index);
    let directions = if index == 3 || index == 7 {
        [
            (Vec2::new(length, length * 0.48), ("X", theme::AXIS_X)),
            (Vec2::new(-length, length * 0.48), ("Y", theme::AXIS_YZ)),
            (Vec2::new(0.0, -length), ("Z", theme::AXIS_Z)),
        ]
    } else {
        [
            (Vec2::new(if matches!(index, 5 | 6) { -length } else { length }, 0.0), horizontal),
            (Vec2::new(0.0, -length), vertical),
            (Vec2::ZERO, ("", theme::AXIS_Z)),
        ]
    };
    for (v, (name, color)) in directions {
        if name.is_empty() {
            continue;
        }
        painter.line_segment([origin, origin + v], Stroke::new(theme::AXIS_STROKE, color));
        painter.text(
            origin + v * 1.22,
            egui::Align2::CENTER_CENTER,
            name,
            egui::FontId::monospace(theme::AXIS_LABEL_SIZE),
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_origin_is_center_and_corners_are_finite() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0));
        assert_eq!(project(rect, 0.0, 0.0, Pose::default(), true), rect.center());
        let edge = theme::GRID_PREVIEW_EXTENT as f32;
        for x in [-edge, edge] {
            for y in [-edge, edge] {
                let point = project(rect, x, y, Pose::default(), true);
                assert!(point.x.is_finite() && point.y.is_finite());
                assert!(rect.contains(point));
            }
        }
    }

    #[test]
    fn dense_grid_stride_is_bounded_and_inhibits_subdivision() {
        assert_eq!(stride(24.0,10,false),1);
        assert!(stride(0.01,10,false)>1);
        assert_eq!(stride(0.01,10,true)%10,0);
    }

    #[test]
    fn orthographic_axes_match_view() {
        assert_eq!(axes(0).map(|axis| axis.0), ["X", "Y"]);
        assert_eq!(axes(1).map(|axis| axis.0), ["X", "Z"]);
        assert_eq!(axes(2).map(|axis| axis.0), ["Y", "Z"]);
    }
}
