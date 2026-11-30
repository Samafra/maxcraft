//! Time controls for the UI preview. No animation tracks or keyframe engine.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

pub(crate) const FIRST: i32 = 0;
pub(crate) const LAST: i32 = 100;
pub(crate) const PLAYBACK: &[&str] = &["Go to Start", "Previous Frame", "Play Animation", "Next Frame", "Go to End"];

pub(crate) fn frame_at(rect: Rect, x: f32) -> i32 {
    let span = (rect.width() - 2.0 * theme::TRACK_END_PADDING).max(1.0);
    let fraction = ((x - rect.left() - theme::TRACK_END_PADDING) / span).clamp(0.0, 1.0);
    FIRST + (fraction * (LAST - FIRST) as f32).round() as i32
}

fn x_at(rect: Rect, frame: i32) -> f32 {
    rect.left() + theme::TRACK_END_PADDING
        + (rect.width() - 2.0 * theme::TRACK_END_PADDING).max(1.0)
            * (frame - FIRST) as f32 / (LAST - FIRST) as f32
}

pub(crate) fn show(ui: &mut egui::Ui, locale: Locale, frame: &mut i32, key_mode: bool) {
    let width = ui.available_width().max(0.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, theme::TIME_SLIDER_HEIGHT), egui::Sense::click_and_drag());
    if let (true, Some(pointer)) = (response.clicked() || response.dragged(), response.interact_pointer_pos()) {
        *frame = frame_at(rect, pointer.x);
    }
    let painter = ui.painter_at(rect);
    let fill = if key_mode { theme::KEY_ACTIVE_BORDER } else { theme::TIME_SLIDER_BACKGROUND };
    painter.rect_filled(rect, 0.0, fill);
    let x = x_at(rect, *frame);
    let text = format!("{} / {}", *frame, LAST);
    let thumb_width = theme::TIME_THUMB_WIDTH.min(rect.width());
    let center = x.clamp(rect.left() + thumb_width / 2.0, rect.right() - thumb_width / 2.0);
    let thumb = Rect::from_center_size(Pos2::new(center, rect.center().y), Vec2::new(thumb_width, rect.height()));
    painter.rect_filled(thumb, 2.0, theme::TIME_THUMB);
    painter.text(thumb.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(theme::TRACK_LABEL_SIZE), theme::TEXT);
    response.on_hover_text(locale.text("Time Slider"));

    let (track, response) = ui.allocate_exact_size(Vec2::new(width, theme::TRACK_HEIGHT), egui::Sense::click_and_drag());
    if let (true, Some(pointer)) = (response.clicked() || response.dragged(), response.interact_pointer_pos()) {
        *frame = frame_at(track, pointer.x);
    }
    let painter = ui.painter_at(track);
    painter.rect_filled(track, 0.0, theme::TRACK_BACKGROUND);
    for i in FIRST..=LAST {
        let x = x_at(track, i);
        let h = if i % 10 == 0 { 9.0 } else { 4.0 };
        painter.line_segment([Pos2::new(x, track.top()), Pos2::new(x, track.top() + h)], Stroke::new(theme::TRACK_TICK_STROKE, theme::TRACK_TICK));
        if i % 10 == 0 {
            painter.text(Pos2::new(x, track.top() + theme::TRACK_LABEL_TOP_OFFSET), egui::Align2::CENTER_TOP, i.to_string(), egui::FontId::monospace(theme::TRACK_LABEL_SIZE), theme::TEXT);
        }
    }
    let x = x_at(track, *frame);
    painter.line_segment([Pos2::new(x, track.top()), Pos2::new(x, track.bottom())], Stroke::new(theme::TRACK_CURSOR_STROKE, theme::TRACK_CURSOR));
    response.on_hover_text(locale.text("Track Bar"));
}

pub(crate) fn advance(frame: i32, steps: i32) -> i32 {
    FIRST + (frame - FIRST + steps).rem_euclid(LAST - FIRST + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_maps_endpoints_and_clamps() {
        for width in [400.0, 1024.0, 1440.0] {
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 20.0));
            assert_eq!(frame_at(rect, -10.0), FIRST);
            assert_eq!(frame_at(rect, width), LAST);
            for frame in FIRST..=LAST {
                assert_eq!(frame_at(rect, x_at(rect, frame)), frame);
            }
        }
    }

    #[test]
    fn preview_playback_wraps() {
        assert_eq!(advance(LAST, 1), FIRST);
        assert_eq!(advance(20, 3), 23);
        assert_eq!(advance(FIRST, 101), FIRST);
    }
}
