//! Session-only customization, with live menu visibility and keyboard assignments.
use eframe::egui;
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::{menus, settings_dialogs::integer};

const ACTIONS: &[&str] = &["Search Commands", "Material Editor", "Show Grids", "Maximize Viewport", "Select and Move", "Select and Rotate", "Select and Scale", "Snaps Toggle", "Angle Snap Toggle", "Zoom", "Pan View", "Orbit", "Home", "2D Pan Zoom Mode", "SteeringWheels", "Zoom Extents"];
const DEFAULT_KEYS: [usize; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 21, 22, 23, 24, 25, 26, 27];
// Index zero is unassigned; Alt+W is distinct from W.
const CHORDS: &[(&str, egui::Key, bool)] = &[
    ("", egui::Key::Escape, false),
    ("X", egui::Key::X, false), ("M", egui::Key::M, false),
    ("G", egui::Key::G, false), ("Alt+W", egui::Key::W, true),
    ("W", egui::Key::W, false), ("E", egui::Key::E, false),
    ("R", egui::Key::R, false), ("S", egui::Key::S, false),
    ("A", egui::Key::A, false), ("B", egui::Key::B, false),
    ("D", egui::Key::D, false), ("F", egui::Key::F, false),
    ("H", egui::Key::H, false), ("J", egui::Key::J, false),
    ("K", egui::Key::K, false), ("L", egui::Key::L, false),
    ("Q", egui::Key::Q, false), ("T", egui::Key::T, false),
    ("Y", egui::Key::Y, false), ("Z", egui::Key::Z, false),
    ("Alt+Z", egui::Key::Z, true), ("Alt+P", egui::Key::P, true),
    ("Alt+O", egui::Key::O, true), ("Alt+H", egui::Key::H, true),
    ("Alt+D", egui::Key::D, true), ("Alt+S", egui::Key::S, true), ("Alt+E", egui::Key::E, true),
];
const PREF_TABS: &[&str] = &["General", "Files", "Viewports", "Animation", "Gizmos"];
const UI_TABS: &[&str] = &["Toolbars", "Colors"];
const UI_ELEMENTS: &[&str] = &["Main Toolbar", "Ribbon", "Scene Explorer", "Command Panel", "Track Bar"];

#[derive(Clone)]
pub(crate) struct Customization {
    keys: [usize; 16],
    hidden_menus: Vec<&'static str>,
    undo_levels: i32,
    auto_backup: bool,
    backup_interval: i32,
    backup_count: i32,
    vertex_size: i32,
    vertex_ticks: bool,
    auto_key_default: bool,
    default_frame: i32,
    gizmo_enabled: bool,
    gizmo_size: i32,
    preview_color: egui::Color32,
    pub(crate) visibility: [bool; 5],
}

impl Default for Customization {
    fn default() -> Self {
        Self {
            keys: DEFAULT_KEYS, hidden_menus: Vec::new(),
            undo_levels: 20, auto_backup: true, backup_interval: 5, backup_count: 10,
            vertex_size: 3, vertex_ticks: false, auto_key_default: true, default_frame: 0,
            gizmo_enabled: true, gizmo_size: 100, preview_color: theme::SELECTION,
            visibility: [true, false, true, true, true],
        }
    }
}

#[derive(Default)]
pub(crate) struct EditorState {
    pub(crate) pref_tab: usize,
    pub(crate) ui_tab: usize,
    selected_action: usize,
    proposed: usize,
    query: String,
    assigned_only: bool,
    menu_index: usize,
}

fn tabs(ui: &mut egui::Ui, locale: Locale, current: &mut usize, labels: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        for (i, key) in labels.iter().enumerate() {
            ui.selectable_value(current, i, locale.text(key));
        }
    });
    ui.separator();
}

fn matches_chord(modifiers: egui::Modifiers, alt: bool) -> bool {
    if alt {
        modifiers.alt && !modifiers.ctrl && !modifiers.shift && !modifiers.mac_cmd && !modifiers.command
    } else {
        modifiers.is_none()
    }
}

impl Customization {
    pub(crate) fn sync_hotkey_selection(&self, state: &mut EditorState) {
        state.proposed = self.keys[state.selected_action];
    }

