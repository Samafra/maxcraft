//! Session-only configuration drafts; no engine or timeline effects.
use eframe::egui;
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialog {
    Grid,
    Units,
    Time,
    Render,
    Environment,
    Materials,
    Preferences,
    Interface,
    Menus,
    QuadMenus,
    Hotkeys,
    Curve,
    Dope,
    Schematic,
    ScriptEditor,
    ScriptListener,
    Projects,
    Files,
    RenderFrame,
}

impl Dialog {
    fn window_id(self, compact_materials: bool) -> &'static str {
        match self {
            Self::Grid => "grid_settings",
            Self::Units => "units_settings",
            Self::Time => "time_settings",
            Self::Render => "render_settings",
            Self::Environment => "environment_settings",
            Self::Materials if compact_materials => "compact_material_editor",
            Self::Materials => "slate_material_editor",
            Self::Preferences => "preferences_settings",
            Self::Interface => "interface_settings",
            Self::Menus => "menu_editor",
            Self::QuadMenus => "quad_menu_editor",
            Self::Hotkeys => "hotkey_editor",
            Self::Curve => "curve_editor",
            Self::Dope => "dope_sheet",
            Self::Schematic => "schematic_view",
            Self::ScriptEditor => "script_editor",
            Self::ScriptListener => "script_listener",
            Self::Projects => "project_settings",
            Self::Files => "file_request",
            Self::RenderFrame => "render_frame_window",
        }
    }

    fn from_action(key: &str) -> Option<Self> {
        match key {
            "Grid and Snap Settings" | "Edit Working Pivot" | "Configure User Grids" => Some(Self::Grid),
            "Units Setup..." => Some(Self::Units),
            "Time Configuration" => Some(Self::Time),
            "Render Setup" | "Render Setup..." | "Render Elements" => Some(Self::Render),
            "Environment..." | "Effects..." => Some(Self::Environment),
            "Material Editor" | "Compact Material Editor" | "Slate Material Editor" => Some(Self::Materials),
            "Preferences..." => Some(Self::Preferences),
            "Customize User Interface..." => Some(Self::Interface),
            "Menu Editor" => Some(Self::Menus),
            "Quad Menu Editor" => Some(Self::QuadMenus),
            "Hotkey Editor" => Some(Self::Hotkeys),
            "Track View - Curve Editor" | "Curve Editor" => Some(Self::Curve),
            "Track View - Dope Sheet" => Some(Self::Dope),
            "Schematic View" => Some(Self::Schematic),
            "Script Editor" | "New Script" => Some(Self::ScriptEditor),
            "Script Listener" => Some(Self::ScriptListener),
            "Render Frame Window" => Some(Self::RenderFrame),
            key if crate::file_dialogs::action(key).is_some() => Some(Self::Files),
            key if crate::projects::ACTIONS.contains(&key) => Some(Self::Projects),
            _ => None,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Grid => "Grid and Snap Settings",
            Self::Units => "Units Setup...",
            Self::Time => "Time Configuration",
            Self::Render => "Render Setup",
            Self::Environment => "Environment and Effects",
            Self::Materials => "Material Editor",
            Self::Preferences => "Preference Settings",
            Self::Interface => "Customize User Interface...",
            Self::Menus => "Menu Editor",
            Self::QuadMenus => "Quad Menu Editor",
            Self::Hotkeys => "Hotkey Editor",
            Self::Curve => "Track View - Curve Editor",
            Self::Dope => "Track View - Dope Sheet",
            Self::Schematic => "Schematic View",
            Self::ScriptEditor => "Script Editor",
            Self::ScriptListener => "Script Listener",
            Self::Projects => "Project",
            Self::Files => "File",
            Self::RenderFrame => "Render Frame Window",
        }
    }
}

