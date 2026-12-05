//! Real scene hierarchy and explicitly separate legacy viewport samples.
mod real;
use crate::SceneAdapter;
use eframe::egui::{self, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

pub(crate) const COLUMNS: [&str; 5] = ["Name", "Type", "Layer", "Hidden", "Frozen"];

/// Presentation only: never stored in the scene or object undo history.
pub(crate) struct Columns {
    pub(crate) visible: [bool; 5],
    pub(crate) widths: [f32; 5],
    pub(crate) sort: usize,
    pub(crate) descending: bool,
    pub(crate) collapsed: u64,
    pub(crate) locked: bool,
    pub(crate) search_properties: bool,
}

impl Default for Columns {
    fn default() -> Self {
        Self { visible: [true; 5], widths: theme::EXPLORER_COLUMN_WIDTHS,
            sort: 0, descending: false, collapsed: 0, locked: false, search_properties: false }
    }
}

impl Columns {
    // Allocate one fixed row and derive every cell from the same geometry.
    // Child widgets cannot shift the next column when their text is too wide.
    fn cell_rects(&self, origin: egui::Pos2) -> [Option<egui::Rect>; 5] {
        let mut x = origin.x;
        std::array::from_fn(|index| {
            if !self.visible[index] { return None; }
            let rect = egui::Rect::from_min_size(egui::pos2(x, origin.y),
                Vec2::new(self.widths[index], theme::EXPLORER_BUTTON_SIZE));
            x = rect.right();
            Some(rect)
        })
    }

    pub(crate) fn allocate_row(&self, ui: &mut egui::Ui) -> [Option<egui::Rect>; 5] {
        let width: f32 = self.widths.iter().zip(self.visible)
            .filter_map(|(&width, visible)| visible.then_some(width)).sum();
        let (row, _) = ui.allocate_exact_size(Vec2::new(width, theme::EXPLORER_BUTTON_SIZE), egui::Sense::hover());
        self.cell_rects(row.min)
    }

    pub(crate) fn header(&mut self, ui: &mut egui::Ui, locale: Locale) {
        for (index, rect) in self.allocate_row(ui).into_iter().enumerate() {
            let Some(rect) = rect else { continue; };
            let label = locale.text(COLUMNS[index]);
            let response = ui.interact(rect, ui.id().with(("explorer_header", index)), egui::Sense::click());
            if response.clicked() {
                if self.sort == index { self.descending = !self.descending; }
                else { self.sort = index; self.descending = false; }
            }
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label));
            let visuals = ui.style().interact(&response);
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, visuals.bg_fill);
            painter.line_segment([rect.right_top(), rect.right_bottom()], visuals.bg_stroke);
            let active = self.sort == index;
            let mut text_rect = rect.shrink2(Vec2::new(theme::EXPLORER_CELL_PADDING, 0.0));
            if active {
                text_rect.max.x -= theme::EXPLORER_SORT_SIZE + theme::EXPLORER_CELL_PADDING;
            }
            painter.with_clip_rect(text_rect).text(
                text_rect.left_center(), egui::Align2::LEFT_CENTER, label,
                egui::TextStyle::Button.resolve(ui.style()), visuals.text_color());
            if active {
                // Vector chevron: does not depend on glyphs in the bundled font.
                let r = theme::EXPLORER_SORT_SIZE / 2.0;
                let center = egui::pos2(rect.right() - theme::EXPLORER_CELL_PADDING - r, rect.center().y);
                let direction = if self.descending { 1.0 } else { -1.0 };
                let tip = center + Vec2::new(0.0, direction * r / 2.0);
                let stroke = egui::Stroke::new(theme::ICON_STROKE, visuals.text_color());
                painter.line_segment([center + Vec2::new(-r, -direction * r / 2.0), tip], stroke);
                painter.line_segment([tip, center + Vec2::new(r, -direction * r / 2.0)], stroke);
            }
            response.on_hover_text(label);
        }
    }

    fn customize(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.menu_button(locale.text("Explorer Columns"), |ui| {
            for (index, key) in COLUMNS.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_enabled(index != 0, egui::Checkbox::new(&mut self.visible[index], locale.text(key)));
                    ui.add(egui::DragValue::new(&mut self.widths[index])
                        .range(theme::EXPLORER_COLUMN_MIN..=theme::EXPLORER_COLUMN_MAX).speed(1.0));
                });
            }
            if ui.button(locale.text("Reset Columns")).clicked() {
                self.visible = [true; 5];
                self.widths = theme::EXPLORER_COLUMN_WIDTHS;
                self.sort = 0;
                self.descending = false;
            }
        });
    }
}

#[derive(Default)]
pub(crate) struct Explorer {
    // Default to the real document. Sample layer mode remains separate.
    samples: bool,
    real: real::RealExplorer,
    by_layer: bool,
    search: String,
    filters: [bool; 7],
    columns: Columns,
}

impl Explorer {
    fn reset_filters(&mut self) {
        self.search.clear();
        self.filters = [false; 7];
        self.real.empty_filter = false;
        self.columns.search_properties = false;
    }

