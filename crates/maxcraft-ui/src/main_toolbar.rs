//! Main toolbar UI preferences, independent of future scene and transform engines.
use crate::{icons, menus};
use eframe::egui::{self, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

const TOGGLES: &[&str] = &["Window/Crossing", "Keyboard Shortcut Override Toggle", "Snaps Toggle", "Angle Snap Toggle", "Percent Snap Toggle", "Spinner Snap Toggle"];
const FLYOUTS: &[(&str, &[&str])] = &[
    ("Region", &["Rectangular Selection Region", "Circular Selection Region", "Fence Selection Region", "Lasso Selection Region", "Paint Selection Region"]),
    ("Scale", &["Uniform Scale", "Non-Uniform Scale", "Squash"]),
    ("Select and Place", &["Select and Place", "Select and Rotate"]),
    ("Use Center", &["Use Pivot Point Center", "Use Selection Center", "Use Transform Coordinate Center"]),
    ("Snaps Toggle", &["2D Snap", "2.5D Snap", "3D Snap"]),
    ("Align", &["Align", "Quick Align", "Normal Align", "Place Highlight", "Align Camera", "Align to View"]),
    ("Material Editor", &["Compact Material Editor", "Slate Material Editor"]),
    ("Render", &["Render Production", "Render Iterative", "ActiveShade"]),
];

const MODES: &[&str] = &["Select", "Region", "Move", "Rotate", "Scale", "Select and Place", "Select and Manipulate"];

/// Persistent subset of the existing toolbar state. No translated strings are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SelectionTools {
    pub(crate) mode: usize,
    pub(crate) region: usize,
    pub(crate) crossing: bool,
    pub(crate) scale: usize,
    pub(crate) center: usize,
    pub(crate) coordinates: usize,
    pub(crate) filter: usize,
}

impl Default for SelectionTools {
    fn default() -> Self {
        Self { mode: 0, region: 0, crossing: true, scale: 0, center: 0, coordinates: 0, filter: 0 }
    }
}

impl SelectionTools {
    pub(crate) fn encode(self) -> String {
        format!("{},{},{},{},{},{},{}", self.mode, self.region, u8::from(self.crossing), self.scale,
            self.center, self.coordinates, self.filter)
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let fields = value.split(',').map(str::parse::<usize>).collect::<Result<Vec<_>, _>>().ok()?;
        let [mode, region, crossing, scale, center, coordinates, filter] = fields.as_slice() else { return None; };
        if *mode >= MODES.len() || *region >= FLYOUTS[0].1.len() || *crossing > 1
            || *scale >= FLYOUTS[1].1.len() || *center >= FLYOUTS[3].1.len()
            || *coordinates >= menus::COORDINATE_SYSTEMS.len() || *filter >= menus::SELECTION_FILTERS.len() { return None; }
        Some(Self { mode: *mode, region: *region, crossing: *crossing == 1, scale: *scale,
            center: *center, coordinates: *coordinates, filter: *filter })
    }

    pub(crate) fn mode_key(self) -> &'static str { MODES[self.mode] }
    pub(crate) fn region_key(self) -> &'static str { FLYOUTS[0].1[self.region] }
}

pub(crate) struct Toolbar {
    mode: &'static str,
    filter: &'static str,
    coordinates: &'static str,
    toggles: [bool; 6],
    choices: [usize; 8],
    selection_name: String,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self {
            mode: "Select",
            filter: "All",
            coordinates: "View",
            toggles: [true, false, false, false, false, false],
            choices: [0, 0, 0, 0, 2, 0, 0, 0],
            selection_name: String::new(),
        }
    }
}

impl Toolbar {
    pub(crate) fn selection_name(&self)->&str{&self.selection_name}

    pub(crate) fn snap_tools(&self) -> crate::viewport_precision::SnapTools {
        crate::viewport_precision::SnapTools { mode: self.choices[4], position: self.toggles[2], angle: self.toggles[3], percent: self.toggles[4], spinner: self.toggles[5] }
    }

