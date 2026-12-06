//! Real selection actions, independent of legacy viewport samples and profiles.
use crate::{history_error_text, node_kind_text, SceneAdapter};
use eframe::egui;
use maxcraft_core::{HistoryError, NodeId};
use maxcraft_i18n::Locale;
use maxcraft_scene::{NameMatch, NodeKind, SceneCommand, SceneError, SelectionFilter, SelectionMode, SelectionQuery, MAX_NAME_CHARS};
use maxcraft_theme as theme;

pub(crate) fn handles(key: &str) -> bool {
    matches!(key, "Select All" | "Select None" | "Select Invert" | "Select By Name" | "Select by Name" | "Named Selection Sets" | "Edit Named Selection Sets")
}

pub(crate) fn enabled(scene: &SceneAdapter, key: &str) -> bool {
    !matches!(key, "Select All" | "Select None" | "Select Invert") || !scene.state().selection_locked()
}

pub(crate) fn click_mode(modifiers: egui::Modifiers) -> SelectionMode {
    if modifiers.command || modifiers.ctrl {
        SelectionMode::Toggle
    } else if modifiers.shift {
        SelectionMode::Add
    } else {
        SelectionMode::Replace
    }
}

/// Viewport gestures follow the modern 3ds Max add/remove convention,
/// independently of Explorer row shortcuts. Command is a macOS-friendly
/// alternative to Ctrl, whose physical click may become a secondary click.
/// Reserve Shift for future clone gestures; ignore ambiguous combinations.
pub(crate) fn viewport_click_mode(modifiers: egui::Modifiers) -> Option<SelectionMode> {
    let add = modifiers.ctrl || modifiers.command || modifiers.mac_cmd;
    if modifiers.shift || (add && modifiers.alt) {
        None
    } else if modifiers.alt {
        Some(SelectionMode::Remove)
    } else if add {
        Some(SelectionMode::Add)
    } else {
        Some(SelectionMode::Replace)
    }
}

/// A blocked row click may still inspect its properties; it never clears
/// another selection. A successful click uses the engine's strict batch API.
pub(crate) fn select_node(scene: &mut SceneAdapter, id: NodeId, mode: SelectionMode) -> Option<HistoryError<SceneError>> {
    if scene.state().selection_locked() || !scene.state().is_selectable(id).unwrap_or(false) {
        return None;
    }
    let selected = scene.state().is_selected(id);
    let unchanged = match mode {
        SelectionMode::Replace => selected && scene.state().selection_count() == 1,
        SelectionMode::Add => selected,
        SelectionMode::Remove => !selected,
        SelectionMode::Toggle => false,
    };
    if unchanged { return None; }
    scene.execute(SceneCommand::SelectNodes { mode, ids: &[id] }).err()
}

