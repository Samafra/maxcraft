//! Static 2D workspace illustration; not a camera or geometry engine.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_theme as theme;
use crate::viewport_navigation::Pose;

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

fn grid_stroke(i: i32, color: egui::Color32, custom: Option<egui::Color32>) -> Stroke {
    if i == 0 {
        Stroke::new(theme::GRID_AXIS_STROKE, color)
    } else if i % 5 == 0 {
        Stroke::new(theme::GRID_MAJOR_STROKE, custom.unwrap_or(theme::GRID_MAJOR))
    } else {
        Stroke::new(theme::GRID_STROKE, custom.unwrap_or(theme::GRID))
    }
}

pub(crate) fn draw_grid(painter: &egui::Painter, rect: Rect, index: usize, pose: Pose, custom: Option<egui::Color32>) {
    if index == 3 || index == 7 {
        let n = theme::GRID_PREVIEW_EXTENT;
        let edge = n as f32;
        for i in -n..=n {
            let v = i as f32;
            painter.line_segment(
                [project(rect, -edge, v, pose, index == 3), project(rect, edge, v, pose, index == 3)],
                grid_stroke(i, theme::AXIS_X, custom),
            );
            painter.line_segment(
                [project(rect, v, -edge, pose, index == 3), project(rect, v, edge, pose, index == 3)],
                grid_stroke(i, theme::AXIS_YZ, custom),
            );
        }
    } else {
        let center = rect.center() + pose.offset(rect.width().min(rect.height()));
        let [(_, horizontal), (_, vertical)] = axes(index);
        let step = theme::GRID_STEP * pose.scale();
        // Limit work to visible lines even when the origin is outside the viewport.
        let first_x = ((rect.left() - center.x) / step).ceil() as i32;
        let last_x = ((rect.right() - center.x) / step).floor() as i32;
        let first_y = ((rect.top() - center.y) / step).ceil() as i32;
        let last_y = ((rect.bottom() - center.y) / step).floor() as i32;
        for i in first_x..=last_x.min(first_x.saturating_add(2048)) {
            let x = center.x + i as f32 * step;
            if x >= rect.left() && x <= rect.right() {
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    grid_stroke(i, vertical, custom),
                );
            }
        }
        for i in first_y..=last_y.min(first_y.saturating_add(2048)) {
            let y = center.y + i as f32 * step;
            if y >= rect.top() && y <= rect.bottom() {
                painter.line_segment(
                    [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    grid_stroke(i, horizontal, custom),
                );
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
    fn orthographic_axes_match_view() {
        assert_eq!(axes(0).map(|axis| axis.0), ["X", "Y"]);
        assert_eq!(axes(1).map(|axis| axis.0), ["X", "Z"]);
        assert_eq!(axes(2).map(|axis| axis.0), ["Y", "Z"]);
    }
}
