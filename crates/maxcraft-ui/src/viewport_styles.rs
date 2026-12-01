//! UI-only visual style preferences and a labelled, original illustrative sample.
//! The sample never creates scene entities or changes actual renderer state.
use crate::viewport_controls::SHADING;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

const CATEGORIES: [&str; 6] = ["Geometry", "Shapes", "Lights", "Cameras", "Helpers", "Space Warps"];
const ALL_CATEGORIES: u8 = (1 << CATEGORIES.len()) - 1;
const PRIMARY_STYLES: &[&str] = &["Default Shading", "Realistic", "Shaded", "Consistent Colors", "Wireframe", "Edged Faces", "Hidden Line", "Bounding Box", "Clay"];
const STYLIZED: &[&str] = &["Graphite", "Color Pencil", "Ink", "Color Ink", "Acrylic", "Pastel", "Tech"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Lighting {
    #[default]
    Default,
    Scene,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    lighting: Lighting,
    two_lights: bool,
    pub(crate) shadows: bool,
    ambient_occlusion: bool,
    pub(crate) materials: bool,
    pub(crate) realistic_materials: bool,
    textures: bool,
    edges: bool,
    categories: u8,
    pub(crate) show_sample: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lighting: Lighting::Default, two_lights: false, shadows: false,
            ambient_occlusion: false, materials: true, realistic_materials: false,
            textures: true, edges: false, categories: ALL_CATEGORIES, show_sample: false,
        }
    }
}

impl Settings {
    pub(crate) fn encode(self) -> String {
        let flags = [self.two_lights, self.shadows, self.ambient_occlusion, self.materials,
            self.realistic_materials, self.textures, self.edges, self.show_sample]
            .into_iter().enumerate().fold(0_u8, |bits, (i, flag)| bits | (u8::from(flag) << i));
        format!("{},{},{}", self.lighting as u8, flags, self.categories)
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let mut fields = value.split(',');
        let lighting = match fields.next()? { "0" => Lighting::Default, "1" => Lighting::Scene, _ => return None };
        let flags: u8 = fields.next()?.parse().ok()?;
        let categories: u8 = fields.next()?.parse().ok()?;
        if fields.next().is_some() || categories & !ALL_CATEGORIES != 0 { return None; }
        let bit = |i: u32| flags & (1_u8 << i) != 0;
        Some(Self {
            lighting, two_lights: bit(0), shadows: bit(1), ambient_occlusion: bit(2),
            materials: bit(3), realistic_materials: bit(4), textures: bit(5),
            edges: bit(6), show_sample: bit(7), categories,
        })
    }

    pub(crate) fn visible(self, index: usize) -> bool {
        index < CATEGORIES.len() && self.categories & (1 << index) != 0
    }

    pub(crate) fn set_visible(&mut self, index: usize, visible: bool) {
        if index < CATEGORIES.len() {
            if visible { self.categories |= 1 << index; }
            else { self.categories &= !(1 << index); }
        }
    }

    pub(crate) fn reset_style(&mut self) {
        // Reset only style settings, preserving the category mask and sample visibility.
        *self = Self { categories: self.categories, show_sample: self.show_sample, ..Self::default() };
    }

    pub(crate) fn lighting_ui(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.radio_value(&mut self.lighting, Lighting::Default, locale.text("Default Lights"));
        ui.radio_value(&mut self.lighting, Lighting::Scene, locale.text("Scene Lights"));
        ui.add_enabled_ui(self.lighting == Lighting::Default, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut self.two_lights, false, locale.text("One Light"));
                ui.radio_value(&mut self.two_lights, true, locale.text("Two Lights"));
            });
        });
        ui.checkbox(&mut self.shadows, locale.text("Shadows"));
        ui.checkbox(&mut self.ambient_occlusion, locale.text("Ambient Occlusion"));
    }

    pub(crate) fn surface_ui(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.checkbox(&mut self.materials, locale.text("Show Materials"));
        ui.add_enabled_ui(self.materials, |ui| {
            ui.radio_value(&mut self.realistic_materials, false, locale.text("Show Shaded Material in Viewport"));
            ui.radio_value(&mut self.realistic_materials, true, locale.text("Show Realistic Material in Viewport"));
            ui.checkbox(&mut self.textures, locale.text("Show Textures"));
        });
        ui.checkbox(&mut self.edges, locale.text("Overlay Edges"));
    }

    pub(crate) fn filters_ui(&mut self, ui: &mut egui::Ui, locale: Locale) {
        for (index, key) in CATEGORIES.iter().enumerate() {
            let mut visible = self.visible(index);
            if ui.checkbox(&mut visible, locale.text(key)).changed() { self.set_visible(index, visible); }
        }
        ui.separator();
        if ui.button(locale.text("Show All Categories")).clicked() { self.categories = ALL_CATEGORIES; }
        if ui.button(locale.text("Hide All Categories")).clicked() { self.categories = 0; }
        if ui.button(locale.text("Invert Display Filters")).clicked() { self.categories ^= ALL_CATEGORIES; }
    }
}