const SNAP_TABS: &[&str] = &["Snaps", "Options", "Home Grid", "User Grids", "Working Pivot"];
const SNAP_TYPES: &[&str] = &["Grid Points", "Grid Lines", "Vertex", "Edge", "Midpoint", "Endpoint", "Face", "Center", "Pivot", "Perpendicular", "Tangent"];
const DISPLAY_UNITS: &[&str] = &["Generic Units", "Metric", "US Standard"];
const METRIC: &[&str] = &["Millimeters", "Centimeters", "Meters", "Kilometers"];
const IMPERIAL: &[&str] = &["Inches", "Feet", "Miles"];
const SYSTEM_UNITS: &[&str] = &["Inches", "Feet", "Miles", "Millimeters", "Centimeters", "Meters", "Kilometers"];
const RATES: &[&str] = &["NTSC", "PAL", "Film", "Custom"];
const TIME_DISPLAY: &[&str] = &["Frames", "SMPTE", "Frame:Ticks", "MIN:SEC:TICKS"];
const SPEEDS: &[&str] = &["1/4x", "1/2x", "1x", "2x", "4x"];

use crate::viewport_precision::GridSettings;

#[derive(Clone)]
struct UnitSettings {
    display: usize,
    metric: usize,
    imperial: usize,
    system: usize,
    scale: f64,
    respect: bool,
}

impl Default for UnitSettings {
    fn default() -> Self {
        Self { display: 0, metric: 1, imperial: 0, system: 0, scale: 1.0, respect: true }
    }
}

#[derive(Clone)]
struct TimeSettings {
    rate: usize,
    custom_fps: i32,
    display: usize,
    real_time: bool,
    active_only: bool,
    looped: bool,
    speed: usize,
    start: i32,
    end: i32,
}

impl Default for TimeSettings {
    fn default() -> Self {
        Self { rate: 0, custom_fps: 30, display: 0, real_time: true, active_only: true, looped: true, speed: 2, start: 0, end: 100 }
    }
}

#[derive(Clone, Default)]
struct Settings {
    grid: GridSettings,
    reference: crate::viewport_reference::Settings,
    units: UnitSettings,
    time: TimeSettings,
    rendering: crate::render_dialogs::RenderDrafts,
    materials: crate::material_editors::MaterialDrafts,
    customization: crate::customization::Customization,
    graph_editors: crate::graph_editors::GraphEditors,
    script_editors: crate::script_editors::ScriptEditors,
    projects: crate::projects::Projects,
    files: crate::file_dialogs::FileDrafts,
}

#[derive(Default)]
pub(crate) struct Dialogs {
    active: Option<Dialog>,
    file_action: Option<&'static str>,
    grid_tab: usize,
    system_units: bool,
    render_tab: usize,
    environment_tab: usize,
    compact_materials: bool,
    customization_editor: crate::customization::EditorState,
    accepted_visibility: Option<[bool; 5]>,
    saved: Settings,
    draft: Settings,
}

pub(crate) fn choices(ui: &mut egui::Ui, locale: Locale, value: &mut usize, labels: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        for (index, key) in labels.iter().enumerate() {
            ui.radio_value(value, index, locale.text(key));
        }
    });
}

pub(crate) fn combo(ui: &mut egui::Ui, locale: Locale, id: &str, value: &mut usize, labels: &[&str]) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(locale.text(labels[*value]))
        .show_ui(ui, |ui| {
            for (index, key) in labels.iter().enumerate() {
                ui.selectable_value(value, index, locale.text(key));
            }
        });
}

pub(crate) fn decimal(ui: &mut egui::Ui, locale: Locale, label: &str, value: &mut f64, min: f64, max: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(locale.text(label));
        ui.add_sized([theme::DIALOG_NUMBER_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT],
            egui::DragValue::new(value).range(min..=max).speed(theme::PARAMETER_SPEED));
    });
}

pub(crate) fn integer(ui: &mut egui::Ui, locale: Locale, label: &str, value: &mut i32, min: i32, max: i32) {
    ui.horizontal_wrapped(|ui| {
        ui.label(locale.text(label));
        ui.add_sized([theme::DIALOG_NUMBER_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT],
            egui::DragValue::new(value).range(min..=max));
    });
}

impl Dialogs {
    pub(crate) fn projects(&self) -> &crate::projects::Projects { &self.saved.projects }

