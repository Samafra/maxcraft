//! Material-editor UI drafts only: no shader evaluation, scene assignment or asset I/O.
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::settings_dialogs::decimal;

const MAPS: &[&str] = &["Bitmap", "Checker", "Gradient", "Noise"];
const SLOT_COUNT: usize = 6;

#[derive(Clone)]
struct Material {
    name: String,
    color: Color32,
    roughness: f64,
    metalness: f64,
}

impl Default for Material {
    fn default() -> Self {
        Self { name: String::new(), color: theme::MATERIAL_SAMPLE, roughness: 0.5, metalness: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Material(usize),
    Map(&'static str),
}

#[derive(Clone)]
struct Node {
    id: usize,
    kind: Kind,
    position: Vec2,
}

#[derive(Clone)]
pub(crate) struct MaterialDrafts {
    slots: [Material; SLOT_COUNT],
    slot: usize,
    nodes: Vec<Node>,
    links: Vec<(usize, usize)>,
    next_id: usize,
    selected: Option<usize>,
    source: Option<usize>,
    search: String,
    clipboard: Option<Material>,
    compact_browser: bool,
}

impl Default for MaterialDrafts {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| Material::default()),
            slot: 0, nodes: Vec::new(), links: Vec::new(), next_id: 0,
            selected: None, source: None, search: String::new(),
            clipboard: None, compact_browser: false,
        }
    }
}

fn sample(ui: &mut egui::Ui, color: Color32, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(theme::MATERIAL_SLOT_SIZE), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, theme::VIEW_PERSPECTIVE);
    // Original illustrative shaded disc, not a material evaluation.
    let radius = rect.width() * 0.38;
    for i in (1..=16).rev() {
        let t = i as f32 / 16.0;
        let strength = 1.0 - t * 0.72;
        let shade = |channel: u8| (f32::from(channel) * strength).round() as u8;
        painter.circle_filled(rect.center() + Vec2::new(-radius * (1.0 - t) * 0.3, -radius * (1.0 - t) * 0.3), radius * t,
            Color32::from_rgb(shade(color.r()), shade(color.g()), shade(color.b())));
    }
    painter.rect_stroke(rect, 0.0, Stroke::new(theme::VIEW_BORDER, if selected { theme::ACTIVE_BORDER } else { theme::GRID }), egui::StrokeKind::Inside);
    response
}

fn parameters(ui: &mut egui::Ui, locale: Locale, material: &mut Material) {
    ui.strong(locale.text("Physical Material"));
    ui.horizontal_wrapped(|ui| {
        ui.label(locale.text("Name"));
        let _ = ui.text_edit_singleline(&mut material.name);
    });
    egui::CollapsingHeader::new(locale.text("Basic Parameters")).default_open(true).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text("Base Color"));
            let _ = ui.color_edit_button_srgba(&mut material.color);
        });
        decimal(ui, locale, "Roughness", &mut material.roughness, 0.0, 1.0);
        decimal(ui, locale, "Metalness", &mut material.metalness, 0.0, 1.0);
    });
    let _ = ui.add_enabled(false, egui::Button::new(locale.text("Assign to Selection")));
}

fn node_rect(origin: Pos2, node: &Node) -> Rect {
    Rect::from_min_size(origin + node.position, Vec2::new(theme::MATERIAL_NODE_WIDTH, theme::MATERIAL_NODE_HEIGHT))
}

fn socket(rect: Rect, output: bool) -> Pos2 {
    Pos2::new(if output { rect.right() } else { rect.left() }, rect.center().y)
}

