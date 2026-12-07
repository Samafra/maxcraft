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

/// The three transform tools share one slot for all Scale variants.
/// Selection-only tools retain the last transform slot without changing it.
fn transform_slot(mode:&str)->Option<usize> {
    match mode {"Move"=>Some(0),"Rotate"=>Some(1),"Scale"=>Some(2),_=>None}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct ReferenceMemory {
    coordinates:[usize;3],
    // Active selection class and the opposite class each own three centers.
    centers:[usize;3],
    other_centers:[usize;3],
    multiple:bool,
    constant:bool,
    last_tool:usize,
}

impl ReferenceMemory {
    fn seed(coordinates:usize,center:usize,last_tool:usize)->Self {
        Self {coordinates:[coordinates;3],centers:[center;3],other_centers:[1;3],multiple:false,constant:false,last_tool}
    }

    fn remember(&mut self,coordinates:usize,center:usize) {
        if self.constant {
            self.coordinates.fill(coordinates);
            self.centers.fill(center);
            self.other_centers.fill(center);
        } else {
            self.coordinates[self.last_tool]=coordinates;
            self.centers[self.last_tool]=center;
        }
    }

    /// Empty selection retains the last nonempty class.
    fn select_count(&mut self,count:usize)->bool {
        if count==0 || self.multiple==(count>1) {return false;}
        self.multiple=count>1;
        std::mem::swap(&mut self.centers,&mut self.other_centers);
        true
    }

    fn needs_center_suffix(self)->bool {
        self.multiple || self.other_centers!=if self.constant {self.centers} else {[1;3]}
    }

    /// Keep legacy seven-field records when they fully represent the bank.
    fn needs_suffix(self,mode:&str)->bool {
        self.needs_center_suffix() || self.constant || self.coordinates.iter().any(|&v|v!=self.coordinates[0])
            || self.centers.iter().any(|&v|v!=self.centers[0])
            || (transform_slot(mode).is_none() && self.last_tool!=0)
    }
}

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
    pub(crate) reference_memory: Option<ReferenceMemory>,
}

impl Default for SelectionTools {
    fn default() -> Self {
        Self { mode: 0, region: 0, crossing: true, scale: 0, center: 0, coordinates: 0, filter: 0, reference_memory:None }
    }
}

impl SelectionTools {
    pub(crate) fn encode(self) -> String {
        let legacy=format!("{},{},{},{},{},{},{}", self.mode, self.region, u8::from(self.crossing), self.scale,
            self.center, self.coordinates, self.filter);
        if let Some(memory)=self.reference_memory {
            let [a,b,c]=memory.coordinates;
            let [x,y,z]=memory.centers;
            let extended=format!("{legacy},{},{},{a},{b},{c},{x},{y},{z}",u8::from(memory.constant),memory.last_tool);
            if memory.needs_center_suffix() {
                let [x,y,z]=memory.other_centers;
                format!("{extended},{},{x},{y},{z}",u8::from(memory.multiple))
            } else {extended}
        } else {legacy}
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let fields = value.split(',').map(str::parse::<usize>).collect::<Result<Vec<_>, _>>().ok()?;
        let (prefix,suffix)=fields.split_at_checked(7)?;
        let [mode, region, crossing, scale, center, coordinates, filter] = prefix else { return None; };
        if *mode >= MODES.len() || *region >= FLYOUTS[0].1.len() || *crossing > 1
            || *scale >= FLYOUTS[1].1.len() || *center >= FLYOUTS[3].1.len()
            || *coordinates >= menus::COORDINATE_SYSTEMS.len() || *filter >= menus::SELECTION_FILTERS.len() { return None; }
        let reference_memory=match suffix {
            []=>None,
            [constant,last,a,b,c,x,y,z,rest @ ..] if *constant<=1 && *last<3
                && [a,b,c].into_iter().all(|&v|v<menus::COORDINATE_SYSTEMS.len())
                && [x,y,z].into_iter().all(|&v|v<FLYOUTS[3].1.len()) => {
                let centers=[*x,*y,*z];
                let (multiple,other_centers)=match rest {
                    []=>(false,if *constant==1 {centers} else {[1;3]}),
                    [class,a,b,c] if *class<=1 && [a,b,c].into_iter().all(|&v|v<FLYOUTS[3].1.len())=>(*class==1,[*a,*b,*c]),
                    _=>return None,
                };
                let memory=ReferenceMemory {constant:*constant==1,last_tool:*last,coordinates:[*a,*b,*c],centers,other_centers,multiple};
                // Reject inconsistent Constant banks rather than silently
                // accepting a corrupted preference file.
                if memory.constant && (memory.coordinates!=[*coordinates;3] || memory.centers!=[*center;3] || memory.other_centers!=[*center;3]) {return None;}
                if transform_slot(MODES[*mode]).is_some_and(|slot|slot!=*last) {return None;}
                Some(memory)
            }
            _=>return None,
        };
        Some(Self { mode: *mode, region: *region, crossing: *crossing == 1, scale: *scale,
            center: *center, coordinates: *coordinates, filter: *filter,reference_memory })
    }

