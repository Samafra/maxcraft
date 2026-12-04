//! Scene and layer explorers share the active viewport sample. Empty scenes remain empty.
use eframe::egui::{self, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

#[derive(Default)]
pub(crate) struct Explorer {
    by_layer: bool,
    search: String,
    filters: [bool; 7],
}

impl Explorer {
    fn reset_filters(&mut self) {
        self.search.clear();
        self.filters = [false; 7];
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
        ui.separator();
        ui.columns(2, |columns| {
            columns[0].label(locale.text(if self.by_layer { "Layer" } else { "Name" }));
            columns[1].label(locale.text("Type"));
        });
        if let Some(sample)=sample{
            ui.weak(locale.text("Sample operations only; no scene objects."));
            egui::ScrollArea::vertical().max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui,|ui|{
                sample.explorer_rows(ui,locale,(&self.search,self.by_layer,self.filters,filter));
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
        };
        explorer.reset_filters();
        assert!(explorer.by_layer);
        assert!(explorer.search.is_empty());
        assert_eq!(explorer.filters, [false; 7]);
    }
}