    pub(crate) fn toggle_project_switch(&mut self) {
        if self.active.is_none() {
            self.saved.projects.automatic = !self.saved.projects.automatic;
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.active.is_some()
    }

    pub(crate) fn open_action(&mut self, key: &str) -> bool {
        let Some(dialog) = Dialog::from_action(key) else { return false; };
        if self.active != Some(dialog) || (dialog == Dialog::Files && self.file_action != crate::file_dialogs::action(key)) {
            self.draft = self.saved.clone();
            self.active = Some(dialog);
            self.system_units = false;
            if dialog == Dialog::Hotkeys {
                self.draft.customization.sync_hotkey_selection(&mut self.customization_editor);
            }
        }
        match dialog {
            Dialog::Curve => self.draft.graph_editors.set_mode(crate::graph_editors::GraphMode::Curve),
            Dialog::Dope => self.draft.graph_editors.set_mode(crate::graph_editors::GraphMode::Dope),
            Dialog::Schematic => self.draft.graph_editors.set_mode(crate::graph_editors::GraphMode::Schematic),
            _ => {}
        }
        if dialog == Dialog::Projects { self.draft.projects.begin(key); }
        if dialog == Dialog::Files { self.file_action = crate::file_dialogs::action(key); }
        if key == "New Script" {
            self.draft.script_editors.new_script();
        }
        match key {
            "Edit Working Pivot" => self.grid_tab = 4,
            "Configure User Grids" => self.grid_tab = 3,
            "Render Elements" => self.render_tab = 2,
            "Render Setup" | "Render Setup..." => self.render_tab = 0,
            "Effects..." => self.environment_tab = 1,
            "Environment..." => self.environment_tab = 0,
            "Compact Material Editor" => self.compact_materials = true,
            "Slate Material Editor" => self.compact_materials = false,
            _ => {}
        }
        true
    }

    // The mini listener edits accepted session text. The full window opens
    // a copy through the existing dialog transaction, so Cancel is safe.
    pub(crate) fn mini_listener(&mut self, ui: &mut egui::Ui, locale: Locale) -> Option<&'static str> {
        let enabled = self.active.is_none();
        ui.add_enabled_ui(enabled, |ui| self.saved.script_editors.mini_listener(ui, locale)).inner
    }

    pub(crate) fn time_display(&self) -> crate::timeline::TimeDisplay {
        crate::timeline::TimeDisplay::from_index(self.saved.time.display)
    }

    // Only accepted settings affect the timeline; Cancel leaves playback unchanged.
    pub(crate) fn preview_time(&self) -> crate::timeline::PreviewTime {
        let s = &self.saved.time;
        let rate = match s.rate {
            1 => 25.0,
            2 => 24.0,
            3 => f64::from(s.custom_fps),
            _ => 30.0,
        };
        let speed = [0.25, 0.5, 1.0, 2.0, 4.0][s.speed];
        crate::timeline::PreviewTime {
            start: s.start,
            end: s.end,
            fps: rate * speed,
            rate: rate as u32,
            real_time: s.real_time,
            active_only: s.active_only,
            looped: s.looped,
        }
    }

    pub(crate) fn reference_settings(&self) -> crate::viewport_reference::Settings { self.saved.reference }

    pub(crate) fn restore_reference_settings(&mut self, value: crate::viewport_reference::Settings) {
        self.saved.reference = value;
        self.draft.reference = value;
    }

    pub(crate) fn grid_settings(&self) -> GridSettings { self.saved.grid }

    pub(crate) fn restore_grid_settings(&mut self, value: GridSettings) {
        self.saved.grid = value;
        self.draft.grid = value;
    }

    pub(crate) fn constant_reference(&self)->bool {self.saved.customization.constant_reference}

    pub(crate) fn restore_constant_reference(&mut self,value:bool) {
        self.saved.customization.constant_reference=value;
        self.draft.customization.constant_reference=value;
    }

    pub(crate) fn customization(&self) -> &crate::customization::Customization {
        &self.saved.customization
    }

    pub(crate) fn restore_commands(&mut self, settings: crate::customization::CommandSettings) {
        self.saved.customization.commands = settings.clone();
        self.draft.customization.commands = settings;
    }

    pub(crate) fn set_visibility_draft(&mut self, values: [bool; 5]) {
        self.draft.customization.visibility = values;
    }