    pub(crate) fn constant_reference(self)->bool {
        self.reference_memory.is_some_and(|memory|memory.constant)
    }

    pub(crate) fn mode_key(self) -> &'static str { MODES[self.mode] }
    pub(crate) fn region_key(self) -> &'static str { FLYOUTS[0].1[self.region] }
}

pub(crate) struct Toolbar {
    mode: &'static str,
    filter: &'static str,
    coordinates: &'static str,
    reference_memory:ReferenceMemory,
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
            reference_memory:ReferenceMemory::seed(0,0,0),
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

    fn current_coordinates(&self)->usize {
        menus::COORDINATE_SYSTEMS.iter().position(|key|*key==self.coordinates).unwrap_or(0)
    }

    fn remembered(&self)->ReferenceMemory {
        let mut memory=self.reference_memory;
        memory.remember(self.current_coordinates(),self.choices[3]);
        memory
    }

    pub(crate) fn constant_reference(&self)->bool {self.reference_memory.constant}

    pub(crate) fn reference_slot(&self)->usize {self.reference_memory.last_tool}

    /// Synchronize before consuming a transform tool; no scene commands.
    pub(crate) fn sync_selection_count(&mut self,count:usize)->bool {
        let mut memory=self.remembered();
        if !memory.select_count(count) {return false;}
        self.choices[3]=memory.centers[memory.last_tool];
        self.reference_memory=memory;
        true
    }

    /// Inactive sample viewports read their own selection class without
    /// changing the active toolbar or the remembered banks.
    pub(crate) fn tools_for_count(&self,count:usize)->SelectionTools {
        let mut tools=self.selection_tools();
        let mut memory=self.remembered();
        memory.select_count(count);
        tools.center=memory.centers[memory.last_tool];
        tools.reference_memory=memory.needs_suffix(self.mode).then_some(memory);
        tools
    }

    pub(crate) fn set_center(&mut self,center:usize) {
        self.choices[3]=center;
    }

    pub(crate) fn set_reference_index(&mut self,index:usize) {
        self.coordinates=menus::COORDINATE_SYSTEMS[index];
    }

    /// Constant deliberately synchronizes all three slots to the visible
    /// settings. Disabling it keeps the common values as the new baseline.
    pub(crate) fn set_constant_reference(&mut self,value:bool) {
        if self.reference_memory.constant==value {return;}
        // Both count classes start from the last shared values when
        // Constant is turned off, matching the F.9.A transition policy.
        let mut memory=self.remembered();
        memory.coordinates.fill(self.current_coordinates());
        memory.centers.fill(self.choices[3]);
        memory.other_centers.fill(self.choices[3]);
        memory.constant=value;
        self.reference_memory=memory;
    }

