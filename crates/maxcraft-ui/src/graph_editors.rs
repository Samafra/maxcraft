//! Empty-scene graph editor UI. No animation tracks or scene nodes are fabricated.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GraphMode {
    Curve,
    Dope,
    Schematic,
}

#[derive(Clone)]
pub(crate) struct GraphEditors {
    mode: GraphMode,
    filters: String,
    hierarchy: bool,
    show_grid: bool,
    zoom: f32,
    offset: Vec2,
}

impl Default for GraphEditors {
    fn default() -> Self {
        Self { mode: GraphMode::Curve, filters: String::new(), hierarchy: true, show_grid: true, zoom: 1.0, offset: Vec2::ZERO }
    }
}

impl GraphEditors {
    pub(crate) fn set_mode(&mut self, mode: GraphMode) {
        if self.mode != mode {
            self.mode = mode;
            self.reset_view();
        }
    }

    fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.offset = Vec2::ZERO;
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale,
        timeline: (crate::timeline::PreviewTime, crate::timeline::TimeDisplay, i32)) {
        let (time, display, frame) = timeline;
        if self.mode != GraphMode::Schematic {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}: {}", locale.text("Frame"), display.format(time.clamp(frame), time.rate)));
                ui.label(format!("{}: {} / {}", locale.text("Animation Range"), time.start, time.end));
            });
            ui.weak(locale.text("Timeline reference only; no animation tracks"));
        }
        if self.mode == GraphMode::Schematic {
            egui::menu::bar(ui, |ui| {
                for (label, commands) in [
                    ("Edit", &["Select All", "Select None", "Connect", "Delete"][..]),
                    ("View", &["Zoom Extents", "Pan View"][..]),
                    ("Options", &["Preferences..."][..]),
                ] {
                    ui.menu_button(locale.text(label), |ui| {
                        for key in commands {
                            if *key == "Zoom Extents" {
                                if ui.button(locale.text(key)).clicked() {
                                    self.reset_view();
                                    ui.close_menu();
                                }
                            } else {
                                let _ = ui.add_enabled(false, egui::Button::new(locale.text(key)));
                            }
                        }
                    });
                }
            });
        } else {
            egui::menu::bar(ui, |ui| {
                for (label, commands) in [
                    ("Edit", &["Select All", "Select None", "Delete"][..]),
                    ("Controllers", &["Assign Controller"][..]),
                    ("Keys", &["Create Key", "Delete Key"][..]),
                    ("View", &["Zoom Extents", "Pan View"][..]),
                ] {
                    ui.menu_button(locale.text(label), |ui| {
                        for key in commands {
                            if *key == "Zoom Extents" {
                                if ui.button(locale.text(key)).clicked() {
                                    self.reset_view();
                                    ui.close_menu();
                                }
                            } else {
                                let _ = ui.add_enabled(false, egui::Button::new(locale.text(key)));
                            }
                        }
                    });
                }
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if self.mode == GraphMode::Schematic {
                ui.radio_value(&mut self.hierarchy, true, locale.text("Hierarchy Mode"));
                ui.radio_value(&mut self.hierarchy, false, locale.text("Reference Mode"));
                let _ = ui.add_enabled(false, egui::Button::new(locale.text("Connect")));
            } else {
                let _ = ui.add_enabled(false, egui::Button::new(locale.text("Create Key")));
                let _ = ui.add_enabled(false, egui::Button::new(locale.text("Delete Key")));
                let _ = ui.add_enabled(false, egui::Button::new(locale.text("Assign Controller")));
            }
            ui.checkbox(&mut self.show_grid, locale.text("Show Grids"));
            if ui.button(locale.text("Zoom Extents")).clicked() {
                self.reset_view();
            }
            let _ = ui.add(egui::Slider::new(&mut self.zoom, 0.5..=4.0).text(locale.text("Zoom")));
        });
        ui.separator();
        if self.mode == GraphMode::Schematic {
            self.canvas(ui, locale);
        } else {
            egui::ScrollArea::horizontal().id_salt("track_editor_horizontal").show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(theme::GRAPH_TREE_WIDTH);
                        ui.strong(locale.text("Controller Window"));
                        let _ = ui.add(egui::TextEdit::singleline(&mut self.filters).hint_text(locale.text("Type to search")).desired_width(theme::GRAPH_TREE_WIDTH));
                        ui.weak(locale.text("No animation tracks"));
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.strong(locale.text("Key Window"));
                        self.canvas(ui, locale);
                    });
                });
            });
        }
        ui.weak(locale.text("Drag the graph to pan"));
    }

    fn canvas(&mut self, ui: &mut egui::Ui, locale: Locale) {
        let width = if self.mode == GraphMode::Schematic { theme::GRAPH_WINDOW_WIDTH - theme::GRAPH_TREE_WIDTH } else { theme::GRAPH_CANVAS_WIDTH };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, theme::GRAPH_CANVAS_HEIGHT), egui::Sense::drag());
        if response.dragged() {
            let delta = ui.input(|input| input.pointer.delta());
            self.offset.x = (self.offset.x + delta.x).clamp(-theme::GRAPH_PAN_LIMIT, theme::GRAPH_PAN_LIMIT);
            self.offset.y = (self.offset.y + delta.y).clamp(-theme::GRAPH_PAN_LIMIT, theme::GRAPH_PAN_LIMIT);
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::VIEW_PERSPECTIVE);
        let plot = Rect::from_min_max(rect.min + Vec2::splat(theme::GRAPH_LABEL_MARGIN), rect.max - Vec2::splat(theme::GRAPH_LABEL_MARGIN));
        let step = theme::GRAPH_STEP * self.zoom;
        let origin = plot.left_top() + self.offset;
        let font = egui::TextStyle::Small.resolve(ui.style());
        if self.show_grid {
            let first = ((plot.left() - origin.x) / step).ceil() as i32;
            let last = ((plot.right() - origin.x) / step).floor() as i32;
            for i in first..=last {
                let x = origin.x + i as f32 * step;
                painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(theme::GRID_STROKE, theme::GRID));
                if self.mode != GraphMode::Schematic {
                    painter.text(Pos2::new(x, rect.bottom()), egui::Align2::CENTER_BOTTOM, (i * 10).to_string(), font.clone(), theme::TEXT);
                }
            }
            let first = ((plot.top() - origin.y) / step).ceil() as i32;
            let last = ((plot.bottom() - origin.y) / step).floor() as i32;
            for i in first..=last {
                let y = origin.y + i as f32 * step;
                painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(theme::GRID_STROKE, theme::GRID));
                if self.mode == GraphMode::Curve {
                    painter.text(Pos2::new(plot.left(), y), egui::Align2::RIGHT_CENTER, (-i).to_string(), font.clone(), theme::TEXT);
                }
            }
        }
        let message = if self.mode == GraphMode::Schematic { "Empty scene" } else { "No animation tracks" };
        painter.text(plot.center(), egui::Align2::CENTER_CENTER, locale.text(message), egui::TextStyle::Body.resolve(ui.style()), theme::TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_modes_reset_navigation_without_scene_data() {
        let mut editor = GraphEditors {
            zoom: 2.0,
            offset: Vec2::new(25.0, 10.0),
            ..Default::default()
        };
        editor.set_mode(GraphMode::Dope);
        assert_eq!(editor.zoom, 1.0);
        assert_eq!(editor.offset, Vec2::ZERO);
        editor.set_mode(GraphMode::Schematic);
        assert_eq!(editor.mode, GraphMode::Schematic);
    }
}
