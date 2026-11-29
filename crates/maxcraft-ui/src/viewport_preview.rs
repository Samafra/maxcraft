//! Static 2D workspace illustration; not a camera or geometry engine.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_theme as theme;

fn axes(index: usize) -> [(&'static str, egui::Color32); 2] {
    match index {
        0 => [("X", theme::AXIS_X), ("Y", theme::AXIS_YZ)],
        2 => [("Y", theme::AXIS_YZ), ("Z", theme::AXIS_Z)],
        _ => [("X", theme::AXIS_X), ("Z", theme::AXIS_Z)],
    }
}

// Bounded projected plane for a visual preview only. All coordinates are
// logical points relative to the viewport. No scene data is consumed.
fn project(rect: Rect, x: f32, y: f32) -> Pos2 {
    let extent = rect.width().min(rect.height());
    let scale = extent * theme::GRID_PREVIEW_SCALE;
    let depth = 1.0 + (x + y) * theme::GRID_PREVIEW_DEPTH;
    let center = rect.center();
    Pos2::new(
        center.x + (x - y) * scale / depth,
        center.y + (x + y) * scale * 0.48 / depth,
    )
}

fn grid_stroke(i: i32, color: egui::Color32) -> Stroke {
    if i == 0 {
        Stroke::new(theme::GRID_AXIS_STROKE, color)
    } else if i % 5 == 0 {
        Stroke::new(theme::GRID_MAJOR_STROKE, theme::GRID_MAJOR)
    } else {
        Stroke::new(theme::GRID_STROKE, theme::GRID)
    }
}

pub(crate) fn draw_grid(painter: &egui::Painter, rect: Rect, index: usize) {
    if index == 3 {
        let n = theme::GRID_PREVIEW_EXTENT;
        let edge = n as f32;
        for i in -n..=n {
            let v = i as f32;
            painter.line_segment(
                [project(rect, -edge, v), project(rect, edge, v)],
                grid_stroke(i, theme::AXIS_X),
            );
            painter.line_segment(
                [project(rect, v, -edge), project(rect, v, edge)],
                grid_stroke(i, theme::AXIS_YZ),
            );
        }
    } else {
        let center = rect.center();
        let [(_, horizontal), (_, vertical)] = axes(index);
        let nx = (rect.width() / (2.0 * theme::GRID_STEP)).ceil() as i32;
        let ny = (rect.height() / (2.0 * theme::GRID_STEP)).ceil() as i32;
        for i in -nx..=nx {
            let x = center.x + i as f32 * theme::GRID_STEP;
            if x >= rect.left() && x <= rect.right() {
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    grid_stroke(i, vertical),
                );
            }
        }
        for i in -ny..=ny {
            let y = center.y + i as f32 * theme::GRID_STEP;
            if y >= rect.top() && y <= rect.bottom() {
                painter.line_segment(
                    [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    grid_stroke(i, horizontal),
                );
            }
        }
    }
}

pub(crate) fn draw_axes(painter: &egui::Painter, rect: Rect, index: usize) {
    let origin = rect.left_bottom() + Vec2::new(theme::AXIS_INSET, -theme::AXIS_INSET);
    let length = theme::AXIS_LENGTH;
    let [horizontal, vertical] = axes(index);
    let directions = if index == 3 {
        [
            (Vec2::new(length, length * 0.48), ("X", theme::AXIS_X)),
            (Vec2::new(-length, length * 0.48), ("Y", theme::AXIS_YZ)),
            (Vec2::new(0.0, -length), ("Z", theme::AXIS_Z)),
        ]
    } else {
        [
            (Vec2::new(length, 0.0), horizontal),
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
        assert_eq!(project(rect, 0.0, 0.0), rect.center());
        let edge = theme::GRID_PREVIEW_EXTENT as f32;
        for x in [-edge, edge] {
            for y in [-edge, edge] {
                let point = project(rect, x, y);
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