pub(crate) fn style_menu(ui: &mut egui::Ui, locale: Locale, style: &mut &'static str) {
    for &key in PRIMARY_STYLES {
        if ui.selectable_value(style, key, locale.text(key)).clicked() { ui.close_menu(); }
    }
    ui.menu_button(locale.text("Stylized"), |ui| {
        for &key in STYLIZED {
            if ui.selectable_value(style, key, locale.text(key)).clicked() { ui.close_menu(); }
        }
    });
}

pub(crate) fn style_selector(ui: &mut egui::Ui, locale: Locale, style: &mut &'static str) {
    ui.label(locale.text("Visual Style"));
    egui::ComboBox::from_id_salt("visual_style_selector").selected_text(locale.text(style)).show_ui(ui, |ui| {
        for &key in SHADING {
            ui.selectable_value(style, key, locale.text(key));
        }
    });
}

// A small fixed diagram, not a scene projection. Geometry is bounded to its panel.
fn paint_sample(painter: &egui::Painter, rect: Rect, locale: Locale, style: &str, settings: Settings) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.rect_filled(rect, 0.0, theme::VIEW_PERSPECTIVE);
    painter.rect_stroke(rect, 0.0, Stroke::new(theme::STYLE_SAMPLE_STROKE, theme::SEPARATOR), egui::StrokeKind::Inside);
    let at = |x: f32, y: f32| Pos2::new(rect.left() + x * rect.width(), rect.top() + y * rect.height());
    let stroke = |c| Stroke::new(theme::STYLE_SAMPLE_STROKE, c);
    painter.text(at(0.5, 0.09), egui::Align2::CENTER_CENTER, locale.text("Style Sample — No Scene Objects"),
        egui::FontId::proportional(theme::SMALL_TEXT_SIZE), theme::TEXT);
    if settings.visible(0) {
        let p = [at(0.22,0.42), at(0.40,0.23), at(0.58,0.42), at(0.40,0.59),
            at(0.22,0.74), at(0.40,0.90), at(0.58,0.74)];
        let wire = matches!(style, "Wireframe" | "Bounding Box");
        let paper = matches!(style, "Hidden Line" | "Ink" | "Graphite");
        let flat = style == "Consistent Colors";
        let base = match style {
            "Clay" => theme::STYLE_CLAY,
            "Graphite" | "Ink" | "Hidden Line" => theme::STYLE_PAPER,
            "Pastel" => theme::STYLE_PASTEL,
            "Tech" => theme::STYLE_TECH,
            "Color Pencil" | "Acrylic" => theme::STYLE_WARM,
            _ if !settings.materials => theme::STYLE_CLAY,
            _ => theme::STYLE_BLUE,
        };
        let levels: [f32; 3] = if flat || paper { [1.0; 3] }
            else if settings.lighting == Lighting::Scene { [0.76, 1.0, 0.55] }
            else if settings.two_lights { [1.0, 0.88, 0.78] }
            else { [1.0, 0.77, 0.56] };
        let outline = if paper || matches!(style, "Color Ink" | "Tech" | "Graphite" | "Color Pencil") { theme::STYLE_INK } else { theme::STYLE_WIRE };
        if !wire && settings.shadows {
            painter.add(egui::Shape::convex_polygon(vec![at(0.25,0.81),at(0.48,0.70),at(0.70,0.83),at(0.47,0.95)],theme::STYLE_SHADOW,Stroke::NONE));
        }
        if !wire && settings.ambient_occlusion {
            painter.add(egui::Shape::convex_polygon(vec![at(0.22,0.78),at(0.40,0.68),at(0.58,0.78),at(0.40,0.96)],theme::STYLE_AO,Stroke::NONE));
        }
        let faces = [[0,1,2,3],[0,3,5,4],[3,2,6,5]];
        for (index, face) in faces.iter().enumerate() {
            let edge = if wire || paper || settings.edges || matches!(style,"Edged Faces"|"Color Ink"|"Color Pencil"|"Tech"|"Graphite") { stroke(outline) } else { Stroke::NONE };
            let fill = if wire { Color32::TRANSPARENT } else { base.gamma_multiply(levels[index]) };
            painter.add(egui::Shape::convex_polygon(face.iter().map(|&i| p[i]).collect(), fill, edge));
        }
        if style == "Wireframe" || style == "Bounding Box" {
            let hidden = at(0.40,0.57);
            for index in [1,4,6] { painter.line_segment([p[index],hidden],stroke(theme::STYLE_WIRE)); }
            if style == "Bounding Box" {
                for point in p { painter.rect_filled(Rect::from_center_size(point,Vec2::splat(3.0)),0.0,theme::STYLE_WIRE); }
            }
        }
        if !wire && !paper && !flat && settings.materials && settings.textures {
            for i in 1..4 {
                let t = i as f32 / 4.0;
                let start = p[0] + (p[4]-p[0])*t;
                let end = p[3] + (p[5]-p[3])*t;
                painter.line_segment([start,end],stroke(theme::STYLE_INK.gamma_multiply(0.45)));
            }
        }
        if matches!(style,"Realistic"|"Acrylic") || (settings.realistic_materials && settings.materials && !wire && !paper && !flat) {
            painter.line_segment([at(0.28,0.42),at(0.40,0.30)],stroke(theme::STYLE_WIRE));
        }
        if matches!(style,"Graphite"|"Color Pencil"|"Pastel") {
            for i in 1..6 {
                let t = i as f32 / 6.0;
                let a = p[3] + (p[5]-p[3])*t;
                let b = p[2] + (p[6]-p[2])*t;
                painter.line_segment([a,b],stroke(outline.gamma_multiply(0.6)));
            }
        }
    }
    // Category symbols are deliberately independent of the scene and each other.
    let r = rect.height() * 0.065;
    let c = at(0.75,0.36);
    if settings.visible(1) { painter.circle_stroke(c,r,stroke(theme::STYLE_PASTEL)); }
    let c = at(0.89,0.36);
    if settings.visible(2) {
        painter.circle_stroke(c,r*0.55,stroke(theme::SAFE_FRAME_COLOR));
        for i in 0..8 {
            let angle = i as f32 * std::f32::consts::TAU / 8.0;
            let v = Vec2::new(angle.cos(),angle.sin());
            painter.line_segment([c+v*r*0.7,c+v*r],stroke(theme::SAFE_FRAME_COLOR));
        }
    }
    let c = at(0.75,0.59);
    if settings.visible(3) {
        painter.rect_stroke(Rect::from_center_size(c,Vec2::new(r*1.5,r)),0.0,stroke(theme::STYLE_WIRE),egui::StrokeKind::Inside);
        painter.add(egui::Shape::closed_line(vec![c+Vec2::new(r*0.75,0.0),c+Vec2::new(r*1.3,-r*0.6),c+Vec2::new(r*1.3,r*0.6)],stroke(theme::STYLE_WIRE)));
    }
    let c = at(0.89,0.59);
    if settings.visible(4) {
        painter.line_segment([c-Vec2::new(r,0.0),c+Vec2::new(r,0.0)],stroke(theme::AXIS_X));
        painter.line_segment([c-Vec2::new(0.0,r),c+Vec2::new(0.0,r)],stroke(theme::AXIS_YZ));
    }
    if settings.visible(5) {
        let points = (0..=20).map(|i| {
            let t = i as f32 / 20.0;
            at(0.69+t*0.26,0.82+(t*std::f32::consts::TAU*2.0).sin()*0.055)
        }).collect();
        painter.add(egui::Shape::line(points,stroke(theme::STYLE_TECH)));
    }
}