    pub(crate) fn take_visibility(&mut self) -> Option<[bool; 5]> {
        self.accepted_visibility.take()
    }

    fn finish(&mut self, accept: bool) {
        if accept {
            if self.active == Some(Dialog::Projects) {
                if !self.draft.projects.valid() { return; }
                self.draft.projects.commit();
            }
            if self.active == Some(Dialog::Interface) {
                self.accepted_visibility = Some(self.draft.customization.visibility);
            }
            self.saved = self.draft.clone();
        }
        self.active = None;
    }

    fn grid(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.horizontal_wrapped(|ui| {
            for (index, key) in SNAP_TABS.iter().enumerate() {
                ui.selectable_value(&mut self.grid_tab, index, locale.text(key));
            }
        });
        ui.separator();
        let s = &mut self.draft.grid;
        match self.grid_tab {
            0 => {
                ui.label(locale.text("Standard"));
                egui::Grid::new("snap_types").num_columns(2).show(ui, |ui| {
                    for (index, key) in SNAP_TYPES.iter().enumerate() {
                        ui.checkbox(&mut s.snaps[index], locale.text(key));
                        if index % 2 == 1 { ui.end_row(); }
                    }
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    if ui.button(locale.text("Clear All")).clicked() { s.snaps.fill(false); }
                    if ui.button(locale.text("Select All")).clicked() { s.snaps.fill(true); }
                });
            }
            1 => {
                decimal(ui, locale, "Angle", &mut s.angle, 0.01, 360.0);
                decimal(ui, locale, "Percent", &mut s.percent, 0.01, 100.0);
                integer(ui, locale, "Snap Radius", &mut s.radius, 1, 100);
                ui.checkbox(&mut s.axis_constraints, locale.text("Use Axis Constraints"));
            }
            2 => {
                decimal(ui, locale, "Grid Spacing", &mut s.spacing, 0.001, 1000000.0);
                integer(ui, locale, "Major Lines Every Nth Grid Line", &mut s.major, 1, 1000);
                integer(ui, locale, "Perspective View Grid Extent", &mut s.extent, 1, 1000);
                ui.checkbox(&mut s.inhibit, locale.text("Inhibit Grid Subdivision Below Grid Spacing"));
            }
            3 => {
                self.draft.reference.user_ui(ui, locale);
                ui.radio_value(&mut s.world_space, true, locale.text("World Space"));
                ui.radio_value(&mut s.world_space, false, locale.text("Object Space"));
            }
            _ => self.draft.reference.pivot_ui(ui, locale),
        }
    }

    fn units(&mut self, ui: &mut egui::Ui, locale: Locale) {
        let s = &mut self.draft.units;
        if ui.button(locale.text("System Unit Setup")).clicked() {
            self.system_units = !self.system_units;
        }
        if self.system_units {
            ui.group(|ui| {
                ui.strong(locale.text("System Unit Scale"));
                decimal(ui, locale, "Unit Scale", &mut s.scale, 0.000001, 1000000.0);
                combo(ui, locale, "system_unit", &mut s.system, SYSTEM_UNITS);
                ui.checkbox(&mut s.respect, locale.text("Respect System Units in Files"));
            });
        }
        ui.group(|ui| {
            ui.strong(locale.text("Display Unit Scale"));
            for (index, key) in DISPLAY_UNITS.iter().enumerate() {
                ui.radio_value(&mut s.display, index, locale.text(key));
                if index == 1 {
                    ui.add_enabled_ui(s.display == 1, |ui| combo(ui, locale, "metric", &mut s.metric, METRIC));
                } else if index == 2 {
                    ui.add_enabled_ui(s.display == 2, |ui| combo(ui, locale, "imperial", &mut s.imperial, IMPERIAL));
                }
            }
        });
    }

