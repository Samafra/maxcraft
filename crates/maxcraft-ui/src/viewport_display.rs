//! UI-only viewport display preferences and original overlay drawing.
use eframe::egui::{self, Color32, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Background {
    #[default]
    Default,
    Solid,
    Gradient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DisplaySettings {
    background: Background,
    top: [u8; 3],
    bottom: [u8; 3],
    custom_grid: bool,
    grid: [u8; 3],
    pub(crate) safe_frames: bool,
    pub(crate) enabled: bool,
}

fn rgb(color: Color32) -> [u8; 3] {
    [color.r(), color.g(), color.b()]
}

fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            background: Background::Default,
            top: rgb(theme::VIEW_GRADIENT_TOP),
            bottom: rgb(theme::VIEW_GRADIENT_BOTTOM),
            custom_grid: false,
            grid: rgb(theme::GRID),
            safe_frames: false,
            enabled: true,
        }
    }
}

impl DisplaySettings {
    // All values are finite bytes or validated flags. No translated strings are stored.
    pub(crate) fn encode(self) -> String {
        let mut fields = vec![
            self.background as u8,
            u8::from(self.custom_grid),
            u8::from(self.safe_frames),
            u8::from(self.enabled),
        ];
        fields.extend(self.top);
        fields.extend(self.bottom);
        fields.extend(self.grid);
        fields.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let fields = value.split(',').map(str::parse::<u8>).collect::<Result<Vec<_>, _>>().ok()?;
        let [background, custom, safe, enabled, tr, tg, tb, br, bg, bb, gr, gg, gb] = fields.as_slice() else {
            return None;
        };
        let background = match background {
            0 => Background::Default,
            1 => Background::Solid,
            2 => Background::Gradient,
            _ => return None,
        };
        if *custom > 1 || *safe > 1 || *enabled > 1 {
            return None;
        }
        Some(Self {
            background,
            top: [*tr, *tg, *tb],
            bottom: [*br, *bg, *bb],
            custom_grid: *custom == 1,
            grid: [*gr, *gg, *gb],
            safe_frames: *safe == 1,
            enabled: *enabled == 1,
        })
    }

    pub(crate) fn grid_color(self) -> Option<Color32> {
        self.custom_grid.then(|| color(self.grid))
    }

    pub(crate) fn background_ui(&mut self, ui: &mut egui::Ui, locale: Locale) {
        for (key, mode) in [
            ("Default Background", Background::Default),
            ("Solid Color", Background::Solid),
            ("Gradient", Background::Gradient),
        ] {
            ui.radio_value(&mut self.background, mode, locale.text(key));
        }
        if self.background != Background::Default {
            ui.horizontal(|ui| {
                ui.label(locale.text(if self.background == Background::Solid { "Solid Color" } else { "Top Color" }));
                ui.color_edit_button_srgb(&mut self.top);
            });
        }
        if self.background == Background::Gradient {
            ui.horizontal(|ui| {
                ui.label(locale.text("Bottom Color"));
                ui.color_edit_button_srgb(&mut self.bottom);
            });
        }
        if ui.button(locale.text("Reset Background")).clicked() {
            let defaults = Self::default();
            self.background = defaults.background;
            self.top = defaults.top;
            self.bottom = defaults.bottom;
        }
    }

    pub(crate) fn display_ui(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.checkbox(&mut self.enabled, locale.text("Enable Viewport"));
        ui.checkbox(&mut self.safe_frames, locale.text("Show Safe Frames"));
        ui.checkbox(&mut self.custom_grid, locale.text("Custom Grid Color"));
        if self.custom_grid {
            ui.horizontal(|ui| {
                ui.label(locale.text("Grid Color"));
                ui.color_edit_button_srgb(&mut self.grid);
            });
        }
        if ui.button(locale.text("Reset Display Settings")).clicked() {
            let defaults = Self::default();
            self.enabled = defaults.enabled;
            self.safe_frames = defaults.safe_frames;
            self.custom_grid = defaults.custom_grid;
            self.grid = defaults.grid;
        }
    }

    pub(crate) fn paint_background(self, painter: &egui::Painter, rect: Rect, perspective: bool) {
        match self.background {
            Background::Default => {
                painter.rect_filled(rect, 0.0, if perspective { theme::VIEW_PERSPECTIVE } else { theme::VIEW_ORTHOGRAPHIC });
            }
            Background::Solid => {
                painter.rect_filled(rect, 0.0, color(self.top));
            }
            Background::Gradient => {
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(rect.left_top(), color(self.top));
                mesh.colored_vertex(rect.right_top(), color(self.top));
                mesh.colored_vertex(rect.right_bottom(), color(self.bottom));
                mesh.colored_vertex(rect.left_bottom(), color(self.bottom));
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                painter.add(egui::Shape::mesh(mesh));
            }
        }
    }
}

// Fit a fixed preview aspect ratio without changing viewport geometry.
fn safe_rect(rect: Rect) -> Rect {
    let width = rect.width().max(0.0).min(rect.height().max(0.0) * theme::SAFE_FRAME_ASPECT);
    Rect::from_center_size(rect.center(), Vec2::new(width, width / theme::SAFE_FRAME_ASPECT))
}

pub(crate) fn paint_safe_frames(painter: &egui::Painter, rect: Rect) {
    let outer = safe_rect(rect);
    let stroke = Stroke::new(theme::SAFE_FRAME_STROKE, theme::SAFE_FRAME_COLOR);
    painter.rect_stroke(outer, 0.0, stroke, egui::StrokeKind::Inside);
    for ratio in theme::SAFE_FRAME_INNER {
        painter.rect_stroke(Rect::from_center_size(outer.center(), outer.size() * ratio),
            0.0, stroke, egui::StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_round_trip_and_invalid_records() {
        let value = DisplaySettings {
            background: Background::Gradient,
            custom_grid: true,
            safe_frames: true,
            enabled: false,
            top: [3, 5, 7],
            ..Default::default()
        };
        assert_eq!(DisplaySettings::decode(&value.encode()), Some(value));
        assert_eq!(DisplaySettings::decode(&DisplaySettings::default().encode()), Some(DisplaySettings::default()));
        assert!(DisplaySettings::decode("3,0,0,1,1,2,3,4,5,6,7,8,9").is_none());
        assert!(DisplaySettings::decode("0,0,0,2,1,2,3,4,5,6,7,8,9").is_none());
        assert!(DisplaySettings::decode("0,0,0,1,256,2,3,4,5,6,7,8,9").is_none());
    }

    #[test]
    fn safe_frames_fit_landscape_and_portrait() {
        for size in [Vec2::new(900.0, 300.0), Vec2::new(300.0, 900.0), Vec2::ZERO] {
            let rect = Rect::from_min_size(egui::Pos2::ZERO, size);
            let safe = safe_rect(rect);
            assert!(rect.contains(safe.min) && rect.contains(safe.max));
            assert!((safe.width() - safe.height() * theme::SAFE_FRAME_ASPECT).abs() < 0.01);
        }
    }
}