pub(crate) fn filter_combo(ui: &mut egui::Ui, locale: Locale, filter: &mut SelectionFilter, salt: &'static str) {
    let label = match *filter {
        SelectionFilter::All => locale.text("All"),
        SelectionFilter::Kind(kind) => node_kind_text(locale, kind),
    };
    egui::ComboBox::from_id_salt(salt).width(theme::FILTER_WIDTH)
        .selected_text(label).show_ui(ui, |ui| {
            ui.selectable_value(filter, SelectionFilter::All, locale.text("All"));
            for kind in NodeKind::ALL {
                ui.selectable_value(filter, SelectionFilter::Kind(kind), node_kind_text(locale, kind));
            }
        }).response.on_hover_text(locale.text("Selection Filter"));
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page { Name, Sets }

#[derive(Default)]
pub(crate) struct SelectionUi {
    page: Option<Page>,
    query: String,
    exact: bool,
    new_name: String,
    target: Option<String>,
    rename: String,
    confirm_delete: bool,
    error: Option<HistoryError<SceneError>>,
}

impl SelectionUi {
    pub(crate) fn is_open(&self) -> bool { self.page.is_some() }

    pub(crate) fn clear_error(&mut self) { self.error = None; }

    /// Apply a point selection using the same strict transactional API as
    /// Explorer rows. True permits presentation focus to follow the result.
    /// Modified misses and redundant add/remove operations leave both the
    /// selection history and the inspector focus unchanged.
    pub(crate) fn viewport_pick(&mut self, scene: &mut SceneAdapter, pick: crate::real_viewport::PointPick, mode: SelectionMode) -> bool {
        use crate::real_viewport::PointPick;
        if scene.state().selection_locked() { return false; }
        match pick {
            PointPick::Blocked => return false,
            PointPick::Hit(id) => {
                if !scene.state().is_selectable(id).unwrap_or(false) { return false; }
                let selected = scene.state().is_selected(id);
                if (mode == SelectionMode::Add && selected) || (mode == SelectionMode::Remove && !selected) {
                    return false;
                }
                self.error = select_node(scene, id, mode);
            }
            PointPick::Miss => {
                if mode != SelectionMode::Replace { return false; }
                self.error = if scene.state().selection_count() == 0 { None }
                    else { scene.execute(SceneCommand::ClearSelection).err() };
            }
        }
        self.error.is_none()
    }

    /// Apply one atomic region selection, preserving redo on a redundant
    /// operation. The read-only query supplies unique eligible node IDs.
    pub(crate) fn viewport_region(&mut self, scene: &mut SceneAdapter, ids: &[NodeId], mode: SelectionMode) -> bool {
        if scene.state().selection_locked() || ids.iter().any(|&id| !scene.state().is_selectable(id).unwrap_or(false)) {
            return false;
        }
        let unchanged = match mode {
            SelectionMode::Replace => ids.len() == scene.state().selection_count() && ids.iter().all(|&id| scene.state().is_selected(id)),
            SelectionMode::Add => ids.iter().all(|&id| scene.state().is_selected(id)),
            SelectionMode::Remove => ids.iter().all(|&id| !scene.state().is_selected(id)),
            SelectionMode::Toggle => return false,
        };
        if unchanged { return false; }
        self.error = if ids.is_empty() && mode == SelectionMode::Replace {
            scene.execute(SceneCommand::ClearSelection).err()
        } else {
            scene.execute(SceneCommand::SelectNodes { mode, ids }).err()
        };
        self.error.is_none()
    }

    pub(crate) fn run(&mut self, scene: &mut SceneAdapter, command: SceneCommand<'_>) {
        self.error = scene.execute(command).err();
    }

    pub(crate) fn set_filter(&mut self, scene: &mut SceneAdapter, filter: SelectionFilter) {
        if scene.state().selection_filter() != filter {
            self.run(scene, SceneCommand::SetSelectionFilter { filter });
        }
    }

    pub(crate) fn error_text(&self, locale: Locale) -> Option<String> {
        self.error.as_ref().map(|error| history_error_text(locale, error))
    }

    pub(crate) fn close(&mut self) {
        self.page = None;
        self.confirm_delete = false;
        self.error = None;
    }

    pub(crate) fn dispatch(&mut self, scene: &mut SceneAdapter, key: &str, name: &str) {
        match key {
            "Select All" => self.run(scene, SceneCommand::SelectAll),
            "Select None" => self.run(scene, SceneCommand::ClearSelection),
            "Select Invert" => self.run(scene, SceneCommand::InvertSelection),
            "Select By Name" | "Select by Name" => {
                self.page = Some(Page::Name);
                self.error = None;
            }
            "Named Selection Sets" | "Edit Named Selection Sets" => {
                self.page = Some(Page::Sets);
                self.confirm_delete = false;
                self.error = None;
                if key == "Named Selection Sets" && !name.trim().is_empty() {
                    self.new_name = name.to_owned();
                    if scene.state().selection_set(name.trim()).is_some() {
                        self.focus_set(name.trim());
                    }
                }
            }
            _ => {}
        }
    }

    fn name_query(&self) -> SelectionQuery<'_> {
        SelectionQuery::Name { text: &self.query, matching: if self.exact { NameMatch::Exact } else { NameMatch::ContainsIgnoreCase } }
    }

    fn select_name(&mut self, scene: &mut SceneAdapter, mode: SelectionMode) {
        // Copy the draft before dispatch so the error state can be updated.
        let query = self.query.clone();
        let matching = if self.exact { NameMatch::Exact } else { NameMatch::ContainsIgnoreCase };
        self.run(scene, SceneCommand::SelectQuery { mode, query: SelectionQuery::Name { text: &query, matching } });
    }

    fn name_ui(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter) {
        ui.add(egui::TextEdit::singleline(&mut self.query).hint_text(locale.text("Search Objects")).char_limit(MAX_NAME_CHARS));
        ui.checkbox(&mut self.exact, locale.text("Exact name (case sensitive)"));
        let ids = scene.state().query_nodes(self.name_query()).unwrap_or_default();
        let eligible = ids.iter().filter(|&&id| scene.state().is_selectable(id).unwrap_or(false)).count();
        ui.label(format!("{}: {} · {}: {}", locale.text("Matching nodes"), ids.len(), locale.text("Eligible nodes"), eligible));
        egui::ScrollArea::vertical().id_salt("real_name_matches").max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui, |ui| {
            for id in ids {
                if let Some(node) = scene.state().node(id) {
                    let allowed = scene.state().is_selectable(id).unwrap_or(false);
                    ui.label(format!("{} ({}) - {}{}", node.name(), id.get(), node_kind_text(locale, node.kind()),
                        if allowed { "" } else { locale.text(" (not selectable)") }));
                }
            }
        });
        let unlocked = !scene.state().selection_locked();
        ui.horizontal_wrapped(|ui| {
            for (mode, key) in [(SelectionMode::Replace, "Replace selection"), (SelectionMode::Add, "Add to selection"), (SelectionMode::Remove, "Remove from selection")] {
                if ui.add_enabled(unlocked, egui::Button::new(locale.text(key))).clicked() {
                    self.select_name(scene, mode);
                }
            }
        });
    }

    fn focus_set(&mut self, name: &str) {
        self.target = Some(name.to_owned());
        self.rename = name.to_owned();
        self.confirm_delete = false;
        self.error = None;
    }

    fn create_set(&mut self, scene: &mut SceneAdapter) {
        let name = self.new_name.clone();
        self.run(scene, SceneCommand::CreateSelectionSet { name: &name });
        if self.error.is_none() {
            self.focus_set(name.trim());
            self.new_name.clear();
        }
    }

    fn rename_set(&mut self, scene: &mut SceneAdapter, target: &str) {
        let name = self.rename.clone();
        self.run(scene, SceneCommand::RenameSelectionSet { name: target, new_name: &name });
        if self.error.is_none() {
            self.focus_set(name.trim());
        }
    }

    fn sets_ui(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter) {
        if self.target.as_ref().is_some_and(|name| scene.state().selection_set(name).is_none()) {
            self.target = None;
            self.confirm_delete = false;
        }
        ui.label(format!("{}: {}", locale.text("Selected scene nodes"), scene.state().selection_count()));
        ui.add(egui::TextEdit::singleline(&mut self.new_name).char_limit(MAX_NAME_CHARS).hint_text(locale.text("Selection set name")));
        if ui.add_enabled(!self.new_name.trim().is_empty(), egui::Button::new(locale.text("Create selection set"))).clicked() {
            self.create_set(scene);
        }
        egui::ScrollArea::vertical().id_salt("real_named_sets").max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui, |ui| {
            for (name, ids) in scene.state().selection_sets() {
                if ui.selectable_label(self.target.as_deref() == Some(name), format!("{name} ({})", ids.len())).clicked() {
                    self.focus_set(name);
                }
            }
        });
        let Some(target) = self.target.clone() else { return; };
        let Some(ids) = scene.state().selection_set(&target) else { return; };
        let eligible = ids.iter().filter(|&&id| scene.state().is_selectable(id).unwrap_or(false)).count();
        ui.label(format!("{}: {} · {}: {}", locale.text("Saved members"), ids.len(), locale.text("Eligible nodes"), eligible));
        let unlocked = !scene.state().selection_locked();
        ui.horizontal_wrapped(|ui| {
            for (mode, key) in [(SelectionMode::Replace, "Recall selection set"), (SelectionMode::Add, "Add to selection"), (SelectionMode::Remove, "Remove from selection")] {
                if ui.add_enabled(unlocked, egui::Button::new(locale.text(key))).clicked() {
                    self.run(scene, SceneCommand::RecallSelectionSet { name: &target, mode });
                }
            }
        });
        if ui.button(locale.text("Update selection set")).clicked() {
            self.run(scene, SceneCommand::UpdateSelectionSet { name: &target });
        }
        ui.label(locale.text("Selection set name"));
        ui.add(egui::TextEdit::singleline(&mut self.rename).char_limit(MAX_NAME_CHARS));
        if ui.add_enabled(!self.rename.trim().is_empty() && self.rename.trim() != target, egui::Button::new(locale.text("Rename selection set"))).clicked() {
            self.rename_set(scene, &target);
            return;
        }
        if ui.button(locale.text("Delete selection set")).clicked() {
            self.confirm_delete = true;
        }
        if self.confirm_delete {
            ui.label(locale.text("Delete this selection set?"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(locale.text("Confirm deletion")).clicked() {
                    self.run(scene, SceneCommand::RemoveSelectionSet { name: &target });
                    if self.error.is_none() { self.target = None; }
                    self.confirm_delete = false;
                }
                if ui.button(locale.text("Cancel")).clicked() {
                    self.confirm_delete = false;
                }
            });
        }
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, locale: Locale, scene: &mut SceneAdapter) {
        let Some(page) = self.page else { return; };
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.close();
            return;
        }
        let mut open = true;
        let screen = ctx.screen_rect().size();
        egui::Window::new(locale.text(match page { Page::Name => "Select By Name", Page::Sets => "Edit Named Selection Sets" }))
            .id(egui::Id::new("real_scene_selection_dialog"))
            .open(&mut open).collapsible(false)
            .min_size(theme::dialog_min_size(screen))
            .max_size(theme::dialog_max_size(screen))
            .default_width(theme::dialog_default_width(screen, theme::DIALOG_WIDTH))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(theme::dialog_body_height(screen.y, ui.available_height())).show(ui, |ui| {
                    ui.weak(locale.text("Real scene"));
                    let mut filter = scene.state().selection_filter();
                    ui.add_enabled_ui(!scene.state().selection_locked(), |ui| {
                        filter_combo(ui, locale, &mut filter, "real_selection_dialog_filter");
                    });
                    self.set_filter(scene, filter);
                    let mut locked = scene.state().selection_locked();
                    if ui.checkbox(&mut locked, locale.text("Lock Selection")).changed() {
                        self.run(scene, SceneCommand::SetSelectionLocked { locked });
                    }
                    match page {
                        Page::Name => self.name_ui(ui, locale, scene),
                        Page::Sets => self.sets_ui(ui, locale, scene),
                    }
                    if let Some(message) = self.error_text(locale) { ui.label(message); }
                });
            });
        if !open { self.close(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::Transform;
    use maxcraft_scene::{LayerProperties, NodeProperties, SceneCommandOutcome};

    fn node(scene: &mut SceneAdapter, name: &str, kind: NodeKind) -> NodeId {
        let SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreateNode {
            name, kind, transform: Transform::IDENTITY,
        }).unwrap() else { panic!("expected node"); };
        id
    }

    #[test]
    fn viewport_pick_is_transactional_and_noop_preserves_redo() {
        use crate::real_viewport::PointPick;
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        let mut ui = SelectionUi::default();
        assert!(ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Replace));
        assert!(ui.viewport_pick(&mut scene, PointPick::Hit(b), SelectionMode::Replace));
        scene.undo();
        assert!(scene.state().is_selected(a));
        let summary = scene.summary();
        let revision = scene.revision();
        assert!(summary.redo_key.is_some());
        assert!(ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Replace));
        assert!(!ui.viewport_pick(&mut scene, PointPick::Blocked, SelectionMode::Replace));
        assert_eq!(scene.summary(), summary);
        assert_eq!(scene.revision(), revision);
        scene.redo();
        assert!(scene.state().is_selected(b));
        assert!(ui.viewport_pick(&mut scene, PointPick::Miss, SelectionMode::Replace));
        assert_eq!(scene.state().selection_count(), 0);
        let summary = scene.summary();
        assert!(ui.viewport_pick(&mut scene, PointPick::Miss, SelectionMode::Replace));
        assert_eq!(scene.summary(), summary);
        scene.undo();
        assert!(scene.state().is_selected(b));
    }

    #[test]
    fn viewport_pick_rechecks_lock_and_eligibility() {
        use crate::real_viewport::PointPick;
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        let mut ui = SelectionUi::default();
        ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Replace);
        scene.execute(SceneCommand::SetNodeProperties { id: b, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        let before = scene.summary();
        assert!(!ui.viewport_pick(&mut scene, PointPick::Hit(b), SelectionMode::Replace));
        assert_eq!(scene.summary(), before);
        scene.execute(SceneCommand::SetSelectionLocked { locked: true }).unwrap();
        let before = scene.summary();
        assert!(!ui.viewport_pick(&mut scene, PointPick::Miss, SelectionMode::Replace));
        assert!(!ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Replace));
        assert_eq!(scene.summary(), before);
    }

    #[test]
    fn viewport_region_batch_is_atomic_and_preserves_noop_redo() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        let mut ui = SelectionUi::default();
        assert!(ui.viewport_region(&mut scene, &[a,b], SelectionMode::Replace));
        assert_eq!(scene.state().selection_count(), 2);
        scene.undo();
        assert_eq!(scene.state().selection_count(), 0);
        let before = scene.summary();
        let revision = scene.revision();
        assert!(!ui.viewport_region(&mut scene, &[], SelectionMode::Replace));
        assert!(!ui.viewport_region(&mut scene, &[a,b], SelectionMode::Remove));
        assert_eq!(scene.summary(), before);
        assert_eq!(scene.revision(), revision);
        scene.redo();
        assert_eq!(scene.state().selection_count(), 2);
        assert!(ui.viewport_region(&mut scene, &[a,b], SelectionMode::Remove));
        assert_eq!(scene.state().selection_count(), 0);
        scene.undo();
        assert_eq!(scene.state().selection_count(), 2);
    }

    #[test]
    fn viewport_modifier_modes_are_independent_of_explorer_rows() {
        assert_eq!(viewport_click_mode(egui::Modifiers::NONE), Some(SelectionMode::Replace));
        assert_eq!(viewport_click_mode(egui::Modifiers::CTRL), Some(SelectionMode::Add));
        assert_eq!(viewport_click_mode(egui::Modifiers::COMMAND), Some(SelectionMode::Add));
        assert_eq!(viewport_click_mode(egui::Modifiers::ALT), Some(SelectionMode::Remove));
        assert_eq!(viewport_click_mode(egui::Modifiers::SHIFT), None);
        assert_eq!(viewport_click_mode(egui::Modifiers { ctrl: true, alt: true, ..Default::default() }), None);
        assert_eq!(viewport_click_mode(egui::Modifiers { command: true, shift: true, ..Default::default() }), None);
        assert_eq!(viewport_click_mode(egui::Modifiers { alt: true, shift: true, ..Default::default() }), None);
        assert_eq!(viewport_click_mode(egui::Modifiers { mac_cmd: true, ..Default::default() }), Some(SelectionMode::Add));
        assert_eq!(click_mode(egui::Modifiers::CTRL), SelectionMode::Toggle);
        assert_eq!(click_mode(egui::Modifiers::SHIFT), SelectionMode::Add);
    }

    #[test]
    fn viewport_modifier_selection_is_atomic_and_noops_preserve_redo() {
        use crate::real_viewport::PointPick;
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        let c = node(&mut scene, "C", NodeKind::Geometry);
        let mut ui = SelectionUi::default();
        assert!(ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Replace));
        assert!(ui.viewport_pick(&mut scene, PointPick::Hit(b), SelectionMode::Add));
        assert_eq!(scene.state().selection_count(), 2);
        assert!(ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Remove));
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![b]);
        scene.undo();
        assert_eq!(scene.state().selection_count(), 2);
        let before = scene.summary();
        let revision = scene.revision();
        assert!(before.redo_key.is_some());
        assert!(!ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Add));
        assert!(!ui.viewport_pick(&mut scene, PointPick::Hit(c), SelectionMode::Remove));
        for mode in [SelectionMode::Add, SelectionMode::Remove] {
            assert!(!ui.viewport_pick(&mut scene, PointPick::Miss, mode));
            assert!(!ui.viewport_pick(&mut scene, PointPick::Blocked, mode));
        }
        assert_eq!(scene.summary(), before);
        assert_eq!(scene.revision(), revision);
        scene.redo();
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![b]);
        assert!(ui.viewport_pick(&mut scene, PointPick::Hit(b), SelectionMode::Remove));
        assert_eq!(scene.state().selection_count(), 0);
        scene.undo();
        assert!(scene.state().is_selected(b));
    }

    #[test]
    fn viewport_modifier_selection_respects_lock_and_eligibility() {
        use crate::real_viewport::PointPick;
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        let mut ui = SelectionUi::default();
        assert!(ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Replace));
        scene.execute(SceneCommand::SetNodeProperties { id: b, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        let before = scene.summary();
        let revision = scene.revision();
        assert!(!ui.viewport_pick(&mut scene, PointPick::Hit(b), SelectionMode::Add));
        assert!(!ui.viewport_pick(&mut scene, PointPick::Hit(b), SelectionMode::Remove));
        assert_eq!(scene.summary(), before);
        assert_eq!(scene.revision(), revision);
        scene.execute(SceneCommand::SetSelectionLocked { locked: true }).unwrap();
        let before = scene.summary();
        let revision = scene.revision();
        assert!(!ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Remove));
        assert!(!ui.viewport_pick(&mut scene, PointPick::Hit(a), SelectionMode::Add));
        assert_eq!(scene.summary(), before);
        assert_eq!(scene.revision(), revision);
    }

    #[test]
    fn scene_audit_unchanged_row_click_preserves_redo() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        select_node(&mut scene, a, SelectionMode::Replace);
        select_node(&mut scene, b, SelectionMode::Add);
        scene.undo();
        let summary = scene.summary();
        assert!(summary.redo_key.is_some());
        select_node(&mut scene, a, SelectionMode::Replace);
        select_node(&mut scene, a, SelectionMode::Add);
        select_node(&mut scene, b, SelectionMode::Remove);
        assert_eq!(scene.summary(), summary);
        scene.redo();
        assert_eq!(scene.state().selection_count(), 2);
    }

    #[test]
    fn trackpad_click_modes_and_real_selection() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Camera);
        let c = node(&mut scene, "C", NodeKind::Empty);
        assert_eq!(click_mode(egui::Modifiers::NONE), SelectionMode::Replace);
        assert_eq!(click_mode(egui::Modifiers::SHIFT), SelectionMode::Add);
        assert_eq!(click_mode(egui::Modifiers::CTRL), SelectionMode::Toggle);
        assert_eq!(click_mode(egui::Modifiers::COMMAND), SelectionMode::Toggle);
        assert!(select_node(&mut scene, a, SelectionMode::Replace).is_none());
        select_node(&mut scene, b, SelectionMode::Add);
        select_node(&mut scene, a, SelectionMode::Toggle);
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![b]);
        select_node(&mut scene, c, SelectionMode::Replace);
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![c]);
    }

    #[test]
    fn locked_hidden_frozen_and_filtered_rows_do_not_replace_selection() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        let c = node(&mut scene, "C", NodeKind::Camera);
        scene.execute(SceneCommand::SetNodeProperties { id: b, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        select_node(&mut scene, a, SelectionMode::Replace);
        let before = scene.summary();
        select_node(&mut scene, b, SelectionMode::Replace);
        assert_eq!(scene.summary(), before);
        scene.execute(SceneCommand::SetNodeProperties { id: b, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        select_node(&mut scene, b, SelectionMode::Replace);
        assert!(scene.state().is_selected(a));
        let mut ui = SelectionUi::default();
        ui.set_filter(&mut scene, SelectionFilter::Kind(NodeKind::Geometry));
        select_node(&mut scene, c, SelectionMode::Replace);
        assert!(scene.state().is_selected(a));
        ui.run(&mut scene, SceneCommand::SetSelectionLocked { locked: true });
        select_node(&mut scene, a, SelectionMode::Toggle);
        assert!(scene.state().is_selected(a));
        assert!(!enabled(&scene, "Select None"));
        ui.dispatch(&mut scene, "Select None", "");
        assert!(ui.error.is_some());
        assert!(scene.state().is_selected(a));
    }

    #[test]
    fn real_bulk_actions_and_filter_do_not_reselect_on_relaxation() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Camera);
        let mut ui = SelectionUi::default();
        ui.dispatch(&mut scene, "Select All", "");
        assert_eq!(scene.state().selection_count(), 2);
        ui.set_filter(&mut scene, SelectionFilter::Kind(NodeKind::Geometry));
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![a]);
        ui.set_filter(&mut scene, SelectionFilter::All);
        assert_eq!(scene.state().selection_count(), 1);
        ui.dispatch(&mut scene, "Select Invert", "");
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![b]);
        ui.dispatch(&mut scene, "Select None", "");
        assert_eq!(scene.state().selection_count(), 0);
    }

    #[test]
    fn name_query_supports_case_sensitive_exact_and_unicode_partial() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "Cámara", NodeKind::Camera);
        let b = node(&mut scene, "CÁMARA2", NodeKind::Camera);
        let mut ui = SelectionUi { query: "cámara".to_owned(), ..Default::default() };
        ui.select_name(&mut scene, SelectionMode::Replace);
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![a,b]);
        ui.exact = true;
        ui.query = "Cámara".to_owned();
        ui.select_name(&mut scene, SelectionMode::Replace);
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![a]);
        ui.query = "CÁMARA2".to_owned();
        ui.select_name(&mut scene, SelectionMode::Add);
        assert_eq!(scene.state().selection_count(), 2);
        ui.select_name(&mut scene, SelectionMode::Remove);
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![a]);
    }

    #[test]
    fn named_sets_crud_and_eligible_recall_use_live_ids() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Camera);
        let mut ui = SelectionUi { new_name: "Saved".to_owned(), ..Default::default() };
        ui.dispatch(&mut scene, "Select All", "");
        ui.create_set(&mut scene);
        assert_eq!(scene.state().selection_set("Saved").unwrap().len(), 2);
        ui.new_name = "Saved".to_owned();
        ui.create_set(&mut scene);
        assert!(ui.error.is_some());
        ui.rename = "Renamed".to_owned();
        ui.rename_set(&mut scene, "Saved");
        assert!(scene.state().selection_set("Saved").is_none());
        ui.dispatch(&mut scene, "Select None", "");
        scene.execute(SceneCommand::SetNodeProperties { id: b, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        ui.run(&mut scene, SceneCommand::RecallSelectionSet { name: "Renamed", mode: SelectionMode::Replace });
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![a]);
        assert_eq!(scene.state().selection_set("Renamed").unwrap().len(), 2);
        ui.run(&mut scene, SceneCommand::UpdateSelectionSet { name: "Renamed" });
        assert_eq!(scene.state().selection_set("Renamed").unwrap().len(), 1);
        ui.run(&mut scene, SceneCommand::RemoveSelectionSet { name: "Renamed" });
        assert!(scene.state().selection_set("Renamed").is_none());
    }

    #[test]
    fn named_sets_manager_allows_metadata_edits_while_locked_and_rejects_recall() {
        let mut scene = SceneAdapter::initial();
        let id = node(&mut scene, "A", NodeKind::Geometry);
        let mut ui = SelectionUi::default();
        select_node(&mut scene, id, SelectionMode::Replace);
        ui.run(&mut scene, SceneCommand::SetSelectionLocked { locked: true });
        ui.new_name = "Locked set".to_owned();
        ui.create_set(&mut scene);
        assert!(scene.state().selection_set("Locked set").unwrap().contains(&id));
        ui.rename = "Renamed".to_owned();
        ui.rename_set(&mut scene, "Locked set");
        ui.run(&mut scene, SceneCommand::UpdateSelectionSet { name: "Renamed" });
        assert!(ui.error.is_none());
        ui.run(&mut scene, SceneCommand::RecallSelectionSet { name: "Renamed", mode: SelectionMode::Replace });
        assert!(matches!(ui.error, Some(HistoryError::Rejected { source: SceneError::SelectionLocked, .. })));
        ui.run(&mut scene, SceneCommand::RemoveSelectionSet { name: "Renamed" });
        assert!(ui.error.is_none());
        assert!(scene.state().is_selected(id));
        assert!(scene.state().selection_locked());
    }

    #[test]
    fn layer_selection_and_lock_pruning_preserve_saved_members() {
        let mut scene = SceneAdapter::initial();
        let SceneCommandOutcome::LayerCreated(layer) = scene.execute(SceneCommand::CreateLayer {
            name: "L", properties: LayerProperties::default(),
        }).unwrap() else { panic!("expected layer"); };
        let a = node(&mut scene, "A", NodeKind::Geometry);
        node(&mut scene, "B", NodeKind::Geometry);
        scene.execute(SceneCommand::SetNodeLayer { node: a, layer }).unwrap();
        let mut ui = SelectionUi::default();
        ui.run(&mut scene, SceneCommand::SelectQuery { mode: SelectionMode::Replace, query: SelectionQuery::Layer(layer) });
        assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![a]);
        ui.run(&mut scene, SceneCommand::CreateSelectionSet { name: "L" });
        ui.run(&mut scene, SceneCommand::SetSelectionLocked { locked: true });
        scene.execute(SceneCommand::SetLayerProperties { id: layer, properties: LayerProperties { hidden: true, ..Default::default() } }).unwrap();
        assert_eq!(scene.state().selection_count(), 0);
        assert!(scene.state().selection_set("L").unwrap().contains(&a));
        ui.run(&mut scene, SceneCommand::RecallSelectionSet { name: "L", mode: SelectionMode::Replace });
        assert!(ui.error.is_some());
        ui.run(&mut scene, SceneCommand::SetSelectionLocked { locked: false });
        scene.execute(SceneCommand::SetLayerProperties { id: layer, properties: LayerProperties::default() }).unwrap();
        ui.run(&mut scene, SceneCommand::RecallSelectionSet { name: "L", mode: SelectionMode::Replace });
        assert!(scene.state().is_selected(a));
    }
}