    pub(crate) fn shortcut(&self, action: &str) -> &'static str {
        ACTIONS.iter().position(|key| *key == action).map_or("", |i| CHORDS[self.keys[i]].0)
    }

    pub(crate) fn pressed_action(&self, ctx: &egui::Context) -> Option<&'static str> {
        ctx.input(|input| {
            self.keys.iter().enumerate().find_map(|(i, &chord)| {
                let (_, key, alt) = CHORDS[chord];
                (chord != 0 && matches_chord(input.modifiers, alt) && input.key_pressed(key)).then_some(ACTIONS[i])
            })
        })
    }

    fn conflict(&self, action: usize, chord: usize) -> Option<usize> {
        if chord == 0 { return None; }
        self.keys.iter().enumerate().position(|(i, &value)| i != action && value == chord)
    }

    fn assign(&mut self, action: usize, chord: usize) -> bool {
        if self.conflict(action, chord).is_some() { return false; }
        self.keys[action] = chord;
        true
    }

    pub(crate) fn gizmo_preferences(&self) -> (bool, i32) {
        (self.gizmo_enabled, self.gizmo_size)
    }

    pub(crate) fn menu_visible(&self, key: &str) -> bool {
        key == "Customize" || !self.hidden_menus.contains(&key)
    }

    fn set_menu_visible(&mut self, key: &'static str, visible: bool) {
        self.hidden_menus.retain(|item| *item != key);
        if !visible && key != "Customize" {
            self.hidden_menus.push(key);
        }
    }

    pub(crate) fn preferences(&mut self, ui: &mut egui::Ui, locale: Locale, state: &mut EditorState) {
        tabs(ui, locale, &mut state.pref_tab, PREF_TABS);
        match state.pref_tab {
            0 => {
                ui.strong(locale.text("Scene Undo"));
                integer(ui, locale, "Levels", &mut self.undo_levels, 1, 1000);
            }
            1 => {
                ui.strong(locale.text("Auto Backup"));
                ui.checkbox(&mut self.auto_backup, locale.text("Enable Auto Backup"));
                ui.add_enabled_ui(self.auto_backup, |ui| {
                    integer(ui, locale, "Backup Interval (minutes)", &mut self.backup_interval, 1, 120);
                    integer(ui, locale, "Number of Backup Files", &mut self.backup_count, 1, 100);
                });
            }
            2 => {
                ui.strong(locale.text("Viewport Display"));
                ui.checkbox(&mut self.vertex_ticks, locale.text("Vertex Ticks"));
                integer(ui, locale, "Vertex Size", &mut self.vertex_size, 2, 7);
            }
            3 => {
                ui.checkbox(&mut self.auto_key_default, locale.text("Auto Key Default Frame"));
                ui.add_enabled_ui(self.auto_key_default, |ui| {
                    integer(ui, locale, "Default Frame", &mut self.default_frame, -100000, 100000);
                });
            }
            _ => {
                ui.checkbox(&mut self.gizmo_enabled, locale.text("Enable Transform Gizmos"));
                ui.add_enabled_ui(self.gizmo_enabled, |ui| {
                    integer(ui, locale, "Gizmo Size", &mut self.gizmo_size, 1, 200);
                });
            }
        }
        ui.weak(locale.text("Engine preferences are drafts only"));
    }

    pub(crate) fn interface(&mut self, ui: &mut egui::Ui, locale: Locale, state: &mut EditorState) {
        tabs(ui, locale, &mut state.ui_tab, UI_TABS);
        if state.ui_tab == 0 {
            for (i, key) in UI_ELEMENTS.iter().enumerate() {
                ui.checkbox(&mut self.visibility[i], locale.text(key));
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(locale.text("Selection Color"));
                let _ = ui.color_edit_button_srgba(&mut self.preview_color);
            });
            ui.colored_label(self.preview_color, locale.text("Color Preview"));
            if ui.button(locale.text("Reset Color Preview")).clicked() {
                self.preview_color = theme::SELECTION;
            }
            ui.weak(locale.text("Preview only - theme unchanged"));
        }
    }

    pub(crate) fn menus(&mut self, ui: &mut egui::Ui, locale: Locale, state: &mut EditorState) {
        ui.strong(locale.text("Main Menu Bar"));
        for &(name, _) in menus::MENUS {
            let mut visible = self.menu_visible(name);
            let response = ui.add_enabled(name != "Customize", egui::Checkbox::new(&mut visible, locale.text(name)));
            if response.changed() {
                self.set_menu_visible(name, visible);
            }
        }
        if ui.button(locale.text("Restore Default Menus")).clicked() {
            self.hidden_menus.clear();
        }
        ui.separator();
        ui.strong(locale.text("Menu Contents"));
        let (name, _) = menus::MENUS[state.menu_index];
        egui::ComboBox::from_id_salt("menu_inspector").selected_text(locale.text(name)).show_ui(ui, |ui| {
            for (i, &(key, _)) in menus::MENUS.iter().enumerate() {
                ui.selectable_value(&mut state.menu_index, i, locale.text(key));
            }
        });
        menu_contents(ui, locale, menus::MENUS[state.menu_index].1);
        ui.weak(locale.text("Individual menu editing pending"));
    }

    pub(crate) fn hotkeys(&mut self, ui: &mut egui::Ui, locale: Locale, state: &mut EditorState) {
        ui.label(locale.text("Session Hotkey Set"));
        let _ = ui.add(egui::TextEdit::singleline(&mut state.query).hint_text(locale.text("Type to search")));
        ui.checkbox(&mut state.assigned_only, locale.text("Assigned Hotkeys Only"));
        let query = state.query.trim().to_lowercase();
        egui::Grid::new("hotkey_rows").num_columns(2).show(ui, |ui| {
            ui.strong(locale.text("Action"));
            ui.strong(locale.text("Hotkey"));
            ui.end_row();
            for (i, &key) in ACTIONS.iter().enumerate() {
                let shortcut = self.shortcut(key);
                if state.assigned_only && shortcut.is_empty() { continue; }
                if !locale.text(key).to_lowercase().contains(&query) && !key.to_lowercase().contains(&query) && !shortcut.to_lowercase().contains(&query) { continue; }
                if ui.selectable_label(state.selected_action == i, locale.text(key)).clicked() {
                    state.selected_action = i;
                    state.proposed = self.keys[i];
                }
                ui.label(if shortcut.is_empty() { locale.text("None") } else { shortcut });
                ui.end_row();
            }
        });
        ui.separator();
        ui.label(locale.text(ACTIONS[state.selected_action]));
        egui::ComboBox::from_id_salt("hotkey_chord").selected_text(if state.proposed == 0 { locale.text("None") } else { CHORDS[state.proposed].0 }).show_ui(ui, |ui| {
            for (i, (label, _, _)) in CHORDS.iter().enumerate() {
                ui.selectable_value(&mut state.proposed, i, if i == 0 { locale.text("None") } else { label });
            }
        });
        let conflict = self.conflict(state.selected_action, state.proposed);
        if let Some(i) = conflict {
            ui.label(format!("{}: {}", locale.text("Hotkey conflict"), locale.text(ACTIONS[i])));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(conflict.is_none(), egui::Button::new(locale.text("Assign"))).clicked() {
                self.assign(state.selected_action, state.proposed);
            }
            if ui.button(locale.text("Remove")).clicked() {
                self.assign(state.selected_action, 0);
                state.proposed = 0;
            }
            if ui.button(locale.text("Restore Default Hotkeys")).clicked() {
                self.keys = DEFAULT_KEYS;
                state.proposed = self.keys[state.selected_action];
            }
        });
    }
}