    fn time(&mut self, ui: &mut egui::Ui, locale: Locale) {
        let s = &mut self.draft.time;
        ui.group(|ui| {
            ui.strong(locale.text("Frame Rate"));
            choices(ui, locale, &mut s.rate, RATES);
            ui.add_enabled_ui(s.rate == 3, |ui| integer(ui, locale, "FPS", &mut s.custom_fps, 1, 240));
        });
        ui.group(|ui| {
            ui.strong(locale.text("Time Display"));
            choices(ui, locale, &mut s.display, TIME_DISPLAY);
        });
        ui.group(|ui| {
            ui.strong(locale.text("Playback"));
            ui.checkbox(&mut s.real_time, locale.text("Real Time"));
            ui.checkbox(&mut s.active_only, locale.text("Active Viewport Only"));
            ui.checkbox(&mut s.looped, locale.text("Loop"));
            choices(ui, locale, &mut s.speed, SPEEDS);
        });
        ui.group(|ui| {
            ui.strong(locale.text("Animation"));
            integer(ui, locale, "Start Time", &mut s.start, -100000, s.end);
            integer(ui, locale, "End Time", &mut s.end, s.start, 100000);
            ui.label(format!("{}: {}", locale.text("Length"), s.end - s.start));
        });
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, locale: Locale, frame: i32) {
        let Some(dialog) = self.active else { return; };
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.finish(false);
            return;
        }
        let mut open = true;
        let mut accept = None;
        let materials = dialog == Dialog::Materials;
        let title = if materials {
            if self.compact_materials { "Compact Material Editor" } else { "Slate Material Editor" }
        } else if dialog == Dialog::Files {
            self.file_action.unwrap_or("File")
        } else {
            dialog.title()
        };
        let id = dialog.window_id(self.compact_materials);
        let preview_time = self.preview_time();
        let time_display = self.time_display();
        let wide_editor = matches!(dialog, Dialog::Curve | Dialog::Dope | Dialog::Schematic | Dialog::ScriptEditor | Dialog::ScriptListener | Dialog::RenderFrame);
        let preferred_width = if wide_editor {
            theme::GRAPH_WINDOW_WIDTH
        } else if materials && !self.compact_materials {
            theme::MATERIAL_WINDOW_WIDTH
        } else {
            theme::DIALOG_WIDTH
        };
        let screen = ctx.screen_rect().size();
        egui::Window::new(locale.text(title))
            .id(egui::Id::new(id))
            .open(&mut open)
            .collapsible(false)
            .constrain(true)
            .min_size(theme::dialog_min_size(screen))
            .max_size(theme::dialog_max_size(screen))
            .default_width(theme::dialog_default_width(screen, preferred_width))
            .show(ctx, |ui| {
                let body_width = ui.available_width().max(1.0);
                let body_height = theme::dialog_body_height(screen.y, ui.available_height());
                egui::ScrollArea::both()
                    .id_salt("dialog_body")
                    .max_width(body_width)
                    .max_height(body_height)
                    .show(ui, |ui| {
                    ui.set_max_width(body_width);
                    match dialog {
                        Dialog::Grid => self.grid(ui, locale),
                        Dialog::Units => self.units(ui, locale),
                        Dialog::Time => self.time(ui, locale),
                        Dialog::Render => self.draft.rendering.render_setup(ui, locale, &mut self.render_tab),
                        Dialog::Environment => self.draft.rendering.environment(ui, locale, &mut self.environment_tab),
                        Dialog::Preferences => self.draft.customization.preferences(ui, locale, &mut self.customization_editor),
                        Dialog::Interface => self.draft.customization.interface(ui, locale, &mut self.customization_editor),
                        Dialog::Menus => self.draft.customization.menus(ui, locale, &mut self.customization_editor),
                        Dialog::QuadMenus => self.draft.customization.quad_editor(ui, locale, &mut self.customization_editor),
                        Dialog::Hotkeys => self.draft.customization.hotkeys(ui, locale, &mut self.customization_editor),
                        Dialog::Curve | Dialog::Dope | Dialog::Schematic => self.draft.graph_editors.show(ui, locale, (preview_time, time_display, frame)),
                        Dialog::ScriptEditor => self.draft.script_editors.editor(ui, locale),
                        Dialog::ScriptListener => self.draft.script_editors.listener(ui, locale),
                        Dialog::Projects => self.draft.projects.show(ui, locale),
                        Dialog::Files => self.draft.files.show(ui, locale, self.file_action.unwrap_or("File")),
                        Dialog::RenderFrame => self.draft.rendering.frame_window(ui, locale),
                        Dialog::Materials => {
                            ui.horizontal_wrapped(|ui| {
                                ui.selectable_value(&mut self.compact_materials, true, locale.text("Compact Material Editor"));
                                ui.selectable_value(&mut self.compact_materials, false, locale.text("Slate Material Editor"));
                            });
                            if self.compact_materials {
                                self.draft.materials.compact(ui, locale);
                            } else {
                                self.draft.materials.slate(ui, locale);
                            }
                        }
                    }
                });
                // Keep transaction actions outside the scrolling content.
                ui.separator();
                ui.weak(locale.text(if dialog == Dialog::Grid { "Grid and snap settings are saved per workspace" } else { "Session settings only" }));
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(dialog != Dialog::Projects || self.draft.projects.valid(), egui::Button::new(locale.text(if dialog == Dialog::Hotkeys { "Done" } else if dialog == Dialog::Files { "Keep Request Draft" } else { "OK" }))).clicked() { accept = Some(true); }
                    if ui.button(locale.text("Cancel")).clicked() { accept = Some(false); }
                });
            });
        if let Some(value) = accept {
            self.finish(value);
        } else if !open {
            self.finish(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_window_ids_are_independent_and_locale_neutral() {
        let mut ids = std::collections::HashSet::new();
        for dialog in [Dialog::Grid, Dialog::Units, Dialog::Time, Dialog::Render, Dialog::Environment,
            Dialog::Materials, Dialog::Preferences, Dialog::Interface, Dialog::Menus, Dialog::QuadMenus, Dialog::Hotkeys,
            Dialog::Curve, Dialog::Dope, Dialog::Schematic, Dialog::ScriptEditor, Dialog::ScriptListener, Dialog::Projects, Dialog::Files, Dialog::RenderFrame] {
            assert!(ids.insert(dialog.window_id(false)));
        }
        assert!(ids.insert(Dialog::Materials.window_id(true)));
    }

    #[test]
    fn f9a_constant_preferences_commit_cancel_and_restore() {
        let mut dialogs=Dialogs::default();
        assert!(!dialogs.constant_reference());
        assert!(dialogs.open_action("Preferences..."));
        dialogs.draft.customization.constant_reference=true;
        dialogs.finish(false);
        assert!(!dialogs.constant_reference());
        assert!(dialogs.open_action("Preferences..."));
        assert!(!dialogs.draft.customization.constant_reference);
        dialogs.draft.customization.constant_reference=true;
        dialogs.finish(true);
        assert!(dialogs.constant_reference());
        dialogs.restore_constant_reference(false);
        assert!(!dialogs.constant_reference());
        assert!(dialogs.open_action("Preferences..."));
        assert!(!dialogs.draft.customization.constant_reference);
        assert!(Locale::Es.has_translation("Constant"));
        assert!(Locale::Es.has_translation("Reference and center settings are saved per workspace"));
    }

    #[test]
    fn settings_commit_and_cancel_are_transactional() {
        let mut dialogs = Dialogs::default();
        assert!(dialogs.open_action("Grid and Snap Settings"));
        dialogs.draft.grid.spacing = 25.0;
        dialogs.finish(false);
        assert!(dialogs.open_action("Grid and Snap Settings"));
        assert_eq!(dialogs.draft.grid.spacing, 10.0);
        dialogs.draft.grid.spacing = 25.0;
        dialogs.finish(true);
        assert!(dialogs.open_action("Units Setup..."));
        assert_eq!(dialogs.draft.grid.spacing, 25.0);
        assert_eq!(dialogs.draft.units.scale, 1.0);
        dialogs.finish(false);
        assert!(!dialogs.is_open());
        assert!(!dialogs.open_action("Render"));
    }

    #[test]
    fn file_and_render_frame_actions_route_without_engine_execution() {
        let mut dialogs = Dialogs::default();
        assert!(dialogs.open_action("Open..."));
        assert_eq!(dialogs.active, Some(Dialog::Files));
        assert_eq!(dialogs.file_action, Some("Open..."));
        dialogs.finish(false);
        assert!(dialogs.open_action("Save As..."));
        assert_eq!(dialogs.file_action, Some("Save As..."));
        dialogs.finish(true);
        assert!(dialogs.open_action("Render Frame Window"));
        assert_eq!(dialogs.active, Some(Dialog::RenderFrame));
        dialogs.finish(false);
        assert!(!dialogs.open_action("Render"));
        assert!(!dialogs.open_action("Open"));
    }

    #[test]
    fn rendering_routes_share_environment_window() {
        let mut dialogs = Dialogs::default();
        assert!(dialogs.open_action("Render Setup"));
        assert_eq!(dialogs.active, Some(Dialog::Render));
        assert!(dialogs.open_action("Render Elements"));
        assert_eq!(dialogs.render_tab, 2);
        assert!(dialogs.open_action("Effects..."));
        assert_eq!(dialogs.active, Some(Dialog::Environment));
        assert_eq!(dialogs.environment_tab, 1);
        assert!(dialogs.open_action("Environment..."));
        assert_eq!(dialogs.environment_tab, 0);
    }

    #[test]
    fn material_editor_routes_preserve_mode() {
        let mut d = Dialogs::default();
        assert!(d.open_action("Compact Material Editor"));
        assert!(d.compact_materials);
        d.finish(true);
        assert!(d.open_action("Material Editor"));
        assert!(d.compact_materials);
        assert!(d.open_action("Slate Material Editor"));
        assert!(!d.compact_materials);
        assert_eq!(d.active, Some(Dialog::Materials));
    }

    #[test]
    fn quad_editor_uses_transactional_dialog() {
        let mut d = Dialogs::default();
        assert!(d.open_action("Quad Menu Editor"));
        assert_eq!(d.active, Some(Dialog::QuadMenus));
        let before = d.customization().commands.clone();
        let encoded = before.encode();
        let changed = crate::customization::CommandSettings::decode(
            &encoded.replace("maxcraft.command.search_commands=X", "maxcraft.command.search_commands=C")
        ).unwrap();
        assert_ne!(before, changed);
        d.draft.customization.commands = changed.clone();
        d.finish(false);
        assert_eq!(d.customization().commands, before);
        assert!(!d.is_open());
        assert!(d.open_action("Hotkey Editor"));
        d.draft.customization.commands = changed.clone();
        d.finish(true);
        assert_eq!(d.customization().commands, changed);
        assert_eq!(d.customization().shortcut("Search Commands"), "C");
    }

    #[test]
    fn customization_visibility_is_applied_only_on_accept() {
        let mut d = Dialogs::default();
        assert!(d.open_action("Customize User Interface..."));
        d.set_visibility_draft([false; 5]);
        d.finish(false);
        assert_eq!(d.take_visibility(), None);
        assert!(d.open_action("Customize User Interface..."));
        d.set_visibility_draft([true; 5]);
        d.finish(true);
        assert_eq!(d.take_visibility(), Some([true; 5]));
        assert_eq!(d.take_visibility(), None);
    }

    #[test]
    fn graph_and_script_actions_open_the_expected_editors() {
        let mut d = Dialogs::default();
        for (action, expected) in [
            ("Curve Editor", Dialog::Curve),
            ("Track View - Curve Editor", Dialog::Curve),
            ("Track View - Dope Sheet", Dialog::Dope),
            ("Schematic View", Dialog::Schematic),
            ("Script Editor", Dialog::ScriptEditor),
            ("New Script", Dialog::ScriptEditor),
            ("Script Listener", Dialog::ScriptListener),
        ] {
            assert!(d.open_action(action));
            assert_eq!(d.active, Some(expected));
            d.finish(true);
        }
        assert!(!d.open_action("Run Script..."));
    }

    #[test]
    fn time_defaults_and_catalogs_are_valid() {
        let s = TimeSettings::default();
        assert_eq!((s.start, s.end, s.custom_fps), (0, 100, 30));
        for key in SNAP_TABS.iter().chain(SNAP_TYPES).chain(DISPLAY_UNITS).chain(METRIC).chain(IMPERIAL).chain(SYSTEM_UNITS).chain(RATES).chain(TIME_DISPLAY).chain(SPEEDS) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