    pub(crate) fn show_layers(&mut self) {
        self.samples = true;
        self.by_layer = true;
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, maximized: &mut bool, sample: Option<&mut crate::viewport_selection::Sample>, filter:usize, scene: &mut SceneAdapter) -> bool {
        let mut manage=false;
        ui.heading(locale.text(if self.samples && self.by_layer { "Layer Explorer" } else { "Scene Explorer" }));
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.samples, false, locale.text("Real scene"));
            ui.selectable_value(&mut self.samples, true, locale.text("2D samples"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
            if crate::icons::button(ui, "Hierarchy", locale.text("Sort by Hierarchy"), !self.samples || !self.by_layer, Vec2::splat(theme::EXPLORER_BUTTON_SIZE)).clicked() {
                self.by_layer = false;
            }
            if crate::icons::button(ui, "Layers", locale.text("Sample layers"), self.samples && self.by_layer, Vec2::splat(theme::EXPLORER_BUTTON_SIZE)).clicked() {
                self.show_layers();
            }
            if crate::icons::button(ui, "Clear Search", locale.text("Clear Search"), false, Vec2::splat(theme::EXPLORER_BUTTON_SIZE)).clicked() {
                self.search.clear();
            }
        });
        let width = (ui.available_width() - theme::NAME_FIELD_PADDING).max(0.0);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(locale.text("Search Objects")).desired_width(width).clip_text(true));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
            for (index, key) in crate::menus::CATEGORIES.iter().copied().enumerate() {
                if crate::icons::button(ui, key, locale.text(key), self.filters[index], Vec2::splat(theme::EXPLORER_BUTTON_SIZE)).clicked() {
                    self.filters[index] = !self.filters[index];
                }
            }
            if !self.samples {
                ui.toggle_value(&mut self.real.empty_filter, locale.text("Empty node"));
            }
        });
        // Reset the search and category filters independently of scene data.
        ui.horizontal_wrapped(|ui| {
            if ui.button(locale.text("Show All Categories")).clicked() {
                self.filters = [false; 7];
                self.real.empty_filter = false;
            }
            if ui.button(locale.text("Reset Explorer Filters")).clicked() {
                self.reset_filters();
            }
        });
        if self.samples && self.by_layer {
            manage=ui.add_enabled(sample.is_some(),egui::Button::new(locale.text("Manage Layers"))).clicked();
        }
        ui.horizontal_wrapped(|ui| {
            self.columns.customize(ui, locale);
            ui.checkbox(&mut self.columns.search_properties, locale.text("Search properties"));
            if !self.samples {
                let filtering = self.real.filtering(&self.search, self.filters);
                if ui.add_enabled(!filtering, egui::Button::new(locale.text("Expand All"))).clicked() {
                    self.real.expand_all();
                }
                if ui.add_enabled(!filtering, egui::Button::new(locale.text("Collapse All"))).clicked() {
                    self.real.collapse_all(scene.state());
                }
            } else if !self.by_layer {
                if ui.button(locale.text("Expand All")).clicked() { self.columns.collapsed = 0; }
                if ui.button(locale.text("Collapse All")).clicked() { self.columns.collapsed = u64::MAX; }
            }
        });
        ui.separator();
        if !self.samples {
            self.real.show(ui, locale, scene, &mut self.columns, (&self.search, self.filters));
        } else if let Some(sample)=sample{
            ui.weak(locale.text("Sample operations only; no scene objects."));
            self.columns.locked = sample.selection_locked();
            egui::ScrollArea::both().max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui,|ui|{
                self.columns.header(ui, locale);
                sample.explorer_rows(ui,locale,(&self.search,self.by_layer,self.filters,filter), &mut self.columns);
            });
        }else{ui.weak(locale.text("No active 2D sample"));}
        ui.separator();
        ui.label(locale.text("Viewport Layouts"));
        ui.horizontal_wrapped(|ui| {
            if crate::icons::button(ui, "Four Views", locale.text("Four Views"), !*maximized, Vec2::splat(theme::EXPLORER_BUTTON_SIZE)).clicked() {
                *maximized = false;
            }
            if crate::icons::button(ui, "Single View", locale.text("Single View"), *maximized, Vec2::splat(theme::EXPLORER_BUTTON_SIZE)).clicked() {
                *maximized = true;
            }
        });
        manage
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_rects_share_exact_boundaries_after_resize_and_hide() {
        let mut columns = Columns::default();
        let origin = egui::pos2(12.0, 20.0);
        let first = columns.cell_rects(origin);
        assert_eq!(first[0].unwrap().right(), first[1].unwrap().left());
        columns.widths[0] = 220.0;
        columns.visible[1] = false;
        let next = columns.cell_rects(origin);
        assert!(next[1].is_none());
        assert_eq!(next[0].unwrap().width(), 220.0);
        assert_eq!(next[0].unwrap().right(), next[2].unwrap().left());
        assert_eq!(next[2].unwrap().right(), next[3].unwrap().left());
        assert_eq!(next[3].unwrap().right(), next[4].unwrap().left());
    }

    #[test]
    fn explorer_defaults_to_real_scene_and_legacy_layer_mode_is_explicit() {
        let mut explorer = Explorer::default();
        assert!(!explorer.samples);
        explorer.show_layers();
        assert!(explorer.samples && explorer.by_layer);
        explorer.reset_filters();
        assert!(explorer.samples && explorer.by_layer);
    }

    #[test]
    fn reset_filters_preserves_layer_mode() {
        let mut explorer = Explorer {
            by_layer: true,
            search: "Box".to_owned(),
            filters: [true; 7],
            columns: Columns::default(),
            ..Default::default()
        };
        explorer.reset_filters();
        assert!(explorer.by_layer);
        assert!(explorer.search.is_empty());
        assert_eq!(explorer.filters, [false; 7]);
    }
}
