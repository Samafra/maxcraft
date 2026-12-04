//! Scene and layer explorers share the active viewport sample. Empty scenes remain empty.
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
    pub(crate) fn header(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.horizontal(|ui| {
            for (index, key) in COLUMNS.iter().enumerate() {
                if !self.visible[index] { continue; }
                let arrow = if self.sort == index { if self.descending { " ↓" } else { " ↑" } } else { "" };
                if ui.add_sized([self.widths[index], theme::EXPLORER_BUTTON_SIZE],
                    egui::Button::new(format!("{}{arrow}", locale.text(key)))).clicked() {
                    if self.sort == index { self.descending = !self.descending; }
                    else { self.sort = index; self.descending = false; }
                }
            }
        });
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
    by_layer: bool,
    search: String,
    filters: [bool; 7],
    columns: Columns,
}

impl Explorer {
    fn reset_filters(&mut self) {
        self.search.clear();
        self.filters = [false; 7];
        self.columns.search_properties = false;
    }

    pub(crate) fn show_layers(&mut self) {
        self.by_layer = true;
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, maximized: &mut bool, sample: Option<&mut crate::viewport_selection::Sample>, filter:usize) -> bool {
        let mut manage=false;
        ui.heading(locale.text(if self.by_layer { "Layer Explorer" } else { "Scene Explorer" }));
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
            if crate::icons::button(ui, "Hierarchy", locale.text("Sort by Hierarchy"), !self.by_layer, Vec2::splat(theme::EXPLORER_BUTTON_SIZE)).clicked() {
                self.by_layer = false;
            }
            if crate::icons::button(ui, "Layers", locale.text("Sort by Layer"), self.by_layer, Vec2::splat(theme::EXPLORER_BUTTON_SIZE)).clicked() {
                self.by_layer = true;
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
        });
        // Reset the search and category filters independently of scene data.
        ui.horizontal_wrapped(|ui| {
            if ui.button(locale.text("Show All Categories")).clicked() {
                self.filters = [false; 7];
            }
            if ui.button(locale.text("Reset Explorer Filters")).clicked() {
                self.reset_filters();
            }
        });
        if self.by_layer {
            manage=ui.add_enabled(sample.is_some(),egui::Button::new(locale.text("Manage Layers"))).clicked();
        }
        ui.horizontal_wrapped(|ui| {
            self.columns.customize(ui, locale);
            ui.checkbox(&mut self.columns.search_properties, locale.text("Search properties"));
            if !self.by_layer {
                if ui.button(locale.text("Expand All")).clicked() { self.columns.collapsed = 0; }
                if ui.button(locale.text("Collapse All")).clicked() { self.columns.collapsed = u64::MAX; }
            }
        });
        ui.separator();
        if let Some(sample)=sample{
            ui.weak(locale.text("Sample operations only; no scene objects."));
            self.columns.locked = sample.selection_locked();
            egui::ScrollArea::both().max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui,|ui|{
                self.columns.header(ui, locale);
                sample.explorer_rows(ui,locale,(&self.search,self.by_layer,self.filters,filter), &mut self.columns);
            });
        }else{ui.weak(locale.text("Empty scene"));}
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
    fn reset_filters_preserves_layer_mode() {
        let mut explorer = Explorer {
            by_layer: true,
            search: "Box".to_owned(),
            filters: [true; 7],
            columns: Columns::default(),
        };
        explorer.reset_filters();
        assert!(explorer.by_layer);
        assert!(explorer.search.is_empty());
        assert_eq!(explorer.filters, [false; 7]);
    }
}
