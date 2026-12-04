//! Time controls for the UI preview. No animation tracks or keyframe engine.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

/// Display format is independent of playback speed and the stored frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TimeDisplay {
    #[default]
    Frames,
    Smpte,
    FrameTicks,
    MinuteTicks,
}

impl TimeDisplay {
    pub(crate) fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Smpte,
            2 => Self::FrameTicks,
            3 => Self::MinuteTicks,
            _ => Self::Frames,
        }
    }

    pub(crate) fn format(self, frame: i32, rate: u32) -> String {
        let rate = i64::from(rate.max(1));
        let magnitude = i64::from(frame).abs();
        let sign = if frame < 0 { "-" } else { "" };
        let seconds = magnitude / rate;
        let remainder = magnitude % rate;
        // The preview has whole frames only. For non-divisible custom rates,
        // round the fractional second to the nearest representable tick.
        let ticks = (remainder * 4800 + rate / 2) / rate;
        match self {
            Self::Frames => frame.to_string(),
            Self::Smpte => format!("{sign}{}:{}:{remainder}", seconds / 60, seconds % 60),
            Self::FrameTicks => format!("{frame}:0"),
            Self::MinuteTicks => format!("{sign}{}:{}:{ticks}", seconds / 60, seconds % 60),
        }
    }
}

/// Accepted time configuration for the UI preview, not animation data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PreviewTime {
    pub(crate) start: i32,
    pub(crate) end: i32,
    pub(crate) fps: f64,
    pub(crate) rate: u32,
    pub(crate) real_time: bool,
    pub(crate) active_only: bool,
    pub(crate) looped: bool,
}

impl PreviewTime {
    pub(crate) fn clamp(self, frame: i32) -> i32 {
        frame.clamp(self.start, self.end)
    }

    // Real-time mode catches up after a slow UI frame. Otherwise advance
    // only one preview frame per eligible repaint.
    pub(crate) fn elapsed_steps(self, elapsed: f64) -> i32 {
        let steps = (elapsed.max(0.0) * self.fps).floor() as i32;
        if self.real_time { steps.min(1000) } else { steps.min(1) }
    }

    pub(crate) fn advance(self, frame: i32, steps: i32) -> (i32, bool) {
        let next = i64::from(self.clamp(frame)) + i64::from(steps.max(0));
        if self.looped {
            let length = i64::from(self.end) - i64::from(self.start) + 1;
            let frame = i64::from(self.start) + (next - i64::from(self.start)).rem_euclid(length);
            (frame as i32, true)
        } else {
            (next.min(i64::from(self.end)) as i32, next < i64::from(self.end))
        }
    }
}
/// Per-view preview timestamps, independent of scene and camera state.
/// Non-playing navigation synchronizes every view; during playback only
/// visible, enabled targets receive the current global frame.
#[derive(Default)]
pub(crate) struct ViewTimes {
    frames: [i32; 4],
}

impl ViewTimes {
    pub(crate) fn update(&mut self, frame: i32, playing: bool, active_only: bool, active: usize, eligible: [bool; 4]) {
        for (index, value) in self.frames.iter_mut().enumerate() {
            if !playing || (eligible[index] && (!active_only || index == active)) {
                *value = frame;
            }
        }
    }

    pub(crate) fn frame(&self, index: usize) -> i32 {
        self.frames[index]
    }
}

pub(crate) const PLAYBACK: &[&str] = &["Go to Start", "Previous Frame", "Play Animation", "Next Frame", "Go to End"];

fn frame_at(rect: Rect, x: f32, time: PreviewTime) -> i32 {
    let span = (rect.width() - 2.0 * theme::TRACK_END_PADDING).max(1.0);
    let fraction = ((x - rect.left() - theme::TRACK_END_PADDING) / span).clamp(0.0, 1.0);
    time.start + (fraction * (time.end - time.start) as f32).round() as i32
}

