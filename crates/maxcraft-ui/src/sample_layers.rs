//! Bounded layer metadata for the isolated sample, not the scene engine.
//! Stable slots prevent reassignment when an empty layer is deleted.
use eframe::egui;
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

pub(crate) const MAX_LAYERS: usize = 16;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Layer {
    pub(crate) name: String,
    pub(crate) parent: Option<usize>,
    pub(crate) hidden: bool,
    pub(crate) frozen: bool,
    pub(crate) color: Option<[u8; 3]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layers {
    slots: Vec<Option<Layer>>,
    pub(crate) current: usize,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            slots: vec![Some(Layer { name: "0".to_owned(), ..Default::default() })],
            current: 0,
        }
    }
}

impl Layers {
    pub(crate) fn get(&self, id: usize) -> Option<&Layer> {
        self.slots.get(id).and_then(Option::as_ref)
    }

    pub(crate) fn ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.slots.iter().enumerate().filter_map(|(id, layer)| layer.as_ref().map(|_| id))
    }

    pub(crate) fn name(&self, id: usize, locale: Locale) -> String {
        if id == 0 { locale.text("0 (Default)").to_owned() }
        else { self.get(id).map_or_else(String::new, |l| l.name.clone()) }
    }

    pub(crate) fn available(&self) -> bool {
        self.ids().count() < MAX_LAYERS
    }

    fn clean(value: &str) -> String {
        value.trim().chars().take(64).collect()
    }

    pub(crate) fn valid_name(&self, value: &str, except: Option<usize>) -> bool {
        let name = Self::clean(value);
        !name.is_empty() && name != "0" && name.to_lowercase() != "0 (default)"
            && !self.ids().any(|id| Some(id) != except && self.get(id).unwrap().name.to_lowercase() == name.to_lowercase())
    }

    pub(crate) fn suggested_name(&self) -> String {
        (1..=MAX_LAYERS * 2).map(|id| format!("Layer{id:03}"))
            .find(|name| self.valid_name(name, None)).unwrap_or_default()
    }

    pub(crate) fn create(&mut self, value: &str) -> Option<usize> {
        if !self.available() || !self.valid_name(value, None) { return None; }
        let id = self.slots.iter().position(Option::is_none).unwrap_or(self.slots.len());
        let layer = Some(Layer { name: Self::clean(value), ..Default::default() });
        if id == self.slots.len() { self.slots.push(layer); }
        else { self.slots[id] = layer; }
        self.current = id;
        Some(id)
    }

    pub(crate) fn rename(&mut self, id: usize, value: &str) -> bool {
        if id == 0 || !self.valid_name(value, Some(id)) { return false; }
        let Some(layer) = self.slots.get_mut(id).and_then(Option::as_mut) else { return false; };
        layer.name = Self::clean(value);
        true
    }

    pub(crate) fn can_delete(&self, id: usize, occupied: bool) -> bool {
        id != 0 && !occupied && self.get(id).is_some()
            && !self.ids().any(|child| self.get(child).unwrap().parent == Some(id))
    }

    pub(crate) fn delete(&mut self, id: usize, occupied: bool) -> bool {
        if !self.can_delete(id, occupied) { return false; }
        self.slots[id] = None;
        if self.current == id { self.current = 0; }
        true
    }

    pub(crate) fn can_parent(&self, id: usize, parent: Option<usize>) -> bool {
        if id == 0 || self.get(id).is_none() { return false; }
        let mut next = parent;
        for _ in 0..MAX_LAYERS {
            let Some(p) = next else { return true; };
            if p == id { return false; }
            let Some(layer) = self.get(p) else { return false; };
            next = layer.parent;
        }
        next.is_none()
    }

    pub(crate) fn set_parent(&mut self, id: usize, parent: Option<usize>) -> bool {
        if !self.can_parent(id, parent) { return false; }
        self.slots[id].as_mut().unwrap().parent = parent;
        true
    }

    pub(crate) fn effective(&self, id: usize) -> (bool, bool) {
        let mut hidden = false;
        let mut frozen = false;
        let mut next = Some(id);
        for _ in 0..MAX_LAYERS {
            let Some(p) = next else { return (hidden, frozen); };
            let Some(layer) = self.get(p) else { return (true, true); };
            hidden |= layer.hidden;
            frozen |= layer.frozen;
            next = layer.parent;
        }
        if next.is_none() { (hidden, frozen) } else { (true, true) }
    }

    pub(crate) fn color(&self, id: usize) -> Option<egui::Color32> {
        let [r, g, b] = self.get(id)?.color?;
        Some(egui::Color32::from_rgb(r, g, b))
    }

    pub(crate) fn children(&self, parent: Option<usize>) -> Vec<usize> {
        self.ids().filter(|id| self.get(*id).unwrap().parent == parent).collect()
    }

    pub(crate) fn set_flags(&mut self, id: usize, hidden: bool, frozen: bool) {
        if let Some(layer) = self.slots.get_mut(id).and_then(Option::as_mut) {
            layer.hidden = hidden;
            layer.frozen = frozen;
        }
    }

    // Only the transactional manager edits names, parent relationships and colors.
    pub(crate) fn properties_ui(&mut self, ui: &mut egui::Ui, locale: Locale, id: usize) {
        let Some(layer) = self.get(id).cloned() else { return; };
        let mut hidden = layer.hidden;
        let mut frozen = layer.frozen;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut hidden, locale.text("Hidden"));
            ui.checkbox(&mut frozen, locale.text("Frozen"));
        });
        self.set_flags(id, hidden, frozen);
        let mut parent = layer.parent;
        ui.add_enabled_ui(id != 0, |ui| {
            ui.label(locale.text("Parent Layer"));
            egui::ComboBox::from_id_salt("sample_layer_parent")
                .selected_text(parent.map_or_else(|| locale.text("No Parent").to_owned(), |p| self.name(p, locale)))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut parent, None, locale.text("No Parent"));
                    for p in self.ids().filter(|p| self.can_parent(id, Some(*p))) {
                        ui.selectable_value(&mut parent, Some(p), self.name(p, locale));
                    }
                });
        });
        if parent != layer.parent { self.set_parent(id, parent); }
        let mut use_color = layer.color.is_some();
        let [r, g, b, _] = theme::STYLE_BLUE.to_array();
        let mut color = layer.color.unwrap_or([r, g, b]);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut use_color, locale.text("Use Layer Color"));
            ui.add_enabled_ui(use_color, |ui| { ui.color_edit_button_srgb(&mut color); });
        });
        self.slots[id].as_mut().unwrap().color = use_color.then_some(color);
        let (effective_hidden, effective_frozen) = self.effective(id);
        if effective_hidden && !hidden { ui.weak(locale.text("Hidden by parent layer")); }
        if effective_frozen && !frozen { ui.weak(locale.text("Frozen by parent layer")); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_default_and_stable_slots() {
        let mut layers = Layers::default();
        assert!(!layers.rename(0, "Other"));
        assert!(!layers.delete(0, false));
        assert!(!layers.set_parent(0, None));
        let a = layers.create("A").unwrap();
        let b = layers.create("B").unwrap();
        assert!(layers.create(" a ").is_none());
        assert!(!layers.delete(a, true));
        assert!(layers.delete(a, false));
        assert_eq!(layers.get(b).unwrap().name, "B");
        assert_eq!(layers.create("C"), Some(a));
    }

    #[test]
    fn inheritance_cycles_and_nonempty_parent() {
        let mut layers = Layers::default();
        let a = layers.create("A").unwrap();
        let b = layers.create("B").unwrap();
        assert!(layers.set_parent(b, Some(a)));
        assert!(!layers.set_parent(a, Some(b)));
        assert!(!layers.set_parent(b, Some(b)));
        assert!(!layers.delete(a, false));
        layers.set_flags(a, true, true);
        assert_eq!(layers.effective(b), (true, true));
        layers.set_flags(a, false, false);
        assert_eq!(layers.effective(b), (false, false));
        assert!(layers.set_parent(b, None));
        assert!(layers.delete(b, false));
        assert_eq!(layers.current, 0);
    }

    #[test]
    fn capacity_is_bounded() {
        let mut layers = Layers::default();
        for n in 1..MAX_LAYERS { assert!(layers.create(&format!("L{n}")).is_some()); }
        assert!(!layers.available());
        assert!(layers.create("Overflow").is_none());
    }
}