fn menu_contents(ui: &mut egui::Ui, locale: Locale, entries: &[menus::Entry]) {
    for (i, entry) in entries.iter().enumerate() {
        ui.push_id(i, |ui| {
            match *entry {
                menus::Entry::Action(key) => { ui.label(locale.text(key)); }
                menus::Entry::Submenu(key, children) => {
                    egui::CollapsingHeader::new(locale.text(key)).show(ui, |ui| menu_contents(ui, locale, children));
                }
                menus::Entry::Separator => { ui.separator(); }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignments_reject_conflicts_and_can_be_removed() {
        let mut c = Customization::default();
        assert_eq!(c.shortcut("Search Commands"), "X");
        assert_eq!(c.shortcut("Maximize Viewport"), "Alt+W");
        assert!(!c.assign(0, 2));
        assert_eq!(c.shortcut("Search Commands"), "X");
        assert!(c.assign(1, 0));
        assert!(c.assign(0, 2));
        assert_eq!(c.shortcut("Search Commands"), "M");
        assert_eq!(c.shortcut("Material Editor"), "");
    }

    #[test]
    fn hotkey_selector_matches_saved_assignment_on_open() {
        let mut c = Customization::default();
        let mut state = EditorState::default();
        c.sync_hotkey_selection(&mut state);
        assert_eq!(state.proposed, 1);
        assert!(c.assign(0, 10));
        c.sync_hotkey_selection(&mut state);
        assert_eq!(state.proposed, 10);
        assert!(c.assign(0, 0));
        c.sync_hotkey_selection(&mut state);
        assert_eq!(state.proposed, 0);
    }

    #[test]
    fn customize_menu_cannot_be_hidden() {
        let mut c = Customization::default();
        c.set_menu_visible("Rendering", false);
        assert!(!c.menu_visible("Rendering"));
        c.set_menu_visible("Customize", false);
        assert!(c.menu_visible("Customize"));
        c.set_menu_visible("Rendering", true);
        assert!(c.menu_visible("Rendering"));
    }

    #[test]
    fn navigation_shortcuts_are_unique_and_localized() {
        let c = Customization::default();
        for (action, chord) in [("Zoom", "Alt+Z"), ("Pan View", "Alt+P"), ("Orbit", "Alt+O"), ("Home", "Alt+H"), ("2D Pan Zoom Mode", "Alt+D"), ("SteeringWheels", "Alt+S"), ("Zoom Extents", "Alt+E")] {
            assert_eq!(c.shortcut(action), chord);
            assert!(Locale::Es.has_translation(action));
        }
        for (i, chord) in DEFAULT_KEYS.iter().enumerate() {
            assert!(DEFAULT_KEYS.iter().skip(i + 1).all(|other| other != chord));
        }
    }

    #[test]
    fn alt_and_plain_keys_are_distinct() {
        assert!(matches_chord(egui::Modifiers::NONE, false));
        assert!(!matches_chord(egui::Modifiers::NONE, true));
        assert!(matches_chord(egui::Modifiers { alt: true, ..Default::default() }, true));
    }
}
