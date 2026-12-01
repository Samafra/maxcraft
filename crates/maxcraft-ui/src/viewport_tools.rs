//! Original radial steering control. Tools select the existing viewport gesture modes.
use crate::viewport_navigation::Mode;
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

const ACTIONS: [(&str, &str); 8] = [
    ("Zoom", "Zoom"), ("Orbit", "Orbit"), ("Pan View", "Wheel Pan"), ("Home", "Home"),
    ("Zoom Extents", "Wheel Extents"), ("Undo View Change", "Wheel Undo"),
    ("Redo View Change", "Wheel Redo"), ("Field of View", "Wheel FOV"),
];

fn sector(delta: Vec2, radius: f32) -> Option<usize> {
    let distance = delta.length();
    if distance < theme::STEERING_HUB || distance > radius { return None; }
    let step = std::f32::consts::TAU / ACTIONS.len() as f32;
    Some(((delta.y.atan2(delta.x) / step).round() as i32).rem_euclid(ACTIONS.len() as i32) as usize)
}

pub(crate) fn wheel(ui: &mut egui::Ui, viewport: Rect, index: usize, locale: Locale, mode: Mode, perspective: bool) -> Option<&'static str> {
    let radius = theme::STEERING_RADIUS;
    if viewport.width() < radius * 2.0 + theme::CUBE_MARGIN * 2.0 || viewport.height() < radius * 2.0 + theme::VIEW_MENU_HEIGHT {
        return None;
    }
    let mut center = viewport.right_bottom() - Vec2::splat(radius + theme::CUBE_MARGIN);
    let mut bounds = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    // Keep the wheel away from the orientation cube on shorter viewports.
    let cube = crate::viewport_controls::cube_bounds(viewport);
    if bounds.intersects(cube) {
        center.x = cube.left() - radius - theme::CUBE_MARGIN;
        bounds = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
        if !viewport.contains(bounds.min) || !viewport.contains(bounds.max) { return None; }
    }
    let mut actions = ACTIONS;
    if !perspective { actions[7] = ("Zoom Region", "Wheel Region"); }
    let response = ui.interact(bounds, ui.id().with(("steering_wheel", index)), egui::Sense::click());
    let hover = response.hover_pos().map(|pos| pos - center);
    let hot = hover.and_then(|delta| sector(delta, radius));
    let painter = ui.painter_at(viewport);
    let step = std::f32::consts::TAU / ACTIONS.len() as f32;
    let point = |angle: f32, r: f32| -> Pos2 { center + Vec2::new(angle.cos(), angle.sin()) * r };
    for (i, (action, label)) in actions.iter().enumerate() {
        let angle = i as f32 * step;
        let a = angle - step * 0.5;
        let b = angle + step * 0.5;
        let selected = Mode::for_action(action).is_some_and(|value| value == mode);
        let fill = if hot == Some(i) || selected { theme::CUBE_HOVER } else { theme::CUBE_FRONT };
        // Split each annular segment into convex quads; no proprietary wheel artwork.
        for segment in 0..4 {
            let left = a + (b - a) * segment as f32 / 4.0;
            let right = a + (b - a) * (segment + 1) as f32 / 4.0;
            painter.add(egui::Shape::convex_polygon(vec![
                point(left, theme::STEERING_HUB), point(left, radius),
                point(right, radius), point(right, theme::STEERING_HUB),
            ], fill, Stroke::NONE));
        }
        painter.line_segment([point(a, theme::STEERING_HUB), point(a, radius)], Stroke::new(theme::ICON_STROKE, theme::CUBE_OUTLINE));
        painter.text(point(angle, (radius + theme::STEERING_HUB) * 0.5), egui::Align2::CENTER_CENTER,
            locale.text(label), egui::FontId::proportional(theme::CUBE_LABEL_SIZE), theme::CUBE_TEXT);
    }
    painter.circle_filled(center, theme::STEERING_HUB, theme::CUBE_TOP);
    painter.circle_stroke(center, radius, Stroke::new(theme::ICON_STROKE, theme::CUBE_OUTLINE));
    painter.text(center, egui::Align2::CENTER_CENTER, locale.text("Close"),
        egui::FontId::proportional(theme::CUBE_LABEL_SIZE), theme::CUBE_TEXT);
    if !response.clicked() { return None; }
    let delta = response.interact_pointer_pos()? - center;
    if delta.length() < theme::STEERING_HUB { return Some("Close"); }
    sector(delta, radius).map(|i| actions[i].0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheel_sectors_have_distinct_hits() {
        let radius = theme::STEERING_RADIUS;
        let step = std::f32::consts::TAU / 8.0;
        for i in 0..8 {
            let angle = i as f32 * step;
            assert_eq!(sector(Vec2::new(angle.cos(), angle.sin()) * (radius * 0.8), radius), Some(i));
        }
        assert_eq!(sector(Vec2::ZERO, radius), None);
        assert_eq!(sector(Vec2::splat(radius), radius), None);
    }
}