pub(crate) fn sample_ui(ui: &mut egui::Ui, locale: Locale, style: &str, settings: Settings) {
    let width = ui.available_width().clamp(1.0, theme::STYLE_SAMPLE_WIDTH);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width,theme::STYLE_SAMPLE_HEIGHT),egui::Sense::hover());
    paint_sample(ui.painter(),rect,locale,style,settings);
}

pub(crate) fn viewport_sample(painter: &egui::Painter, viewport: Rect, locale: Locale, style: &str, settings: Settings) {
    // Opt-in noninteractive panel; keep the cube, labels and navigation controls unobstructed.
    let width = (viewport.width()*0.48).min(theme::STYLE_SAMPLE_WIDTH);
    let height = (viewport.height()*0.48).min(theme::STYLE_SAMPLE_HEIGHT);
    if width < theme::STYLE_SAMPLE_MIN || height < theme::STYLE_SAMPLE_MIN*0.6 { return; }
    let center = viewport.left_top() + Vec2::new(viewport.width()*0.32,viewport.height()*0.50);
    paint_sample(painter,Rect::from_center_size(center,Vec2::new(width,height)),locale,style,settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_reject_invalid() {
        let mut s = Settings { lighting: Lighting::Scene, shadows: true, show_sample: true, ..Default::default() };
        s.set_visible(2,false);
        assert_eq!(Settings::decode(&s.encode()),Some(s));
        assert!(Settings::decode("2,0,63").is_none());
        assert!(Settings::decode("0,0,64").is_none());
        assert!(Settings::decode("0,256,63").is_none());
        assert!(Settings::decode("0,0,63,0").is_none());
        s.reset_style();
        assert!(!s.visible(2));
        assert!(s.show_sample);
        assert!(!s.shadows);
    }

    #[test]
    fn category_mask_and_styles_are_stable() {
        let mut s = Settings::default();
        for i in 0..CATEGORIES.len() { assert!(s.visible(i)); s.set_visible(i,false); }
        assert_eq!(s.categories,0);
        s.set_visible(100,true);
        assert_eq!(s.categories,0);
        assert!(!s.visible(100));
        assert_eq!(&SHADING[..5],&["Default Shading","Wireframe","Edged Faces","Clay","Bounding Box"]);
        assert_eq!(PRIMARY_STYLES.len()+STYLIZED.len(),SHADING.len());
        for key in SHADING.iter().chain(CATEGORIES.iter()) { assert!(Locale::Es.has_translation(key),"{key}"); }
        assert!(PRIMARY_STYLES.iter().chain(STYLIZED.iter()).all(|key| SHADING.contains(key)));
    }
}