    pub(crate) fn restore_snap_tools(&mut self, tools: crate::viewport_precision::SnapTools) {
        self.choices[4] = tools.mode;
        self.toggles[2] = tools.position;
        self.toggles[3] = tools.angle;
        self.toggles[4] = tools.percent;
        self.toggles[5] = tools.spinner;
    }

    pub(crate) fn selection_tools(&self) -> SelectionTools {
        SelectionTools {
            mode: MODES.iter().position(|key| *key == self.mode).unwrap_or(0),
            region: self.choices[0], crossing: self.toggles[0], scale: self.choices[1],
            center: self.choices[3],
            coordinates: menus::COORDINATE_SYSTEMS.iter().position(|key| *key == self.coordinates).unwrap_or(0),
            filter: menus::SELECTION_FILTERS.iter().position(|key| *key == self.filter).unwrap_or(0),
        }
    }

    pub(crate) fn restore_selection_tools(&mut self, tools: SelectionTools) {
        self.mode = MODES[tools.mode];
        self.choices[0] = tools.region;
        self.toggles[0] = tools.crossing;
        self.choices[1] = tools.scale;
        self.choices[3] = tools.center;
        self.coordinates = menus::COORDINATE_SYSTEMS[tools.coordinates];
        self.filter = menus::SELECTION_FILTERS[tools.filter];
    }

    pub(crate) fn checked(&self, key: &str) -> Option<bool> {
        match key {
            "2D Snap" => Some(self.choices[4] == 0),
            "2.5D Snap" => Some(self.choices[4] == 1),
            "3D Snap" => Some(self.choices[4] == 2),
            _ if FLYOUTS[0].1.contains(&key) => Some(FLYOUTS[0].1[self.choices[0]] == key),
            _ => TOGGLES.iter().position(|item| *item == key).map(|index| self.toggles[index]),
        }
    }

    pub(crate) fn menu_action(&mut self, key: &str) -> bool {
        match key {
            "Window" => self.toggles[0] = false,
            "Crossing" => self.toggles[0] = true,
            "2D Snap" => self.choices[4] = 0,
            "2.5D Snap" => self.choices[4] = 1,
            "3D Snap" => self.choices[4] = 2,
            _ => {
                if let Some(index) = FLYOUTS[0].1.iter().position(|item| *item == key) {
                    self.choices[0] = index;
                    self.mode = "Region";
                } else { return self.toggle(key); }
            }
        }
        true
    }

    fn toggle(&mut self, key: &str) -> bool {
        if let Some(index) = TOGGLES.iter().position(|item| *item == key) {
            self.toggles[index] = !self.toggles[index];
            true
        } else {
            false
        }
    }

    pub(crate) fn select_mode(&mut self, key: &'static str) {
        self.mode = key;
    }

