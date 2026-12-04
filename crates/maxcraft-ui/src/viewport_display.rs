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
    Image,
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
    pub(crate) image: Option<crate::viewport_images::ImageRef>,
    pub(crate) image_fit: crate::viewport_images::Fit,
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
            image: None,
            image_fit: Default::default(),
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
        let base = fields.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
        if let Some(id) = self.image {
            format!("{base}:{}:{}", id.encode(), self.image_fit as u8)
        } else {
            base
        }
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let mut sections = value.split(':');
        let fields = sections.next()?.split(',').map(str::parse::<u8>).collect::<Result<Vec<_>, _>>().ok()?;
        let [background, custom, safe, enabled, tr, tg, tb, br, bg, bb, gr, gg, gb] = fields.as_slice() else {
            return None;
        };
        let background = match background {
            0 => Background::Default,
            1 => Background::Solid,
            2 => Background::Gradient,
            3 => Background::Image,
            _ => return None,
        };
        if *custom > 1 || *safe > 1 || *enabled > 1 {
            return None;
        }
        let (image, image_fit) = if let Some(value) = sections.next() {
            (Some(crate::viewport_images::ImageRef::decode(value)?), crate::viewport_images::Fit::decode(sections.next()?)?)
        } else {
            (None, Default::default())
        };
        if sections.next().is_some() || (background == Background::Image && image.is_none()) { return None; }
        Some(Self {
            background,
            top: [*tr, *tg, *tb],
            bottom: [*br, *bg, *bb],
            custom_grid: *custom == 1,
            grid: [*gr, *gg, *gb],
            safe_frames: *safe == 1,
            enabled: *enabled == 1,
            image,
            image_fit,
        })
    }

    pub(crate) fn grid_color(self) -> Option<Color32> {
        self.custom_grid.then(|| color(self.grid))
    }

    pub(crate) fn uses_image(self) -> bool {
        self.background == Background::Image
    }

    pub(crate) fn set_image(&mut self, image: crate::viewport_images::ImageRef) {
        self.image = Some(image);
        self.background = Background::Image;
    }

    pub(crate) fn remove_image(&mut self) {
        self.image = None;
        self.image_fit = Default::default();
        if self.uses_image() { self.background = Background::Default; }
    }

    pub(crate) fn background_ui(&mut self, ui: &mut egui::Ui, locale: Locale) {
        for (key, mode) in [
            ("Default Background", Background::Default),
            ("Solid Color", Background::Solid),
            ("Gradient", Background::Gradient),
        ] {
            ui.radio_value(&mut self.background, mode, locale.text(key));
        }
        ui.add_enabled_ui(self.image.is_some(), |ui| {
            ui.radio_value(&mut self.background, Background::Image, locale.text("Image Background"));
        });
        if matches!(self.background, Background::Solid | Background::Gradient) {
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
            self.remove_image();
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

    // The label strip sits at the top of the viewport. Images and gradients
    // can vary across the strip, so give those labels a predictable backing.
    pub(crate) fn menu_backdrop(self, perspective: bool) -> (Color32, bool) {
        match self.background {
            Background::Default => (
                if perspective { theme::VIEW_PERSPECTIVE } else { theme::VIEW_ORTHOGRAPHIC },
                false,
            ),
            Background::Solid => (color(self.top), false),
            Background::Gradient => (color(self.top), true),
            Background::Image => (theme::VIEW_OVERLAY_BACKING, true),
        }
    }

    pub(crate) fn paint_background(self, painter: &egui::Painter, rect: Rect, perspective: bool) {
        match self.background {
            Background::Default | Background::Image => {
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
    fn menu_backdrop_tracks_display_settings() {
        let mut value = DisplaySettings::default();
        assert_eq!(value.menu_backdrop(true), (theme::VIEW_PERSPECTIVE, false));
        assert_eq!(value.menu_backdrop(false), (theme::VIEW_ORTHOGRAPHIC, false));
        value.background = Background::Solid;
        value.top = [255, 255, 255];
        assert_eq!(value.menu_backdrop(true), (Color32::WHITE, false));
        value.background = Background::Gradient;
        assert_eq!(value.menu_backdrop(true), (Color32::WHITE, true));
        value.background = Background::Image;
        assert_eq!(value.menu_backdrop(true), (theme::VIEW_OVERLAY_BACKING, true));
    }

    #[test]
    fn image_reference_round_trip_and_remove() {
        let mut value = DisplaySettings::default();
        value.set_image(crate::viewport_images::ImageRef::decode("0123456789abcdef").unwrap());
        value.image_fit = crate::viewport_images::Fit::Fill;
        assert_eq!(DisplaySettings::decode(&value.encode()), Some(value));
        value.remove_image();
        assert_eq!(value, DisplaySettings::default());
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