impl MaterialDrafts {
    fn add_node(&mut self, kind: Kind) {
        if let Some(node) = self.nodes.iter().find(|node| matches!(kind, Kind::Material(_)) && node.kind == kind) {
            self.selected = Some(node.id);
            return;
        }
        if self.nodes.len() >= theme::MATERIAL_NODE_LIMIT {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let col = self.nodes.len() % 3;
        let row = self.nodes.len() / 3;
        self.nodes.push(Node {
            id, kind, position: Vec2::new(theme::MATERIAL_GRAPH_INSET + col as f32 * theme::MATERIAL_NODE_STEP_X,
                theme::MATERIAL_GRAPH_INSET + row as f32 * theme::MATERIAL_NODE_STEP_Y),
        });
        self.selected = Some(id);
    }

    fn connect(&mut self, from: usize, to: usize) -> bool {
        let valid_source = self.nodes.iter().any(|n| n.id == from && matches!(n.kind, Kind::Map(_)));
        let valid_target = self.nodes.iter().any(|n| n.id == to && matches!(n.kind, Kind::Material(_)));
        if !valid_source || !valid_target {
            return false;
        }
        self.links.retain(|&(_, target)| target != to);
        self.links.push((from, to));
        true
    }

    fn delete_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            self.nodes.retain(|n| n.id != id);
            self.links.retain(|&(from, to)| from != id && to != id);
            if self.source == Some(id) {
                self.source = None;
            }
        }
    }

    fn copy_slot(&mut self) {
        self.clipboard = Some(self.slots[self.slot].clone());
    }

    fn paste_slot(&mut self) {
        if let Some(material) = &self.clipboard {
            self.slots[self.slot] = material.clone();
        }
    }

    pub(crate) fn compact(&mut self, ui: &mut egui::Ui, locale: Locale) {
        egui::Grid::new("compact_samples").num_columns(3).show(ui, |ui| {
            for (i, material) in self.slots.iter().enumerate() {
                let response = ui.push_id(i, |ui| sample(ui, material.color, self.slot == i)).inner;
                if response.on_hover_text(format!("{} {}", locale.text("Sample Slot"), i + 1)).clicked() {
                    self.slot = i;
                }
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(locale.text("Material/Map Browser")).clicked() {
                self.compact_browser = !self.compact_browser;
            }
            for key in ["Get Material", "Pick From Object", "Put to Scene", "Show Shaded Material in Viewport"] {
                let _ = ui.add_enabled(false, egui::Button::new(locale.text(key)));
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.button(locale.text("Copy Sample Slot")).clicked() { self.copy_slot(); }
            if ui.add_enabled(self.clipboard.is_some(), egui::Button::new(locale.text("Paste Sample Slot"))).clicked() { self.paste_slot(); }
            if ui.button(locale.text("Reset Sample Slot")).clicked() { self.slots[self.slot] = Material::default(); }
        });
        parameters(ui, locale, &mut self.slots[self.slot]);
        if self.compact_browser {
            ui.separator();
            ui.weak(locale.text("Browser adds nodes to the shared Slate draft."));
            self.browser(ui, locale);
        }
    }

    fn browser(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.strong(locale.text("Material/Map Browser"));
        let _ = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(locale.text("Search Materials and Maps")).desired_width(theme::MATERIAL_BROWSER_WIDTH));
        if ui.button(locale.text("Clear Search")).clicked() { self.search.clear(); }
        ui.label(format!("{}: {} / {}", locale.text("Draft Nodes"), self.nodes.len(), theme::MATERIAL_NODE_LIMIT));
        let query = self.search.trim().to_lowercase();
        let matches = |key: &str| key.to_lowercase().contains(&query) || locale.text(key).to_lowercase().contains(&query);
        let room = self.nodes.len() < theme::MATERIAL_NODE_LIMIT;
        ui.label(locale.text("Materials"));
        if matches("Physical Material") && ui.add_enabled(room, egui::Button::new(locale.text("Physical Material"))).clicked() {
            self.add_node(Kind::Material(self.slot));
        }
        ui.label(locale.text("Sample Slots"));
        for i in 0..SLOT_COUNT {
            if ui.selectable_label(self.slot == i, format!("{} {}", locale.text("Sample Slot"), i + 1)).clicked() {
                self.slot = i;
            }
        }
        ui.label(locale.text("Maps"));
        for &key in MAPS {
            if matches(key) && ui.add_enabled(room, egui::Button::new(locale.text(key))).clicked() {
                self.add_node(Kind::Map(key));
            }
        }
        if !room {
            ui.weak(locale.text("Draft node limit reached"));
        }
    }

    fn graph(&mut self, ui: &mut egui::Ui, locale: Locale) {
        let size = Vec2::new(theme::MATERIAL_GRAPH_WIDTH, theme::MATERIAL_GRAPH_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::VIEW_PERSPECTIVE);
        let step = theme::MATERIAL_GRID_STEP;
        for i in 0..=(size.x / step) as usize {
            let x = rect.left() + i as f32 * step;
            painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(theme::ICON_STROKE, theme::GRID));
        }
        for i in 0..=(size.y / step) as usize {
            let y = rect.top() + i as f32 * step;
            painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(theme::ICON_STROKE, theme::GRID));
        }
        for &(from, to) in &self.links {
            if let (Some(a), Some(b)) = (self.nodes.iter().find(|n| n.id == from), self.nodes.iter().find(|n| n.id == to)) {
                painter.line_segment([socket(node_rect(rect.min, a), true), socket(node_rect(rect.min, b), false)], Stroke::new(theme::ICON_STROKE, theme::MATERIAL_WIRE));
            }
        }
        let mut target = None;
        for node in &mut self.nodes {
            let bounds = node_rect(rect.min, node);
            let header = Rect::from_min_size(bounds.min, Vec2::new(bounds.width(), theme::MATERIAL_NODE_HEADER));
            let response = ui.interact(header, ui.id().with(("node_header", node.id)), egui::Sense::click_and_drag());
            if response.clicked() || response.dragged() {
                self.selected = Some(node.id);
            }
            if response.dragged() {
                let delta = ui.input(|input| input.pointer.delta());
                let limit = size - bounds.size() - Vec2::splat(theme::MATERIAL_GRAPH_INSET);
                node.position.x = (node.position.x + delta.x).clamp(theme::MATERIAL_GRAPH_INSET, limit.x);
                node.position.y = (node.position.y + delta.y).clamp(theme::MATERIAL_GRAPH_INSET, limit.y);
            }
            painter.rect_filled(bounds, 0.0, theme::PANEL);
            painter.rect_filled(header, 0.0, if self.selected == Some(node.id) { theme::SELECTION } else { theme::INACTIVE_WIDGET });
            painter.rect_stroke(bounds, 0.0, Stroke::new(theme::VIEW_BORDER, theme::GRID), egui::StrokeKind::Inside);
            let (title, port, output) = match node.kind {
                Kind::Material(slot) => (format!("{} {}", locale.text("Sample Slot"), slot + 1), "Base Color", false),
                Kind::Map(key) => (locale.text(key).to_owned(), "Output", true),
            };
            let font = egui::TextStyle::Small.resolve(ui.style());
            painter.text(header.center(), egui::Align2::CENTER_CENTER, title, font.clone(), theme::TEXT);
            painter.text(bounds.center(), egui::Align2::CENTER_CENTER, locale.text(port), font, theme::TEXT);
            let point = socket(bounds, output);
            let hit = Rect::from_center_size(point, Vec2::splat(theme::MATERIAL_SOCKET_HIT));
            let response = ui.interact(hit, ui.id().with(("node_socket", node.id)), egui::Sense::click());
            painter.circle_filled(point, theme::MATERIAL_SOCKET_RADIUS,
                if self.source == Some(node.id) || response.hovered() { theme::ACTIVE_BORDER } else { theme::MATERIAL_WIRE });
            if response.on_hover_text(locale.text(port)).clicked() {
                self.selected = Some(node.id);
                if output {
                    self.source = Some(node.id);
                } else {
                    target = Some(node.id);
                }
            }
        }
        let connected = match (self.source, target) {
            (Some(from), Some(to)) => self.connect(from, to),
            _ => false,
        };
        if connected {
            self.source = None;
        }
    }

    fn navigator(&self, ui: &mut egui::Ui, locale: Locale) {
        ui.strong(locale.text("Navigator"));
        let size = Vec2::new(theme::MATERIAL_NAV_WIDTH, theme::MATERIAL_NAV_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::VIEW_PERSPECTIVE);
        let scale = (size.x / theme::MATERIAL_GRAPH_WIDTH).min(size.y / theme::MATERIAL_GRAPH_HEIGHT);
        for node in &self.nodes {
            let bounds = Rect::from_min_size(rect.min + node.position * scale,
                Vec2::new(theme::MATERIAL_NODE_WIDTH, theme::MATERIAL_NODE_HEIGHT) * scale);
            painter.rect_filled(bounds, 0.0, if self.selected == Some(node.id) { theme::SELECTION } else { theme::INACTIVE_WIDGET });
        }
    }

    pub(crate) fn slate(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.selected.is_some(), egui::Button::new(locale.text("Delete"))).clicked() {
                self.delete_selected();
            }
            if ui.add_enabled(self.source.is_some(), egui::Button::new(locale.text("Cancel Connection"))).clicked() {
                self.source = None;
            }
            ui.weak(locale.text("Click a map output, then a material input"));
        });
        egui::ScrollArea::horizontal().id_salt("slate_horizontal").show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(theme::MATERIAL_BROWSER_WIDTH);
                    self.browser(ui, locale);
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.strong(locale.text("Active View"));
                    self.graph(ui, locale);
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_width(theme::MATERIAL_PROPERTIES_WIDTH);
                    self.navigator(ui, locale);
                    ui.separator();
                    ui.strong(locale.text("Parameter Editor"));
                    match self.selected.and_then(|id| self.nodes.iter().find(|n| n.id == id).map(|n| n.kind)) {
                        Some(Kind::Material(slot)) => parameters(ui, locale, &mut self.slots[slot]),
                        Some(Kind::Map(key)) => {
                            ui.label(locale.text(key));
                            ui.weak(locale.text("Pending material engine"));
                        }
                        None => { ui.weak(locale.text("No node selected")); }
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_links_require_map_to_material_and_cleanup_on_delete() {
        let mut d = MaterialDrafts::default();
        d.add_node(Kind::Map("Checker"));
        d.add_node(Kind::Material(0));
        assert!(d.connect(0, 1));
        assert!(!d.connect(1, 0));
        d.add_node(Kind::Map("Noise"));
        assert!(d.connect(2, 1));
        assert_eq!(d.links, vec![(2, 1)]);
        d.delete_selected();
        assert!(d.links.is_empty());
        d.add_node(Kind::Material(0));
        assert_eq!(d.nodes.len(), 2);
    }

    #[test]
    fn copied_slots_are_independent_and_reset_does_not_change_source() {
        let mut d = MaterialDrafts::default();
        d.slots[0].roughness = 0.8;
        d.copy_slot();
        d.slot = 1;
        d.paste_slot();
        assert_eq!(d.slots[1].roughness, 0.8);
        d.slots[1] = Material::default();
        assert_eq!(d.slots[1].roughness, 0.5);
        assert_eq!(d.slots[0].roughness, 0.8);
    }

    #[test]
    fn samples_are_independent_and_catalog_is_localized() {
        let mut d = MaterialDrafts::default();
        d.slots[0].roughness = 0.8;
        assert_eq!(d.slots[1].roughness, 0.5);
        for key in MAPS.iter().copied().chain(["Physical Material", "Base Color", "Roughness", "Metalness", "Sample Slot"]) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