    pub(crate) fn selection_tools(&self) -> SelectionTools {
        let memory=self.remembered();
        SelectionTools {
            mode: MODES.iter().position(|key| *key == self.mode).unwrap_or(0),
            region: self.choices[0], crossing: self.toggles[0], scale: self.choices[1],
            center: self.choices[3],
            coordinates: self.current_coordinates(),
            filter: menus::SELECTION_FILTERS.iter().position(|key| *key == self.filter).unwrap_or(0),
            reference_memory:memory.needs_suffix(self.mode).then_some(memory),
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
        self.reference_memory=tools.reference_memory.unwrap_or_else(||ReferenceMemory::seed(tools.coordinates,tools.center,transform_slot(self.mode).unwrap_or(0)));
        if let Some(slot)=transform_slot(self.mode) {self.reference_memory.last_tool=slot;}
        // Existing callers may explicitly update the visible center or
        // reference in a restored record; honor that active-slot edit.
        self.reference_memory.remember(tools.coordinates,tools.center);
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
                    self.select_mode("Region");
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
        if self.mode==key {return;}
        self.reference_memory=self.remembered();
        if let Some(slot)=transform_slot(key) {
            self.reference_memory.last_tool=slot;
            self.coordinates=menus::COORDINATE_SYSTEMS[self.reference_memory.coordinates[slot]];
            self.choices[3]=self.reference_memory.centers[slot];
        }
        self.mode = key;
    }

    /// Real Local and Gimbal Rotate fix individual pivots. Do not mutate
    /// the remembered center preference when temporarily disabling it.
    fn center_locked(&self,real_reference:bool) -> bool {
        real_reference && (self.coordinates=="Local" || (self.coordinates=="Gimbal" && self.mode=="Rotate"))
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, panels:(bool,bool), real_filter: &mut Option<(maxcraft_scene::SelectionFilter, bool)>, enabled:impl Fn(&str)->bool, reference:(bool,Option<&mut crate::real_reference::PickMenu>)) -> Option<&'static str> {
        let (real_reference,mut pick)=reference;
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
                            self.select_mode(key);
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
                                            self.select_mode(key);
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
                                .selected_text(if self.coordinates=="Pick" {
                                    pick.as_ref().and_then(|menu|menu.active.as_ref()).map_or(locale.text("Pick"),|(_,name)|name.as_str())
                                } else {locale.text(self.coordinates)})
                                .show_ui(ui, |ui| {
                                    for (index,&system) in menus::COORDINATE_SYSTEMS.iter().enumerate() {
                                        let selected=self.coordinates==system && (system!="Pick" || pick.as_ref().is_none_or(|menu|menu.active.is_none()));
                                        if ui.selectable_label(selected,locale.text(system)).clicked() {
                                            self.set_reference_index(index);
                                            if system=="Pick" {
                                                if let Some(menu)=pick.as_mut() {menu.request=Some(crate::real_reference::PickRequest::New);}
                                            }
                                        }
                                    }
                                    if let Some(menu)=pick.as_mut() {
                                        if !menu.recent.is_empty() {ui.separator();}
                                        for (id,name) in &menu.recent {
                                            let selected=self.coordinates=="Pick" && menu.active.as_ref().is_some_and(|(active,_)|active==id);
                                            if ui.selectable_label(selected,name).clicked() {
                                                self.set_reference_index(crate::real_reference::PICK);
                                                menu.request=Some(crate::real_reference::PickRequest::Recent(*id));
                                            }
                                        }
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
        // Independently choose Gimbal for both Rotate and Scale.
        toolbar.coordinates="Gimbal";
        toolbar.select_mode("Rotate");
        assert_eq!(toolbar.selection_tools().coordinates,4);
        toolbar.coordinates="Gimbal";
        assert!(toolbar.center_locked(true));
        toolbar.select_mode("Scale");
        assert_eq!(toolbar.selection_tools().coordinates,5);
        assert!(!toolbar.center_locked(true));
        toolbar.coordinates="World";
        assert!(!toolbar.center_locked(true));
        assert_eq!(toolbar.selection_tools().center,2);
    }

    #[test]
    fn f9b_defaults_and_independent_count_banks() {
        let mut toolbar=Toolbar::default();
        for mode in ["Move","Rotate","Scale"] {
            toolbar.select_mode(mode);
            assert_eq!(toolbar.selection_tools().center,0);
            toolbar.set_center(2);
            assert!(toolbar.sync_selection_count(2));
            assert_eq!(toolbar.selection_tools().center,1);
            toolbar.set_center(0);
            assert!(!toolbar.sync_selection_count(3));
            assert!(!toolbar.sync_selection_count(0));
            assert_eq!(toolbar.selection_tools().center,0);
            assert!(toolbar.sync_selection_count(1));
            assert_eq!(toolbar.selection_tools().center,2);
        }
        toolbar.select_mode("Move");
        assert_eq!(toolbar.selection_tools().center,2);
        let before=toolbar.selection_tools();
        assert_eq!(toolbar.tools_for_count(5).center,0);
        assert_eq!(toolbar.selection_tools(),before);
        toolbar.sync_selection_count(5);
        assert_eq!(toolbar.selection_tools().center,0);
    }

    #[test]
    fn f9b_constant_overrides_selection_count_and_tool() {
        let mut toolbar=Toolbar::default();
        toolbar.select_mode("Move");
        toolbar.sync_selection_count(2);
        assert_eq!(toolbar.selection_tools().center,1);
        toolbar.set_constant_reference(true);
        toolbar.set_center(2);
        for count in [1,2,0,3] {
            toolbar.sync_selection_count(count);
            for mode in ["Move","Rotate","Scale"] {
                toolbar.select_mode(mode);
                assert_eq!(toolbar.selection_tools().center,2);
            }
        }
        toolbar.set_constant_reference(false);
        toolbar.set_center(0);
        toolbar.sync_selection_count(1);
        assert_eq!(toolbar.selection_tools().center,2);
        toolbar.sync_selection_count(2);
        assert_eq!(toolbar.selection_tools().center,0);
    }

    #[test]
    fn f9b_migration_and_extended_record_validation() {
        for legacy in ["3,0,1,0,2,4,0","3,0,1,0,2,4,0,0,1,0,4,3,1,2,0"] {
            let record=SelectionTools::decode(legacy).unwrap();
            assert_eq!(record.encode(),legacy);
            let mut toolbar=Toolbar::default();
            toolbar.restore_selection_tools(record);
            assert_eq!(toolbar.selection_tools().center,2);
            toolbar.sync_selection_count(2);
            assert_eq!(toolbar.selection_tools().center,1);
            toolbar.set_center(0);
            let record=toolbar.selection_tools();
            let encoded=record.encode();
            assert_eq!(encoded.split(',').count(),19);
            assert_eq!(SelectionTools::decode(&encoded),Some(record));
            let mut restored=Toolbar::default();
            restored.restore_selection_tools(record);
            assert_eq!(restored.selection_tools().center,0);
            restored.sync_selection_count(1);
            assert_eq!(restored.selection_tools().center,2);
        }
        for bad in ["3,0,1,0,2,4,0,0,1,0,4,3,1,2,0,2,1,1,1",
            "3,0,1,0,2,4,0,0,1,0,4,3,1,2,0,1,1,3,1",
            "3,0,1,0,2,4,0,1,1,4,4,4,2,2,2,1,2,1,2"] {
            assert!(SelectionTools::decode(bad).is_none());
        }
    }

    #[test]
    fn f9b_locked_center_preserves_each_requested_class() {
        let mut toolbar=Toolbar::default();
        toolbar.select_mode("Rotate");
        toolbar.set_center(2);
        toolbar.sync_selection_count(2);
        toolbar.set_center(1);
        toolbar.set_reference_index(4);
        assert!(toolbar.center_locked(true));
        toolbar.sync_selection_count(1);
        assert!(toolbar.center_locked(true));
        toolbar.set_reference_index(2);
        assert!(!toolbar.center_locked(true));
        assert_eq!(toolbar.selection_tools().center,2);
        toolbar.sync_selection_count(2);
        assert_eq!(toolbar.selection_tools().center,1);
    }

    #[test]
    fn f9a_independent_reference_and_center_slots() {
        let mut toolbar=Toolbar::default();
        for (mode,reference,center) in [("Move","World",2),("Rotate","Local",0),("Scale","Parent",1)] {
            toolbar.select_mode(mode);
            toolbar.coordinates=reference;
            toolbar.set_center(center);
        }
        // Selection modes do not consume a fourth transform slot.
        toolbar.select_mode("Select");
        assert_eq!(toolbar.selection_tools().coordinates,3);
        toolbar.select_mode("Region");
        assert_eq!(toolbar.selection_tools().center,1);
        for (mode,reference,center) in [("Move",2,2),("Rotate",4,0),("Scale",3,1)] {
            toolbar.select_mode(mode);
            assert_eq!(toolbar.selection_tools().coordinates,reference);
            assert_eq!(toolbar.selection_tools().center,center);
        }
        toolbar.choices[1]=2;
        toolbar.select_mode("Scale");
        assert_eq!(toolbar.selection_tools().coordinates,3);
        assert_eq!(toolbar.selection_tools().scale,2);
    }

    #[test]
    fn f9a_constant_synchronizes_slots_and_disabling_starts_from_common_values() {
        let mut toolbar=Toolbar::default();
        toolbar.select_mode("Move");
        toolbar.coordinates="World";
        toolbar.set_center(2);
        toolbar.select_mode("Rotate");
        toolbar.coordinates="Local";
        toolbar.set_constant_reference(true);
        assert!(toolbar.constant_reference());
        for mode in ["Move","Rotate","Scale"] {
            toolbar.select_mode(mode);
            assert_eq!(toolbar.selection_tools().coordinates,4);
            assert_eq!(toolbar.selection_tools().center,0);
        }
        toolbar.coordinates="Parent";
        toolbar.set_center(1);
        toolbar.select_mode("Move");
        assert_eq!(toolbar.selection_tools().coordinates,3);
        assert_eq!(toolbar.selection_tools().center,1);
        let record=toolbar.selection_tools();
        let decoded=SelectionTools::decode(&record.encode()).unwrap();
        assert_eq!(record,decoded);
        let mut restored=Toolbar::default();
        restored.restore_selection_tools(decoded);
        assert!(restored.constant_reference());
        restored.set_constant_reference(false);
        restored.coordinates="Screen";
        restored.select_mode("Rotate");
        assert_eq!(restored.selection_tools().coordinates,3);
        restored.select_mode("Move");
        assert_eq!(restored.selection_tools().coordinates,1);
    }

    #[test]
    fn f9a_legacy_and_extended_toolbar_records_round_trip() {
        let legacy="3,0,1,0,2,4,0";
        let record=SelectionTools::decode(legacy).unwrap();
        assert_eq!(record.encode(),legacy);
        let mut toolbar=Toolbar::default();
        toolbar.restore_selection_tools(record);
        for mode in ["Move","Scale","Rotate"] {
            toolbar.select_mode(mode);
            assert_eq!(toolbar.selection_tools().coordinates,4);
            assert_eq!(toolbar.selection_tools().center,2);
        }
        toolbar.coordinates="Gimbal";
        toolbar.set_center(0);
        toolbar.select_mode("Select");
        let record=toolbar.selection_tools();
        let encoded=record.encode();
        assert_eq!(encoded.split(',').count(),15);
        assert_eq!(SelectionTools::decode(&encoded),Some(record));
        let mut restored=Toolbar::default();
        restored.restore_selection_tools(record);
        restored.select_mode("Move");
        assert_eq!(restored.selection_tools().coordinates,4);
        restored.select_mode("Rotate");
        assert_eq!(restored.selection_tools().coordinates,5);
        for bad in ["3,0,1,0,2,4,0,2,1,4,4,4,2,2,2",
            "3,0,1,0,2,4,0,0,3,4,4,4,2,2,2",
            "3,0,1,0,2,4,0,0,1,4,9,4,2,2,2",
            "3,0,1,0,2,4,0,0,1,4,4,4,2,3,2",
            "3,0,1,0,2,4,0,1,1,4,3,4,2,2,2",
            "3,0,1,0,2,4,0,0,0,4,4,4,2,2,2",
            "3,0,1,0,2,4,0,0"] {
            assert!(SelectionTools::decode(bad).is_none(),"{bad}");
        }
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
