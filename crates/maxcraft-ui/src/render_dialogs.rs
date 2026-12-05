//! Rendering configuration drafts, independent of renderer and scene engines.
use eframe::egui;
use maxcraft_i18n::Locale;
use crate::settings_dialogs::{choices, combo, decimal, integer};

const TIME_OUTPUT: &[&str] = &["Single", "Active Time Segment", "Range", "Frames"];
const AREAS: &[&str] = &["View", "Selected", "Region", "Crop", "Blowup"];
const TARGETS: &[&str] = &["Render Production", "Render Iterative", "ActiveShade"];
const VIEWS: &[&str] = &["Active Viewport", "Top", "Front", "Left", "Perspective"];
const TABS: &[&str] = &["Common", "Renderer", "Render Elements"];
const ENV_TABS: &[&str] = &["Environment", "Effects"];
const ATMOSPHERE: &[&str] = &["Fire Effect", "Fog", "Volume Fog", "Volume Light"];
const EFFECTS: &[&str] = &["Blur", "Brightness and Contrast", "Color Balance", "Film Grain"];
const ELEMENTS: &[&str] = &["Diffuse", "Specular", "Reflection", "Refraction", "Shadow", "Z Depth", "Alpha"];
const CHANNELS: &[&str] = &["RGB", "Red", "Green", "Blue", "Alpha"];

#[derive(Clone)]
struct EffectDraft {
    kind: &'static str,
    name: String,
    active: bool,
}

#[derive(Clone, Default)]
struct EffectList {
    items: Vec<EffectDraft>,
    selected: Option<usize>,
    adding: bool,
}

impl EffectList {
    fn add(&mut self, kind: &'static str, name: &str) {
        self.items.push(EffectDraft { kind, name: name.to_owned(), active: true });
        self.selected = Some(self.items.len() - 1);
    }

    fn remove(&mut self) {
        if let Some(i) = self.selected {
            self.items.remove(i);
            self.selected = if self.items.is_empty() { None } else { Some(i.min(self.items.len() - 1)) };
        }
    }