fn x_at(rect: Rect, frame: i32, time: PreviewTime) -> f32 {
    rect.left() + theme::TRACK_END_PADDING
        + (rect.width() - 2.0 * theme::TRACK_END_PADDING).max(1.0)
            * (time.clamp(frame) - time.start) as f32 / (time.end - time.start).max(1) as f32
}

pub(crate) fn show(ui: &mut egui::Ui, locale: Locale, frame: &mut i32, key_mode: bool, time: PreviewTime, display: TimeDisplay) {
    let width = ui.available_width().max(0.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, theme::TIME_SLIDER_HEIGHT), egui::Sense::click_and_drag());
    if let (true, Some(pointer)) = (response.clicked() || response.dragged(), response.interact_pointer_pos()) {
        *frame = frame_at(rect, pointer.x, time);
    }
    let painter = ui.painter_at(rect);
    let fill = if key_mode { theme::KEY_ACTIVE_BORDER } else { theme::TIME_SLIDER_BACKGROUND };
    painter.rect_filled(rect, 0.0, fill);
    let x = x_at(rect, *frame, time);
    let text = format!("{} / {}", display.format(*frame, time.rate), display.format(time.end, time.rate));
    let font = egui::FontId::proportional(theme::TRACK_LABEL_SIZE);
    let text_width = painter.layout_no_wrap(text.clone(), font.clone(), theme::TEXT).size().x;
    let thumb_width = theme::TIME_THUMB_WIDTH.max(text_width + 2.0 * theme::TRACK_END_PADDING).min(rect.width());
    let center = x.clamp(rect.left() + thumb_width / 2.0, rect.right() - thumb_width / 2.0);
    let thumb = Rect::from_center_size(Pos2::new(center, rect.center().y), Vec2::new(thumb_width, rect.height()));
    painter.rect_filled(thumb, 2.0, theme::TIME_THUMB);
    painter.text(thumb.center(), egui::Align2::CENTER_CENTER, text, font, theme::TEXT);
    response.on_hover_text(locale.text("Time Slider"));

    let (track, response) = ui.allocate_exact_size(Vec2::new(width, theme::TRACK_HEIGHT), egui::Sense::click_and_drag());
    if let (true, Some(pointer)) = (response.clicked() || response.dragged(), response.interact_pointer_pos()) {
        *frame = frame_at(track, pointer.x, time);
    }
    let painter = ui.painter_at(track);
    painter.rect_filled(track, 0.0, theme::TRACK_BACKGROUND);
    // Cap the number of ticks for long ranges; keep the usual 0–100 density.
    let stride = ((time.end - time.start + 99) / 100).max(1);
    let mut last_label_right = f32::NEG_INFINITY;
    for i in (time.start..=time.end).step_by(stride as usize) {
        let x = x_at(track, i, time);
        let major = (i - time.start) % (stride * 10) == 0;
        let h = if major { 9.0 } else { 4.0 };
        painter.line_segment([Pos2::new(x, track.top()), Pos2::new(x, track.top() + h)], Stroke::new(theme::TRACK_TICK_STROKE, theme::TRACK_TICK));
        if major {
            let label = display.format(i, time.rate);
            let font = egui::FontId::monospace(theme::TRACK_LABEL_SIZE);
            let width = painter.layout_no_wrap(label.clone(), font.clone(), theme::TEXT).size().x;
            // Keep longer time codes from overlapping adjacent ruler labels.
            if x - width / 2.0 >= last_label_right {
                painter.text(Pos2::new(x, track.top() + theme::TRACK_LABEL_TOP_OFFSET), egui::Align2::CENTER_TOP, label, font, theme::TEXT);
                last_label_right = x + width / 2.0 + theme::TRACK_END_PADDING;
            }
        }
    }
    let x = x_at(track, *frame, time);
    painter.line_segment([Pos2::new(x, track.top()), Pos2::new(x, track.bottom())], Stroke::new(theme::TRACK_CURSOR_STROKE, theme::TRACK_CURSOR));
    response.on_hover_text(locale.text("Track Bar"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(start: i32, end: i32, looped: bool) -> PreviewTime {
        PreviewTime { start, end, fps: 30.0, rate: 30, real_time: true, active_only: true, looped }
    }

    #[test]
    fn viewport_preview_targets_follow_active_and_visibility() {
        let mut views = ViewTimes::default();
        views.update(10, false, true, 3, [true; 4]);
        assert_eq!(views.frames, [10; 4]);
        views.update(11, true, true, 3, [true; 4]);
        assert_eq!(views.frames, [10, 10, 10, 11]);
        views.update(12, true, true, 0, [true; 4]);
        assert_eq!(views.frames, [12, 10, 10, 11]);
        views.update(13, true, false, 0, [true, false, true, false]);
        assert_eq!(views.frames, [13, 10, 13, 11]);
        views.update(14, true, true, 1, [true, false, true, true]);
        assert_eq!(views.frames, [13, 10, 13, 11]);
        views.update(15, false, true, 1, [false; 4]);
        assert_eq!(views.frames, [15; 4]);
    }

    #[test]
    fn display_formats_use_base_rate_and_signed_frames() {
        assert_eq!(TimeDisplay::Frames.format(35, 30), "35");
        assert_eq!(TimeDisplay::Smpte.format(35, 30), "0:1:5");
        assert_eq!(TimeDisplay::FrameTicks.format(35, 30), "35:0");
        assert_eq!(TimeDisplay::MinuteTicks.format(35, 30), "0:1:800");
        assert_eq!(TimeDisplay::Smpte.format(-35, 30), "-0:1:5");
        assert_eq!(TimeDisplay::MinuteTicks.format(-35, 30), "-0:1:800");
        assert_eq!(TimeDisplay::MinuteTicks.format(26, 25), "0:1:192");
        assert_eq!(TimeDisplay::MinuteTicks.format(25, 24), "0:1:200");
        assert_eq!(TimeDisplay::MinuteTicks.format(1, 29), "0:0:166");
        assert_eq!(TimeDisplay::Smpte.format(1800, 30), "1:0:0");
        assert_eq!(TimeDisplay::FrameTicks.format(0, 30), "0:0");
        assert_eq!(TimeDisplay::from_index(99), TimeDisplay::Frames);
    }

    #[test]
    fn scrub_maps_endpoints_and_clamps() {
        for width in [400.0, 1024.0, 1440.0] {
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 20.0));
            for range in [time(0, 100, true), time(-20, 40, true), time(5, 5, true)] {
                assert_eq!(frame_at(rect, -10.0, range), range.start);
                assert_eq!(frame_at(rect, width, range), range.end);
                for frame in range.start..=range.end {
                    assert_eq!(frame_at(rect, x_at(rect, frame, range), range), frame);
                }
            }
        }
    }

    #[test]
    fn elapsed_steps_respects_real_time_mode() {
        let mut preview = time(0, 100, true);
        assert_eq!(preview.elapsed_steps(0.0), 0);
        assert_eq!(preview.elapsed_steps(0.01), 0);
        assert_eq!(preview.elapsed_steps(0.5), 15);
        assert_eq!(preview.elapsed_steps(100.0), 1000);
        preview.real_time = false;
        assert_eq!(preview.elapsed_steps(0.01), 0);
        assert_eq!(preview.elapsed_steps(0.5), 1);
    }

    #[test]
    fn preview_playback_wraps_or_stops() {
        assert_eq!(time(0, 100, true).advance(100, 1), (0, true));
        assert_eq!(time(-20, 40, true).advance(40, 1), (-20, true));
        assert_eq!(time(-20, 40, false).advance(39, 2), (40, false));
        assert_eq!(time(5, 5, false).advance(5, 1), (5, false));
        assert_eq!(time(5, 5, true).advance(5, 1), (5, true));
    }
}