    /// Real Local and Gimbal Rotate fix individual pivots. Do not mutate
    /// the remembered center preference when temporarily disabling it.
    fn center_locked(&self,real_reference:bool) -> bool {
        real_reference && (self.coordinates=="Local" || (self.coordinates=="Gimbal" && self.mode=="Rotate"))
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, panels:(bool,bool), real_filter: &mut Option<(maxcraft_scene::SelectionFilter, bool)>, enabled:impl Fn(&str)->bool, real_reference:bool) -> Option<&'static str> {
        let (scene,ribbon)=panels;
        let mut action = None;
        egui::ScrollArea::horizontal()
            .id_salt("main_toolbar_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
                for &key in menus::TOOLS {
                    let mode = matches!(key, "Select" | "Region" | "Move" | "Rotate" | "Scale" | "Select and Place" | "Select and Manipulate");
                    let toggle_index = TOGGLES.iter().position(|item| *item == key);
                    let active = (mode && self.mode == key)
                        || toggle_index.is_some_and(|index| self.toggles[index])
                        || (key == "Scene Explorer" && scene)
                        || (key == "Ribbon" && ribbon);
                    let flyout = FLYOUTS.iter().position(|(item, _)| *item == key);
                    let center_locked=key=="Use Center" && self.center_locked(real_reference);
                    let label = if center_locked {FLYOUTS[3].1[0]} else {flyout.map_or(key, |index| FLYOUTS[index].1[self.choices[index]])};
                    let response = ui.add_enabled_ui(enabled(label) && !center_locked, |ui|
                        icons::button(ui, key, locale.text(label), active, Vec2::splat(theme::TOOL_BUTTON_SIZE))).inner;
                    if response.clicked() {
                        if mode {
                            self.mode = key;
                        }
                        if !self.toggle(key) {
                            action = Some(label);
                        }
                    }
                    if matches!(key, "Move" | "Rotate" | "Scale") && response.secondary_clicked() {
                        action = Some("Transform Type-In");
                    }
                    if matches!(key, "Snaps Toggle" | "Angle Snap Toggle" | "Percent Snap Toggle" | "Spinner Snap Toggle") && response.secondary_clicked() {
                        action = Some("Grid and Snap Settings");
                    }
                    if let Some(index) = flyout {
                        ui.add_enabled_ui(!center_locked, |ui| ui.push_id(key, |ui| {
                            let response = ui.menu_button(" ", |ui| {
                                for (choice, &option) in FLYOUTS[index].1.iter().enumerate() {
                                    if ui.selectable_value(&mut self.choices[index], choice, locale.text(option)).clicked() {
                                        if mode {
                                            self.mode = key;
                                        }
                                        ui.close_menu();
                                    }
                                }
                            }).response;
                            let center = response.rect.center();
                            let r = theme::FLYOUT_ARROW_HALF_WIDTH;
                            let h = theme::FLYOUT_ARROW_HALF_HEIGHT;
                            ui.painter().add(egui::Shape::convex_polygon(
                                vec![
                                    center + Vec2::new(-r, -h),
                                    center + Vec2::new(r, -h),
                                    center + Vec2::new(0.0, h),
                                ],
                                theme::icon_state_color_for(ui.visuals().dark_mode, ui.is_enabled(), false),
                                egui::Stroke::NONE,
                            ));
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !center_locked, locale.text(key)));
                            response.on_hover_text(locale.text(key));
                        }));
                    }
                    match key {
                        "Redo" | "Window/Crossing" | "Use Center" | "Keyboard Shortcut Override Toggle" | "Spinner Snap Toggle" | "Align" | "Ribbon" | "Schematic View" => { ui.separator(); }
                        "Bind to Space Warp" => {
                            ui.separator();
                            if let Some((filter, locked)) = real_filter {
                                ui.add_enabled_ui(!*locked, |ui| {
                                    crate::scene_selection::filter_combo(ui, locale, filter, "real_toolbar_filter");
                                });
                            } else {
                                egui::ComboBox::from_id_salt("selection_filter")
                                    .width(theme::FILTER_WIDTH)
                                    .selected_text(locale.text(self.filter))
                                    .show_ui(ui, |ui| {
                                        for &filter in menus::SELECTION_FILTERS {
                                            ui.selectable_value(&mut self.filter, filter, locale.text(filter));
                                        }
                                    }).response.on_hover_text(locale.text("Selection Filter"));
                            }
                        }
                        "Select and Place" => {
                            egui::ComboBox::from_id_salt("reference_coordinates")
                                .width(theme::COORDINATE_WIDTH)
                                .selected_text(locale.text(self.coordinates))
                                .show_ui(ui, |ui| {
                                    for &system in menus::COORDINATE_SYSTEMS {
                                        ui.selectable_value(&mut self.coordinates, system, locale.text(system));
                                    }
                                }).response.on_hover_text(locale.text("Reference Coordinate System"));
                        }
                        "Edit Named Selection Sets" => {
                            let response = ui.add(egui::TextEdit::singleline(&mut self.selection_name)
                                .desired_width(theme::SELECTION_NAME_WIDTH)
                                .clip_text(true)
                                .hint_text(locale.text("Named Selection Sets")));
                            if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                                action = Some("Named Selection Sets");
                            }
                            response.on_hover_text(locale.text("Named Selection Sets"));
                            ui.separator();
                        }
                        _ => {}
                    }
                }
            });
        });
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heterogeneous_center_selector_lock_preserves_saved_choice() {
        let mut toolbar=Toolbar::default();
        let tools=SelectionTools {center:2,coordinates:4,..Default::default()};
        toolbar.restore_selection_tools(tools);
        for mode in ["Move","Rotate","Scale"] {
            toolbar.select_mode(mode);
            assert!(toolbar.center_locked(true));
            assert!(!toolbar.center_locked(false));
            assert_eq!(toolbar.selection_tools().center,2);
        }
        let mut tools=toolbar.selection_tools();
        tools.coordinates=5;
        toolbar.restore_selection_tools(tools);
        toolbar.select_mode("Rotate");
        assert!(toolbar.center_locked(true));
        toolbar.select_mode("Scale");
        assert!(!toolbar.center_locked(true));
        tools.coordinates=2;
        toolbar.restore_selection_tools(tools);
        assert!(!toolbar.center_locked(true));
        assert_eq!(toolbar.selection_tools().center,2);
    }

    #[test]
    fn selection_toolbar_round_trip() {
        let mut toolbar = Toolbar::default();
        let tools = SelectionTools { mode: 4, region: 3, crossing: false, center: 2, coordinates: 4, ..Default::default() };
        toolbar.restore_selection_tools(tools);
        assert_eq!(toolbar.selection_tools(), tools);
        assert_eq!(SelectionTools::decode(&tools.encode()), Some(tools));
        assert!(SelectionTools::decode("0,9,1,0,0,0,0").is_none());
        assert!(SelectionTools::decode("0,0,2,0,0,0,0").is_none());
    }

    #[test]
    fn toggle_states_are_independent() {
        let mut toolbar = Toolbar::default();
        assert!(toolbar.toggle("Snaps Toggle"));
        assert!(toolbar.toggles[2]);
        assert!(!toolbar.toggles[3]);
        assert!(toolbar.toggle("Angle Snap Toggle"));
        assert!(toolbar.toggles[2] && toolbar.toggles[3]);
        assert!(!toolbar.toggle("Undo"));
        assert!(toolbar.toggle("Snaps Toggle"));
        assert!(!toolbar.toggles[2]);
    }

    #[test]
    fn menu_and_toolbar_share_snap_state() {
        let mut toolbar = Toolbar::default();
        assert_eq!(toolbar.checked("Snaps Toggle"), Some(false));
        assert!(toolbar.menu_action("Snaps Toggle"));
        assert_eq!(toolbar.checked("Snaps Toggle"), Some(true));
        assert!(toolbar.toggle("Snaps Toggle"));
        assert_eq!(toolbar.checked("Snaps Toggle"), Some(false));
        assert!(toolbar.menu_action("Window"));
        assert_eq!(toolbar.checked("Window/Crossing"), Some(false));
        assert!(toolbar.menu_action("Crossing"));
        assert_eq!(toolbar.checked("Window/Crossing"), Some(true));
        assert!(!toolbar.menu_action("Render"));
    }

    #[test]
    fn flyout_defaults_and_translations_are_valid() {
        let toolbar = Toolbar::default();
        for (index, (key, options)) in FLYOUTS.iter().enumerate() {
            assert!(menus::TOOLS.contains(key));
            assert!(toolbar.choices[index] < options.len());
            for option in *options {
                assert!(Locale::Es.has_translation(option), "{option}");
            }
        }
        assert_eq!(FLYOUTS[4].1[toolbar.choices[4]], "3D Snap");
    }
}