    fn move_selected(&mut self, up: bool) {
        if let Some(i) = self.selected {
            let next = if up { i.saturating_sub(1) } else { (i + 1).min(self.items.len() - 1) };
            self.items.swap(i, next);
            self.selected = Some(next);
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, locale: Locale, types: &[&'static str], empty_label: &str) {
        ui.group(|ui| {
            if self.items.is_empty() {
                ui.weak(locale.text(empty_label));
            }
            for (index, item) in self.items.iter().enumerate() {
                let label = format!("{} ({})", item.name, locale.text(item.kind));
                if ui.selectable_label(self.selected == Some(index), label).clicked() {
                    self.selected = Some(index);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(locale.text("Add")).clicked() { self.adding = !self.adding; }
            if ui.add_enabled(self.selected.is_some(), egui::Button::new(locale.text("Delete"))).clicked() { self.remove(); }
            if ui.add_enabled(self.selected.is_some_and(|i| i > 0), egui::Button::new(locale.text("Move Up"))).clicked() { self.move_selected(true); }
            if ui.add_enabled(self.selected.is_some_and(|i| i + 1 < self.items.len()), egui::Button::new(locale.text("Move Down"))).clicked() { self.move_selected(false); }
            let _ = ui.add_enabled(false, egui::Button::new(locale.text("Merge...")));
        });
        if self.adding {
            ui.label(locale.text("Available draft types"));
            for &kind in types {
                if ui.button(locale.text(kind)).clicked() {
                    self.add(kind, locale.text(kind));
                    self.adding = false;
                }
            }
        }
        if let Some(index) = self.selected {
            let item = &mut self.items[index];
            ui.horizontal_wrapped(|ui| {
                ui.label(locale.text("Name"));
                let _ = ui.text_edit_singleline(&mut item.name);
            });
            ui.checkbox(&mut item.active, locale.text("Active"));
        }
    }
}

#[derive(Clone)]
pub(crate) struct RenderDrafts {
    target: usize,
    view: usize,
    time: usize,
    start: i32,
    end: i32,
    nth: i32,
    base: i32,
    frames: String,
    area: usize,
    width: i32,
    height: i32,
    pixel_aspect: f64,
    save_file: bool,
    output: String,
    frame_window: bool,
    background: egui::Color32,
    tint: egui::Color32,
    ambient: egui::Color32,
    level: f64,
    atmosphere: EffectList,
    effects: EffectList,
    interactive: bool,
    preview: usize,
    elements: EffectList,
    elements_enabled: bool,
    channel: usize,
    frame_zoom: f32,
}

impl Default for RenderDrafts {
    fn default() -> Self {
        Self {
            target: 0, view: 0, time: 0, start: 0, end: 100, nth: 1, base: 0,
            frames: String::new(), area: 0, width: 1280, height: 720, pixel_aspect: 1.0,
            save_file: false, output: String::new(), frame_window: true,
            background: egui::Color32::BLACK, tint: egui::Color32::WHITE,
            ambient: egui::Color32::BLACK, level: 1.0,
            atmosphere: EffectList::default(), effects: EffectList::default(),
            interactive: false, preview: 0,
            elements: EffectList::default(), elements_enabled: true, channel: 0, frame_zoom: 1.0,
        }
    }
}

fn color(ui: &mut egui::Ui, locale: Locale, key: &str, value: &mut egui::Color32) {
    ui.horizontal_wrapped(|ui| {
        ui.label(locale.text(key));
        let _ = ui.color_edit_button_srgba(value);
    });
}

fn tabs(ui: &mut egui::Ui, locale: Locale, tab: &mut usize, labels: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        for (i, key) in labels.iter().enumerate() {
            ui.selectable_value(tab, i, locale.text(key));
        }
    });
    ui.separator();
}

impl RenderDrafts {
    pub(crate) fn render_setup(&mut self, ui: &mut egui::Ui, locale: Locale, tab: &mut usize) {
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text("Target"));
            combo(ui, locale, "render_target", &mut self.target, TARGETS);
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text("View to Render"));
            combo(ui, locale, "render_view", &mut self.view, VIEWS);
        });
        ui.label(locale.text("No renderer installed"));
        let _ = ui.add_enabled(false, egui::Button::new(locale.text("Render")));
        tabs(ui, locale, tab, TABS);
        match *tab {
            1 => {
                ui.strong(locale.text("Renderer"));
                ui.label(locale.text("No renderer installed"));
                ui.weak(locale.text("Renderer parameters require an installed engine."));
                return;
            }
            2 => {
                ui.checkbox(&mut self.elements_enabled, locale.text("Enable Render Elements"));
                ui.add_enabled_ui(self.elements_enabled, |ui| {
                    self.elements.show(ui, locale, ELEMENTS, "No render elements configured");
                });
                ui.weak(locale.text("Render element drafts only; no passes are generated."));
                return;
            }
            _ => {}
        }
        egui::CollapsingHeader::new(locale.text("Common Parameters")).default_open(true).show(ui, |ui| {
            ui.group(|ui| {
                ui.strong(locale.text("Time Output"));
                choices(ui, locale, &mut self.time, TIME_OUTPUT);
                ui.add_enabled_ui(self.time == 2, |ui| {
                    integer(ui, locale, "Start Time", &mut self.start, -100000, self.end);
                    integer(ui, locale, "End Time", &mut self.end, self.start, 100000);
                });
                ui.add_enabled_ui(matches!(self.time, 1 | 2), |ui| {
                    integer(ui, locale, "Every Nth Frame", &mut self.nth, 1, 100000);
                    integer(ui, locale, "File Number Base", &mut self.base, -99999, 99999);
                });
                ui.add_enabled_ui(self.time == 3, |ui| {
                    let _ = ui.text_edit_singleline(&mut self.frames);
                });
            });
            ui.group(|ui| {
                ui.strong(locale.text("Area to Render"));
                combo(ui, locale, "render_area", &mut self.area, AREAS);
            });
            ui.group(|ui| {
                ui.strong(locale.text("Output Size"));
                integer(ui, locale, "Width", &mut self.width, 1, 32768);
                integer(ui, locale, "Height", &mut self.height, 1, 32768);
                for (width, height) in [(640, 480), (1280, 720), (1920, 1080)] {
                    if ui.button(format!("{width} × {height}")).clicked() {
                        self.width = width;
                        self.height = height;
                    }
                }
                ui.label(format!("{}: {:.4}", locale.text("Image Aspect"), f64::from(self.width) / f64::from(self.height)));
                decimal(ui, locale, "Pixel Aspect", &mut self.pixel_aspect, 0.01, 100.0);
            });
            ui.group(|ui| {
                ui.strong(locale.text("Render Output"));
                ui.checkbox(&mut self.save_file, locale.text("Save File"));
                ui.add_enabled_ui(self.save_file, |ui| {
                    let _ = ui.text_edit_singleline(&mut self.output);
                });
                let _ = ui.add_enabled(false, egui::Button::new(locale.text("Files...")));
                ui.checkbox(&mut self.frame_window, locale.text("Rendered Frame Window"));
            });
        });
    }

    // A fitted outline shows the accepted output proportions, not a render.
    // The logical canvas stays bounded even for very large output dimensions.
    fn frame_outline(&self, size: egui::Vec2) -> egui::Vec2 {
        let aspect = self.width as f32 / self.height as f32;
        let width = size.x.min(size.y * aspect);
        egui::Vec2::new(width, width / aspect) * self.frame_zoom
    }

    pub(crate) fn frame_window(&mut self, ui: &mut egui::Ui, locale: Locale) {
        use maxcraft_theme as theme;
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text("Channel"));
            combo(ui, locale, "frame_channel", &mut self.channel, CHANNELS);
            if ui.button(locale.text("Fit Image")).clicked() { self.frame_zoom = 1.0; }
            ui.add(egui::Slider::new(&mut self.frame_zoom, 0.25..=4.0).text(locale.text("Zoom")));
        });
        ui.horizontal_wrapped(|ui| {
            for key in ["Render", "Save As...", "Copy"] {
                ui.add_enabled(false, egui::Button::new(locale.text(key)));
            }
        });
        ui.label(format!("{}: {} x {}", locale.text("Output Size"), self.width, self.height));
        let size = egui::Vec2::new(ui.available_width().clamp(1.0, theme::GRAPH_CANVAS_WIDTH), theme::GRAPH_CANVAS_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::VIEW_PERSPECTIVE);
        let outline = egui::Rect::from_center_size(rect.center(), self.frame_outline(size));
        painter.rect_stroke(outline, 0.0, egui::Stroke::new(theme::VIEW_BORDER, theme::GRID), egui::StrokeKind::Inside);
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, locale.text("No render output"),
            egui::TextStyle::Body.resolve(ui.style()), theme::TEXT);
        ui.weak(locale.text("Output outline only; no image has been rendered."));
    }

    pub(crate) fn environment(&mut self, ui: &mut egui::Ui, locale: Locale, tab: &mut usize) {
        tabs(ui, locale, tab, ENV_TABS);
        if *tab == 0 {
            egui::CollapsingHeader::new(locale.text("Common Parameters")).default_open(true).show(ui, |ui| {
                ui.group(|ui| {
                    ui.strong(locale.text("Background"));
                    color(ui, locale, "Color", &mut self.background);
                    ui.label(locale.text("Environment Map"));
                    let _ = ui.add_enabled(false, egui::Button::new(locale.text("None")));
                    let mut use_map = false;
                    ui.add_enabled_ui(false, |ui| {
                        ui.checkbox(&mut use_map, locale.text("Use Map"));
                    });
                });
                ui.group(|ui| {
                    ui.strong(locale.text("Global Lighting"));
                    color(ui, locale, "Tint", &mut self.tint);
                    decimal(ui, locale, "Level", &mut self.level, 0.0, 1000000.0);
                    color(ui, locale, "Ambient", &mut self.ambient);
                });
            });
            egui::CollapsingHeader::new(locale.text("Exposure Control")).default_open(true).show(ui, |ui| {
                let _ = ui.add_enabled(false, egui::Button::new(locale.text("No Exposure Control")));
            });
            egui::CollapsingHeader::new(locale.text("Atmosphere")).default_open(true).show(ui, |ui| {
                self.atmosphere.show(ui, locale, ATMOSPHERE, "No effects configured");
            });
        } else {
            egui::CollapsingHeader::new(locale.text("Effects")).default_open(true).show(ui, |ui| {
                self.effects.show(ui, locale, EFFECTS, "No effects configured");
                ui.group(|ui| {
                    ui.strong(locale.text("Preview"));
                    choices(ui, locale, &mut self.preview, &["All", "Current"]);
                    ui.checkbox(&mut self.interactive, locale.text("Interactive"));
                    ui.add_enabled_ui(false, |ui| {
                        for key in ["Show Original", "Update Scene", "Update Effect"] {
                            let _ = ui.button(locale.text(key));
                        }
                    });
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_drafts_can_be_reordered_and_deleted() {
        let mut list = EffectList::default();
        list.add("Blur", "Blur");
        list.add("Film Grain", "Film Grain");
        list.move_selected(true);
        assert_eq!(list.items[0].kind, "Film Grain");
        list.remove();
        assert_eq!(list.items.len(), 1);
        list.remove();
        assert_eq!(list.selected, None);
        list.move_selected(false);
    }

    #[test]
    fn render_elements_are_separate_and_frame_outline_is_bounded_at_fit() {
        let mut draft = RenderDrafts::default();
        draft.elements.add("Diffuse", "Diffuse");
        assert!(draft.effects.items.is_empty() && draft.atmosphere.items.is_empty());
        let size = egui::Vec2::new(400.0, 300.0);
        let fit = draft.frame_outline(size);
        assert!(fit.x <= size.x && fit.y <= size.y);
        assert!((fit.x / fit.y - 1280.0 / 720.0).abs() < 0.001);
        draft.frame_zoom = 2.0;
        assert_eq!(draft.frame_outline(size), fit * 2.0);
        for key in ELEMENTS.iter().chain(CHANNELS) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }

    #[test]
    fn render_defaults_and_catalogs() {
        let draft = RenderDrafts::default();
        assert_eq!((draft.width, draft.height), (1280, 720));
        assert!(draft.effects.items.is_empty() && draft.atmosphere.items.is_empty());
        for key in TIME_OUTPUT.iter().chain(AREAS).chain(TARGETS).chain(VIEWS).chain(TABS).chain(ENV_TABS).chain(ATMOSPHERE).chain(EFFECTS) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
