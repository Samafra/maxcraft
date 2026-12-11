use crate::docking::{DockPanel, Docking, FloatingGeometry, Placement};
use crate::menus::{self, Entry};
use crate::workspace_profiles::{Profiles, ThemeChoice, ToolbarPlacement};
use crate::viewport_layout::LayoutKind;
use crate::viewport_configuration::{Configuration, Preferences, Tab};
use crate::viewport_navigation::{CameraState, History, Mode, Pose, Snapshot};
use crate::viewport_controls::{self, CubeVisibility, ViewKind, ViewState};
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

type LayoutWriter = Box<dyn FnMut(&str) -> bool>;

/// One capability policy for menus, toolbar, search, shortcuts and quad
/// commands. Real operations never fall through to a sample mutation.
struct CommandAvailability<'a> {
    scene: &'a crate::SceneAdapter,
    explorer: &'a crate::scene_explorer::Explorer,
    sample: &'a crate::viewport_selection::Sample,
    sample_visible: bool,
    edit_open: bool,
    pivot_editing: bool,
    working_editing:bool,
}

impl CommandAvailability<'_> {
    fn enabled(&self, key: &str) -> bool {
        if self.working_editing {
            return matches!(key,"Edit Working Pivot" | "Select and Move" | "Move" | "Select and Rotate" | "Rotate" | "Search Commands" | "Pin Working Pivot");
        }
        if self.edit_open || (self.pivot_editing && key == "Transform Type-In") { return false; }
        let samples = self.explorer.is_samples();
        if key == "Zoom Extents Selected" { return !samples; }
        if !samples {
            if crate::scene_edit::handles(key) {
                return crate::scene_edit::enabled(self.scene, key);
            }
            if crate::scene_selection::handles(key) {
                return crate::scene_selection::enabled(self.scene, key);
            }
            match key {
                "Set Working Pivot from Selection" => {
                    let mut reference=crate::viewport_reference::Settings::default();
                    return reference.align_real_pivot(self.scene.state());
                }
                "Manage Layers" => return true,
                "Object Properties" => return self.explorer.can_inspect_real(self.scene),
                _ => {}
            }
        }
        // Unmigrated preview operations are intentionally unavailable in
        // real mode, even when the sample visibility preference is enabled.
        if crate::viewport_operations::Tool::for_action(key).is_some() || key == "Set Working Pivot from Selection" {
            samples && self.sample_visible && self.sample.has_selection()
        } else if crate::sample_objects::Objects::managed(key) {
            samples && self.sample_visible && self.sample.management_enabled(key)
        } else if matches!(key, "Select All" | "Select None" | "Select Invert" | "Reset Selection Sample") {
            samples && self.sample_visible
        } else {
            crate::menu_ui::enabled(key)
        }
    }
}

/// Supported real primary-drag tools. Unsupported sample-only regions
/// cannot start a real document selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RealRegionKind { Rectangle, Circle }

impl RealRegionKind {
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "Rectangular Selection Region" => Some(Self::Rectangle),
            "Circular Selection Region" => Some(Self::Circle),
            _ => None,
        }
    }

    // The disk keeps its press origin and radial distance. Clamp the
    // endpoint to the initiating viewport, not the disk to a rectangle.
    fn area(self, start: Pos2, end: Pos2, rect: Rect) -> crate::real_viewport::RegionArea<'static> {
        use crate::real_viewport::RegionArea;
        match self {
            Self::Rectangle => RegionArea::Rectangle(Rect::from_two_pos(start, end).intersect(rect)),
            Self::Circle => {
                let end = Pos2::new(end.x.clamp(rect.left(), rect.right()), end.y.clamp(rect.top(), rect.bottom()));
                RegionArea::Circle { center: start, radius: start.distance(end) }
            }
        }
    }
}

/// One captured real region gesture. The start, camera, document revision
/// and viewport rectangle must still agree at release; no live selection.
#[derive(Clone, Copy)]
struct RealRegionDrag {
    index: usize,
    start: Pos2,
    rect: Rect,
    kind: RealRegionKind,
    view: ViewState,
    crossing: bool,
    revision: u64,
}

/// Fence is a sequence of clicks, not a drag. Retain the originating
/// slot and snapshot until a valid close, or discard on context changes.
struct RealFence {
    index: usize,
    rect: Rect,
    view: ViewState,
    crossing: bool,
    revision: u64,
    points: Vec<Pos2>,
}

impl RealFence {
    fn add_vertex(&mut self, point: Pos2) -> bool {
        if self.points.last().is_some_and(|last| last.distance(point) <= 1.0) { return true; }
        if self.points.len() >= maxcraft_viewport::MAX_POLYGON_REGION_POINTS { return false; }
        self.points.push(point);
        true
    }

    fn closes(&self, point: Pos2, double: bool) -> bool {
        self.points.len() >= 3 && (double || self.points.first().is_some_and(|first| first.distance(point) <= theme::GIZMO_PREVIEW_HIT))
    }
}

/// A freehand gesture uses the same scene snapshot policy as the other
/// real regions, but owns a bounded path rather than just two endpoints.
struct RealLasso {
    index: usize,
    rect: Rect,
    view: ViewState,
    crossing: bool,
    revision: u64,
    paint: bool,
    trace: crate::viewport_lasso::Trace,
}

/// Owns the sole real transformation gesture until release or cancellation.
struct RealMove {
    index: usize,
    rect: Rect,
    view: ViewState,
    revision: u64,
    tools: crate::main_toolbar::SelectionTools,
    size: i32,
    reference: crate::viewport_reference::Settings,
    picked: Option<maxcraft_core::NodeId>,
    drag: crate::viewport_move::Drag,
}

/// One captured working-pivot gesture. The candidate is never serialized
/// or applied to the scene until the physical primary release.
struct WorkingDrag {
    index:usize,
    rect:Rect,
    view:ViewState,
    revision:u64,
    reference:crate::viewport_reference::Settings,
    edit:crate::working_pivot_edit::Edit,
    size:i32,
    drag:crate::working_pivot_edit::Drag,
}

/// Detached surface placement captured on a primary press. All inputs
/// needed to reject a stale release are kept with the candidate.
struct WorkingPlace {
    index:usize,
    rect:Rect,
    view:ViewState,
    revision:u64,
    reference:crate::viewport_reference::Settings,
    edit:crate::working_pivot_edit::Edit,
    candidate:crate::viewport_reference::WorldFrame,
}

/// Complete cache key for an idle pointer, including misses. A hover
/// is never a press capture and is never persisted.
#[derive(Clone,Copy,Debug,PartialEq)]
struct WorkingHoverKey {
    index:usize,
    rect:Rect,
    view:ViewState,
    revision:u64,
    reference:crate::viewport_reference::Settings,
    edit:crate::working_pivot_edit::Edit,
    point:Pos2,
}

struct WorkingHover {
    key:WorkingHoverKey,
    candidate:Option<crate::viewport_reference::WorldFrame>,
}

impl WorkingHover {
    /// Solve at most once for identical inputs, even when there is no hit.
    fn refresh(slot:&mut Option<Self>,key:WorkingHoverKey,
        solve:impl FnOnce()->Option<crate::viewport_reference::WorldFrame>)->bool
    {
        if slot.as_ref().is_some_and(|cached|cached.key==key) {return false;}
        *slot=Some(Self {key,candidate:solve()});
        true
    }
}

pub struct Workspace {
    panel: usize,
    category: usize,
    primitive: Option<&'static str>,
    active_view: usize,
    maximized: bool,
    scene: bool,
    // One functional document, independent of the four legacy previews.
    scene_adapter: crate::scene_adapter::SceneAdapter,
    real_selection: crate::scene_selection::SelectionUi,
    real_edit: crate::scene_edit::EditUi,
    ribbon: bool,
    ribbon_ui: crate::ribbon::Ribbon,
    commands: bool,
    track: bool,
    views: [ViewState; 4],
    cube_visibility: CubeVisibility,
    viewport_configuration: Configuration,
    expert_mode: bool,
    viewport_images: crate::viewport_images::Textures,
    shaded_cache: [crate::real_viewport::ShadeCache; 4],
    navigation_mode: Mode,
    wheel_open: bool,
    view_history: [History; 4],
    // Only navigation is banked; common presentation settings stay in views.
    inactive_cameras: [CameraState; 4],
    inactive_view_history: [History; 4],
    cameras_are_samples: bool,
    region_start: Option<Pos2>,
    real_region_drag: Option<RealRegionDrag>,
    real_fence: Option<RealFence>,
    real_lasso: Option<RealLasso>,
    real_move: Option<RealMove>,
    working_edit:Option<crate::working_pivot_edit::Edit>,
    // Selection at the last edit entry, scoped to this document/profile.
    working_edit_selection:Option<Vec<maxcraft_core::NodeId>>,
    working_drag:Option<WorkingDrag>,
    working_place:Option<WorkingPlace>,
    working_hover:Option<WorkingHover>,
    pivot_edit: Option<(maxcraft_core::NodeId,maxcraft_scene::PivotEdit)>,
    picked_reference: Option<maxcraft_core::NodeId>,
    pick_history:crate::real_reference::PickHistory,
    picking_reference: bool,
    selection_samples: [crate::viewport_selection::Sample; 4],
    type_in: crate::viewport_precision::TypeIn,
    operations: crate::viewport_operations::Operations,
    object_dialog: Option<crate::sample_objects::Draft>,
    frame: i32,
    playing: bool,
    last_playback_time: Option<f64>,
    preview_view_times: crate::timeline::ViewTimes,
    explorer: crate::scene_explorer::Explorer,
    auto_key: bool,
    set_key: bool,
    coordinate_offset: bool,
    locale: Locale,
    pending_action: Option<&'static str>,
    viewport_fit_status: Option<&'static str>,
    object_name: String,
    main_toolbar: bool,
    toolbar: crate::main_toolbar::Toolbar,
    search: crate::command_search::Search,
    quad: crate::quad_menu::QuadMenu,
    geometry_group: &'static str,
    create_drafts: crate::create_panel::CreateDrafts,
    real_primitives: crate::real_primitives::PrimitiveUi,
    other_panels: crate::command_panels::Panels,
    dialogs: crate::settings_dialogs::Dialogs,
    docking: Docking,
    layout_generation: u64,
    profiles: Profiles,
    profile_manager_open: bool,
    profile_name: String,
    profile_delete_confirm: bool,
    layout_storage_blocked: bool,
    layout_writer: Option<LayoutWriter>,
    last_layout: String,
    layout_storage_error: bool,
    object_color: [u8; 3],
}

impl Workspace {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        Self::initial()
    }

    pub fn with_layout_storage(
        cc: &eframe::CreationContext<'_>,
        stored: Option<&str>,
        writer: impl FnMut(&str) -> bool + 'static,
    ) -> Self {
        let mut workspace = Self::new(cc);
        workspace.load_layout(stored);
        workspace.profiles.theme.apply(&cc.egui_ctx);
        workspace.layout_writer = Some(Box::new(writer));
        workspace
    }

    /// Functional scene session; independent of layout preferences and previews.
    pub fn scene_adapter(&self) -> &crate::SceneAdapter {
        &self.scene_adapter
    }

    /// The adapter exposes only validated engine commands, not mutable snapshots.
    /// Existing preview controls will migrate to this boundary incrementally.
    pub fn scene_adapter_mut(&mut self) -> &mut crate::SceneAdapter {
        // The public mutable accessor also permits replacing the adapter.
        // Never reuse a previous document's texture at the same revision.
        self.shaded_cache = Default::default();
        &mut self.scene_adapter
    }

    fn load_layout(&mut self, stored: Option<&str>) {
        if let Some(value) = stored {
            if let Some(profiles) = Profiles::decode(value) {
                if let Some((docking, visible)) = profiles.active_layout() {
                    self.profiles = profiles;
                    self.locale = self.profiles.locale;
                    self.dialogs.restore_commands(self.profiles.commands.clone());
                    self.docking = docking;
                    self.restore_view_preferences();
                    self.apply_visibility(visible);
                }
            } else {
                // Preserve unreadable or future-version data. Do not silently overwrite it.
                self.layout_storage_error = true;
                self.layout_storage_blocked = true;
            }
        }
        // Migrating an old record does not write until a preference changes.
        self.last_layout = self.profiles.encode();
    }

    fn visibility(&self) -> [bool; 5] {
        [self.main_toolbar, self.ribbon, self.scene, self.commands, self.track]
    }

    fn apply_visibility(&mut self, values: [bool; 5]) {
        [self.main_toolbar, self.ribbon, self.scene, self.commands, self.track] = values;
    }

    /// Exchange navigation state only, preserving shared display settings
    /// and each source's independent bounded session history.
    fn sync_camera_source(&mut self) {
        let samples = self.explorer.is_samples();
        if samples == self.cameras_are_samples { return; }
        let outgoing = self.views.map(CameraState::from_view);
        for (view, camera) in self.views.iter_mut().zip(self.inactive_cameras) {
            camera.apply(view);
        }
        self.inactive_cameras = outgoing;
        std::mem::swap(&mut self.view_history, &mut self.inactive_view_history);
        self.cameras_are_samples = samples;
        self.end_working_edit();
        self.pivot_edit = None;
        self.picking_reference = false;
        self.shaded_cache = Default::default();
        self.navigation_mode = Mode::None;
        self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
        self.wheel_open = false;
        self.viewport_fit_status = None;
        self.viewport_configuration.cancel();
    }

    /// One real selection for all views; sample selections belong to slots.
    /// Empty selection preserves the last nonempty center class.
    fn sync_selection_center(&mut self)->bool {
        let count=if self.explorer.is_samples() {
            self.selection_samples[self.active_view].selected_count() as usize
        } else {self.scene_adapter.state().selection_count()};
        if self.toolbar.sync_selection_count(count) {
            self.real_move=None;
            true
        } else {false}
    }

    fn sync_pick_session(&mut self) {
        if self.pick_history.sync_session(self.scene_adapter.session()) {
            self.end_working_edit();
            self.working_edit_selection=None;
            self.profiles.clear_pick_slots();
            self.picked_reference=None;
            self.picking_reference=false;
            self.real_move=None;
        }
    }

    fn capture_view_preferences(&mut self) {
        self.sync_pick_session();
        self.sync_camera_source();
        self.sync_selection_center();
        let mut views = self.views;
        let sample_bank = if self.cameras_are_samples {
            let samples = views.map(CameraState::from_view);
            for (view, camera) in views.iter_mut().zip(self.inactive_cameras) {
                camera.apply(view);
            }
            samples
        } else {
            self.inactive_cameras
        };
        // Avoid rewriting an unchanged legacy profile merely on startup.
        // Once the banks differ, persist the preview bank explicitly.
        let sample_cameras = (sample_bank != views.map(CameraState::legacy_sample)).then_some(sample_bank);
        self.docking.set_view_preferences(Preferences { views, sample_cameras, cube: self.cube_visibility, expert: self.expert_mode, selection_tools: self.toolbar.selection_tools(), precision: crate::viewport_precision::Record::new(self.dialogs.grid_settings(), self.toolbar.snap_tools()), reference: self.dialogs.reference_settings(), operations: self.operations.settings() });
    }

    fn restore_view_preferences(&mut self) {
        self.end_working_edit();
        self.working_edit_selection=None;
        let preferences = self.docking.view_preferences();
        self.views = preferences.views;
        let sample_bank = preferences.sample_cameras.unwrap_or_else(|| preferences.views.map(CameraState::legacy_sample));
        self.cameras_are_samples = self.explorer.is_samples();
        if self.cameras_are_samples {
            self.inactive_cameras = self.views.map(CameraState::from_view);
            for (view, camera) in self.views.iter_mut().zip(sample_bank) {
                camera.apply(view);
            }
        } else {
            self.inactive_cameras = sample_bank;
        }
        self.inactive_view_history = Default::default();
        self.shaded_cache = Default::default();
        self.cube_visibility = preferences.cube;
        self.expert_mode = preferences.expert;
        self.toolbar.restore_selection_tools(preferences.selection_tools);
        self.dialogs.restore_constant_reference(preferences.selection_tools.constant_reference());
        self.sync_pick_session();
        self.pick_history.restore_slots(self.profiles.pick_slots());
        if self.toolbar.constant_reference() {self.pick_history.synchronize(self.toolbar.reference_slot());}
        self.profiles.set_pick_slots(self.pick_history.slots());
        self.picked_reference=self.pick_history.reference(self.toolbar.reference_slot());
        self.pivot_edit = None;
        self.picking_reference = false;
        self.toolbar.restore_snap_tools(preferences.precision.tools());
        self.dialogs.restore_grid_settings(preferences.precision.grid());
        self.dialogs.restore_reference_settings(preferences.reference);
        self.create_drafts.auto_grid = preferences.reference.auto_grid;
        self.type_in.cancel();
        self.real_edit.close();
        self.real_selection.close();
        self.operations.restore(preferences.operations);
        self.object_dialog=None;
        self.selection_samples = Default::default();
        self.viewport_configuration.cancel();
        self.navigation_mode = Mode::default();
        self.wheel_open = false;
        self.view_history = Default::default();
        self.viewport_fit_status = None;
        self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
        self.sync_selection_center();
    }

    fn persist_layout(&mut self) {
        if self.layout_storage_blocked {
            return;
        }
        self.capture_view_preferences();
        self.profiles.capture(self.docking.encode(self.visibility()));
        self.profiles.commands = self.dialogs.customization().commands.clone();
        self.profiles.locale = self.locale;
        let encoded = self.profiles.encode();
        if encoded != self.last_layout {
            if let Some(writer) = self.layout_writer.as_mut() {
                self.layout_storage_error = !writer(&encoded);
            }
            self.last_layout = encoded;
        }
    }

    fn initial() -> Self {
        Self {
            panel: 0, category: 0, primitive: None, active_view: 3,
            maximized: false, scene: true, ribbon: false, commands: true,
            scene_adapter: crate::scene_adapter::SceneAdapter::initial(),
            real_selection: Default::default(),
            real_edit: Default::default(),
            ribbon_ui: crate::ribbon::Ribbon::default(),
            track: true, views: ViewKind::ALL.map(ViewState::new), cube_visibility: CubeVisibility::Active,
            viewport_configuration: Configuration::default(),
            expert_mode: false,
            viewport_images: Default::default(),
            shaded_cache: Default::default(),
            navigation_mode: Mode::default(),
            wheel_open: false,
            view_history: Default::default(),
            inactive_cameras: ViewKind::ALL.map(ViewState::new).map(CameraState::from_view),
            inactive_view_history: Default::default(),
            cameras_are_samples: false,
            region_start: None,
            real_region_drag: None,
            real_fence: None,
            real_lasso: None,
            real_move: None,
            working_edit:None,
            working_edit_selection:None,
            working_drag:None,
            working_place:None,
            working_hover:None,
            pivot_edit: None,
            picked_reference: None,
            pick_history:Default::default(),
            picking_reference: false,
            selection_samples: Default::default(),
            type_in: Default::default(),
            operations: Default::default(),
            object_dialog: None,
            frame: 0, playing: false, last_playback_time: None,
            preview_view_times: Default::default(),
            explorer: crate::scene_explorer::Explorer::default(), auto_key: false, set_key: false,
            coordinate_offset: false, locale: Locale::default(), pending_action: None, viewport_fit_status: None,
            object_name: String::new(),
            main_toolbar: true, toolbar: crate::main_toolbar::Toolbar::default(),
            search: crate::command_search::Search::default(),
            quad: crate::quad_menu::QuadMenu::default(),
            geometry_group: "Standard Primitives", object_color: theme::OBJECT_COLOR,
            create_drafts: crate::create_panel::CreateDrafts::default(),
            real_primitives: crate::real_primitives::PrimitiveUi::default(),
            other_panels: crate::command_panels::Panels::default(),
            dialogs: crate::settings_dialogs::Dialogs::default(),
            docking: Docking::default(),
            layout_generation: 0,
            profiles: Profiles::default(),
            profile_manager_open: false,
            profile_name: String::new(),
            profile_delete_confirm: false,
            layout_storage_blocked: false,
            layout_writer: None,
            last_layout: String::new(),
            layout_storage_error: false,
        }
    }

    fn profile_label(&self, index: usize) -> &str {
        if index == 0 { self.locale.text("Default Workspace") } else { self.profiles.name(index) }
    }

    fn reset_profile_editor(&mut self) {
        self.profile_name = if self.profiles.active() == 0 {
            String::new()
        } else {
            self.profiles.name(self.profiles.active()).to_owned()
        };
        self.profile_delete_confirm = false;
    }

    fn apply_profile_layout(&mut self, docking: Docking, visible: [bool; 5]) {
        self.docking = docking;
        self.restore_view_preferences();
        self.maximized = false;
        self.apply_visibility(visible);
        self.layout_generation = self.layout_generation.wrapping_add(1);
        self.pending_action = None;
        self.reset_profile_editor();
    }

    fn switch_profile(&mut self, index: usize) -> bool {
        self.capture_view_preferences();
        let current = self.docking.encode(self.visibility());
        if let Some((docking, visible)) = self.profiles.activate(index, current) {
            self.apply_profile_layout(docking, visible);
            true
        } else {
            false
        }
    }

    fn profile_selector(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("{}: {}", self.locale.text("Active Workspace"), self.profile_label(self.profiles.active())));
        for index in 0..self.profiles.count() {
            let response = ui.add_enabled(!self.docking.locked(),
                egui::SelectableLabel::new(self.profiles.active() == index, self.profile_label(index)));
            if response.clicked() {
                self.switch_profile(index);
            }
        }
        if self.docking.locked() {
            ui.weak(self.locale.text("Unlock UI Layout to change workspaces"));
        }
    }

    fn show_profile_manager(&mut self, ctx: &egui::Context) {
        if !self.profile_manager_open { return; }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.profile_manager_open = false;
            self.profile_delete_confirm = false;
            return;
        }
        let locale = self.locale;
        let mut open = true;
        let mut close = false;
        let screen = ctx.screen_rect().size();
        egui::Window::new(locale.text("Manage Workspaces"))
            .id(egui::Id::new("workspace_profile_manager"))
            .open(&mut open)
            .collapsible(false)
            .min_size(theme::dialog_min_size(screen))
            .max_size(theme::dialog_max_size(screen))
            .default_width(theme::dialog_default_width(screen, theme::DIALOG_WIDTH))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(theme::dialog_body_height(screen.y, ui.available_height())).show(ui, |ui| {
                    self.profile_selector(ui);
                    ui.separator();
                    ui.label(locale.text("Workspace Name"));
                    if ui.text_edit_singleline(&mut self.profile_name).changed() {
                        self.profile_delete_confirm = false;
                    }
                    let unlocked = !self.docking.locked();
                    let create = unlocked && self.profiles.can_create(&self.profile_name);
                    let rename = unlocked && self.profiles.can_rename(&self.profile_name);
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(create, egui::Button::new(locale.text("Create Workspace"))).clicked() {
                            self.capture_view_preferences();
                            let current = self.docking.encode(self.visibility());
                            if self.profiles.create(&self.profile_name, current) {
                                self.reset_profile_editor();
                            }
                        }
                        if ui.add_enabled(rename, egui::Button::new(locale.text("Rename Workspace"))).clicked()
                            && self.profiles.rename(&self.profile_name) {
                            self.reset_profile_editor();
                        }
                        if ui.add_enabled(unlocked && self.profiles.active() != 0,
                            egui::Button::new(locale.text("Delete Workspace"))).clicked() {
                            self.profile_delete_confirm = true;
                        }
                    });
                    ui.weak(locale.text("Workspace changes are saved automatically"));
                    if self.profile_delete_confirm {
                        ui.label(locale.text("Delete active workspace and return to default?"));
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(unlocked, egui::Button::new(locale.text("Delete"))).clicked() {
                                self.capture_view_preferences();
                                let current = self.docking.encode(self.visibility());
                                if let Some((docking, visible)) = self.profiles.delete_active(&current) {
                                    self.apply_profile_layout(docking, visible);
                                }
                            }
                            if ui.button(locale.text("Cancel")).clicked() {
                                self.profile_delete_confirm = false;
                            }
                        });
                    }
                });
                ui.separator();
                if ui.button(locale.text("Close")).clicked() {
                    close = true;
                }
            });
        self.profile_manager_open = open && !close;
        if !self.profile_manager_open {
            self.profile_delete_confirm = false;
        }
    }

    fn pending(&mut self, label: &'static str) {
        self.pending_action = Some(label);
    }

    // Use the existing numeric transform implementation, never a second
    // coordinate model. Absolute fields are read from the selected sample;
    // offset fields apply a single-axis delta when edited.
    fn bottom_controls(&mut self, ui: &mut egui::Ui, locale: Locale, editable: bool) {
        let editable=editable && self.working_edit.is_none();
        let index = self.active_view;
        let active = self.explorer.is_samples() && self.views[index].display.enabled && self.views[index].selection.sample;
        let isolated = self.selection_samples[index].management_enabled("End Isolate Selection");
        let isolate = if isolated { "End Isolate Selection" } else { "Isolate Selection" };
        if ui.add_enabled(editable && active && self.selection_samples[index].management_enabled(isolate),
            egui::Button::new(locale.text(isolate))).clicked() {
            self.dispatch(isolate);
        }
        let real = !self.explorer.is_samples();
        let locked = if real { self.scene_adapter.state().selection_locked() } else { self.selection_samples[index].selection_locked() };
        let can_lock = real || (active && (locked || self.selection_samples[index].has_selection()));
        if ui.add_enabled(editable && !self.real_edit.is_open() && can_lock,
            egui::Button::new(locale.text(if locked { "Unlock Selection" } else { "Lock Selection" }))).clicked() {
            if real {
                self.real_selection.run(&mut self.scene_adapter, maxcraft_scene::SceneCommand::SetSelectionLocked { locked: !locked });
            } else {
                self.selection_samples[index].toggle_selection_lock();
            }
        }
        if ui.add_enabled(editable, egui::Button::new(locale.text("Mini Curve Editor"))).clicked() {
            self.dispatch("Track View - Curve Editor");
        }
        ui.separator();
        let tools = self.toolbar.selection_tools();
        let mode = crate::viewport_precision::TransformMode::from_key(tools.mode_key());
        if real {
            // Explicit Apply in the real Type-In dialog avoids a history entry
            // for every intermediate spinner/trackpad movement.
            self.real_edit.bottom(ui, locale, &self.scene_adapter, mode, editable);
            return;
        }
        let reference = self.dialogs.reference_settings().coordinate_frame(tools.coordinates);
        let values = self.selection_samples[index].numeric_values(mode, reference).filter(|_| active);
        ui.add_enabled_ui(editable && values.is_some(), |ui| {
            ui.toggle_value(&mut self.coordinate_offset, locale.text("Offset"));
            if !self.coordinate_offset { ui.weak(locale.text("Absolute")); }
            let mut values = if self.coordinate_offset { [0.0; 3] } else { values.unwrap_or_default() };
            for axis in 0..3 {
                let mut value = values[axis];
                let response = ui.add_enabled(mode.axis_enabled(axis), egui::DragValue::new(&mut value)
                    .prefix(format!("{}: ", ["X", "Y", "Z"][axis])).speed(0.1).max_decimals(3));
                if response.changed() {
                    values[axis] = value;
                    self.selection_samples[index].apply_numeric(crate::viewport_precision::NumericCommand {
                        index, mode, relative: self.coordinate_offset, values, reference,
                    });
                    if self.coordinate_offset { values[axis] = 0.0; }
                }
            }
        });
    }

    fn selection_status(&self) -> String {
        let index = self.active_view;
        let view = &self.views[index];
        if self.explorer.is_samples() {
            let count = if view.display.enabled && view.selection.sample {
                self.selection_samples[index].selected_count()
            } else {
                0
            };
            format!("{}: {} · {}: {}", self.locale.text("Active Viewport"), self.locale.text(view.kind.label()),
                self.locale.text("Selected Samples"), count)
        } else {
            let state = self.scene_adapter.state();
            format!("{}: {} · {}: {}{}", self.locale.text("Active Viewport"), self.locale.text(view.kind.label()),
                self.locale.text("Selected scene nodes"), state.selection_count(),
                if state.selection_locked() { self.locale.text(" (selection locked)") } else { "" })
        }
    }

    fn status(&self) -> String {
        if self.layout_storage_error {
            return self.locale.text("Workspace storage unavailable or invalid").to_owned();
        }
        if let Some(message) = self.real_edit.message(self.locale).filter(|_| !self.explorer.is_samples()) {
            return message;
        }
        if let Some(message) = self.real_selection.error_text(self.locale).filter(|_| !self.explorer.is_samples()) {
            return message;
        }
        if let Some(key) = self.viewport_fit_status.filter(|_| !self.explorer.is_samples()) {
            return self.locale.text(key).to_owned();
        }
        match self.pending_action {
            Some(key) => format!("{} - {}", self.locale.text(key), self.locale.text("not implemented (UI phase)")),
            None if self.playing => self.locale.text("Preview playback").to_owned(),
            None if self.navigation_mode != Mode::None => self.locale.text(self.navigation_mode.label()).to_owned(),
            None => self.locale.text("Scene engine ready - preview UI").to_owned(),
        }
    }

    fn command_availability(&self, index: usize) -> CommandAvailability<'_> {
        CommandAvailability {
            scene: &self.scene_adapter,
            explorer: &self.explorer,
            sample: &self.selection_samples[index],
            sample_visible: self.views[index].display.enabled && self.views[index].selection.sample,
            edit_open: self.real_edit.is_open(),
            pivot_editing: self.active_pivot_edit().is_some(),
            working_editing:self.working_edit.is_some(),
        }
    }

    // Special modes belong to one selected node and the Hierarchy tab,
    // never to whichever object happens to be selected later.
    fn active_pivot_edit(&self) -> Option<maxcraft_scene::PivotEdit> {
        let (id,edit) = self.pivot_edit?;
        if self.explorer.is_samples() || self.expert_mode || self.panel != 2 || !self.other_panels.pivot_tab()
            || crate::pivot_tools::target(self.scene_adapter.state()) != Some(id)
        { return None; }
        if edit == maxcraft_scene::PivotEdit::HierarchyOnly
            && self.scene_adapter.state().children(id).ok()?.is_empty()
        { return None; }
        Some(edit)
    }

    fn set_pivot_edit(&mut self, edit: Option<maxcraft_scene::PivotEdit>) {
        self.pivot_edit = edit.and_then(|edit|crate::pivot_tools::target(self.scene_adapter.state()).map(|id|(id,edit)));
        self.real_move = None;
        self.real_region_drag = None;
        self.real_fence = None;
        self.real_lasso = None;
        self.region_start = None;
        self.shaded_cache = Default::default();
    }

    fn sample_operation_enabled(&self, label: &str) -> bool {
        self.command_availability(self.active_view).enabled(label)
    }

    /// Enabling the working pivot defaults Rotate/Scale to the working
    /// coordinate center. Subsequent explicit Use Center choices remain
    /// available. Do not overwrite restored profile preferences.
    fn working_center_on_enable(&mut self, before: bool) {
        if !self.explorer.is_samples() && !before && self.dialogs.reference_settings().use_pivot {
            self.toolbar.set_center(crate::real_center::COORDINATE_CENTER);
        }
    }

    /// A recalled Pick can reuse the existing live reference. If it is
    /// missing, enter the existing picking flow instead of falling back.
    fn apply_constant_reference(&mut self) {
        let constant=self.dialogs.constant_reference();
        if self.toolbar.constant_reference()!=constant {
            self.toolbar.set_constant_reference(constant);
            self.pick_history.synchronize(self.toolbar.reference_slot());
            self.profiles.set_pick_slots(self.pick_history.slots());
            self.picked_reference=self.pick_history.reference(self.toolbar.reference_slot());
            self.real_move=None;
            self.capture_view_preferences();
        }
    }

    /// Restore the actual picked identity, not merely the Pick index.
    /// Switching between two tools whose index is Pick must still recall
    /// their independent references.
    fn reference_on_tool_change(&mut self,before:usize) {
        let current=self.toolbar.selection_tools().coordinates;
        let picked=self.pick_history.reference(self.toolbar.reference_slot());
        let changed=self.picked_reference!=picked;
        self.picked_reference=picked;
        if before==current && !changed && current!=crate::real_reference::PICK {return;}
        self.picking_reference = !self.explorer.is_samples() && current==crate::real_reference::PICK
            && !self.dialogs.reference_settings().use_pivot
            && self.picked_reference.is_none();
        // An explicitly deleted reference remains unresolved, rather
        // than hijacking ordinary selection clicks after a tool switch.
        // Undo restores its identity automatically; Pick can replace it.
    }

    fn choose_pick_reference(&mut self,id:maxcraft_core::NodeId)->bool {
        self.sync_pick_session();
        if self.explorer.is_samples() || !self.pick_history.choose(self.scene_adapter.state(),id,self.toolbar.reference_slot(),self.toolbar.constant_reference()) {
            return false;
        }
        self.profiles.set_pick_slots(self.pick_history.slots());
        self.toolbar.set_reference_index(crate::real_reference::PICK);
        self.picked_reference=Some(id);
        self.picking_reference=false;
        self.real_move=None;
        self.real_region_drag=None;
        self.real_fence=None;
        self.real_lasso=None;
        self.region_start=None;
        self.navigation_mode=Mode::None;
        true
    }

    fn request_pick(&mut self,request:crate::real_reference::PickRequest) {
        self.sync_pick_session();
        if self.explorer.is_samples() {return;}
        match request {
            crate::real_reference::PickRequest::New=>{
                self.toolbar.set_reference_index(crate::real_reference::PICK);
                self.picking_reference = !self.dialogs.reference_settings().use_pivot;
                self.real_move=None;
                self.real_region_drag=None;
                self.real_fence=None;
                self.real_lasso=None;
                self.region_start=None;
                self.navigation_mode=Mode::None;
            }
            crate::real_reference::PickRequest::Recent(id)=>{
                if self.pick_history.contains_recent(id) {self.choose_pick_reference(id);}
            }
        }
    }

    fn end_working_edit(&mut self) {
        self.working_drag=None;
        self.working_place=None;
        self.working_hover=None;
        self.working_edit=None;
    }

    fn toggle_working_edit(&mut self) {
        if self.working_edit.is_some() {
            self.end_working_edit();
            return;
        }
        if self.explorer.is_samples() || self.dialogs.is_open() || self.real_edit.is_open()
            || self.operations.is_open() || self.type_in.is_open() || self.object_dialog.is_some()
            || self.viewport_configuration.is_open() || self.profile_manager_open {return;}
        self.set_pivot_edit(None);
        self.real_selection.close();
        self.picking_reference=false;
        self.navigation_mode=Mode::None;
        self.wheel_open=false;
        self.region_start=None;
        self.real_region_drag=None;
        self.real_fence=None;
        self.real_lasso=None;
        self.real_move=None;
        // Pin preserves the pose on re-entry, not a lock on explicit edits.
        // First entry preserves existing profiles; multi-selection reset is
        // deferred to the dedicated selection/reset phase.
        let state=self.scene_adapter.state();
        let selection:Vec<_>=state.nodes().filter(|node|state.is_selected(node.id())).map(|node|node.id()).collect();
        let mut reference=self.dialogs.reference_settings();
        if !reference.pin_pivot && self.working_edit_selection.as_ref().is_some_and(|previous|previous!=&selection)
            && reference.align_real_pivot(state) {
            self.dialogs.restore_reference_settings(reference);
        }
        self.working_edit_selection=Some(selection);
        self.working_edit=Some(Default::default());
    }

    fn working_edit_controls(&mut self,ui:&mut egui::Ui,locale:Locale) {
        use maxcraft_viewport::GizmoMode;
        let Some(mut edit)=self.working_edit else {return;};
        let before=edit;
        let mut local=edit.local();
        let finish=ui.horizontal_wrapped(|ui| {
            ui.strong(locale.text("Edit Working Pivot"));
            if ui.selectable_label(!edit.placement && edit.mode==GizmoMode::Move,locale.text("Move")).clicked() {
                edit.mode=GizmoMode::Move;
                edit.placement=false;
            }
            if ui.selectable_label(!edit.placement && edit.mode==GizmoMode::Rotate,locale.text("Rotate")).clicked() {
                edit.mode=GizmoMode::Rotate;
                edit.placement=false;
            }
            if ui.selectable_label(edit.placement,locale.text("Place on Surface")).clicked() {
                edit.placement=true;
            }
            if before.mode!=edit.mode {local=edit.local();}
            if edit.placement {
                use maxcraft_viewport::PlacementTarget;
                for (target,key) in [
                    (PlacementTarget::Surface,"Surface Point"),
                    (PlacementTarget::Vertex,"Vertex"),
                    (PlacementTarget::Edge,"Edge"),
                    (PlacementTarget::FaceCenter,"Face Center"),
                ] {
                    ui.selectable_value(&mut edit.target,target,locale.text(key));
                }
                ui.checkbox(&mut edit.align_normal,locale.text("Align to Surface Normal"));
            } else {
                ui.selectable_value(&mut local,true,locale.text("Local"));
                ui.selectable_value(&mut local,false,locale.text("World"));
            }
            let mut reference=self.dialogs.reference_settings();
            if ui.checkbox(&mut reference.pin_pivot,locale.text("Pin Working Pivot")).changed() {
                self.dialogs.restore_reference_settings(reference);
                self.working_drag=None;
                self.working_place=None;
                self.working_hover=None;
            }
            ui.button(locale.text("OK")).clicked()
        }).inner;
        edit.set_local(local);
        if edit!=before {
            self.working_drag=None;
            self.working_place=None;
            self.working_hover=None;
        }
        self.working_edit=Some(edit);
        if finish {self.end_working_edit();}
    }

    fn dispatch(&mut self, label: &'static str) {
        self.sync_pick_session();
        self.sync_camera_source();
        self.sync_selection_center();
        if self.operations.is_open() || self.object_dialog.is_some() || self.real_edit.is_open() { return; }
        if label=="Edit Working Pivot" && !self.explorer.is_samples() {
            self.toggle_working_edit();
            return;
        }
        // While editing, commands cannot change real scene membership or
        // geometry. The normal toolbar's banks remain completely intact.
        if self.working_edit.is_some() && label=="Pin Working Pivot" {
            let mut reference=self.dialogs.reference_settings();
            reference.pin_pivot = !reference.pin_pivot;
            self.dialogs.restore_reference_settings(reference);
            self.working_drag=None;
            self.working_place=None;
            self.working_hover=None;
            return;
        }
        if self.working_edit.is_some() && label=="Search Commands" {
            self.working_drag=None;
            self.working_place=None;
            self.working_hover=None;
            self.search.open(None);
            return;
        }
        if let Some(edit)=self.working_edit.as_mut() {
            let mode=match label {
                "Move" | "Select and Move"=>Some(maxcraft_viewport::GizmoMode::Move),
                "Rotate" | "Select and Rotate"=>Some(maxcraft_viewport::GizmoMode::Rotate),
                _=>None,
            };
            if let Some(mode)=mode.filter(|&mode|mode!=edit.mode || edit.placement) {
                edit.mode=mode;
                edit.placement=false;
                self.working_drag=None;
                self.working_place=None;
                self.working_hover=None;
            }
            return;
        }
        if label == "Transform Type-In" && self.active_pivot_edit().is_some() { return; }
        self.viewport_fit_status = None;
        if matches!(label, "Select All" | "Select None" | "Select Invert" | "Set Working Pivot from Selection" | "Reset Selection Sample")
            && !self.sample_operation_enabled(label) { return; }
        if !self.explorer.is_samples() && crate::scene_edit::handles(label) {
            if !self.type_in.is_open() && !self.dialogs.is_open()
                && !self.viewport_configuration.is_open() && !self.profile_manager_open {
                let mode = crate::viewport_precision::TransformMode::from_key(self.toolbar.selection_tools().mode_key());
                self.real_selection.close();
                self.real_edit.dispatch(&mut self.scene_adapter, label, mode);
                self.sync_selection_center();
                self.pending_action = None;
                self.navigation_mode = Mode::None;
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                self.wheel_open = false;
            }
            return;
        }
        if !self.explorer.is_samples() && crate::scene_selection::handles(label) {
            self.real_edit.clear_message();
            if !self.type_in.is_open() && !self.dialogs.is_open()
                && !self.viewport_configuration.is_open() && !self.profile_manager_open {
                self.real_selection.dispatch(&mut self.scene_adapter, label, self.toolbar.selection_name());
                self.sync_selection_center();
                self.pending_action = None;
                self.navigation_mode = Mode::None;
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
            }
            return;
        }
        // In the real explorer, route these actions to the real inspectors.
        // Other legacy operations keep their existing sample dispatch.
        if !self.explorer.is_samples() && matches!(label, "Manage Layers" | "Object Properties") {
            if self.sample_operation_enabled(label) && !self.type_in.is_open() && !self.dialogs.is_open()
                && !self.viewport_configuration.is_open() && !self.profile_manager_open {
                self.scene = true;
                if label == "Manage Layers" {
                    self.explorer.show_layers();
                } else {
                    self.explorer.show_real_properties_for(&self.scene_adapter);
                }
                self.pending_action = None;
                self.navigation_mode = Mode::None;
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                self.wheel_open = false;
            }
            return;
        }
        if crate::sample_objects::Objects::managed(label) {
            let index=self.active_view;
            if self.sample_operation_enabled(label) && !self.type_in.is_open() && !self.dialogs.is_open()
                && !self.viewport_configuration.is_open() && !self.profile_manager_open {
                let filter=self.toolbar.selection_tools().filter;
                if crate::sample_objects::Objects::dialog(label) {
                    let name=self.toolbar.selection_name().to_owned();
                    self.object_dialog=Some(self.selection_samples[index].management_draft(label,index,name));
                    if label=="Manage Layers" { self.scene=true; self.explorer.show_layers(); }
                } else { self.selection_samples[index].management_action(label,filter); }
                self.pending_action=None;
                self.navigation_mode=Mode::None;
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                self.wheel_open=false;
            }
            return;
        }
        if let Some(tool) = crate::viewport_operations::Tool::for_action(label) {
            let index = self.active_view;
            if self.sample_operation_enabled(label) && !self.type_in.is_open() && !self.dialogs.is_open()
                && !self.viewport_configuration.is_open() && !self.profile_manager_open {
                self.selection_samples[index].cancel();
                let source = self.selection_samples[index].operation_source();
                let tools = self.toolbar.selection_tools();
                let frame = self.dialogs.reference_settings().coordinate_frame(tools.coordinates).unwrap_or_default();
                self.operations.open(index,tool,source,frame);
                self.pending_action = None;
                self.navigation_mode = Mode::None;
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                self.wheel_open = false;
            }
            return;
        }
        if !crate::menu_ui::enabled(label) { return; }
        if let Some(tab) = Tab::for_action(label) {
            self.viewport_configuration.open(tab, self.active_view, self.docking.viewport(),
                Preferences { views: self.views, sample_cameras: None, cube: self.cube_visibility, expert: self.expert_mode, selection_tools: self.toolbar.selection_tools(), precision: crate::viewport_precision::Record::new(self.dialogs.grid_settings(), self.toolbar.snap_tools()), reference: self.dialogs.reference_settings(), operations: self.operations.settings() });
            self.pending_action = None;
            return;
        }
        self.capture_view_preferences();
        let mut visible = self.visibility();
        let restore_geometry = !self.docking.locked() && matches!(label, "Restore Session Workspace" | "Restore Default Workspace");
        if self.docking.action(label, &mut visible) {
            if restore_geometry {
                self.profiles.restore_project_bar(label == "Restore Default Workspace");
                self.restore_view_preferences();
                self.maximized = false;
                self.layout_generation = self.layout_generation.wrapping_add(1);
            }
            self.apply_visibility(visible);
            if label == "Save Session Workspace" {
                self.profiles.save_project_bar();
                self.last_layout.clear();
            }
            self.pending_action = None;
            return;
        }
        if label == "Automatic switch" {
            self.dialogs.toggle_project_switch();
            self.pending_action = None;
            return;
        }
        if matches!(label, "Projects Toolbar" | "Dock Projects Toolbar Top" | "Dock Projects Toolbar Bottom" | "Float Projects Toolbar") {
            if !self.docking.locked() {
                let mut bar = self.profiles.project_bar();
                match label {
                    "Projects Toolbar" => bar.visible = !bar.visible,
                    "Dock Projects Toolbar Top" => { bar.visible = true; bar.placement = ToolbarPlacement::Top; }
                    "Dock Projects Toolbar Bottom" => { bar.visible = true; bar.placement = ToolbarPlacement::Bottom; }
                    _ => { bar.visible = true; bar.placement = ToolbarPlacement::Floating; }
                }
                self.profiles.set_project_bar(bar);
            }
            return;
        }
        if self.dialogs.open_action(label) {
            if label == "Customize User Interface..." {
                self.dialogs.set_visibility_draft([self.main_toolbar, self.ribbon, self.scene, self.commands, self.track]);
            }
            self.pending_action = None;
            return;
        }
        if self.toolbar.menu_action(label) {
            if self.toolbar.selection_tools().region_key() == label { self.navigation_mode = Mode::None; self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None; }
            return;
        }
        match label {
            "Manage Workspaces" => {
                self.reset_profile_editor();
                self.profile_manager_open = true;
            }
            "Search Commands" => self.search.open(None),
            "Select and Move" | "Move" | "Select and Rotate" | "Rotate" | "Select and Scale" | "Scale" | "Select" => {
                let mode = match label {
                    "Select and Move" | "Move" => "Move",
                    "Select and Rotate" | "Rotate" => "Rotate",
                    "Select and Scale" | "Scale" => "Scale",
                    _ => "Select",
                };
                let before=self.toolbar.selection_tools();
                self.toolbar.select_mode(mode);
                if before.mode!=self.toolbar.selection_tools().mode {
                    self.reference_on_tool_change(before.coordinates);
                }
                self.navigation_mode = Mode::None;
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
            }
            "Home Grid" | "User Grid 1" | "User Grid 2" | "AutoGrid" | "Use Working Pivot" | "Show Working Pivot" | "Pin Working Pivot" | "Reset Working Pivot" | "Set Working Pivot from Selection" => {
                let mut reference = self.dialogs.reference_settings();
                let before_working = reference.use_pivot;
                match label {
                    "AutoGrid" => reference.auto_grid = !reference.auto_grid,
                    "Use Working Pivot" => reference.use_pivot = !reference.use_pivot,
                    "Show Working Pivot" => reference.show_pivot = !reference.show_pivot,
                    "Pin Working Pivot" => reference.pin_pivot = !reference.pin_pivot,
                    "Reset Working Pivot" => reference.reset_pivot(),
                    "Set Working Pivot from Selection" => {
                        if self.explorer.is_samples() {
                            let index = self.active_view;
                            let selected = self.selection_samples[index].selected_frame().filter(|_| self.views[index].selection.sample && self.views[index].display.enabled);
                            if let Some(frame) = selected { reference.set_pivot(frame); }
                        } else {
                            reference.align_real_pivot(self.scene_adapter.state());
                        }
                    }
                    _ => { reference.activate(label); }
                }
                for sample in &mut self.selection_samples { sample.cancel(); }
                self.dialogs.restore_reference_settings(reference);
                self.working_center_on_enable(before_working);
                self.real_move = None;
                self.create_drafts.auto_grid = reference.auto_grid;
                self.pending_action = None;
            }
            "Transform Type-In" => {
                let index = self.active_view;
                let tools = self.toolbar.selection_tools();
                let mode = crate::viewport_precision::TransformMode::from_key(tools.mode_key());
                let reference = self.dialogs.reference_settings().coordinate_frame(tools.coordinates);
                self.selection_samples[index].cancel();
                let values = if self.views[index].selection.sample && self.views[index].display.enabled {
                    self.selection_samples[index].numeric_values(mode,reference)
                } else { None };
                self.type_in.open(index, mode, values, reference);
                self.pending_action = None;
            }
            "Show Selection Sample" => {
                let index = self.active_view;
                self.views[index].selection.sample = !self.views[index].selection.sample;
                self.selection_samples[index].cancel();
            }
            "Show Transform Gizmo" => {
                let settings = &mut self.views[self.active_view].selection;
                settings.gizmo = !settings.gizmo;
            }
            "Reset Selection Sample" => self.selection_samples[self.active_view] = Default::default(),
            "Select All" | "Select None" | "Select Invert" if self.explorer.is_samples() && self.views[self.active_view].selection.sample && self.views[self.active_view].display.enabled => {
                self.selection_samples[self.active_view].select_action(label, self.toolbar.selection_tools().filter);
            }
            "Placement" => self.toolbar.select_mode("Select and Place"),
            "Standard Light"|"Photometric Light"=>{
                self.panel=0;self.category=2;self.commands=true;
                self.geometry_group=if label=="Photometric Light"{"Photometric"}else{"Standard"};
                self.primitive=None;
            }
            key if crate::sample_lights_cameras::supports(key,3)=>{
                self.panel=0;self.category=3;self.geometry_group="Standard";self.primitive=Some(key);self.commands=true;
            }
            key if crate::create_panel::primitive_group(key).is_some() => {
                self.panel = 0;
                self.category = 0;
                self.geometry_group = crate::create_panel::primitive_group(key).unwrap_or("Standard Primitives");
                self.primitive = Some(key);
                self.commands = true;
                self.pending(key);
            }
            "Scene Explorer" => self.scene = !self.scene,
            "Layer Explorer" => {
                self.scene = true;
                self.explorer.show_layers();
            }
            "Ribbon" => self.ribbon = !self.ribbon,
            "Main Toolbar" => self.main_toolbar = !self.main_toolbar,
            "Command Panel" => self.commands = !self.commands,
            "Toggle Command Panel" => {
                self.commands = !self.commands;
                self.panel = 1;
            }
            "Track Bar" => self.track = !self.track,
            "Maximize Viewport" => self.maximized = !self.maximized,
            "Undo View Change" => {
                let index = self.active_view;
                if let Some(value) = self.view_history[index].undo(Snapshot::from_view(self.views[index])) {
                    value.apply(&mut self.views[index]);
                }
            }
            "Redo View Change" => {
                let index = self.active_view;
                if let Some(value) = self.view_history[index].redo(Snapshot::from_view(self.views[index])) {
                    value.apply(&mut self.views[index]);
                }
            }
            "Save Active View" => {
                let view = &mut self.views[self.active_view];
                view.saved = Some(Snapshot::from_view(*view));
            }
            "Restore Active View" => {
                let index = self.active_view;
                if let Some(value) = self.views[index].saved {
                    self.record_view(index);
                    value.apply(&mut self.views[index]);
                }
            }
            "Home" => {
                let index = self.active_view;
                self.record_view(index);
                self.views[index].reset_home();
            }
            "Set Current View as Home" => self.views[self.active_view].save_home(),
            "SteeringWheels" => {
                self.wheel_open = !self.wheel_open;
                self.pending_action = None;
            }
            "2D Pan Zoom Mode" => {
                let view = &mut self.views[self.active_view];
                if view.display.enabled { view.screen_mode = !view.screen_mode; }
                self.navigation_mode = Mode::None;
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                self.pending_action = None;
            }
            "Reset 2D Pan Zoom" => {
                let index = self.active_view;
                self.record_view(index);
                self.views[index].screen_pose = Pose::default();
            }
            "Zoom Extents" | "Zoom Extents All" | "Zoom Extents Selected" if !self.explorer.is_samples() => {
                self.fit_real_views(label == "Zoom Extents All", label == "Zoom Extents Selected");
            }
            "Zoom Extents Selected" => {},
            "Zoom Extents" | "Zoom Extents All" => {
                for index in 0..4 {
                    if self.views[index].display.enabled && (label == "Zoom Extents All" || index == self.active_view) {
                        self.record_view(index);
                        if self.views[index].screen_mode {
                            self.views[index].screen_pose = Pose::default();
                        } else {
                            // The preview bank no longer holds real world anchors.
                            self.views[index].pose = Pose::default();
                        }
                    }
                }
            }
            key if Mode::for_action(key).is_some() => {
                let mode = Mode::for_action(key).unwrap_or_default();
                self.navigation_mode = if self.navigation_mode == mode { Mode::None } else { mode };
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                self.pending_action = None;
            }
            "Show Shaded Material in Viewport" | "Show Realistic Material in Viewport" => {
                let visual = &mut self.views[self.active_view].visual;
                visual.materials = true;
                visual.realistic_materials = label == "Show Realistic Material in Viewport";
                self.pending_action = None;
            }
            "Show Style Sample" => {
                let visual = &mut self.views[self.active_view].visual;
                visual.show_sample = !visual.show_sample;
            }
            "Show Grids" => self.views[self.active_view].grid = !self.views[self.active_view].grid,
            "Show Safe Frames" => self.views[self.active_view].display.safe_frames = !self.views[self.active_view].display.safe_frames,
            "Disable Viewport" | "Enable Viewport" => {
                self.views[self.active_view].display.enabled = label == "Enable Viewport";
                self.navigation_mode = Mode::None;
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                self.pending_action = None;
            }
            "Expert Mode" => {
                self.expert_mode = !self.expert_mode;
                self.docking.cancel_drag();
                self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                self.pending_action = None;
            }
            "Auto Key" => self.auto_key = !self.auto_key,
            "Set Key" => self.set_key = !self.set_key,
            _ => self.pending(label),
        }
    }

    fn menu_entries(&mut self, ui: &mut egui::Ui, entries: &[Entry]) {
        let locale = self.locale;
        for entry in entries {
            match *entry {
                Entry::Action(label) => {
                    if !self.dialogs.customization().action_visible(label) { continue; }
                    let checked = match label {
                        "Window" => self.toolbar.checked("Window/Crossing").map(|value| !value),
                        "Crossing" => self.toolbar.checked("Window/Crossing"),
                        "Main Toolbar" => Some(self.main_toolbar),
                        "Projects Toolbar" => Some(self.profiles.project_bar().visible),
                        "Dock Projects Toolbar Top" => Some(self.profiles.project_bar().placement == ToolbarPlacement::Top),
                        "Dock Projects Toolbar Bottom" => Some(self.profiles.project_bar().placement == ToolbarPlacement::Bottom),
                        "Float Projects Toolbar" => Some(self.profiles.project_bar().placement == ToolbarPlacement::Floating),
                        "Automatic switch" => Some(self.dialogs.projects().automatic),
                        "Ribbon" => Some(self.ribbon),
                        "Scene Explorer" => Some(self.scene),
                        "Command Panel" => Some(self.commands),
                        "Track Bar" => Some(self.track),
                        "Show Grids" => Some(self.views[self.active_view].grid),
                        "Home Grid" | "User Grid 1" | "User Grid 2" => Some(self.dialogs.reference_settings().active_key() == label),
                        "AutoGrid" => Some(self.dialogs.reference_settings().auto_grid),
                        "Edit Working Pivot" => Some(self.working_edit.is_some()),
                        "Use Working Pivot" => Some(self.dialogs.reference_settings().use_pivot),
                        "Show Working Pivot" => Some(self.dialogs.reference_settings().show_pivot),
                        "Pin Working Pivot" => Some(self.dialogs.reference_settings().pin_pivot),
                        "Show Safe Frames" => Some(self.views[self.active_view].display.safe_frames),
                        "Show Selection Sample" => Some(self.views[self.active_view].selection.sample),
                        "Show Transform Gizmo" => Some(self.views[self.active_view].selection.gizmo),
                        "Show Style Sample" => Some(self.views[self.active_view].visual.show_sample),
                        "Show Shaded Material in Viewport" => Some(self.views[self.active_view].visual.materials && !self.views[self.active_view].visual.realistic_materials),
                        "Show Realistic Material in Viewport" => Some(self.views[self.active_view].visual.materials && self.views[self.active_view].visual.realistic_materials),
                        "SteeringWheels" => Some(self.wheel_open),
                        "2D Pan Zoom Mode" => Some(self.views[self.active_view].screen_mode),
                        "Expert Mode" => Some(self.expert_mode),
                        "Maximize Viewport" => Some(self.maximized),
                        "Auto Key" => Some(self.auto_key),
                        "Set Key" => Some(self.set_key),
                        _ => self.docking.checked(label).or_else(|| self.toolbar.checked(label)),
                    };
                    let shortcut = self.dialogs.customization().shortcut(label);
                    let clicked = if self.working_edit.is_some()
                        || crate::viewport_operations::Tool::for_action(label).is_some()
                        || crate::sample_objects::Objects::managed(label)
                        || crate::scene_selection::handles(label)
                        || crate::scene_edit::handles(label)
                        || matches!(label, "Set Working Pivot from Selection" | "Reset Selection Sample") {
                        crate::menu_ui::action_with_enabled(ui,label,locale.text(label),checked,shortcut,self.sample_operation_enabled(label))
                    } else if matches!(label, "Projects Toolbar" | "Dock Projects Toolbar Top" | "Dock Projects Toolbar Bottom" | "Float Projects Toolbar") {
                        crate::menu_ui::action_with_enabled(ui,label,locale.text(label),checked,shortcut,!self.docking.locked())
                    } else { crate::menu_ui::action(ui,label,locale.text(label),checked,shortcut) };
                    if clicked {
                        self.dispatch(label);
                        ui.close_menu();
                    }
                }
                Entry::Submenu(label, children) => {
                    ui.menu_button(locale.text(label), |ui| {
                        if label == "Workspaces" {
                            ui.menu_button(locale.text("Active Workspace"), |ui| self.profile_selector(ui));
                            ui.separator();
                        }
                        self.menu_entries(ui, children);
                    });
                }
                Entry::Separator => { ui.separator(); }
            }
        }
    }

    fn name_and_color(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let locale = self.locale;
        // A horizontal row uses its natural height, even inside a scroll area.
        // Reserve the swatch, spacing and text-edit padding before sizing the field.
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.x = theme::COLOR_SWATCH_WIDTH;
            let width = (ui.available_width() - theme::COLOR_SWATCH_WIDTH
                - ui.spacing().item_spacing.x - theme::NAME_FIELD_PADDING).max(0.0);
            if width >= theme::NAME_MIN_WIDTH {
                ui.add(egui::TextEdit::singleline(&mut self.object_name)
                    .desired_width(width)
                    .clip_text(true));
            }
            ui.color_edit_button_srgb(&mut self.object_color)
                .on_hover_text(locale.text("Object Color"));
        }).response
    }

    // The lateral dock needs a scroll container for the entire explorer,
    // not just its object table. Keep the docking handle outside this area
    // and constrain both axes to the remaining panel space.
    fn side_explorer_scroll(ui: &egui::Ui) -> egui::ScrollArea {
        let available = ui.available_size().max(Vec2::ZERO);
        egui::ScrollArea::both()
            .id_salt("side_explorer_body")
            .max_width(available.x)
            .max_height(available.y)
            .auto_shrink([false, false])
    }

    fn show_explorer(&mut self,ui:&mut egui::Ui,locale:Locale){
        let index=self.active_view;
        let active=self.views[index].selection.sample && self.views[index].display.enabled;
        let filter=self.toolbar.selection_tools().filter;
        let sample=active.then_some(&mut self.selection_samples[index]);
        let enabled=self.working_edit.is_none() && self.object_dialog.is_none() && !self.operations.is_open() && !self.type_in.is_open() && !self.real_edit.is_open();
        let was_samples = self.explorer.is_samples();
        let manage=ui.add_enabled_ui(enabled,|ui|self.explorer.show(ui,locale,&mut self.maximized,sample,filter,&mut self.scene_adapter)).inner;
        if was_samples != self.explorer.is_samples() {
            self.sync_camera_source();
            self.real_primitives = Default::default();
            self.viewport_fit_status = None;
            for sample in &mut self.selection_samples { sample.cancel(); }
            self.real_selection.close();
            self.real_edit.close();
            self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
            self.navigation_mode = Mode::None;
            self.wheel_open = false;
        }
        if manage {self.dispatch("Manage Layers");}
    }

    fn command_panel(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        if self.working_edit.is_some() {
            self.working_edit_controls(ui,locale);
            let provisional=self.working_place_candidate().or_else(||self.working_hover_candidate(None));
            if provisional.is_some() {ui.label(locale.text("Working Pivot Preview"));}
            let pose=self.working_drag.as_ref().and_then(|active|active.drag.candidate())
                .or(provisional)
                .or_else(||self.dialogs.reference_settings().real_coordinate_frame(7));
            if let Some(pose)=pose {
                if let Ok(origin)=pose.origin() {
                    let [x,y,z]=origin.to_array();
                    ui.label(format!("{}: X {x:.3}  Y {y:.3}  Z {z:.3}",locale.text("Position")));
                }
                if let Ok(rotation)=pose.orientation() {
                    let [x,y,z]=crate::scene_edit::rotation_degrees(rotation);
                    ui.label(format!("{}: X {x:.3}°  Y {y:.3}°  Z {z:.3}°",locale.text("Rotation")));
                }
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
            for (index, name) in menus::PANELS.iter().enumerate() {
                if crate::icons::button(ui, name, locale.text(name), self.panel == index, Vec2::splat(theme::PANEL_TAB_SIZE)).clicked() {
                    self.panel = index;
                }
            }
        });
        ui.separator();
        if self.panel != 2 && self.pivot_edit.is_some() { self.set_pivot_edit(None); }
        if self.panel != 1 || self.explorer.is_samples() {
            self.real_primitives.clear_modify();
        }
        if self.panel == 0 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
                for (index, name) in menus::CATEGORIES.iter().enumerate() {
                    if crate::icons::button(ui, name, locale.text(name), self.category == index, Vec2::splat(theme::CATEGORY_TAB_SIZE)).clicked() && self.category != index {
                        self.category = index;
                        self.geometry_group = crate::create_panel::groups(index)[0];
                        self.primitive = None;
                    }
                }
            });
            ui.separator();
            egui::ComboBox::from_id_salt("geometry_group")
                .width(theme::GEOMETRY_SELECTOR_WIDTH.min(ui.available_width()))
                .selected_text(locale.text(self.geometry_group))
                .show_ui(ui, |ui| {
                    for group in crate::create_panel::groups(self.category) {
                        if ui.selectable_value(&mut self.geometry_group, *group, locale.text(group)).changed() {
                            self.primitive = None;
                        }
                    }
                });
            ui.push_id((self.category, self.geometry_group), |ui| {
                egui::CollapsingHeader::new(locale.text("Object Type")).default_open(true).show(ui, |ui| {
                    if self.explorer.is_samples() && self.category == 0 && matches!(self.geometry_group, "Standard Primitives" | "Extended Primitives") {
                        let mut reference = self.dialogs.reference_settings();
                        if ui.checkbox(&mut reference.auto_grid, locale.text("AutoGrid")).changed() {
                            self.dialogs.restore_reference_settings(reference);
                        }
                        self.create_drafts.auto_grid = reference.auto_grid;
                    }
                    let button_width = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0)
                        .clamp(0.0, theme::PRIMITIVE_BUTTON_WIDTH);
                    egui::Grid::new("primitive_grid").num_columns(2).show(ui, |ui| {
                        for (i, &name) in crate::create_panel::object_types(self.category, self.geometry_group).iter().enumerate() {
                            let fill = if self.primitive == Some(name) {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().widgets.inactive.bg_fill
                            };
                            if ui.add_sized(
                                [button_width, theme::PRIMITIVE_BUTTON_HEIGHT],
                                egui::Button::new(locale.text(name)).fill(fill),
                            ).clicked() {
                                self.primitive = Some(name);
                                self.pending(name);
                            }
                            if i % 2 == 1 { ui.end_row(); }
                        }
                        ui.end_row();
                    });
                });
                // Real scene forms use typed engine parameters only. Never fall
                // through to sample creation, even for an unsupported object type.
                if !self.explorer.is_samples() {
                    let enabled = self.object_dialog.is_none() && !self.operations.is_open()
                        && !self.type_in.is_open() && !self.real_edit.is_open() && !self.dialogs.is_open()
                        && !self.viewport_configuration.is_open() && !self.profile_manager_open;
                    let kind = self.primitive.filter(|_| self.category == 0 && self.geometry_group == "Standard Primitives")
                        .and_then(crate::real_primitives::kind_for_label);
                    if self.real_primitives.show_create(ui, locale, kind, &mut self.scene_adapter, enabled) {
                        self.pending_action = None;
                        self.navigation_mode = Mode::None;
                    }
                    return;
                }
                egui::CollapsingHeader::new(locale.text("Name and Color")).default_open(true).show(ui, |ui| {
                    let _ = self.name_and_color(ui);
                    if self.explorer.is_samples() {
                        ui.label(locale.text("No object selected"));
                    } else {
                        ui.label(format!("{}: {}", locale.text("Selected scene nodes"), self.scene_adapter.state().selection_count()));
                    }
                });
                if let Some(kind)=self.primitive.filter(|_|self.category==1 && self.geometry_group=="Splines").and_then(crate::sample_splines::Kind::for_key){
                    let index=self.active_view;
                    let enabled=self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled
                        && self.selection_samples[index].can_create_spline()
                        && self.object_dialog.is_none() && !self.operations.is_open() && !self.type_in.is_open() && !self.real_edit.is_open()
                        && !self.dialogs.is_open() && !self.viewport_configuration.is_open() && !self.profile_manager_open;
                    let created=self.create_drafts.splines.show(ui,locale,kind,enabled)
                        .is_some_and(|spline|self.selection_samples[index].create_spline(spline,self.toolbar.selection_tools().filter));
                    if created{
                        self.pending_action=None;
                        self.navigation_mode=Mode::None;
                    }
                    if !enabled{ui.weak(locale.text("Enable a sample with room on a visible unfrozen layer."));}
                }else if let Some(key)=self.primitive.filter(|key|self.category==0 && self.geometry_group=="Compound Objects" && crate::sample_compounds::KINDS.contains(key)){
                    let index=self.active_view;
                    let active=self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled;
                    let enabled=active && self.selection_samples[index].can_create_spline()
                        && self.object_dialog.is_none() && !self.operations.is_open() && !self.type_in.is_open() && !self.real_edit.is_open()
                        && !self.dialogs.is_open() && !self.viewport_configuration.is_open() && !self.profile_manager_open;
                    let candidates=if active{self.selection_samples[index].compound_operands()}else{Vec::new()};
                    let created=self.create_drafts.compounds.show(ui,locale,key,index,&candidates,enabled)
                        .is_some_and(|compound|self.selection_samples[index].create_compound(compound,self.toolbar.selection_tools().filter));
                    if created{self.pending_action=None;self.navigation_mode=Mode::None;}
                    if !enabled{ui.weak(locale.text("Enable a sample with room on a visible unfrozen layer."));}
                }else if let Some(key)=self.primitive.filter(|key|crate::sample_lights_cameras::supports(key,self.category)){
                    let index=self.active_view;
                    let active=self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled;
                    let enabled=active && self.selection_samples[index].can_create_spline()
                        && self.object_dialog.is_none() && !self.operations.is_open() && !self.type_in.is_open() && !self.real_edit.is_open()
                        && !self.dialogs.is_open() && !self.viewport_configuration.is_open() && !self.profile_manager_open;
                    let candidates=if active{self.selection_samples[index].compound_operands()}else{Vec::new()};
                    let created=self.create_drafts.devices.show(ui,locale,key,index,&candidates,enabled)
                        .is_some_and(|device|self.selection_samples[index].create_device(device,self.toolbar.selection_tools().filter));
                    if created{self.pending_action=None;self.navigation_mode=Mode::None;}
                    if !enabled{ui.weak(locale.text("Enable a sample with room on a visible unfrozen layer."));}
                }else if let Some(key)=self.primitive.filter(|key|crate::sample_utilities::supports(key,self.category)){
                    let index=self.active_view;
                    let active=self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled;
                    let enabled=active && self.selection_samples[index].can_create_spline()
                        && self.object_dialog.is_none() && !self.operations.is_open() && !self.type_in.is_open() && !self.real_edit.is_open()
                        && !self.dialogs.is_open() && !self.viewport_configuration.is_open() && !self.profile_manager_open;
                    let candidates=if active{self.selection_samples[index].compound_operands()}else{Vec::new()};
                    let created=self.create_drafts.utilities.show(ui,locale,key,index,&candidates,enabled)
                        .is_some_and(|utility|self.selection_samples[index].create_utility(utility,self.toolbar.selection_tools().filter));
                    if created{self.pending_action=None;self.navigation_mode=Mode::None;}
                    if !enabled{ui.weak(locale.text("Enable a sample with room on a visible unfrozen layer."));}
                }else{
                    let index=self.active_view;
                    let enabled=self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled
                        && self.selection_samples[index].can_create_spline()
                        && self.object_dialog.is_none() && !self.operations.is_open() && !self.type_in.is_open() && !self.real_edit.is_open()
                        && !self.dialogs.is_open() && !self.viewport_configuration.is_open() && !self.profile_manager_open;
                    let created=self.create_drafts.show(ui,locale,self.primitive,self.category,self.geometry_group,enabled)
                        .is_some_and(|primitive|self.selection_samples[index].create_primitive(primitive,self.toolbar.selection_tools().filter));
                    if created{self.pending_action=None;self.navigation_mode=Mode::None;}
                    if self.category==0 && self.primitive.is_some() && !enabled{
                        ui.weak(locale.text("Enable a sample with room on a visible unfrozen layer."));
                    }
                }
            });
        } else {
            let index=self.active_view;
            if self.panel==1 && self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled {
                let editable=self.object_dialog.is_none() && !self.operations.is_open() && !self.type_in.is_open() && !self.real_edit.is_open() && !self.dialogs.is_open() && !self.viewport_configuration.is_open();
                ui.push_id(("sample_modify",index),|ui|self.selection_samples[index].modify_panel(ui,locale,editable));
                return;
            }
            let real_count = (!self.explorer.is_samples()).then(|| self.scene_adapter.state().selection_count());
            let active = self.active_pivot_edit();
            let state = self.scene_adapter.state();
            let target = crate::pivot_tools::target(state);
            let pivot_enabled = self.panel == 2 && real_count == Some(1)
                && self.object_dialog.is_none() && !self.operations.is_open()
                && !self.type_in.is_open() && !self.real_edit.is_open() && !self.dialogs.is_open()
                && !self.viewport_configuration.is_open() && !self.profile_manager_open
                && !self.real_selection.is_open() && self.real_move.is_none()
                && target.is_some() && crate::scene_edit::can_center_pivot(&self.scene_adapter);
            let controls = crate::pivot_tools::Controls {
                active, enabled:pivot_enabled,
                hierarchy:target.is_some_and(|id|state.children(id).is_ok_and(|children|!children.is_empty())),
                actions:crate::pivot_tools::ACTIONS.map(|action|pivot_enabled && crate::pivot_tools::plan(state,action,active).is_some()),
            };
            if let Some(request) = self.other_panels.show(ui, locale, self.panel, real_count, controls) {
                use crate::pivot_tools::Request;
                match request {
                    Request::Toggle(edit) => {
                        self.set_pivot_edit((active != Some(edit)).then_some(edit));
                        self.navigation_mode = Mode::None;
                        self.picking_reference = false;
                    }
                    Request::Action(action) => {
                        self.real_edit.pivot_action(&mut self.scene_adapter,action,active);
                        self.set_pivot_edit(active);
                    }
                }
            }
            if self.pivot_edit.is_some() && self.active_pivot_edit().is_none() {
                self.set_pivot_edit(None);
            }
            if self.panel == 1 && !self.explorer.is_samples() {
                let enabled = self.object_dialog.is_none() && !self.operations.is_open()
                    && !self.type_in.is_open() && !self.real_edit.is_open() && !self.dialogs.is_open()
                    && !self.viewport_configuration.is_open() && !self.profile_manager_open;
                self.real_primitives.show_modify(ui, locale, &mut self.scene_adapter, enabled);
            }
            if self.panel == 1 && real_count.is_some_and(|count| count > 0) {
                for key in ["Object Properties", "Transform Type-In"] {
                    if ui.add_enabled(self.sample_operation_enabled(key), egui::Button::new(locale.text(key))).clicked() {
                        self.dispatch(key);
                    }
                }
            }
            // Reuse existing preview state. These sections are collapsed by
            // default, so the established command-panel layout stays intact.
            let editable = self.object_dialog.is_none() && !self.operations.is_open()
                && !self.type_in.is_open() && !self.real_edit.is_open() && !self.dialogs.is_open()
                && !self.viewport_configuration.is_open() && !self.profile_manager_open;
            if self.panel == 2 && self.other_panels.pivot_tab() {
                egui::CollapsingHeader::new(locale.text("Working Pivot")).show(ui, |ui| {
                    let mut reference = self.dialogs.reference_settings();
                    let before_working = reference.use_pivot;
                    ui.add_enabled_ui(editable, |ui| {
                        if !self.explorer.is_samples() && ui.selectable_label(false,locale.text("Edit Working Pivot")).clicked() {
                            self.toggle_working_edit();
                        }
                        reference.pivot_ui(ui, locale);
                        if ui.add_enabled(self.sample_operation_enabled("Set Working Pivot from Selection"),
                            egui::Button::new(locale.text("Set Working Pivot from Selection"))).clicked() {
                            if self.explorer.is_samples() {
                                if let Some(frame) = self.selection_samples[index].selected_frame() { reference.set_pivot(frame); }
                            } else {
                                reference.align_real_pivot(self.scene_adapter.state());
                            }
                        }
                    });
                    if reference != self.dialogs.reference_settings() {
                        self.selection_samples.iter_mut().for_each(|sample| sample.cancel());
                        self.dialogs.restore_reference_settings(reference);
                        self.working_center_on_enable(before_working);
                        self.real_move = None;
                    }
                });
            }
            if self.panel == 3 {
                egui::CollapsingHeader::new(locale.text("Preview Animation")).show(ui, |ui| {
                    let time = self.dialogs.preview_time();
                    let display = self.dialogs.time_display();
                    ui.label(format!("{}: {}", locale.text("Frame"), display.format(self.frame, time.rate)));
                    ui.label(format!("{}: {} / {}", locale.text("Animation Range"), time.start, time.end));
                    ui.add_enabled_ui(editable, |ui| {
                        ui.add(egui::DragValue::new(&mut self.frame).range(time.start..=time.end));
                        for key in ["Time Configuration", "Track View - Curve Editor", "Track View - Dope Sheet"] {
                            if ui.button(locale.text(key)).clicked() { self.dispatch(key); }
                        }
                    });
                    ui.weak(locale.text("Preview timeline only; no animation controllers."));
                });
            }
            if self.panel == 4 {
                egui::CollapsingHeader::new(locale.text("Active Viewport Preview")).show(ui, |ui| {
                    ui.label(locale.text(self.views[index].kind.label()));
                    ui.add_enabled_ui(editable, |ui| {
                        let view = &mut self.views[index];
                        ui.checkbox(&mut view.grid, locale.text("Show Grids"));
                        ui.checkbox(&mut view.display.safe_frames, locale.text("Show Safe Frames"));
                        ui.checkbox(&mut view.visual.show_sample, locale.text("Show Style Sample"));
                        crate::viewport_styles::style_selector(ui, locale, &mut view.shading);
                        view.visual.filters_ui(ui, locale);
                    });
                    ui.weak(locale.text("Style sample filters only; no scene objects."));
                });
            }
            if self.panel == 5 && self.other_panels.selected_utility() == Some("Measure") {
                if self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled {
                    self.selection_samples[index].measure_ui(ui, locale);
                } else {
                    ui.weak(locale.text("Show Selection Sample"));
                }
            }
            if !self.explorer.is_samples() && self.panel == 2 {
                ui.separator();
                for key in ["Link", "Unlink", "Object Properties", "Transform Type-In"] {
                    if ui.add_enabled(self.sample_operation_enabled(key), egui::Button::new(locale.text(key))).clicked() {
                        self.dispatch(key);
                    }
                }
            } else if self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled && matches!(self.panel,2|4){
                ui.separator();
                ui.label(locale.text("Sample operations only; no scene objects."));
                if self.panel==2 {self.selection_samples[index].hierarchy_summary(ui,locale);}
                let keys: &[&str]=if self.panel==2 { &["Link","Unlink","Object Properties"] } else { &["Hide Selection","Hide Unselected","Unhide All","Freeze Selection","Freeze Unselected","Unfreeze All","Isolate Selection","End Isolate Selection"] };
                for &key in keys{
                    if ui.add_enabled(self.sample_operation_enabled(key),egui::Button::new(locale.text(key))).clicked(){self.dispatch(key);}
                }
            }
        }
    }

    fn viewport_menus(&mut self, ui: &mut egui::Ui, index: usize) {
        let locale = self.locale;
        let (background, backed) = self.views[index].display.menu_backdrop(
            self.views[index].kind == ViewKind::Perspective,
        );
        let ink = theme::viewport_contrast_ink(background);
        // Explicit label ink is local to the four menu titles; popup contents
        // continue to use the normal application theme.
        let label = |key: &str| {
            let text = egui::RichText::new(format!("[{}]", locale.text(key)))
                .size(theme::VIEW_LABEL_SIZE)
                .color(ink);
            if backed {
                text.background_color(background)
            } else {
                text
            }
        };
        // Open menu buttons have a fill even when their normal frame is off.
        // Match it to the backdrop so the explicit ink remains readable.
        ui.visuals_mut().widgets.open.weak_bg_fill = background;
        ui.spacing_mut().item_spacing.x = theme::VIEW_MENU_GAP;
        ui.spacing_mut().button_padding = Vec2::new(theme::VIEW_MENU_PADDING, theme::VIEW_MENU_VERTICAL_PADDING);
        ui.visuals_mut().button_frame = false;
        let general = ui.menu_button(label("+"), |ui| {
            self.active_view = index;
            let key = if self.maximized { "Minimize Viewport" } else { "Maximize Viewport" };
            if ui.button(locale.text(key)).clicked() {
                self.maximized = !self.maximized;
                ui.close_menu();
            }
            ui.add_enabled_ui(!self.docking.locked(), |ui| {
                ui.menu_button(locale.text("Viewport Layouts"), |ui| {
                    let mut layout = self.docking.viewport();
                    for kind in LayoutKind::ALL {
                        if ui.selectable_label(layout.kind == kind, locale.text(kind.key())).clicked() {
                            layout.kind = kind;
                            self.docking.set_viewport(layout);
                            self.maximized = false;
                            ui.close_menu();
                        }
                    }
                    if ui.button(locale.text("Reset Viewport Dividers")).clicked() {
                        self.docking.set_viewport(layout.reset_dividers());
                        ui.close_menu();
                    }
                });
            });
            ui.checkbox(&mut self.views[index].grid, locale.text("Show Grids"));
            ui.checkbox(&mut self.views[index].display.safe_frames, locale.text("Show Safe Frames"));
            ui.checkbox(&mut self.views[index].selection.sample, locale.text("Show Selection Sample"));
            for key in ["Configure Viewport Background", "Viewport Display", "Display Filters", "Selection and Gizmos"] {
                if ui.button(locale.text(key)).clicked() {
                    self.dispatch(key);
                    ui.close_menu();
                }
            }
            let toggle = if self.views[index].display.enabled { "Disable Viewport" } else { "Enable Viewport" };
            if ui.button(locale.text(toggle)).clicked() {
                self.dispatch(toggle);
                ui.close_menu();
            }
            ui.menu_button(locale.text("Orientation Cube"), |ui| {
                for (key, value) in [
                    ("Hide Orientation Cube", CubeVisibility::Hidden),
                    ("Show for Active View", CubeVisibility::Active),
                    ("Show for All Views", CubeVisibility::All),
                ] {
                    if ui.selectable_value(&mut self.cube_visibility, value, locale.text(key)).clicked() {
                        ui.close_menu();
                    }
                }
                if ui.button(locale.text("Home")).clicked() {
                    self.record_view(index);
                    self.views[index].reset_home();
                    ui.close_menu();
                }
                ui.menu_button(locale.text("View Type"), |ui| {
                    for kind in ViewKind::OPTIONS {
                        if ui.selectable_label(self.views[index].kind == kind, locale.text(kind.label())).clicked() {
                            self.change_view_kind(index, kind);
                            ui.close_menu();
                        }
                    }
                });
                if ui.button(locale.text("Set Current View as Home")).clicked() {
                    self.views[index].save_home();
                    ui.close_menu();
                }
            });
            if !self.explorer.is_samples() {
                for key in ["Zoom Extents", "Zoom Extents All", "Zoom Extents Selected", "Zoom Region"] {
                    if ui.button(locale.text(key)).clicked() {
                        self.dispatch(key);
                        ui.close_menu();
                    }
                }
            }
            ui.menu_button(locale.text("Orbit"), |ui| {
                for key in ["Orbit", "Orbit Horizontal", "Orbit Vertical"] {
                    if ui.button(locale.text(key)).clicked() {
                        self.dispatch(key);
                        ui.close_menu();
                    }
                }
            });
            ui.separator();
            for (key, selected) in [("SteeringWheels", self.wheel_open), ("2D Pan Zoom Mode", self.views[index].screen_mode)] {
                if ui.selectable_label(selected, locale.text(key)).clicked() {
                    self.dispatch(key);
                    ui.close_menu();
                }
            }
            for key in ["Create Preview", "Configure Viewports", "Reset 2D Pan Zoom"] {
                if ui.button(locale.text(key)).clicked() {
                    self.dispatch(key);
                    ui.close_menu();
                }
            }
        });
        if general.response.clicked() { self.active_view = index; }
        let pov = ui.menu_button(label(self.views[index].kind.label()), |ui| {
            self.active_view = index;
            for kind in ViewKind::OPTIONS {
                if ui.selectable_label(self.views[index].kind == kind, locale.text(kind.label())).clicked() {
                    self.change_view_kind(index, kind);
                    ui.close_menu();
                }
            }
            if ui.button(locale.text("Cameras")).clicked() {
                self.pending("Cameras");
                ui.close_menu();
            }
        });
        if pov.response.clicked() { self.active_view = index; }
        let preset = ui.menu_button(label(self.views[index].preset), |ui| {
            self.active_view = index;
            for key in viewport_controls::PRESETS {
                if ui.selectable_value(&mut self.views[index].preset, *key, locale.text(key)).clicked() {
                    self.pending(key);
                    ui.close_menu();
                }
            }
        });
        if preset.response.clicked() { self.active_view = index; }
        let samples = self.explorer.is_samples();
        let shading_key = if samples { self.views[index].shading } else { crate::real_viewport::real_style(self.views[index].shading) };
        let shading = ui.menu_button(label(shading_key), |ui| {
            self.active_view = index;
            let view = &mut self.views[index];
            if samples {
                crate::viewport_styles::style_menu(ui, locale, &mut view.shading);
                ui.separator();
                ui.menu_button(locale.text("Lighting and Shadows"), |ui| view.visual.lighting_ui(ui, locale));
                ui.menu_button(locale.text("Materials"), |ui| view.visual.surface_ui(ui, locale));
                ui.checkbox(&mut view.visual.show_sample, locale.text("Show Style Sample"));
            } else {
                for &style in crate::real_viewport::REAL_STYLES {
                    if ui.selectable_label(crate::real_viewport::real_style(view.shading) == style, locale.text(style)).clicked() {
                        view.shading = style;
                        ui.close_menu();
                    }
                }
                ui.weak(locale.text("Real scene supports surface, edge and bounds modes"));
            }
            ui.menu_button(locale.text("Display Filters"), |ui| view.visual.filters_ui(ui, locale));
            if samples && ui.button(locale.text("Visual Style")).clicked() {
                self.dispatch("Visual Style");
                ui.close_menu();
            }
        });
        if shading.response.clicked() { self.active_view = index; }
    }

    // Prepare every requested view before recording anything. An error in
    // any candidate leaves all views and their histories unchanged.
    fn fit_real_views(&mut self, all: bool, selected_only: bool) {
        self.navigation_mode = Mode::None;
        self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
        let mut candidates = self.views;
        let mut fitted = false;
        for (index, candidate) in candidates.iter_mut().enumerate() {
            if !all && index != self.active_view { continue; }
            match crate::real_viewport::fit_view(*candidate, self.scene_adapter.state(), selected_only) {
                Ok(Some(view)) => {
                    *candidate = view;
                    fitted = true;
                }
                Ok(None) => {}
                Err(_) => {
                    self.viewport_fit_status = Some("Cannot frame real geometry");
                    self.pending_action = None;
                    return;
                }
            }
        }
        self.pending_action = None;
        self.viewport_fit_status = Some(if fitted { "Real geometry framed" } else { "No eligible geometry to frame" });
        if !fitted { return; }
        for (index, candidate) in candidates.into_iter().enumerate() {
            if self.views[index] != candidate {
                self.record_view(index);
                self.views[index] = candidate;
            }
        }
    }

    fn record_view(&mut self, index: usize) {
        self.view_history[index].record(Snapshot::from_view(self.views[index]));
    }

    fn change_view_kind(&mut self, index: usize, kind: ViewKind) {
        if self.views[index].kind != kind {
            let mut candidate = self.views[index];
            if self.explorer.is_samples() {
                candidate.set_kind(kind);
            } else {
                let Ok(oriented) = crate::real_viewport::orient(candidate, kind, None) else { return; };
                candidate = oriented;
            }
            self.record_view(index);
            self.views[index] = candidate;
        }
    }

    // Primary point selection accepts only supported modifier combinations.
    // Preserve plain double-click maximize, navigation and sample interactions.
    // The top strip and cube are excluded even if an overlay widget has
    // not yet been registered during the current immediate-mode pass.
    fn viewport_pick_allowed(&self, index: usize, rect: Rect, point: Pos2, modifiers: egui::Modifiers) -> bool {
        !self.explorer.is_samples()
            && !self.real_selection.is_open()
            && !self.wheel_open
            && !self.docking.dragging()
            && self.navigation_mode == Mode::None
            && !self.views[index].screen_mode
            && matches!(self.toolbar.selection_tools().mode_key(), "Select" | "Move" | "Rotate" | "Scale")
            && crate::scene_selection::viewport_click_mode(modifiers).is_some()
            && rect.contains(point)
            && point.y > rect.top() + theme::VIEW_MENU_HEIGHT
            // Clicking an inactive slot activates it; reserve the cube
            // area that will appear there too. No cube in tiny viewports.
            && !(self.cube_visibility.visible(true)
                && rect.width() >= theme::CUBE_SIZE * 2.0
                && rect.height() >= theme::CUBE_SIZE * 2.0
                && viewport_controls::cube_bounds(rect).contains(point))
    }

    fn pick_viewport_point(&mut self, index: usize, rect: Rect, point: Pos2, mode: maxcraft_scene::SelectionMode) {
        use crate::real_viewport::PointPick;
        self.viewport_fit_status = None;
        self.real_edit.clear_message();
        self.real_selection.clear_error();
        match crate::real_viewport::pick_point(self.scene_adapter.state(), self.views[index], rect, point) {
            Ok(pick) => {
                if self.real_selection.viewport_pick(&mut self.scene_adapter, pick, mode) {
                    // A removed object must not become the inspector focus.
                    // Fall back to the first remaining selected scene node.
                    let id = match pick {
                        PointPick::Hit(id) if self.scene_adapter.state().is_selected(id) => Some(id),
                        PointPick::Hit(_) => self.scene_adapter.state().selected_nodes().next(),
                        _ => None,
                    };
                    self.explorer.follow_viewport_selection(id);
                }
            }
            Err(_) => self.viewport_fit_status = Some("Viewport selection unavailable"),
        }
    }

    fn pick_viewport_region(&mut self, index: usize, rect: Rect, region: crate::real_viewport::RegionArea<'_>, crossing: bool, mode: maxcraft_scene::SelectionMode) {
        self.viewport_fit_status = None;
        self.real_edit.clear_message();
        self.real_selection.clear_error();
        match crate::real_viewport::pick_region(self.scene_adapter.state(), self.views[index], rect, region, crossing) {
            Ok(Some(ids)) => {
                if self.real_selection.viewport_region(&mut self.scene_adapter, &ids, mode) {
                    let focus = self.scene_adapter.state().selected_nodes().next();
                    self.explorer.follow_viewport_selection(focus);
                }
            }
            Ok(None) => {}
            Err(_) => self.viewport_fit_status = Some("Viewport selection unavailable"),
        }
    }

    // Closing a draft is a single batch query. A rejected or oversized
    // polygon never falls through to ordinary point selection.
    fn fence_click(&mut self, index: usize, rect: Rect, point: Pos2, double: bool, mode: maxcraft_scene::SelectionMode) {
        let crossing = self.toolbar.selection_tools().crossing;
        if self.real_fence.as_ref().is_some_and(|fence| fence.index != index) {
            self.real_fence = None;
        }
        let view = self.views[index];
        let revision = self.scene_adapter.revision();
        let fence = self.real_fence.get_or_insert_with(|| RealFence {
            index, rect, view, crossing, revision, points: Vec::new(),
        });
        let close = fence.closes(point, double);
        let first = fence.points.first().is_some_and(|first| first.distance(point) <= theme::GIZMO_PREVIEW_HIT);
        if (!close || !first) && !fence.add_vertex(point) {
            self.real_fence = None;
            self.viewport_fit_status = Some("Viewport selection unavailable");
            return;
        }
        if !close { return; }
        if let Some(fence) = self.real_fence.take() {
            self.pick_viewport_region(index, rect, crate::real_viewport::RegionArea::Polygon(&fence.points), crossing, mode);
        }
    }

    fn working_place_candidate(&self)->Option<crate::viewport_reference::WorldFrame> {
        self.working_place.as_ref().filter(|active|
            self.working_edit==Some(active.edit)
            && active.reference==self.dialogs.reference_settings()
            && active.revision==self.scene_adapter.revision()
            && active.view==self.views[active.index]
        ).map(|active|active.candidate)
    }

    fn working_hover_candidate(&self,index:Option<usize>)->Option<crate::viewport_reference::WorldFrame> {
        self.working_hover.as_ref().filter(|hover|{
            let key=hover.key;
            self.working_place.is_none() && self.working_edit==Some(key.edit)
                && key.edit.placement && key.reference==self.dialogs.reference_settings()
                && key.revision==self.scene_adapter.revision() && key.view==self.views[key.index]
                && index.is_none_or(|index|index==key.index)
        }).and_then(|hover|hover.candidate)
    }

    /// The placement gesture is deliberately separate from handle dragging:
    /// only a completed primary click may commit the detached world point.
    fn interact_working_place(&mut self,ui:&egui::Ui,response:&egui::Response,rect:Rect,index:usize,enabled:bool) {
        let Some(edit)=self.working_edit else {return;};
        let reference=self.dialogs.reference_settings();
        let Some(pose)=reference.real_coordinate_frame(7) else {return;};
        if self.working_place.as_ref().is_some_and(|active|active.index==index &&
            (!enabled || active.rect!=rect || active.view!=self.views[index]
                || active.revision!=self.scene_adapter.revision() || active.reference!=reference
                || active.edit!=edit || response.dragged_by(egui::PointerButton::Primary)
                || response.drag_stopped_by(egui::PointerButton::Primary))) {
            self.working_place=None;
            ui.ctx().request_repaint();
        }
        let allowed=|point:Pos2| {
            rect.contains(point) && point.y>rect.top()+theme::VIEW_MENU_HEIGHT &&
                !(self.cube_visibility.visible(true) && rect.width()>=theme::CUBE_SIZE*2.0
                && rect.height()>=theme::CUBE_SIZE*2.0 && viewport_controls::cube_bounds(rect).contains(point))
        };
        // Hover exists only for an idle unmodified pointer over this
        // response. Any physical button transition invalidates it.
        let idle=ui.input(|input|!input.pointer.any_down()
            && !input.events.iter().any(|event|matches!(event,egui::Event::PointerButton {..})));
        let hover_point=if enabled && idle && self.working_place.is_none() && response.hovered() {
            ui.input(|input|input.pointer.hover_pos()).filter(|&point|allowed(point))
        } else {None};
        if let Some(point)=hover_point {
            let key=WorkingHoverKey {index,rect,view:self.views[index],revision:self.scene_adapter.revision(),reference,edit,point};
            let state=self.scene_adapter.state();
            if WorkingHover::refresh(&mut self.working_hover,key,||
                crate::working_pivot_edit::placement_pose(state,key.view,rect,point,edit,pose).ok().flatten())
            {ui.ctx().request_repaint();}
        } else if self.working_hover.as_ref().is_some_and(|hover|hover.key.index==index) {
            self.working_hover=None;
            ui.ctx().request_repaint();
        }
        let (press,release)=ui.input(|input| {
            let mut press=None;
            let mut release=None;
            for event in &input.events {
                if let egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers}=event {
                    if *pressed {
                        press=(*modifiers==egui::Modifiers::NONE).then_some(*pos);
                        release=None;
                    } else {
                        release=(*modifiers==egui::Modifiers::NONE).then_some(*pos);
                    }
                }
            }
            (press,release)
        });
        if enabled && self.working_place.is_none()
            && (response.is_pointer_button_down_on() || response.clicked_by(egui::PointerButton::Primary))
            && !response.dragged_by(egui::PointerButton::Primary)
        {
            if let Some(point)=press.filter(|&point|allowed(point)) {
                // Recompute on the actual press. The idle cache is
                // advisory and must never authorize a later commit.
                self.working_hover=None;
                let view=self.views[index];
                let candidate=crate::working_pivot_edit::placement_pose(
                    self.scene_adapter.state(),view,rect,point,edit,pose).ok().flatten();
                if let Some(candidate)=candidate {
                    self.working_place=Some(WorkingPlace {index,rect,view,revision:self.scene_adapter.revision(),reference,edit,candidate});
                    self.active_view=index;
                    ui.ctx().request_repaint();
                }
            }
        }
        if self.working_place.as_ref().is_some_and(|active|active.index==index)
            && (!ui.input(|input|input.pointer.primary_down()) || release.is_some())
        {
            let commit=enabled && response.clicked_by(egui::PointerButton::Primary)
                && release.is_some_and(allowed);
            if let Some(active)=self.working_place.take().filter(|_|commit) {
                if active.candidate!=pose || !reference.show_pivot {
                    let mut reference=reference;
                    reference.set_working_frame(active.candidate);
                    reference.show_pivot=true;
                    self.dialogs.restore_reference_settings(reference);
                }
            }
            ui.ctx().request_repaint();
        }
    }

    fn interact_working_pivot(&mut self,ui:&egui::Ui,response:&egui::Response,rect:Rect,index:usize,enabled:bool,size:i32) {
        let Some(edit)=self.working_edit else {return;};
        let reference=self.dialogs.reference_settings();
        let Some(pose)=reference.real_coordinate_frame(7) else {return;};
        if self.working_drag.as_ref().is_some_and(|active|active.index==index &&
            (!enabled || active.rect!=rect || active.view!=self.views[index] || active.revision!=self.scene_adapter.revision()
                || active.reference!=reference || active.edit!=edit || active.size!=size)) {
            self.working_drag=None;
            ui.ctx().request_repaint();
        }
        let pixels=crate::viewport_move::pixels(size);
        if enabled && self.working_drag.is_none() && response.drag_started_by(egui::PointerButton::Primary) {
            let capture=(|| {
                let point=ui.input(|input|input.pointer.press_origin())?;
                if !rect.contains(point) || point.y<=rect.top()+theme::VIEW_MENU_HEIGHT ||
                    (self.cube_visibility.visible(true) && rect.width()>=theme::CUBE_SIZE*2.0 &&
                    rect.height()>=theme::CUBE_SIZE*2.0 && viewport_controls::cube_bounds(rect).contains(point)) {return None;}
                let camera=crate::real_viewport::viewport_size(rect).and_then(|size|crate::real_viewport::camera_for(self.views[index],size)).ok()?;
                let frame=edit.frame(pose).ok()?;
                let gizmo=maxcraft_viewport::project_gizmo(camera,frame,edit.mode,pixels).ok().flatten()?;
                let start=crate::viewport_move::local(rect,point).ok()?;
                let hit=gizmo.hit_test(start,f64::from(theme::GIZMO_PREVIEW_HIT)).ok().flatten()?;
                crate::working_pivot_edit::Drag::new(pose,edit,camera,(hit.handle,start),&gizmo,pixels).ok().flatten()
            })();
            if let Some(drag)=capture {
                self.active_view=index;
                self.working_drag=Some(WorkingDrag {index,rect,view:self.views[index],revision:self.scene_adapter.revision(),reference,edit,size,drag});
            }
        }
        let release=ui.input(|input|input.events.iter().rev().find_map(|event|match event {
            egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed:false,..}=>Some(*pos),
            _=>None,
        }));
        if let Some(active)=self.working_drag.as_mut().filter(|active|active.index==index) {
            if active.drag.is_rotation() {
                ui.input(|input| {
                    let first=input.events.iter().rposition(|event|matches!(event,egui::Event::PointerButton {button:egui::PointerButton::Primary,pressed:true,..})).map_or(0,|i|i+1);
                    for event in &input.events[first..] {
                        match event {
                            egui::Event::PointerMoved(point)=>{
                                if crate::viewport_move::local(rect,*point).and_then(|end|active.drag.update(end)).is_err() {active.drag.invalidate();break;}
                            }
                            egui::Event::PointerButton {button:egui::PointerButton::Primary,pressed:false,..}=>break,
                            _=>{}
                        }
                    }
                });
            }
            let point=release.or_else(||ui.input(|input|input.pointer.latest_pos()));
            if let Some(point)=point.filter(|point|rect.contains(*point)) {
                if crate::viewport_move::local(rect,point).and_then(|end|active.drag.update(end)).is_err() {active.drag.invalidate();}
            } else {active.drag.invalidate();}
            ui.ctx().request_repaint();
        }
        if self.working_drag.as_ref().is_some_and(|active|active.index==index) {
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                if let Some(candidate)=self.working_drag.take().filter(|_|release.is_some()).and_then(|active|active.drag.candidate()).filter(|candidate|*candidate!=pose) {
                    let mut reference=reference;
                    reference.set_working_frame(candidate);
                    reference.show_pivot=true;
                    self.dialogs.restore_reference_settings(reference);
                }
            } else if !ui.input(|input|input.pointer.primary_down()) {
                self.working_drag=None;
            }
        }
    }

    fn paint_working_edit(&self,painter:&egui::Painter,rect:Rect,index:usize,size:i32) {
        let Some(edit)=self.working_edit else {return;};
        let reference=self.dialogs.reference_settings();
        let captured=self.working_drag.as_ref().filter(|active|active.revision==self.scene_adapter.revision()
            && active.reference==reference && active.edit==edit && active.size==size && active.view==self.views[active.index]);
        let Some(pose)=captured.and_then(|active|active.drag.candidate()).or_else(||reference.real_coordinate_frame(7)) else {return;};
        let Ok(camera)=crate::real_viewport::viewport_size(rect).and_then(|size|crate::real_viewport::camera_for(self.views[index],size)) else {return;};
        if edit.placement {
            let mut display=reference;
            let candidate=self.working_place_candidate().or_else(||self.working_hover_candidate(Some(index)));
            display.set_working_frame(candidate.unwrap_or(pose));
            display.show_pivot=true;
            if candidate.is_some() {
                let _=display.paint_real_pivot_preview(painter,rect,self.locale,camera);
            } else {
                let _=display.paint_real_pivot(painter,rect,self.locale,camera);
            }
            let label=match edit.target {
                maxcraft_viewport::PlacementTarget::Surface=>"Place on Surface",
                maxcraft_viewport::PlacementTarget::Vertex=>"Vertex",
                maxcraft_viewport::PlacementTarget::Edge=>"Edge",
                maxcraft_viewport::PlacementTarget::FaceCenter=>"Face Center",
            };
            painter.text(rect.left_bottom()+Vec2::new(8.,-12.),egui::Align2::LEFT_BOTTOM,self.locale.text(label),
                egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::SELECTION_PREVIEW_HIGHLIGHT);
            return;
        }
        let frame=if let Some(active)=captured {
            // Frozen press axes keep the ring and axis solver visually
            // stable during capture. Move follows the candidate origin.
            let Ok(origin)=pose.origin() else {return;};
            active.drag.frame().with_pivot(origin)
        } else {
            let Ok(frame)=edit.frame(pose) else {return;};
            frame
        };
        // Rotation rings retain the press basis, while the small marker
        // shows the actual candidate orientation in every drawn slot.
        if edit.mode==maxcraft_viewport::GizmoMode::Rotate {
            let mut display=reference;
            display.set_working_frame(pose);
            display.show_pivot=true;
            let _=display.paint_real_pivot(painter,rect,self.locale,camera);
        }
        if let Ok(Some(gizmo))=maxcraft_viewport::project_gizmo(camera,frame,edit.mode,crate::viewport_move::pixels(size)) {
            let active=captured.filter(|active|active.index==index);
            crate::viewport_move::paint(painter,rect,&gizmo,active.map(|active|active.drag.handle),active.and_then(|active|active.drag.angle()),None,edit.mode);
        }
        painter.text(rect.left_bottom()+Vec2::new(8.,-12.),egui::Align2::LEFT_BOTTOM,self.locale.text("Edit Working Pivot"),
            egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::SELECTION_PREVIEW_HIGHLIGHT);
    }

    fn draw_view(&mut self, ui: &mut egui::Ui, rect: Rect, index: usize) {
        self.sync_pick_session();
        if self.sync_selection_center() {ui.ctx().request_repaint();}
        let locale = self.locale;
        let samples = self.explorer.is_samples();
        let working = !samples && self.working_edit.is_some();
        let screen_mode = self.views[index].screen_mode;
        let mode = if screen_mode && self.navigation_mode == Mode::None { Mode::Pan } else { self.navigation_mode };
        let enabled = self.views[index].display.enabled;
        let interactive = enabled && !self.real_edit.is_open() && !self.viewport_configuration.is_open() && !self.dialogs.is_open() && !self.type_in.is_open() && !self.operations.is_open() && self.object_dialog.is_none()
            && !self.profile_manager_open && !self.quad.is_open() && !self.search.open
            && !ui.ctx().memory(|memory| memory.any_popup_open());
        let tools = self.toolbar.selection_tools();
        let pivot_edit = self.active_pivot_edit();
        let region_kind = RealRegionKind::from_key(tools.region_key());
        let fence_mode = !samples && mode == Mode::None && tools.region_key() == "Fence Selection Region";
        let paint_mode = !samples && mode == Mode::None && tools.region_key() == "Paint Selection Region";
        let lasso_mode = !samples && mode == Mode::None && tools.region_key() == "Lasso Selection Region";
        let region_enabled = !working && !samples && interactive && mode == Mode::None
            && region_kind.is_some()
            && matches!(tools.mode_key(), "Select" | "Move" | "Rotate" | "Scale")
            && !self.real_selection.is_open() && !self.wheel_open && !self.docking.dragging()
            && !self.scene_adapter.state().selection_locked() && self.views[index].visual.visible(0);
        let fence_enabled = !working && fence_mode && interactive
            && matches!(tools.mode_key(), "Select" | "Move" | "Rotate" | "Scale")
            && !self.real_selection.is_open() && !self.wheel_open && !self.docking.dragging()
            && !self.scene_adapter.state().selection_locked() && self.views[index].visual.visible(0);
        let lasso_enabled = !working && (lasso_mode || paint_mode) && interactive
            && matches!(tools.mode_key(), "Select" | "Move" | "Rotate" | "Scale")
            && !self.real_selection.is_open() && !self.wheel_open && !self.docking.dragging()
            && !self.scene_adapter.state().selection_locked() && self.views[index].visual.visible(0);
        let (gizmo_preference,gizmo_size) = self.dialogs.customization().gizmo_preferences();
        let gizmo_mode = match tools.mode_key() {
            "Move" => Some(maxcraft_viewport::GizmoMode::Move),
            "Rotate" => Some(maxcraft_viewport::GizmoMode::Rotate),
            "Scale" => Some(maxcraft_viewport::GizmoMode::Scale),
            _ => None,
        };
        let reference_settings=self.dialogs.reference_settings();
        let pick_mode = !working && !samples && self.picking_reference && tools.coordinates==crate::real_reference::PICK
            && !reference_settings.use_pivot;
        let reference_source=(tools.coordinates,reference_settings,self.picked_reference);
        let move_enabled = !working && !pick_mode && !samples && interactive && mode == Mode::None && !screen_mode
            && !matches!((pivot_edit,gizmo_mode),
                (Some(maxcraft_scene::PivotEdit::PivotOnly),Some(maxcraft_viewport::GizmoMode::Scale))
                | (Some(maxcraft_scene::PivotEdit::HierarchyOnly),Some(maxcraft_viewport::GizmoMode::Move)))
            && gizmo_mode.is_some() && gizmo_preference && self.views[index].selection.gizmo
            && !self.real_selection.is_open() && !self.wheel_open && !self.docking.dragging()
            && self.views[index].visual.visible(0);
        let response = ui.interact(rect, ui.id().with(("viewport", index)),
            if interactive && (mode != Mode::None || region_enabled || lasso_enabled || move_enabled || working) { egui::Sense::click_and_drag() } else { egui::Sense::click() });
        let extent = rect.width().min(rect.height()).max(1.0);
        if interactive && response.hovered() {
            let (scroll, pinch) = ui.input(|input| (input.raw_scroll_delta.y, input.zoom_delta()));
            let scroll = if scroll == 0.0 && pinch.is_finite() && pinch > 0.0 && pinch != 1.0 {
                pinch.ln() / theme::VIEW_ZOOM_SENSITIVITY
            } else { scroll };
            if scroll != 0.0 {
                self.viewport_fit_status = None;
                self.active_view = index;
                let mut candidate = self.views[index];
                let delta = Vec2::new(0.0, -scroll);
                if samples {
                    let pose = if screen_mode { &mut candidate.screen_pose } else { &mut candidate.pose };
                    pose.adjust(Mode::Zoom, delta, extent);
                } else if let Ok(view) = crate::real_viewport::navigate(candidate, Mode::Zoom, delta, rect) {
                    candidate = view;
                }
                if candidate != self.views[index] {
                    self.record_view(index);
                    self.views[index] = candidate;
                }
            }
        }
        if interactive && mode != Mode::None {
            let response = response.clone().on_hover_cursor(egui::CursorIcon::Grab);
            if response.drag_started_by(egui::PointerButton::Primary) {
                self.viewport_fit_status = None;
                self.active_view = index;
                if mode == Mode::ZoomRegion {
                    self.region_start = response.interact_pointer_pos().map(|pos| pos - ui.input(|input| input.pointer.delta()));
                } else {
                    for slot in 0..4 {
                        if self.views[slot].display.enabled && (mode == Mode::ZoomAll || slot == index) { self.record_view(slot); }
                    }
                }
            }
            if mode != Mode::ZoomRegion && response.dragged_by(egui::PointerButton::Primary) {
                let delta = ui.input(|input| input.pointer.delta());
                for slot in 0..4 {
                    if self.views[slot].display.enabled && (mode == Mode::ZoomAll || slot == index) {
                        if !samples {
                            if let Ok(candidate) = crate::real_viewport::navigate(self.views[slot], mode, delta, rect) {
                                self.views[slot] = candidate;
                            }
                            continue;
                        }
                        if matches!(mode, Mode::Orbit | Mode::OrbitHorizontal | Mode::OrbitVertical)
                            && !matches!(self.views[slot].kind, ViewKind::Perspective | ViewKind::Orthographic) {
                            self.views[slot].set_kind(ViewKind::Orthographic);
                        }
                        let view = &mut self.views[slot];
                        let pose = if view.screen_mode && matches!(mode, Mode::Pan | Mode::Zoom | Mode::ZoomAll) {
                            &mut view.screen_pose
                        } else { &mut view.pose };
                        pose.adjust(mode, delta, extent);
                    }
                }
            }
            if mode == Mode::ZoomRegion && response.drag_stopped_by(egui::PointerButton::Primary) {
                if let (Some(start), Some(end)) = (self.region_start.take(), ui.input(|input| input.pointer.latest_pos())) {
                    let region = Rect::from_two_pos(start, end).intersect(rect);
                    if region.width() > theme::VIEW_REGION_MIN && region.height() > theme::VIEW_REGION_MIN {
                        let mut candidate = self.views[index];
                        if samples {
                            let pose = if screen_mode { &mut candidate.screen_pose } else { &mut candidate.pose };
                            pose.zoom_region(rect, region);
                        } else if let Ok(view) = crate::real_viewport::zoom_region(candidate, rect, region) {
                            candidate = view;
                        }
                        if candidate != self.views[index] {
                            self.record_view(index);
                            self.views[index] = candidate;
                        }
                    }
                }
            }
        }
        // A region is a distinct drag, captured only in the initiating slot.
        // Changes to the camera, document, toolbar or layout cancel it.
        let modifiers = ui.input(|input| input.modifiers);
        let quiet = ui.input(|input| input.raw_scroll_delta == Vec2::ZERO && input.zoom_delta() == 1.0
            && !input.key_pressed(egui::Key::Escape));
        let selection_mode = crate::scene_selection::viewport_click_mode(modifiers);
        // A transform handle owns a plain primary gesture before region picking.
        // Modified gestures keep their existing selection semantics.
        let plain = modifiers == egui::Modifiers::NONE;
        let move_camera = if move_enabled {
            crate::real_viewport::viewport_size(rect).and_then(|size| crate::real_viewport::camera_for(self.views[index],size)).ok()
        } else { None };
        let move_targets = if move_enabled {
            move_camera.zip(gizmo_mode).map_or_else(Vec::new,|(camera,mode)| {
                crate::viewport_move::Target::group(self.scene_adapter.state(),mode,pivot_edit,reference_source,
                    (self.views[index].kind,camera),tools.center).unwrap_or_default()
            })
        } else {Vec::new()};
        let squash = tools.scale == 2;
        let pixels = crate::viewport_move::pixels(gizmo_size);
        let move_gizmos = move_camera.zip(gizmo_mode).map_or_else(Vec::new,|(camera,mode)| {
            crate::viewport_move::project_group(&move_targets,self.scene_adapter.state(),camera,mode,pixels,squash,[1.;3])
        });
        let handle_at = |point: Pos2| {
            if !plain || !self.viewport_pick_allowed(index,rect,point,modifiers) { return None; }
            let local = crate::viewport_move::local(rect,point).ok()?;
            crate::viewport_move::group_hit(&move_gizmos,local,f64::from(theme::GIZMO_PREVIEW_HIT))
        };
        let hover_handle = if response.hovered() {
            ui.input(|input| input.pointer.hover_pos()).and_then(handle_at)
        } else { None };
        let press = if response.drag_started_by(egui::PointerButton::Primary) {
            ui.input(|input| input.pointer.press_origin())
        } else if response.clicked_by(egui::PointerButton::Primary) {
            ui.input(|input| input.pointer.press_origin()).or_else(||response.interact_pointer_pos())
        } else { None };
        let gizmo_press = press.and_then(handle_at);
        let constraint = self.views[index].selection.axis;
        // An explicit constraint enables direct dragging of the currently
        // selected surface. Empty space and other objects keep region
        // selection; modified gestures keep their existing meaning.
        let direct_handle = if gizmo_press.is_none() && plain && move_enabled && quiet
            && self.real_move.is_none() && response.drag_started_by(egui::PointerButton::Primary)
        {
            press.and_then(|point| {
                if !self.viewport_pick_allowed(index,rect,point,modifiers) {return None;}
                let handle=crate::viewport_constraints::handle(constraint,gizmo_mode?)?;
                let hit=crate::real_viewport::pick_transform_surface(self.scene_adapter.state(),self.views[index],rect,point).ok()?;
                match hit {
                    crate::real_viewport::PointPick::Hit(id) => crate::viewport_move::group_surface(&move_gizmos,self.scene_adapter.state(),id,handle),
                    _ => None,
                }
            })
        } else {None};
        let press_handle=gizmo_press.or(direct_handle);
        let move_claimed = working || pick_mode || self.real_move.is_some() || press_handle.is_some();
        if pick_mode && interactive && quiet && plain && response.clicked_by(egui::PointerButton::Primary) {
            if let Some(point)=response.interact_pointer_pos().filter(|&point|self.viewport_pick_allowed(index,rect,point,modifiers)) {
                if let Ok(crate::real_viewport::PointPick::Hit(id))=crate::real_viewport::pick_transform_surface(
                    self.scene_adapter.state(),self.views[index],rect,point)
                {
                    if self.choose_pick_reference(id) {
                        self.active_view=index;
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
        let pointer_lost = ui.input(|input| input.events.iter().any(|event| matches!(event,egui::Event::PointerGone))
            || input.pointer.button_pressed(egui::PointerButton::Secondary));
        // Working Pivot has a separate capture and never calls the
        // document transform/selection commit paths.
        if working {
            let can_edit=interactive && quiet && plain && !pointer_lost && mode==Mode::None
                && !screen_mode && !self.wheel_open && !self.docking.dragging();
            if self.working_edit.is_some_and(|edit|edit.placement) {
                self.interact_working_place(ui,&response,rect,index,can_edit);
            } else {
                self.interact_working_pivot(ui,&response,rect,index,can_edit && gizmo_preference && self.views[index].selection.gizmo,gizmo_size);
            }
        }
        if self.real_move.as_ref().is_some_and(|active| active.index == index
            && (!move_enabled || !quiet || !plain || pointer_lost || active.rect != rect
                || active.view != self.views[index] || active.revision != self.scene_adapter.revision()
                || active.tools != tools || active.size != gizmo_size
                || active.reference != reference_settings || active.picked != self.picked_reference
                || active.drag.edit() != pivot_edit))
        {
            self.real_move = None;
            ui.ctx().request_repaint();
        }
        if move_enabled && quiet && plain && !pointer_lost && self.real_move.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
        {
            let captured=press_handle.and_then(|(id,handle)|move_gizmos.iter().find(|(target,_)|target.id==id)
                .map(|(target,gizmo)|(*target,gizmo,handle)));
            if let (Some(camera),Some(point),Some((target,gizmo,handle))) = (move_camera,press,captured) {
                if let Ok(Some(drag)) = crate::viewport_move::local(rect,point)
                    .and_then(|start| {
                        match gizmo_mode {
                            Some(maxcraft_viewport::GizmoMode::Rotate) =>
                                crate::viewport_move::Drag::new_rotation(target,camera,handle,start,gizmo,pixels),
                            Some(maxcraft_viewport::GizmoMode::Scale) =>
                                crate::viewport_move::Drag::new_scale(target,camera,handle,start,gizmo,pixels,squash),
                            _ => crate::viewport_move::Drag::new(target,camera,handle,start),
                        }
                    })
                {
                    self.active_view = index;
                    // Explicit gizmo use overrides the prior constraint.
                    // A direct planar rotation retains its plane selection.
                    if gizmo_press.is_some() {
                        self.views[index].selection.axis=crate::viewport_constraints::from_handle(handle);
                    }
                    self.viewport_fit_status = None;
                    self.real_edit.clear_message();
                    self.real_selection.clear_error();
                    self.real_region_drag = None;
                    self.real_fence = None;
                    self.real_lasso = None;
                    for cache in &mut self.shaded_cache { cache.clear(); }
                    self.real_move = Some(RealMove {
                        index,rect,view:self.views[index],revision:self.scene_adapter.revision(),tools,size:gizmo_size,
                        reference:reference_settings,picked:self.picked_reference,drag:drag.with_group(move_targets),
                    });
                }
            }
        }
        if let Some((_,handle))=gizmo_press.filter(|_|quiet && plain && self.real_move.is_none()
            && response.clicked_by(egui::PointerButton::Primary))
        {
            self.active_view=index;
            self.views[index].selection.axis=crate::viewport_constraints::from_handle(handle);
        }
        // Capture the release event's own endpoint, not later hover motion
        // in the same frame. A lost pointer without release cannot commit.
        let release = ui.input(|input| input.events.iter().rev().find_map(|event| match event {
            egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed:false,..} => Some(*pos),
            _ => None,
        }));
        if let Some(active) = self.real_move.as_mut().filter(|active|active.index == index) {
            if active.drag.is_rotation() {
                // Capture intermediate pointer events, not just the frame's
                // final position. Ignore hover before the primary press and
                // stop at the physical release, as for the region tools.
                let samples_ok = ui.input(|input| {
                    let first = input.events.iter().rposition(|event| matches!(event,
                        egui::Event::PointerButton {button:egui::PointerButton::Primary,pressed:true,..}))
                        .map_or(0,|i|i+1);
                    for event in &input.events[first..] {
                        match event {
                            egui::Event::PointerMoved(point) => {
                                if crate::viewport_move::local(rect,*point).and_then(|end|active.drag.sample_rotation(end)).is_err() {
                                    return false;
                                }
                            }
                            egui::Event::PointerButton {button:egui::PointerButton::Primary,pressed:false,..} => break,
                            egui::Event::PointerGone => return false,
                            _ => {}
                        }
                    }
                    true
                });
                if !samples_ok { active.drag.invalidate(); }
            }
            let end = release.or_else(||ui.input(|input| input.pointer.latest_pos()));
            if let Some(point) = end.filter(|&point|rect.contains(point)) {
                if crate::viewport_move::local(rect,point).and_then(|end|active.drag.update(self.scene_adapter.state(),end)).is_err() {
                    active.drag.invalidate();
                }
            } else {
                active.drag.invalidate();
            }
            ui.ctx().request_repaint();
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && self.real_move.as_ref().is_some_and(|active|active.index == index)
        {
            if let Some(active) = self.real_move.take().filter(|_|release.is_some()) {
                if let Some(operations)=active.drag.root_operations() {
                    self.real_edit.commit_viewport_root_transforms(&mut self.scene_adapter,operations);
                } else if let Some(displacement) = active.drag.selection_displacement() {
                    self.real_edit.commit_viewport_selection_move(&mut self.scene_adapter,displacement);
                } else if let Some((axis,radians,center)) = active.drag.selection_rotation() {
                    self.real_edit.commit_viewport_selection_rotate(&mut self.scene_adapter,axis,radians,center);
                } else if let Some(scale) = active.drag.selection_scale() {
                    self.real_edit.commit_viewport_selection_scale(&mut self.scene_adapter,scale);
                } else if let Some((id,transform)) = active.drag.candidate() {
                    let mode = match gizmo_mode {
                        Some(maxcraft_viewport::GizmoMode::Rotate) => crate::viewport_precision::TransformMode::Rotate,
                        Some(maxcraft_viewport::GizmoMode::Scale) => crate::viewport_precision::TransformMode::Scale,
                        _ => crate::viewport_precision::TransformMode::Move,
                    };
                    self.real_edit.commit_viewport_transform(&mut self.scene_adapter,id,transform,mode,active.drag.edit());
                }
            }
        }
        if self.real_move.as_ref().is_some_and(|active|active.index == index)
            && !ui.input(|input|input.pointer.primary_down())
        {
            self.real_move = None;
        }
        if self.real_region_drag.is_some_and(|drag| drag.index == index
            && (!region_enabled || !quiet || selection_mode.is_none() || drag.rect != rect
                || Some(drag.kind) != region_kind || drag.view != self.views[index] || drag.crossing != tools.crossing
                || drag.revision != self.scene_adapter.revision()))
        {
            self.real_region_drag = None;
        }
        if !move_claimed && region_enabled && quiet && selection_mode.is_some() && response.drag_started_by(egui::PointerButton::Primary) {
            if let (Some(kind), Some(start)) = (region_kind, ui.input(|input| input.pointer.press_origin()).filter(|&p| {
                self.viewport_pick_allowed(index, rect, p, modifiers)
            })) {
                self.active_view = index;
                self.real_region_drag = Some(RealRegionDrag {
                    index, start, rect, kind, view: self.views[index], crossing: tools.crossing,
                    revision: self.scene_adapter.revision(),
                });
            }
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && self.real_region_drag.is_some_and(|drag| drag.index == index)
        {
            if let (Some(drag), Some(end), Some(selection_mode)) = (
                self.real_region_drag.take(), ui.input(|input| input.pointer.latest_pos()), selection_mode,
            ) {
                let region = drag.kind.area(drag.start, end, rect);
                let large_enough = match region {
                    crate::real_viewport::RegionArea::Rectangle(region) => region.width() > theme::VIEW_REGION_MIN && region.height() > theme::VIEW_REGION_MIN,
                    crate::real_viewport::RegionArea::Circle { radius, .. } => radius.is_finite() && radius > theme::VIEW_REGION_MIN,
                    crate::real_viewport::RegionArea::Polygon(_) | crate::real_viewport::RegionArea::Brush { .. } => false,
                };
                if large_enough {
                    self.pick_viewport_region(index, rect, region, drag.crossing, selection_mode);
                    ui.ctx().request_repaint();
                }
            }
        }
        if self.real_region_drag.is_some_and(|drag| drag.index == index)
            && !ui.input(|input| input.pointer.primary_down())
        {
            self.real_region_drag = None;
        }
        // Lasso and Paint sample the originating slot only. The final endpoint is
        // sampled on release, even if it is outside the viewport.
        if self.real_lasso.as_ref().is_some_and(|lasso| lasso.index == index
            && (!lasso_enabled || !quiet || selection_mode.is_none() || lasso.rect != rect || lasso.paint != paint_mode
                || lasso.view != self.views[index] || lasso.crossing != tools.crossing
                || lasso.revision != self.scene_adapter.revision() || response.secondary_clicked()
                || (lasso.paint && ui.input(|input| input.pointer.button_pressed(egui::PointerButton::Secondary)))))
        {
            self.real_lasso = None;
        }
        if !move_claimed && lasso_enabled && quiet && selection_mode.is_some() && response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(start) = ui.input(|input| input.pointer.press_origin()).filter(|&p| {
                self.viewport_pick_allowed(index, rect, p, modifiers)
            }) {
                self.active_view = index;
                self.real_lasso = Some(RealLasso {
                    index, rect, view: self.views[index], crossing: tools.crossing,
                    revision: self.scene_adapter.revision(), paint: paint_mode,
                    trace: crate::viewport_lasso::Trace::new(rect,start),
                });
            }
        }
        if let Some(lasso) = self.real_lasso.as_mut().filter(|lasso| lasso.index == index) {
            let accepted = ui.input(|input| {
                // Preserve intermediate pointer events in a single frame
                // instead of sampling only the last position.
                // Ignore hover events before the initiating press and
                // events after its release within the same input frame.
                let first = input.events.iter().rposition(|event| matches!(event,
                    egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: true, .. }))
                    .map_or(0, |i| i + 1);
                for event in &input.events[first..] {
                    match event {
                        egui::Event::PointerMoved(point) => {
                            if !lasso.trace.push(*point) { return false; }
                        }
                        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, .. } => {
                            return lasso.trace.push(*pos);
                        }
                        egui::Event::PointerGone => return false,
                        _ => {}
                    }
                }
                input.pointer.latest_pos().is_none_or(|point| lasso.trace.push(point))
            });
            if !accepted {
                self.real_lasso = None;
                self.viewport_fit_status = Some("Viewport selection unavailable");
            }
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && self.real_lasso.as_ref().is_some_and(|lasso| lasso.index == index)
        {
            if let (Some(lasso), Some(selection_mode)) = (self.real_lasso.take(), selection_mode) {
                if lasso.paint {
                    // An open continuous brush path; never close or simplify it as a polygon.
                    let area = crate::real_viewport::RegionArea::Brush {
                        points: lasso.trace.points(), radius: theme::GIZMO_PREVIEW_HIT,
                    };
                    self.pick_viewport_region(index, rect, area, lasso.crossing, selection_mode);
                } else if let Some(points) = lasso.trace.finish() {
                    self.pick_viewport_region(index, rect, crate::real_viewport::RegionArea::Polygon(&points), lasso.crossing, selection_mode);
                }
                ui.ctx().request_repaint();
            }
        }
        if self.real_lasso.as_ref().is_some_and(|lasso| lasso.index == index)
            && !ui.input(|input| input.pointer.primary_down())
        {
            self.real_lasso = None;
        }
        // Fence owns primary clicks in its mode, including double-clicks.
        // Cancel on context changes or secondary clicks; another slot starts fresh.
        if self.real_fence.as_ref().is_some_and(|fence| fence.index == index
            && (!fence_enabled || !quiet || selection_mode.is_none() || fence.rect != rect
                || fence.view != self.views[index] || fence.crossing != tools.crossing
                || fence.revision != self.scene_adapter.revision() || response.secondary_clicked()))
        {
            self.real_fence = None;
        }
        if !move_claimed && fence_enabled && quiet && response.clicked_by(egui::PointerButton::Primary) {
            if let (Some(selection_mode), Some(point)) = (selection_mode, response.interact_pointer_pos().filter(|&p| self.viewport_pick_allowed(index, rect, p, modifiers))) {
                self.active_view = index;
                self.fence_click(index, rect, point, response.double_clicked(), selection_mode);
                ui.ctx().request_repaint();
            } else {
                self.real_fence = None;
            }
        }
        // A stationary Paint dab uses the same disk query as a stroke.
        if !move_claimed && paint_mode && lasso_enabled && quiet && response.clicked_by(egui::PointerButton::Primary) {
            if let (Some(selection_mode), Some(point)) = (selection_mode, response.interact_pointer_pos().filter(|&p| self.viewport_pick_allowed(index, rect, p, modifiers))) {
                self.active_view = index;
                let points = [point];
                let area = crate::real_viewport::RegionArea::Brush { points: &points, radius: theme::GIZMO_PREVIEW_HIT };
                self.pick_viewport_region(index, rect, area, tools.crossing, selection_mode);
                ui.ctx().request_repaint();
            }
        }
        // A click is a completed primary press/release, not a pointer
        // motion, drag, scroll or secondary/quad-menu interaction.
        if !move_claimed && !fence_mode && !paint_mode && interactive && mode == Mode::None && response.clicked_by(egui::PointerButton::Primary)
            && (!response.double_clicked() || modifiers != egui::Modifiers::NONE)
        {
            if let (Some(selection_mode), Some(point)) = (
                crate::scene_selection::viewport_click_mode(modifiers),
                response.interact_pointer_pos().filter(|&point| {
                    self.viewport_pick_allowed(index, rect, point, modifiers)
                        && ui.input(|input| input.raw_scroll_delta == Vec2::ZERO && input.zoom_delta() == 1.0)
                }),
            ) {
                self.pick_viewport_point(index, rect, point, selection_mode);
                ui.ctx().request_repaint();
            }
        }
        if !self.operations.is_open() && self.object_dialog.is_none() && !self.quad.is_open() && response.clicked() { self.active_view = index; }
        // Modified real point clicks never trigger viewport maximization.
        if enabled && !self.operations.is_open() && self.object_dialog.is_none() && !self.quad.is_open() && response.double_clicked()
            && !move_claimed && !fence_mode && !paint_mode && (samples || mode != Mode::None || modifiers == egui::Modifiers::NONE)
        {
            self.active_view = index;
            self.maximized = !self.maximized;
        }
        let painter = ui.painter_at(rect);
        let kind = self.views[index].kind;
        let display = self.views[index].display;
        let screen = if screen_mode { self.views[index].screen_pose } else { Pose::default() };
        let preview_pose = self.views[index].pose.with_screen(screen);
        let reference = self.dialogs.reference_settings();
        let grid_settings = self.dialogs.grid_settings();
        display.paint_background(&painter, rect, kind == ViewKind::Perspective);
        if display.uses_image() {
            if let Some(id) = display.image {
                self.viewport_images.paint(ui.ctx(), &painter, rect, id, (display.image_fit, screen), locale);
            }
        }
        if enabled && !self.explorer.is_samples() {
            if self.sync_selection_center() {ui.ctx().request_repaint();}
            let tools=self.toolbar.selection_tools();
            let captured=self.real_move.as_ref().filter(|active|active.revision == self.scene_adapter.revision());
            let preview=captured.and_then(|active|active.drag.preview());
            if let Some((scene,key)) = preview {
                crate::real_viewport::paint_snapshot(&painter,rect,locale,self.views[index],
                    (scene,self.scene_adapter.revision(),Some(key)),(grid_settings,reference),&mut self.shaded_cache[index]);
            } else {
                crate::real_viewport::paint(&painter, rect, locale, self.views[index],
                    &self.scene_adapter, (grid_settings,reference), &mut self.shaded_cache[index]);
            }
            if let (Some(camera),Some(mode)) = (move_camera,gizmo_mode) {
                // All real views use the same detached candidate; the
                // initiating slot alone highlights the captured handle.
                let visible = preview.map_or(self.scene_adapter.state(),|(scene,_)|scene);
                let targets=if let Some(active)=captured {
                    let group=active.drag.group_targets(visible,mode);
                    if group.is_empty() {
                        crate::viewport_move::Target::for_mode(visible,mode).ok().flatten()
                            .map(|target|target.with_edit(pivot_edit).with_frozen_frame(active.drag.frame(),mode))
                            .into_iter().collect()
                    } else {group}
                } else {
                    crate::viewport_move::Target::group(visible,mode,pivot_edit,reference_source,(kind,camera),tools.center)
                        .unwrap_or_default()
                };
                let factors=captured.and_then(|active|active.drag.scale_factors()).unwrap_or([1.;3]);
                let gizmos=crate::viewport_move::project_group(&targets,self.scene_adapter.state(),camera,mode,pixels,squash,factors);
                for (target,gizmo) in gizmos {
                    let active=captured.filter(|active|active.index==index && active.drag.target_id()==target.id);
                    let hover=hover_handle.filter(|(id,_)|*id==target.id).map(|(_,handle)|handle);
                    let handle=active.map(|active|active.drag.handle).or(hover)
                        .or_else(||crate::viewport_constraints::handle(self.views[index].selection.axis,mode));
                    let angle=active.and_then(|active|active.drag.angle());
                    let scale=active.and_then(|active|active.drag.scale_factors());
                    crate::viewport_move::paint(&painter,rect,&gizmo,handle,angle,scale,mode);
                }
            }
        } else {
            self.shaded_cache[index].clear();
        }
        // Keep the active special mode visible even when the current
        // transform tool is intentionally unavailable for that mode.
        if let Some(edit) = pivot_edit.filter(|_| enabled && self.active_view == index) {
            let ink = theme::viewport_contrast_ink(theme::VIEW_OVERLAY_BACKING);
            let label = locale.text(crate::pivot_tools::label(edit));
            let font = egui::FontId::proportional(theme::SMALL_TEXT_SIZE);
            let galley = painter.layout_no_wrap(label.to_owned(),font,ink);
            let pos = rect.left_bottom() + Vec2::new(8.0,-galley.size().y-12.0);
            painter.rect_filled(Rect::from_min_size(pos-Vec2::splat(3.0),galley.size()+Vec2::splat(6.0)),0.0,theme::VIEW_OVERLAY_BACKING);
            painter.galley(pos,galley,ink);
        }
        if enabled && self.explorer.is_samples() && self.views[index].grid && rect.width() > 40.0 && rect.height() > 40.0 {
            crate::viewport_preview::draw_grid(&painter, rect, kind.preview_index(), preview_pose, display.grid_color(), (grid_settings,reference));
        }
        if enabled && self.explorer.is_samples() && self.views[index].visual.show_sample && !self.views[index].selection.sample {
            crate::viewport_styles::viewport_sample(&painter, rect, locale, self.views[index].shading, self.views[index].visual);
        }
        // The visibility preference is retained, but sample geometry is only
        // evaluated in its explicit mode (Sample::show can prune selection).
        if enabled && self.explorer.is_samples() && self.views[index].selection.sample {
            let tools = self.toolbar.tools_for_count(self.selection_samples[index].selected_count() as usize);
            let (gizmo_enabled, gizmo_size) = self.dialogs.customization().gizmo_preferences();
            let settings = &mut self.views[index].selection;
            let precision = crate::viewport_precision::Record::new(self.dialogs.grid_settings(), self.toolbar.snap_tools());
            let sample = &mut self.selection_samples[index];
            if sample.show(ui, rect, locale, settings, tools, crate::viewport_selection::Interaction { gizmo: (gizmo_enabled, gizmo_size), interactive: interactive && mode == Mode::None && !self.wheel_open, index, precision, reference }) {
                self.active_view = index;
            }
        } else {
            self.selection_samples[index].cancel();
        }
        if enabled && working {
            self.paint_working_edit(&painter,rect,index,gizmo_size);
        }
        if enabled && !working && self.active_view == index {
            if !samples {
                if reference.use_pivot || reference.show_pivot {
                    let _ = crate::real_viewport::viewport_size(rect)
                        .and_then(|size|crate::real_viewport::camera_for(self.views[index],size))
                        .and_then(|view|reference.paint_real_pivot(&painter,rect,locale,view));
                }
            } else if !self.views[index].selection.sample {
                reference.paint_pivot(&painter,rect,locale);
            }
        }
        if enabled && display.safe_frames {
            crate::viewport_display::paint_safe_frames(&painter, rect);
        }
        if !enabled {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER,
                locale.text("Viewport Disabled"), egui::FontId::proportional(theme::VIEW_LABEL_SIZE),
                theme::SAFE_FRAME_COLOR);
        }
        let border = if self.active_view != index {
            theme::INACTIVE_BORDER
        } else if self.auto_key || self.set_key {
            theme::KEY_ACTIVE_BORDER
        } else {
            theme::ACTIVE_BORDER
        };
        painter.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(theme::VIEW_BORDER, border), egui::StrokeKind::Inside);
        if enabled && self.views[index].axes {
            crate::viewport_preview::draw_axes(&painter, rect, kind.preview_index());
        }
        if let (true, Some(point)) = (
            enabled && !self.viewport_configuration.is_open() && !self.dialogs.is_open() && !self.type_in.is_open() && !self.operations.is_open() && self.object_dialog.is_none() && !self.quad.is_open() && !self.search.open && response.secondary_clicked(),
            response.interact_pointer_pos(),
        ) {
            let below_labels = point.y > rect.top() + theme::VIEW_MENU_HEIGHT;
            let cube_hit = self.cube_visibility.visible(self.active_view == index)
                && viewport_controls::cube_bounds(rect).contains(point);
            if below_labels && !cube_hit {
                self.active_view = index;
                self.quad.open(point, index, ui.input(|input| input.modifiers));
            }
        }
        // Detached child: overlay widgets must not advance or resize the central layout.
        let menu_bounds = Rect::from_min_max(
            rect.left_top() + Vec2::new(theme::VIEW_MENU_INSET, theme::VIEW_MENU_INSET),
            Pos2::new(rect.right() - theme::VIEW_MENU_INSET, rect.top() + theme::VIEW_MENU_HEIGHT),
        );
        if menu_bounds.width() > 0.0 && menu_bounds.height() > 0.0 {
            let mut overlay = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("viewport_labels", index))
                    .max_rect(menu_bounds)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            overlay.set_clip_rect(rect.intersect(ui.clip_rect()));
            overlay.add_enabled_ui(!self.operations.is_open() && self.object_dialog.is_none(),|ui|self.viewport_menus(ui,index));
        }
        if enabled && self.cube_visibility.visible(self.active_view == index) {
            if self.operations.is_open() || self.object_dialog.is_some() {
                let mut preview = self.views[index];
                let _ = viewport_controls::orientation_cube(ui,rect,index,locale,&mut preview,!samples);
            } else {
                let (activated,record) = viewport_controls::orientation_cube(ui,rect,index,locale,&mut self.views[index],!samples);
                if activated { self.active_view=index; }
                if let Some(before)=record { self.view_history[index].record(before); }
            }
        }
        if enabled && self.active_view == index {
            let label = if screen_mode && self.navigation_mode == Mode::None { "2D Pan Zoom Mode" } else { mode.label() };
            if !label.is_empty() {
                painter.text(rect.left_bottom() + Vec2::new(theme::VIEW_MENU_INSET, -theme::NAV_BUTTON_SIZE * 2.5),
                    egui::Align2::LEFT_BOTTOM, locale.text(label), egui::FontId::proportional(theme::VIEW_LABEL_SIZE), theme::SAFE_FRAME_COLOR);
            }
            if self.wheel_open {
                if let Some(action) = crate::viewport_tools::wheel(ui, rect, index, locale, mode, kind == ViewKind::Perspective) {
                    if action == "Close" { self.wheel_open = false; } else { self.dispatch(action); }
                }
            }
        }
        // The timestamp is an explicit UI preview, not evaluated animation.
        // Paint it without touching the camera, selection, grid or overlay menus.
        if enabled && self.playing {
            let time = self.dialogs.preview_time();
            let value = self.dialogs.time_display().format(self.preview_view_times.frame(index), time.rate);
            let label = format!("{} · {}: {}", locale.text("Preview"), locale.text("Frame"), value);
            let background = theme::VIEW_OVERLAY_BACKING;
            let ink = theme::viewport_contrast_ink(background);
            let galley = painter.layout_no_wrap(label, egui::FontId::proportional(theme::VIEW_LABEL_SIZE), ink);
            let size = galley.size() + Vec2::splat(2.0 * theme::VIEW_MENU_INSET);
            if size.x + 2.0 * theme::VIEW_MENU_INSET <= rect.width()
                && size.y + 2.0 * theme::VIEW_MENU_INSET + theme::VIEW_MENU_HEIGHT <= rect.height()
            {
                let badge = Rect::from_min_size(rect.right_bottom() - size - Vec2::splat(theme::VIEW_MENU_INSET), size);
                painter.rect_filled(badge, 0.0, background);
                painter.galley(badge.min + Vec2::splat(theme::VIEW_MENU_INSET), galley, ink);
            }
        }
        if let Some(drag) = self.real_region_drag.filter(|drag| drag.index == index) {
            if let Some(end) = ui.input(|input| input.pointer.latest_pos()) {
                let stroke = Stroke::new(theme::VIEW_BORDER, theme::ACTIVE_BORDER);
                match drag.kind.area(drag.start, end, rect) {
                    crate::real_viewport::RegionArea::Rectangle(region) => {
                        painter.rect_stroke(region, 0.0, stroke, egui::StrokeKind::Inside);
                    }
                    crate::real_viewport::RegionArea::Circle { center, radius } => {
                        // Same radial geometry as the query; clip only the
                        // paint to the initiating viewport.
                        if radius.is_finite() { painter.circle_stroke(center, radius, stroke); }
                    }
                    crate::real_viewport::RegionArea::Polygon(_) | crate::real_viewport::RegionArea::Brush { .. } => {}
                }
            }
        }
        if let Some(lasso) = self.real_lasso.as_ref().filter(|lasso| lasso.index == index) {
            let points = lasso.trace.points();
            let stroke = Stroke::new(theme::VIEW_BORDER, theme::ACTIVE_BORDER);
            if lasso.paint {
                // Show the swept path and current circular brush, without a
                // closing segment. The painter already clips to this slot.
                if points.len() >= 2 {
                    painter.add(egui::Shape::line(points.to_vec(), Stroke::new(theme::GIZMO_PREVIEW_HIT*2.0,theme::SELECTION_PREVIEW_FILL)));
                }
                if let Some(&last) = points.last() {
                    painter.circle_stroke(last,theme::GIZMO_PREVIEW_HIT,stroke);
                }
            } else if points.len() >= 2 {
                painter.add(egui::Shape::line(points.to_vec(), stroke));
                if let (Some(&first), Some(&last)) = (points.first(), points.last()) {
                    painter.line_segment([last,first], stroke);
                }
            }
        }
        // Hover-only brush outline; overlays and blocked tools do not
        // advertise an available brush. Hover never changes selection.
        if paint_mode && lasso_enabled && response.hovered() && self.real_lasso.is_none() && !move_claimed && hover_handle.is_none() {
            if let Some(point) = ui.input(|input| input.pointer.hover_pos()).filter(|&p| self.viewport_pick_allowed(index,rect,p,modifiers)) {
                painter.circle_stroke(point,theme::GIZMO_PREVIEW_HIT,Stroke::new(theme::VIEW_BORDER,theme::ACTIVE_BORDER));
            }
        }
        if let Some(fence) = self.real_fence.as_ref().filter(|fence| fence.index == index) {
            let stroke = Stroke::new(theme::VIEW_BORDER, theme::ACTIVE_BORDER);
            if fence.points.len() >= 2 {
                painter.add(egui::Shape::line(fence.points.clone(), stroke));
            }
            for &point in &fence.points {
                painter.circle_filled(point, 3.0, theme::ACTIVE_BORDER);
            }
            if let (Some(&last), Some(cursor)) = (fence.points.last(), ui.input(|input| input.pointer.latest_pos()).filter(|&p| rect.contains(p))) {
                painter.line_segment([last,cursor], stroke);
            }
            painter.text(rect.center_bottom()-Vec2::new(0.0,theme::VIEW_MENU_INSET), egui::Align2::CENTER_BOTTOM,
                locale.text("Click to add vertices; double-click to close"), egui::FontId::proportional(theme::VIEW_LABEL_SIZE), theme::ACTIVE_BORDER);
        }
        if enabled && mode == Mode::ZoomRegion && self.active_view == index {
            if let (Some(start), Some(end)) = (self.region_start, ui.input(|input| input.pointer.latest_pos())) {
                painter.rect_stroke(Rect::from_two_pos(start, end).intersect(rect), 0.0,
                    Stroke::new(theme::VIEW_BORDER, theme::ACTIVE_BORDER), egui::StrokeKind::Inside);
            }
        }
    }

    fn playback_action(&mut self, key: &str) {
        let time = self.dialogs.preview_time();
        match key {
            "Go to Start" => self.frame = time.start,
            "Previous Frame" => self.frame = time.clamp(self.frame - 1),
            "Next Frame" => self.frame = time.clamp(self.frame + 1),
            "Go to End" => self.frame = time.end,
            "Play Animation" => {
                self.playing = !self.playing;
                self.last_playback_time = None;
                return;
            }
            _ => return,
        }
        self.playing = false;
        self.last_playback_time = None;
    }

    fn update_preview_playback(&mut self, ctx: &egui::Context) {
        if !self.playing {
            return;
        }
        let now = ctx.input(|input| input.time);
        let previous = *self.last_playback_time.get_or_insert(now);
        let time = self.dialogs.preview_time();
        let steps = time.elapsed_steps(now - previous);
        if steps > 0 {
            let (frame, playing) = time.advance(self.frame, steps);
            self.frame = frame;
            self.playing = playing;
            // Retain fractional frame time during real-time playback rather
            // than discarding it on every repaint. Bound catch-up after stalls.
            let next_time = if time.real_time && steps < 1000 {
                previous + f64::from(steps) / time.fps
            } else {
                now
            };
            self.last_playback_time = playing.then_some(next_time);
        }
        if self.playing {
            let remaining = (1.0 / time.fps - (now - self.last_playback_time.unwrap_or(now))).max(0.0);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        }
    }

    fn navigation(&mut self, ui: &mut egui::Ui) {
        let keys = viewport_controls::NAVIGATION;
        // Parent supplies a bounded right-to-left row, so reverse insertion
        // preserves the left-to-right control order without using a spacer.
        for key in keys.iter().rev() {
            let label = if *key == "Field of View" && self.views[self.active_view].kind != ViewKind::Perspective {
                "Zoom Region"
            } else { key };
            let selected = (*key == "Maximize Viewport" && self.maximized)
                || Mode::for_action(label).is_some_and(|mode| mode == self.navigation_mode);
            if crate::icons::button(ui, label, self.locale.text(label), selected, Vec2::splat(theme::NAV_BUTTON_SIZE)).clicked() {
                self.dispatch(label);
            }
        }
    }

}

impl Workspace {
    fn dock_handle(&mut self, ui: &mut egui::Ui, locale: Locale, panel: DockPanel) {
        let response = ui.add_enabled(
            !self.docking.locked(),
            egui::Label::new(locale.text("Drag to dock")).sense(egui::Sense::click_and_drag()),
        ).on_hover_cursor(egui::CursorIcon::Grab);
        if response.drag_started_by(egui::PointerButton::Primary) {
            self.docking.begin_drag(panel);
        }
    }

    fn docking_zones(&mut self, ctx: &egui::Context, region: Rect) {
        if !self.docking.dragging() {
            return;
        }
        let (escape, down, released, pointer) = ctx.input(|input| (
            input.key_pressed(egui::Key::Escape),
            input.pointer.primary_down(),
            input.pointer.primary_released(),
            input.pointer.interact_pos(),
        ));
        if escape || self.docking.locked() || (!down && !released) {
            self.docking.cancel_drag();
            return;
        }
        let edge = (region.width() * theme::DOCK_ZONE_FRACTION).clamp(0.0, theme::DOCK_ZONE_MAX_WIDTH);
        let left = Rect::from_min_max(region.min, Pos2::new(region.left() + edge, region.bottom()));
        let right = Rect::from_min_max(Pos2::new(region.right() - edge, region.top()), region.max);
        let vertical_edge = (region.height() * theme::DOCK_ZONE_FRACTION).clamp(0.0, theme::DOCK_ZONE_MAX_WIDTH);
        let top = Rect::from_min_max(Pos2::new(left.right(), region.top()), Pos2::new(right.left(), region.top() + vertical_edge));
        let bottom = Rect::from_min_max(Pos2::new(left.right(), region.bottom() - vertical_edge), Pos2::new(right.left(), region.bottom()));
        let target = pointer.filter(|p| region.contains(*p)).map(|p| {
            if left.contains(p) {
                Placement::Left
            } else if right.contains(p) {
                Placement::Right
            } else if top.contains(p) {
                Placement::Top
            } else if bottom.contains(p) {
                Placement::Bottom
            } else {
                Placement::Floating
            }
        });
        if released {
            if let Some(placement) = target {
                let mut visible = self.visibility();
                self.docking.finish_drag(placement, &mut visible);
                self.apply_visibility(visible);
            } else {
                self.docking.cancel_drag();
            }
            ctx.request_repaint();
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("dock_zones")));
        for (rect, placement, label) in [(left, Placement::Left, "Dock Left"), (right, Placement::Right, "Dock Right"), (top, Placement::Top, "Dock Top"), (bottom, Placement::Bottom, "Dock Bottom")] {
            let active = target == Some(placement);
            painter.rect_filled(rect, 0.0, theme::SELECTION.gamma_multiply(if active { 0.55 } else { 0.25 }));
            painter.rect_stroke(rect, 0.0, Stroke::new(theme::VIEW_BORDER, if active { theme::ACTIVE_BORDER } else { theme::SELECTION }), egui::StrokeKind::Inside);
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, self.locale.text(label), egui::TextStyle::Small.resolve(&ctx.style()), theme::TEXT);
        }
    }

    fn layout_id(&self, name: &str) -> egui::Id {
        egui::Id::new((name, self.layout_generation))
    }

    fn resize_active(ctx: &egui::Context, id: egui::Id) -> bool {
        ctx.read_response(id.with("__resize")).is_some_and(|response| response.dragged())
    }

    fn seed_panel_size(ctx: &egui::Context, id: egui::Id, size: f32) {
        // egui 0.31.1 reads PanelState's outer rectangle before native resizing.
        // Seed only outside resize, so a small temporary workspace cannot erase the preferred size.
        if !Self::resize_active(ctx, id) {
            ctx.data_mut(|data| data.insert_persisted(id, egui::containers::panel::PanelState {
                rect: Rect::from_min_size(Pos2::ZERO, Vec2::splat(size)),
            }));
        }
    }

    fn horizontal_dock(&mut self, ctx: &egui::Context, locale: Locale, panel: DockPanel, placement: Placement, grouped: bool) {
        let id = self.layout_id(if grouped { "group_horizontal" } else if panel == DockPanel::Explorer { "explorer_horizontal" } else { "command_horizontal" });
        let container = match placement {
            Placement::Top => egui::TopBottomPanel::top(id),
            Placement::Bottom => egui::TopBottomPanel::bottom(id),
            _ => return,
        };
        let maximum = (ctx.available_rect().height() * theme::DOCK_HORIZONTAL_FRACTION).max(0.0);
        let minimum = theme::DOCK_HORIZONTAL_MIN_HEIGHT.min(maximum);
        let preferred = self.docking.dimension(panel, grouped, true).unwrap_or(theme::DOCK_HORIZONTAL_HEIGHT).clamp(minimum, maximum);
        Self::seed_panel_size(ctx, id, preferred);
        let response = container.default_height(preferred)
            .height_range(minimum..=maximum)
            .resizable(!self.docking.locked())
            .show(ctx, |ui| {
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    if grouped {
                        self.group_content(ui, locale);
                    } else {
                        self.dock_handle(ui, locale, panel);
                        match panel {
                            DockPanel::Explorer => self.show_explorer(ui, locale),
                            DockPanel::Command => self.command_panel(ui),
                        }
                    }
                });
            });
        if Self::resize_active(ctx, id) {
            self.docking.remember_dimension(panel, grouped, true, response.response.rect.height().clamp(minimum, maximum));
        }
    }

    fn group_content(&mut self, ui: &mut egui::Ui, locale: Locale) {
        let mut tab = self.docking.active_tab();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut tab, DockPanel::Explorer, locale.text("Scene Explorer"));
            ui.selectable_value(&mut tab, DockPanel::Command, locale.text("Command Panel"));
        });
        self.docking.select_tab(tab);
        ui.separator();
        self.dock_handle(ui, locale, tab);
        match tab {
            DockPanel::Explorer => self.show_explorer(ui, locale),
            DockPanel::Command => self.command_panel(ui),
        }
    }

    fn grouped_dock(&mut self, ctx: &egui::Context, locale: Locale) {
        let placement = self.docking.command();
        match placement {
            Placement::Top | Placement::Bottom => self.horizontal_dock(ctx, locale, DockPanel::Command, placement, true),
            Placement::Left | Placement::Right => {
                let maximum = (ctx.available_rect().width() * theme::COMMAND_MAX_FRACTION).clamp(0.0, theme::COMMAND_MAX_WIDTH);
                let id = self.layout_id("group_side");
                let panel = if placement == Placement::Left { egui::SidePanel::left(id) } else { egui::SidePanel::right(id) };
                let minimum = theme::COMMAND_MIN_WIDTH.min(maximum);
                let preferred = self.docking.dimension(DockPanel::Command, true, false).unwrap_or(theme::COMMAND_WIDTH).clamp(minimum, maximum);
                Self::seed_panel_size(ctx, id, preferred);
                let response = panel.default_width(preferred)
                    .width_range(minimum..=maximum)
                    .resizable(!self.docking.locked()).show(ctx, |ui| {
                        let width = ui.available_width().max(0.0);
                        egui::ScrollArea::both().max_width(width).auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_max_width(width);
                            self.group_content(ui, locale);
                        });
                    });
                if Self::resize_active(ctx, id) {
                    self.docking.remember_dimension(DockPanel::Command, true, false, response.response.rect.width().clamp(minimum, maximum));
                }
            }
            Placement::Floating => {}
        }
    }

    fn floating_window(&mut self, ctx: &egui::Context, locale: Locale, panel: DockPanel) -> bool {
        let (name, title, default_width) = match panel {
            DockPanel::Explorer => ("floating_scene_explorer", "Scene Explorer", theme::EXPLORER_WIDTH),
            DockPanel::Command => ("floating_command_panel", "Command Panel", theme::COMMAND_WIDTH),
        };
        let id = self.layout_id(name);
        let locked = self.docking.locked();
        let screen = ctx.screen_rect();
        let maximum = (screen.size() - Vec2::splat(theme::DOCK_FLOAT_MARGIN)).max(Vec2::splat(1.0));
        let mut open = true;
        let mut window = egui::Window::new(locale.text(title))
            .id(id)
            .open(&mut open)
            .collapsible(false)
            .movable(!locked)
            .resizable(!locked)
            .max_size(maximum)
            .default_size(Vec2::new(default_width, theme::DOCK_FLOAT_HEIGHT).min(maximum));
        if let Some(geometry) = self.docking.floating_geometry(panel) {
            window = window.default_pos(Pos2::new(geometry.x as f32, geometry.y as f32))
                .default_size(Vec2::new(geometry.width as f32, geometry.height as f32).min(maximum));
        }
        let response = window.show(ctx, |ui| {
            // Resize supplies the finite content size, excluding title and frame.
            let size = ui.available_size().max(Vec2::ZERO);
            ui.set_min_size(size);
            self.dock_handle(ui, locale, panel);
            let available = ui.available_size().max(Vec2::ZERO);
            egui::ScrollArea::both().max_width(available.x).max_height(available.y)
                .auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(available.x);
                    match panel {
                        DockPanel::Explorer => self.show_explorer(ui, locale),
                        DockPanel::Command => self.command_panel(ui),
                    }
                });
            size
        });
        if let Some(response) = response {
            let layer = egui::LayerId::new(egui::Order::Middle, id);
            let edge = egui::Id::new(layer).with("edge_drag");
            let resizing = ["right", "left", "bottom", "top", "right_bottom", "right_top", "left_bottom", "left_top"]
                .iter().any(|key| ctx.read_response(edge.with(key)).is_some_and(|r| r.dragged()));
            let moving = response.response.dragged();
            if let Some(size) = response.inner.filter(|size| (resizing || moving) && !locked && size.x.is_finite() && size.y.is_finite()) {
                let position = response.response.rect.min;
                self.docking.remember_floating(panel, FloatingGeometry {
                    x: position.x.round() as i32,
                    y: position.y.round() as i32,
                    width: size.x.round() as u32,
                    height: size.y.round() as u32,
                });
            }
        }
        open
    }

    fn floating_panels(&mut self, ctx: &egui::Context, locale: Locale) {
        if self.scene && self.docking.explorer() == Placement::Floating {
            self.scene = self.floating_window(ctx, locale, DockPanel::Explorer);
        }
        if self.commands && self.docking.command() == Placement::Floating {
            self.commands = self.floating_window(ctx, locale, DockPanel::Command);
        }
    }

    fn show_projects_bar(&mut self, ui: &mut egui::Ui, locale: Locale, editable: bool) {
        let action = ui.add_enabled_ui(editable && !self.dialogs.is_open(), |ui| self.dialogs.projects().toolbar(ui, locale)).inner;
        if let Some(action) = action { self.dispatch(action); }
    }

    fn render(&mut self, ctx: &egui::Context) -> Rect {
        self.sync_pick_session();
        self.sync_camera_source();
        self.sync_selection_center();
        let locale = self.locale;
        if self.pivot_edit.is_some() && self.active_pivot_edit().is_none() {
            self.set_pivot_edit(None);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.working_hover=None;
            if self.working_drag.is_some() || self.working_place.is_some() {
                self.working_drag=None;
                self.working_place=None;
            } else if let Some(edit)=self.working_edit.as_mut().filter(|edit|edit.placement) {
                edit.placement=false;
            } else {self.end_working_edit();}
            if self.pivot_edit.is_some() { self.set_pivot_edit(None); }
            self.picking_reference = false;
            self.navigation_mode = Mode::None;
            self.wheel_open = false;
            self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
            for sample in &mut self.selection_samples { sample.cancel(); }
        }
        let menu_open = self.real_edit.is_open() || self.viewport_configuration.is_open() || self.profile_manager_open || self.dialogs.is_open() || self.type_in.is_open() || self.operations.is_open() || self.object_dialog.is_some() || self.quad.is_open() || ctx.memory(|memory| memory.any_popup_open());
        // Before the command panel reads the cache, remove a preview
        // whose pointer or interaction state already changed this frame.
        if self.working_hover.as_ref().is_some_and(|hover|menu_open || self.search.open
            || self.navigation_mode!=Mode::None || self.wheel_open || self.docking.dragging()
            || ctx.input(|input|input.pointer.hover_pos()!=Some(hover.key.point)
                || input.pointer.any_down() || input.modifiers!=egui::Modifiers::NONE
                || input.raw_scroll_delta!=Vec2::ZERO || input.zoom_delta()!=1.0
                || input.events.iter().any(|event|matches!(event,egui::Event::PointerButton {..}|egui::Event::PointerGone))))
        {
            self.working_hover=None;
            ctx.request_repaint();
        }
        if !self.search.open && !menu_open && !ctx.wants_keyboard_input() {
            match self.dialogs.customization().pressed_action(ctx) {
                Some("Search Commands") => self.search.open(ctx.pointer_hover_pos()),
                Some(action) if self.sample_operation_enabled(action) => self.dispatch(action),
                _ => {}
            }
            // Native default constraint shortcuts. Do not steal function
            // keys from text entry, dialogs, popups or the sample tools.
            if self.working_edit.is_none() && !self.explorer.is_samples() && !self.real_selection.is_open() {
                let current=self.views[self.active_view].selection.axis;
                let next=ctx.input(|input| {
                    if input.modifiers != egui::Modifiers::NONE {return None;}
                    if input.key_pressed(egui::Key::F5) {Some(0)}
                    else if input.key_pressed(egui::Key::F6) {Some(1)}
                    else if input.key_pressed(egui::Key::F7) {Some(2)}
                    else if input.key_pressed(egui::Key::F8) {Some(crate::viewport_constraints::cycle_plane(current))}
                    else {None}
                });
                if let Some(axis)=next {
                    self.views[self.active_view].selection.axis=axis;
                    self.real_move=None;
                    self.real_region_drag=None;
                    self.real_fence=None;
                    self.real_lasso=None;
                    ctx.request_repaint();
                }
            }
        }
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.strong("MaxCraft");
                for (name, entries) in menus::MENUS {
                    if !self.dialogs.customization().menu_visible(name) { continue; }
                    ui.menu_button(locale.text(name), |ui| {
                        self.menu_entries(ui, entries);
                        if *name == "Customize" {
                            ui.separator();
                            ui.menu_button(locale.text("UI Scale"), |ui| {
                                ui.label(locale.text("Relative to system scaling"));
                                for percent in theme::UI_SCALE_PERCENTAGES {
                                    let factor = theme::ui_scale_factor(percent).unwrap_or(1.0);
                                    let selected = (ctx.zoom_factor() - factor).abs() < 0.001;
                                    let allowed = theme::ui_scale_available(ctx.screen_rect().size(), ctx.zoom_factor(), percent);
                                    let response = ui.add_enabled(allowed, egui::SelectableLabel::new(selected, format!("{percent}%")));
                                    let response = if allowed {
                                        response
                                    } else {
                                        response.on_disabled_hover_text(locale.text("Not enough workspace for this scale"))
                                    };
                                    if response.clicked() && theme::set_ui_scale(ctx, percent) {
                                        ui.close_menu();
                                    }
                                }
                            });
                            ui.menu_button(locale.text("UI Theme"), |ui| {
                                for choice in ThemeChoice::ALL {
                                    if ui.selectable_label(self.profiles.theme == choice, locale.text(choice.label())).clicked() {
                                        self.profiles.theme = choice;
                                        choice.apply(ctx);
                                        ctx.request_repaint();
                                        ui.close_menu();
                                    }
                                }
                            });
                            ui.menu_button(locale.text("Language"), |ui| {
                                for language in Locale::ALL {
                                    if ui.selectable_label(self.locale == language, language.native_name()).clicked() {
                                        self.locale = language;
                                        ctx.request_repaint();
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                    });
                }
            });
            if self.expert_mode {
                if ui.button(locale.text("Exit Expert Mode")).clicked() {
                    self.dispatch("Expert Mode");
                }
                return;
            }
            ui.separator();
            // A right-aligned layout must have a bounded height. Otherwise
            // with_layout inherits the remaining panel height, allowing the
            // selector to consume viewport space as the panel is remeasured.
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), theme::NAV_BUTTON_SIZE),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                ui.menu_button(self.profile_label(self.profiles.active()).to_owned(), |ui| {
                    for index in 0..self.profiles.count() {
                        if ui.add_enabled(!self.docking.locked() && !self.dialogs.is_open() && !self.operations.is_open() && self.object_dialog.is_none() && !self.type_in.is_open() && !self.viewport_configuration.is_open(),
                            egui::SelectableLabel::new(self.profiles.active() == index, self.profile_label(index))).clicked() {
                            self.switch_profile(index);
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui.button(locale.text("Manage Workspaces")).clicked() {
                        self.dispatch("Manage Workspaces");
                        ui.close_menu();
                    }
                }).response.on_hover_text(locale.text("Active Workspace"));
                ui.label(locale.text("Active Workspace"));
            });
            if self.main_toolbar && self.working_edit.is_some() {
                self.working_edit_controls(ui,locale);
            } else if self.main_toolbar {
                self.sync_selection_center();
                let previous = self.toolbar.selection_tools();
                let index=self.active_view;
                // The toolbar's persisted filter remains the sample preference.
                // Real filtering is a document command, independent of profiles.
                let real = !self.explorer.is_samples();
                let mut real_filter = real.then(|| (self.scene_adapter.state().selection_filter(), self.scene_adapter.state().selection_locked()));
                let mut pick_menu=self.pick_history.menu(self.scene_adapter.state(),self.picked_reference);
                let availability = CommandAvailability {
                    scene: &self.scene_adapter,
                    explorer: &self.explorer,
                    sample: &self.selection_samples[index],
                    sample_visible: self.views[index].selection.sample && self.views[index].display.enabled,
                    edit_open: self.real_edit.is_open(),
                    pivot_editing: self.active_pivot_edit().is_some(),
            working_editing:self.working_edit.is_some(),
                };
                let action = ui.add_enabled_ui(!self.operations.is_open() && self.object_dialog.is_none() && !self.real_edit.is_open(), |ui|
                    self.toolbar.show(ui, locale, (self.scene,self.ribbon), &mut real_filter, |key| availability.enabled(key), (real && !self.dialogs.reference_settings().use_pivot,real.then_some(&mut pick_menu)))).inner;
                if let Some((filter, _)) = real_filter {
                    self.real_selection.set_filter(&mut self.scene_adapter, filter);
                }
                if let Some(action) = action { self.dispatch(action); }
                let current = self.toolbar.selection_tools();
                if previous.center != current.center {
                    self.real_move = None;
                }
                if previous.mode!=current.mode {
                    self.reference_on_tool_change(previous.coordinates);
                }
                if previous.coordinates!=current.coordinates {
                    if previous.mode==current.mode {
                        self.picking_reference=real && current.coordinates==crate::real_reference::PICK
                            && !self.dialogs.reference_settings().use_pivot;
                    }
                    if self.picking_reference {self.navigation_mode=Mode::None;}
                    self.real_move=None;
                    self.real_region_drag=None;
                    self.real_fence=None;
                    self.real_lasso=None;
                }
                if previous.mode != current.mode || previous.region != current.region {
                    self.navigation_mode = Mode::None;
                    self.region_start = None; self.real_region_drag = None; self.real_fence = None; self.real_lasso = None; self.real_move = None;
                    for sample in &mut self.selection_samples { sample.cancel(); }
                }
                if let Some(request)=pick_menu.request {self.request_pick(request);}
                if real {
                    if current.coordinates==crate::real_reference::PICK {
                        ui.horizontal_wrapped(|ui| {
                            let name=self.picked_reference.and_then(|id|self.scene_adapter.state().node(id))
                                .map_or_else(||locale.text("None").to_owned(),|node|node.name().to_owned());
                            ui.label(name);
                            let enabled = !menu_open && !self.real_selection.is_open() && !self.dialogs.reference_settings().use_pivot;
                            if ui.add_enabled(enabled,egui::Button::new(locale.text(if self.picking_reference {"Cancel"} else {"Pick"}))).clicked() {
                                self.picking_reference = !self.picking_reference;
                                self.real_move=None;
                                self.real_region_drag=None;
                                self.real_fence=None;
                                self.real_lasso=None;
                                self.navigation_mode=Mode::None;
                            }
                        });
                    }
                    let before=self.views[index].selection.axis;
                    ui.add_enabled_ui(!menu_open && !self.real_selection.is_open(),|ui| {
                        self.views[index].selection.axis_ui(ui,locale);
                    });
                    if self.views[index].selection.axis!=before {
                        self.real_move=None;
                        self.real_region_drag=None;
                        self.real_fence=None;
                        self.real_lasso=None;
                    }
                }
            }
            let bar = self.profiles.project_bar();
            if bar.visible && bar.placement == ToolbarPlacement::Top {
                ui.separator();
                self.show_projects_bar(ui, locale, !menu_open);
            }
            if self.ribbon {
                ui.separator();
                let index=self.active_view;
                let sample_active=self.explorer.is_samples() && self.views[index].selection.sample && self.views[index].display.enabled;
                let editable=self.object_dialog.is_none() && !self.operations.is_open() && !self.type_in.is_open() && !self.dialogs.is_open()
                    && !self.viewport_configuration.is_open() && !self.profile_manager_open && !self.real_edit.is_open();
                let context=if sample_active{self.selection_samples[index].ribbon_context(editable)}else{Default::default()};
                if let Some(action) = self.ribbon_ui.show(ui, locale,&context) {
                    if sample_active && context.enabled.contains(&action){
                        if self.selection_samples[index].ribbon_action(action,editable){
                            self.commands=true;
                            self.panel=1;
                            self.navigation_mode=Mode::None;
                        }
                    }else{self.dispatch(action);}
                }
            }
        });
        let preview_time = self.dialogs.preview_time();
        let time_display = self.dialogs.time_display();
        self.frame = preview_time.clamp(self.frame);
        self.update_preview_playback(ctx);
        if !self.expert_mode {
            egui::TopBottomPanel::bottom("animation_status").show(ctx, |ui| {
                if self.track {
                    crate::timeline::show(ui, locale, &mut self.frame, self.auto_key || self.set_key, preview_time, time_display);
                }
                // Keep listener and contextual status separate from transport.
                let listener_enabled = !menu_open && !self.search.open;
                let width = ui.available_width();
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width((width * theme::MINI_LISTENER_WIDTH_FRACTION).clamp(0.0, theme::MINI_LISTENER_WIDTH));
                        let action = ui.add_enabled_ui(listener_enabled, |ui| self.dialogs.mini_listener(ui, locale)).inner;
                        if let Some(action) = action {
                            self.dispatch(action);
                        }
                    });
                    ui.vertical(|ui| {
                        ui.label(format!("{}: {}", locale.text("Status Line"), self.selection_status()));
                        ui.label(format!("{}: {}", locale.text("Prompt Line"), self.status()));
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    self.bottom_controls(ui, locale, listener_enabled && !self.dialogs.is_open());
                    ui.toggle_value(&mut self.auto_key, locale.text("Auto Key"));
                    ui.toggle_value(&mut self.set_key, locale.text("Set Key"));
                });
                // An explicitly bounded row avoids horizontal_wrapped carrying
                // a flexible spacer onto a new line before the navigation buttons.
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), theme::NAV_BUTTON_SIZE),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = theme::ICON_GAP;
                        self.navigation(ui);
                        ui.separator();
                        // Preserve the editable whole-frame field in every mode.
                        // A separate readout displays the accepted time format.
                        ui.add(egui::DragValue::new(&mut self.frame).range(preview_time.start..=preview_time.end))
                            .on_hover_text(locale.text("Frame"));
                        if time_display != crate::timeline::TimeDisplay::Frames {
                            ui.label(time_display.format(self.frame, preview_time.rate));
                        }
                        for key in crate::timeline::PLAYBACK.iter().rev() {
                            let label = if *key == "Play Animation" && self.playing { "Stop Animation" } else { key };
                            if crate::icons::button(ui, label, locale.text(label), *key == "Play Animation" && self.playing, Vec2::splat(theme::NAV_BUTTON_SIZE)).clicked() {
                                self.playback_action(key);
                            }
                        }
                        if crate::icons::button(ui, "Time Configuration", locale.text("Time Configuration"), false, Vec2::splat(theme::NAV_BUTTON_SIZE)).clicked() {
                            self.dispatch("Time Configuration");
                        }
                    },
                );
            });
        }
        let bar = self.profiles.project_bar();
        if !self.expert_mode && bar.visible {
            match bar.placement {
                ToolbarPlacement::Bottom => {
                    egui::TopBottomPanel::bottom("projects_bottom").show(ctx, |ui| {
                        self.show_projects_bar(ui, locale, !menu_open);
                    });
                }
                ToolbarPlacement::Floating => {
                    let mut open = true;
                    egui::Window::new(locale.text("Projects Toolbar"))
                        .id(egui::Id::new(("projects_floating", self.profiles.active())))
                        .open(&mut open).collapsible(false).constrain(true)
                        .movable(!self.docking.locked()).resizable(!self.docking.locked())
                        .default_width(theme::DIALOG_WIDTH)
                        .show(ctx, |ui| { self.show_projects_bar(ui, locale, !menu_open); });
                    if !open && !self.docking.locked() {
                        let mut bar = self.profiles.project_bar();
                        bar.visible = false;
                        self.profiles.set_project_bar(bar);
                    }
                }
                ToolbarPlacement::Top => {}
            }
        }
        let docking_region = ctx.available_rect();
        if !self.expert_mode {
            let grouped = self.docking.grouped() && self.scene && self.commands;
            if grouped {
                self.grouped_dock(ctx, locale);
            }
            let explorer_placement = self.docking.explorer();
            let command_placement = self.docking.command();
            if !grouped && self.scene && matches!(explorer_placement, Placement::Top | Placement::Bottom) {
                self.horizontal_dock(ctx, locale, DockPanel::Explorer, explorer_placement, false);
            }
            if !grouped && self.commands && matches!(command_placement, Placement::Top | Placement::Bottom) {
                self.horizontal_dock(ctx, locale, DockPanel::Command, command_placement, false);
            }
            if !grouped && self.scene && matches!(explorer_placement, Placement::Left | Placement::Right) {
                let max_width = (ctx.available_rect().width() * theme::EXPLORER_MAX_FRACTION)
                    .clamp(0.0, theme::EXPLORER_MAX_WIDTH);
                let id = self.layout_id("scene_explorer");
                let panel = match self.docking.explorer() {
                    Placement::Left => egui::SidePanel::left(id),
                    Placement::Right => egui::SidePanel::right(id),
                    _ => unreachable!(),
                };
                let minimum = theme::EXPLORER_MIN_WIDTH.min(max_width);
                let preferred = self.docking.dimension(DockPanel::Explorer, false, false).unwrap_or(theme::EXPLORER_WIDTH).clamp(minimum, max_width);
                Self::seed_panel_size(ctx, id, preferred);
                let response = panel.default_width(preferred)
                    .width_range(minimum..=max_width)
                    .resizable(!self.docking.locked()).show(ctx, |ui| {
                    self.dock_handle(ui, locale, DockPanel::Explorer);
                    let width = ui.available_width().max(0.0);
                    Self::side_explorer_scroll(ui).show(ui, |ui| {
                        ui.set_max_width(width);
                        self.show_explorer(ui, locale);
                    });
                });
                if Self::resize_active(ctx, id) {
                    self.docking.remember_dimension(DockPanel::Explorer, false, false, response.response.rect.width().clamp(minimum, max_width));
                }
            }
            if !grouped && self.commands && matches!(command_placement, Placement::Left | Placement::Right) {
                let max_width = (ctx.available_rect().width() * theme::COMMAND_MAX_FRACTION)
                    .clamp(0.0, theme::COMMAND_MAX_WIDTH);
                let id = self.layout_id("commands");
                let panel = match self.docking.command() {
                    Placement::Left => egui::SidePanel::left(id),
                    Placement::Right => egui::SidePanel::right(id),
                    _ => unreachable!(),
                };
                let minimum = theme::COMMAND_MIN_WIDTH.min(max_width);
                let preferred = self.docking.dimension(DockPanel::Command, false, false).unwrap_or(theme::COMMAND_WIDTH).clamp(minimum, max_width);
                Self::seed_panel_size(ctx, id, preferred);
                let response = panel.default_width(preferred)
                    .width_range(minimum..=max_width)
                    .resizable(!self.docking.locked()).show(ctx, |ui| {
                    self.dock_handle(ui, locale, DockPanel::Command);
                    let width = ui.available_width().max(0.0);
                    egui::ScrollArea::both()
                        .max_width(width)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width(width);
                            self.command_panel(ui);
                        });
                });
                if Self::resize_active(ctx, id) {
                    self.docking.remember_dimension(DockPanel::Command, false, false, response.response.rect.width().clamp(minimum, max_width));
                }
            }
        }
        let rect = egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
            let mut layout = self.docking.viewport();
            // The active viewport must always belong to the visible arrangement.
            if !layout.kind.indices().contains(&self.active_view) {
                self.active_view = 3;
            }
            let active = self.active_view;
            let eligible = std::array::from_fn(|index| {
                self.views[index].display.enabled
                    && if self.maximized { index == active } else { layout.kind.indices().contains(&index) }
            });
            self.preview_view_times.update(self.frame, self.playing, preview_time.active_only, active, eligible);
            let mut drawn = [false; 4];
            if self.maximized {
                drawn[self.active_view] = true;
                self.draw_view(ui, rect, self.active_view);
            } else {
                // Register the divider hit regions before the viewport click targets.
                layout.resize(ui, rect, !self.docking.locked());
                self.docking.set_viewport(layout);
                for (index, region) in layout.regions(rect) {
                    drawn[index] = true;
                    self.draw_view(ui, region, index);
                }
            }
            // Drop resources of absent slots, but never a texture referenced
            // by the current frame's paint commands. Changes made inside a
            // viewport take effect on the next layout pass.
            if self.real_region_drag.is_some_and(|drag| !drawn[drag.index]) {
                self.real_region_drag = None;
            }
            if self.real_fence.as_ref().is_some_and(|fence| !drawn[fence.index]) {
                self.real_fence = None;
            }
            if self.real_lasso.as_ref().is_some_and(|lasso| !drawn[lasso.index]) {
                self.real_lasso = None;
            }
            if self.working_drag.as_ref().is_some_and(|active|!drawn[active.index]) {self.working_drag=None;ctx.request_repaint();}
            if self.working_place.as_ref().is_some_and(|active|!drawn[active.index]) {self.working_place=None;ctx.request_repaint();}
            if self.working_hover.as_ref().is_some_and(|hover|!drawn[hover.key.index]) {self.working_hover=None;ctx.request_repaint();}
            if self.real_move.as_ref().is_some_and(|active| !drawn[active.index]) {
                self.real_move = None;
                ctx.request_repaint();
            }
            for (cache, drawn) in self.shaded_cache.iter_mut().zip(drawn) {
                if !drawn { cache.clear(); }
            }
            if self.active_view != active && self.playing {
                ctx.request_repaint();
            }
            rect
        }).inner;
        if !self.expert_mode {
            self.floating_panels(ctx, locale);
            self.docking_zones(ctx, docking_region);
        }
        let pivot_editing = self.active_pivot_edit().is_some();
        if let Some((index, action)) = self.quad.show(ctx, locale, &self.dialogs.customization().commands.quad, |key| {
            match key {
                "Auto Key" => Some(self.auto_key),
                "Set Key" => Some(self.set_key),
                _ => self.toolbar.checked(key),
            }
        }, |index, key| {
            CommandAvailability {
                scene: &self.scene_adapter,
                explorer: &self.explorer,
                sample: &self.selection_samples[index],
                sample_visible: self.views[index].selection.sample && self.views[index].display.enabled,
                edit_open: self.real_edit.is_open(),
                pivot_editing,
                working_editing:self.working_edit.is_some(),
            }.enabled(key)
        }) {
            self.active_view = index;
            self.dispatch(action);
        }
        let index = self.active_view;
        let availability = CommandAvailability {
            scene: &self.scene_adapter,
            explorer: &self.explorer,
            sample: &self.selection_samples[index],
            sample_visible: self.views[index].selection.sample && self.views[index].display.enabled,
            edit_open: self.real_edit.is_open(),
            pivot_editing: self.active_pivot_edit().is_some(),
            working_editing:self.working_edit.is_some(),
        };
        if let Some(action) = self.search.show(ctx, locale, self.dialogs.customization(), |key| availability.enabled(key)) {
            self.dispatch(action);
        }
        let before_time = self.dialogs.preview_time();
        let before_reference = self.dialogs.reference_settings();
        self.dialogs.show(ctx, locale, self.frame);
        self.apply_constant_reference();
        if before_reference != self.dialogs.reference_settings() {
            self.working_center_on_enable(before_reference.use_pivot);
            self.real_move = None;
        }
        let after_time = self.dialogs.preview_time();
        if before_time != after_time {
            self.frame = after_time.clamp(self.frame);
            self.playing = false;
            self.last_playback_time = None;
            ctx.request_repaint();
        }
        let reference = self.dialogs.reference_settings();
        self.create_drafts.auto_grid = reference.auto_grid;
        let mut grid = self.dialogs.grid_settings();
        grid.spacing = f64::from(reference.view_grid(grid.spacing).1);
        let precision = crate::viewport_precision::Record::new(grid, self.toolbar.snap_tools());
        if let Some(command) = self.type_in.show(ctx, locale, precision) {
            if self.views[command.index].selection.sample && self.views[command.index].display.enabled {
                self.selection_samples[command.index].apply_numeric(command);
            }
        }
        if let Some((index,source)) = self.operations.show(ctx,locale).filter(|(index,_)|self.views[*index].selection.sample && self.views[*index].display.enabled) {
            self.selection_samples[index].apply_operation(source);
        }
        if let Some(mut draft)=self.object_dialog.take(){
            let index=draft.index;
            let filter=self.toolbar.selection_tools().filter;
            match self.selection_samples[index].show_management(&mut draft,ctx,locale,filter){
                Some(true)=>self.selection_samples[index].accept_management(draft,filter),
                Some(false)=>{},
                None=>self.object_dialog=Some(draft),
            }
        }
        if self.explorer.is_samples() {
            self.real_selection.close();
            self.real_edit.close();
        } else {
            if self.real_edit.is_open() {
                self.real_selection.close();
            }
            self.real_selection.show(ctx, locale, &mut self.scene_adapter);
            self.real_edit.show(ctx, locale, &mut self.scene_adapter);
        }
        if self.sync_selection_center() {ctx.request_repaint();}
        self.show_profile_manager(ctx);
        if let Some(draft) = self.viewport_configuration.show(ctx, locale, self.docking.locked(), &mut self.viewport_images) {
            if !self.docking.locked() && self.docking.viewport() != draft.layout {
                self.docking.set_viewport(draft.layout);
                self.maximized = false;
            }
            for index in 0..4 {
                if Snapshot::from_view(self.views[index]) != Snapshot::from_view(draft.preferences.views[index]) {
                    self.record_view(index);
                }
            }
            self.end_working_edit();
            self.views = draft.preferences.views;
            self.cube_visibility = draft.preferences.cube;
            self.expert_mode = draft.preferences.expert;
            self.toolbar.restore_selection_tools(draft.preferences.selection_tools);
            self.dialogs.restore_constant_reference(draft.preferences.selection_tools.constant_reference());
            if self.toolbar.constant_reference() {self.pick_history.synchronize(self.toolbar.reference_slot());}
            self.profiles.set_pick_slots(self.pick_history.slots());
            self.picked_reference=self.pick_history.reference(self.toolbar.reference_slot());
            self.set_pivot_edit(None);
            self.picking_reference=false;
            self.toolbar.restore_snap_tools(draft.preferences.precision.tools());
            self.dialogs.restore_grid_settings(draft.preferences.precision.grid());
            self.dialogs.restore_reference_settings(draft.preferences.reference);
            self.operations.restore(draft.preferences.operations);
            self.create_drafts.auto_grid = draft.preferences.reference.auto_grid;
            for sample in &mut self.selection_samples { sample.cancel(); }
            if self.expert_mode { self.docking.cancel_drag(); }
            self.capture_view_preferences();
        }
        if let Some([toolbar, ribbon, scene, commands, track]) = self.dialogs.take_visibility() {
            self.main_toolbar = toolbar;
            self.ribbon = ribbon;
            self.scene = scene;
            self.commands = commands;
            self.track = track;
        }
        rect
    }
}

impl eframe::App for Workspace {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
        if !ctx.input(|input| input.pointer.primary_down()) {
            self.persist_layout();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_pick_gesture_policy_excludes_controls_and_other_tools() {
        let mut workspace = Workspace::initial();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
        let center = rect.center();
        let index = 3;
        assert!(workspace.viewport_pick_allowed(index, rect, center, egui::Modifiers::NONE));
        for modifiers in [egui::Modifiers::COMMAND, egui::Modifiers::CTRL, egui::Modifiers::ALT] {
            assert!(workspace.viewport_pick_allowed(index, rect, center, modifiers));
            assert!(!workspace.viewport_pick_allowed(index, rect, rect.left_top(), modifiers));
            assert!(!workspace.viewport_pick_allowed(index, rect, viewport_controls::cube_bounds(rect).center(), modifiers));
        }
        for modifiers in [
            egui::Modifiers::SHIFT,
            egui::Modifiers { ctrl: true, alt: true, ..Default::default() },
            egui::Modifiers { shift: true, alt: true, ..Default::default() },
        ] {
            assert!(!workspace.viewport_pick_allowed(index, rect, center, modifiers));
        }
        assert!(!workspace.viewport_pick_allowed(index, rect, rect.left_top(), egui::Modifiers::NONE));
        assert!(!workspace.viewport_pick_allowed(index, rect, viewport_controls::cube_bounds(rect).center(), egui::Modifiers::NONE));
        workspace.navigation_mode = Mode::Pan;
        assert!(!workspace.viewport_pick_allowed(index, rect, center, egui::Modifiers::NONE));
        workspace.navigation_mode = Mode::None;
        workspace.views[index].screen_mode = true;
        assert!(!workspace.viewport_pick_allowed(index, rect, center, egui::Modifiers::NONE));
        workspace.views[index].screen_mode = false;
        workspace.wheel_open = true;
        assert!(!workspace.viewport_pick_allowed(index, rect, center, egui::Modifiers::NONE));
        workspace.wheel_open = false;
        workspace.dispatch("Select By Name");
        assert!(!workspace.viewport_pick_allowed(index, rect, center, egui::Modifiers::NONE));
        workspace.real_selection.close();
        workspace.explorer.set_samples(true);
        assert!(!workspace.viewport_pick_allowed(index, rect, center, egui::Modifiers::NONE));
    }

    #[test]
    fn viewport_pick_updates_document_and_explorer_focus_with_undo() {
        let mut workspace = Workspace::initial();
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Pick box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
        workspace.pick_viewport_point(0, rect, rect.center(), maxcraft_scene::SelectionMode::Replace);
        assert!(workspace.scene_adapter.state().is_selected(id));
        assert!(workspace.explorer.has_real_focus(&workspace.scene_adapter));
        workspace.pick_viewport_point(0, rect, rect.min - Vec2::splat(1.0), maxcraft_scene::SelectionMode::Replace);
        assert!(workspace.scene_adapter.state().is_selected(id));
        assert_eq!(workspace.viewport_fit_status, Some("Viewport selection unavailable"));
        workspace.pick_viewport_point(0, rect, rect.min + Vec2::new(40.0, 60.0), maxcraft_scene::SelectionMode::Replace);
        assert_eq!(workspace.scene_adapter.state().selection_count(), 0);
        assert!(!workspace.explorer.has_real_focus(&workspace.scene_adapter));
        workspace.scene_adapter.undo();
        assert!(workspace.scene_adapter.state().is_selected(id));
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state().selection_count(), 0);
    }

    #[test]
    fn viewport_center_scale_about_world_origin_commits_one_transaction() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.views[0] = ViewState::new(ViewKind::Top);
        workspace.cube_visibility = CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Scale");
        let mut tools = workspace.toolbar.selection_tools();
        tools.coordinates = 2;
        tools.center = crate::real_center::COORDINATE_CENTER;
        workspace.toolbar.restore_selection_tools(tools);
        let original = maxcraft_core::Transform::new(
            maxcraft_core::Vec3::X,maxcraft_core::Quaternion::IDENTITY,maxcraft_core::Vec3::ONE);
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name:"Off-center box", transform:original, params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        let rect = Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start = rect.center();
        let end = start - Vec2::new(0.,theme::GIZMO_PREVIEW_LENGTH);
        let render = |workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input = egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _ = ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button = |pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let baseline = workspace.scene_adapter.state().clone();
        let revision = workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag = &workspace.real_move.as_ref().unwrap().drag;
        assert_eq!(drag.frame().pivot(),maxcraft_core::Vec3::ZERO);
        let next = drag.candidate().unwrap().1;
        assert_eq!(next.translation().to_array(),[2.,0.,0.]);
        assert_eq!(next.scale().to_array(),[2.;3]);
        assert_eq!(workspace.scene_adapter.state(),&baseline);
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),next);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&baseline);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),next);
    }

    #[test]
    fn f9d2c1_pin_preserves_pose_and_unpin_realigns_on_reentry() {
        use maxcraft_scene::{SceneCommand,SelectionMode};
        let mut workspace=Workspace::initial();
        let a=f9c_create(&mut workspace,"A");
        let b=f9c_create(&mut workspace,"B");
        workspace.scene_adapter.execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&[a]}).unwrap();
        workspace.dispatch("Edit Working Pivot");
        workspace.dispatch("Pin Working Pivot");
        let mut reference=workspace.dialogs.reference_settings();
        let pose=crate::viewport_reference::WorldFrame::default().with_origin(maxcraft_core::Vec3::new(8.,9.,10.).unwrap()).unwrap();
        reference.set_working_frame(pose);
        workspace.dialogs.restore_reference_settings(reference);
        workspace.dispatch("Edit Working Pivot");
        workspace.scene_adapter.execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&[b]}).unwrap();
        let revision=workspace.scene_adapter.revision();
        workspace.dispatch("Edit Working Pivot");
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(pose));
        workspace.dispatch("Pin Working Pivot");
        workspace.dispatch("Edit Working Pivot");
        workspace.dispatch("Edit Working Pivot");
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(pose));
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.dispatch("Edit Working Pivot");
        workspace.scene_adapter.execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&[a]}).unwrap();
        let revision=workspace.scene_adapter.revision();
        workspace.dispatch("Edit Working Pivot");
        assert_ne!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(pose));
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn f9d2b4_hover_cache_reuses_hits_and_misses_for_identical_keys() {
        let workspace=Workspace::initial();
        let key=WorkingHoverKey {index:0,rect:Rect::from_min_size(Pos2::ZERO,Vec2::new(600.,400.)),
            view:workspace.views[0],revision:workspace.scene_adapter.revision(),
            reference:workspace.dialogs.reference_settings(),edit:Default::default(),point:Pos2::new(100.,100.)};
        let mut cache=None;
        assert!(WorkingHover::refresh(&mut cache,key,||None));
        assert!(!WorkingHover::refresh(&mut cache,key,||panic!("cached miss queried again")));
        let key=WorkingHoverKey {point:Pos2::new(101.,100.),..key};
        let pose=crate::viewport_reference::WorldFrame::default();
        assert!(WorkingHover::refresh(&mut cache,key,||Some(pose)));
        assert!(!WorkingHover::refresh(&mut cache,key,||panic!("cached hit queried again")));
        assert_eq!(cache.as_ref().unwrap().candidate,Some(pose));
        assert!(WorkingHover::refresh(&mut cache,WorkingHoverKey {revision:key.revision+1,..key},||None));
        assert!(cache.unwrap().candidate.is_none());
    }

    #[test]
    fn f9d2b4_hover_all_targets_is_detached_and_slot_local() {
        use maxcraft_viewport::PlacementTarget;
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=3;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        f9c_create(&mut workspace,"Surface");
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        let settings=workspace.dialogs.reference_settings();
        workspace.dispatch("Edit Working Pivot");
        workspace.working_edit.as_mut().unwrap().placement=true;
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        render(&mut workspace,vec![]);
        for (target,offset,expected) in [
            (PlacementTarget::Surface,Vec2::new(8.,-8.),[0.2,0.2,1.]),
            (PlacementTarget::Vertex,Vec2::new(23.,-23.),[0.5,0.5,1.]),
            (PlacementTarget::Edge,Vec2::new(0.,-23.),[0.,0.5,1.]),
            (PlacementTarget::FaceCenter,Vec2::new(8.,-8.),[0.,0.,1.]),
        ] {
            let edit=workspace.working_edit.as_mut().unwrap();
            edit.target=target;
            edit.align_normal=true;
            let point=rect.center()+offset;
            render(&mut workspace,vec![egui::Event::PointerMoved(point)]);
            render(&mut workspace,vec![]);
            let candidate=workspace.working_hover_candidate(Some(0)).unwrap();
            assert_eq!(candidate.origin().unwrap().to_array(),expected);
            assert!(workspace.working_hover_candidate(Some(1)).is_none());
            assert!(workspace.working_place.is_none());
            assert_eq!(workspace.dialogs.reference_settings(),settings);
            assert_eq!(workspace.active_view,3);
            assert_eq!(workspace.scene_adapter.state(),&before);
            assert_eq!(workspace.scene_adapter.revision(),revision);
        }
        render(&mut workspace,vec![egui::Event::PointerMoved(rect.center()+Vec2::new(100.,100.))]);
        assert!(workspace.working_hover_candidate(None).is_none());
        assert!(workspace.working_hover.as_ref().is_some_and(|hover|hover.candidate.is_none()));
        render(&mut workspace,vec![egui::Event::PointerGone]);
        assert!(workspace.working_hover.is_none());
    }

    #[test]
    fn f9d2b4_press_resolves_fresh_pose_and_release_commits_only_press() {
        use maxcraft_viewport::PlacementTarget;
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        f9c_create(&mut workspace,"Surface");
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        let settings=workspace.dialogs.reference_settings();
        workspace.dispatch("Edit Working Pivot");
        let edit=workspace.working_edit.as_mut().unwrap();
        edit.placement=true;
        edit.target=PlacementTarget::Vertex;
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let a=rect.center()+Vec2::new(23.,-23.);
        let b=rect.center()+Vec2::new(-23.,-23.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(a)]);
        render(&mut workspace,vec![]);
        let hover=workspace.working_hover_candidate(None).unwrap();
        render(&mut workspace,vec![egui::Event::PointerMoved(b),button(b,true)]);
        let candidate=workspace.working_place_candidate().unwrap();
        assert_ne!(candidate,hover);
        assert!(workspace.working_hover.is_none());
        assert_eq!(candidate.origin().unwrap().to_array(),[-0.5,0.5,1.]);
        assert_eq!(workspace.dialogs.reference_settings(),settings);
        render(&mut workspace,vec![button(b,false)]);
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(candidate));
        assert!(workspace.working_place.is_none());
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn f9d2b4_hover_invalidates_on_mode_reference_and_scene_changes() {
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        let id=f9c_create(&mut workspace,"Surface");
        workspace.dispatch("Edit Working Pivot");
        workspace.working_edit.as_mut().unwrap().placement=true;
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let point=rect.center();
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(point)]);
        render(&mut workspace,vec![]);
        assert!(workspace.working_hover_candidate(None).is_some());
        let mut reference=workspace.dialogs.reference_settings();
        reference.show_pivot = !reference.show_pivot;
        workspace.dialogs.restore_reference_settings(reference);
        assert!(workspace.working_hover_candidate(None).is_none());
        render(&mut workspace,vec![]);
        assert!(workspace.working_hover_candidate(None).is_some());
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::RenameNode {id,name:"Changed"}).unwrap();
        assert!(workspace.working_hover_candidate(None).is_none());
        render(&mut workspace,vec![]);
        assert!(workspace.working_hover_candidate(None).is_some());
        workspace.dispatch("Select and Move");
        assert!(workspace.working_hover.is_none());
        assert!(workspace.working_hover_candidate(None).is_none());
        workspace.dispatch("Edit Working Pivot");
        assert!(workspace.working_edit.is_none());
    }

    #[test]
    fn f9d2b3b_outside_vertex_click_previews_and_commits_without_scene_edit() {
        use maxcraft_viewport::PlacementTarget;
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        f9c_create(&mut workspace,"Surface");
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        let settings=workspace.dialogs.reference_settings();
        workspace.dispatch("Edit Working Pivot");
        let edit=workspace.working_edit.as_mut().unwrap();
        edit.placement=true;
        edit.target=PlacementTarget::Vertex;
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let point=rect.center()+Vec2::new(23.,-23.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(point),button(point,true)]);
        let candidate=workspace.working_place_candidate().unwrap();
        assert_eq!(candidate.origin().unwrap().to_array(),[0.5,0.5,1.]);
        assert_eq!(workspace.dialogs.reference_settings(),settings);
        render(&mut workspace,vec![button(point,false)]);
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(candidate));
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn f9d2b3_face_center_click_is_preference_only_and_mode_is_transient() {
        use maxcraft_viewport::PlacementTarget;
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        f9c_create(&mut workspace,"Surface");
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        let settings=workspace.dialogs.reference_settings();
        workspace.dispatch("Edit Working Pivot");
        let edit=workspace.working_edit.as_mut().unwrap();
        edit.placement=true;
        edit.target=PlacementTarget::FaceCenter;
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let point=rect.center()+Vec2::new(8.,-8.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(point),button(point,true)]);
        let candidate=workspace.working_place_candidate().unwrap();
        assert_eq!(candidate.origin().unwrap().to_array(),[0.,0.,1.]);
        assert_eq!(workspace.dialogs.reference_settings(),settings);
        render(&mut workspace,vec![button(point,false)]);
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(candidate));
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.dispatch("Select and Move");
        assert_eq!(workspace.working_edit.unwrap().target,PlacementTarget::FaceCenter);
        workspace.dispatch("Edit Working Pivot");
        workspace.dispatch("Edit Working Pivot");
        assert_eq!(workspace.working_edit.unwrap().target,PlacementTarget::Surface);
    }

    #[test]
    fn f9d2b2_aligned_surface_click_previews_and_commits_pose_only() {
        use maxcraft_core::Vec3 as WorldVec3;
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Front);
        workspace.cube_visibility=CubeVisibility::Hidden;
        f9c_create(&mut workspace,"Surface");
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        let settings=workspace.dialogs.reference_settings();
        workspace.dispatch("Edit Working Pivot");
        let edit=workspace.working_edit.as_mut().unwrap();
        edit.placement=true;
        edit.align_normal=true;
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let point=rect.center()-Vec2::new(0.,20.);
        let (_,normal)=crate::real_viewport::pick_working_surface_normal(
            workspace.scene_adapter.state(),workspace.views[0],rect,point).unwrap().unwrap();
        assert!(normal.distance(WorldVec3::Y.try_scale(-1.0).unwrap()).unwrap()<1e-8);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(point),button(point,true)]);
        let candidate=workspace.working_place_candidate().unwrap();
        assert!(candidate.orientation().unwrap().rotate(WorldVec3::Z).unwrap().distance(normal).unwrap()<3e-5);
        assert_eq!(workspace.dialogs.reference_settings(),settings);
        assert_eq!(workspace.scene_adapter.state(),&before);
        render(&mut workspace,vec![button(point,false)]);
        assert!(workspace.working_place.is_none());
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(candidate));
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.dispatch("Select and Move");
        assert!(!workspace.working_edit.unwrap().placement);
        assert!(workspace.working_edit.unwrap().align_normal);
        workspace.dispatch("Edit Working Pivot");
        workspace.dispatch("Edit Working Pivot");
        assert!(!workspace.working_edit.unwrap().align_normal);
    }

    #[test]
    fn f9d2b1_surface_click_commits_preference_only_and_keeps_rotation() {
        use maxcraft_core::{Quaternion,Vec3 as WorldVec3};
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        f9c_create(&mut workspace,"Surface");
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        let mut settings=workspace.dialogs.reference_settings();
        let pose=settings.real_coordinate_frame(7).unwrap().with_orientation(
            Quaternion::from_axis_angle(WorldVec3::Z,0.5).unwrap()).unwrap();
        settings.set_working_frame(pose);
        workspace.dialogs.restore_reference_settings(settings);
        workspace.dispatch("Edit Working Pivot");
        workspace.working_edit.as_mut().unwrap().placement=true;
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let point=rect.center();
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(point),button(point,true)]);
        let candidate=workspace.working_place_candidate().unwrap();
        assert!(candidate.origin().unwrap().z()>0.);
        assert_eq!(candidate.orientation().unwrap(),pose.orientation().unwrap());
        assert_eq!(workspace.dialogs.reference_settings(),settings);
        render(&mut workspace,vec![button(point,false)]);
        assert!(workspace.working_place.is_none());
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(candidate));
        assert!(workspace.dialogs.reference_settings().show_pivot);
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.dispatch("Select and Move");
        assert!(!workspace.working_edit.unwrap().placement);
    }

    #[test]
    fn f9d2b1_surface_click_rejects_stale_document_and_drag() {
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        let id=f9c_create(&mut workspace,"Surface");
        workspace.dispatch("Edit Working Pivot");
        workspace.working_edit.as_mut().unwrap().placement=true;
        let settings=workspace.dialogs.reference_settings();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let point=rect.center();
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(point),button(point,true)]);
        assert!(workspace.working_place.is_some());
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::RenameNode {id,name:"Changed"}).unwrap();
        render(&mut workspace,vec![button(point,false)]);
        assert!(workspace.working_place.is_none());
        assert_eq!(workspace.dialogs.reference_settings(),settings);
        render(&mut workspace,vec![egui::Event::PointerMoved(point),button(point,true)]);
        assert!(workspace.working_place.is_some());
        let end=point+Vec2::new(50.,0.);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        render(&mut workspace,vec![button(end,false)]);
        assert!(workspace.working_place.is_none());
        assert_eq!(workspace.dialogs.reference_settings(),settings);
    }

    #[test]
    fn f9d2a_working_edit_keeps_object_tools_and_blocks_scene_commands() {
        let mut workspace=Workspace::initial();
        let id=f9c_create(&mut workspace,"Keep");
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        workspace.dispatch("Select and Scale");
        workspace.toolbar.set_reference_index(3);
        workspace.toolbar.set_center(2);
        let tools=workspace.toolbar.selection_tools();
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        workspace.dispatch("Edit Working Pivot");
        assert!(workspace.working_edit.is_some());
        assert!(!workspace.dialogs.is_open());
        assert!(!workspace.sample_operation_enabled("Select None"));
        workspace.dispatch("Select None");
        workspace.dispatch("Delete");
        workspace.dispatch("Undo");
        workspace.dispatch("Select and Rotate");
        assert_eq!(workspace.working_edit.unwrap().mode,maxcraft_viewport::GizmoMode::Rotate);
        workspace.dispatch("Select and Move");
        assert_eq!(workspace.working_edit.unwrap().mode,maxcraft_viewport::GizmoMode::Move);
        assert_eq!(workspace.toolbar.selection_tools(),tools);
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.dispatch("Edit Working Pivot");
        assert!(workspace.working_edit.is_none());
        assert_eq!(workspace.toolbar.selection_tools(),tools);
    }

    #[test]
    fn f9d2a_viewport_move_release_commits_pose_only() {
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        let id=f9c_create(&mut workspace,"Keep");
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        workspace.dispatch("Edit Working Pivot");
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        let settings=workspace.dialogs.reference_settings();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start=rect.center()+Vec2::new(34.,0.);
        let end=start+Vec2::new(40.,0.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let candidate=workspace.working_drag.as_ref().unwrap().drag.candidate().unwrap();
        assert_eq!(candidate.origin().unwrap(),maxcraft_core::Vec3::X);
        assert_eq!(workspace.dialogs.reference_settings(),settings);
        assert_eq!(workspace.scene_adapter.state(),&before);
        render(&mut workspace,vec![button(end,false)]);
        assert!(workspace.working_drag.is_none());
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(candidate));
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.capture_view_preferences();
        let record=workspace.docking.view_preferences();
        assert_eq!(Preferences::decode(&record.encode()),Some(record));
    }

    #[test]
    fn f9d2a_viewport_rotation_release_and_stale_document_guard() {
        use maxcraft_core::Vec3 as WorldVec3;
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        let id=f9c_create(&mut workspace,"Keep");
        workspace.dispatch("Edit Working Pivot");
        workspace.dispatch("Select and Rotate");
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start=rect.center()+Vec2::new(30.,-30.);
        let end=rect.center()+Vec2::new(-30.,-30.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let candidate=workspace.working_drag.as_ref().unwrap().drag.candidate().unwrap();
        assert!(candidate.orientation().unwrap().rotate(WorldVec3::X).unwrap().distance(WorldVec3::Y).unwrap()<1e-8);
        assert_eq!(candidate.origin().unwrap(),WorldVec3::ZERO);
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(candidate));
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        // Start another capture, then invalidate it through an external
        // document change. A late release must not apply its candidate.
        workspace.dispatch("Select and Move");
        let start=rect.center()-Vec2::new(0.,34.);
        let end=start-Vec2::new(0.,40.);
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        assert!(workspace.working_drag.is_some());
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::RenameNode {id,name:"Renamed externally"}).unwrap();
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![button(end,false)]);
        assert!(workspace.working_drag.is_none());
        assert_eq!(workspace.dialogs.reference_settings().real_coordinate_frame(7),Some(candidate));
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn f9d2a_viewport_escape_cancels_candidate_and_profile_switch_exits_mode() {
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        let layout=workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Working edit",layout));
        workspace.dispatch("Edit Working Pivot");
        let reference=workspace.dialogs.reference_settings();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start=rect.center()+Vec2::new(34.,0.);
        let end=start+Vec2::new(40.,0.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE};
        render(&mut workspace,vec![]);
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        assert!(workspace.working_drag.is_some());
        render(&mut workspace,vec![egui::Event::Key {key:egui::Key::Escape,physical_key:Some(egui::Key::Escape),pressed:true,repeat:false,modifiers:egui::Modifiers::NONE}]);
        assert!(workspace.working_drag.is_none());
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.dialogs.reference_settings(),reference);
        assert!(workspace.switch_profile(0));
        assert!(workspace.working_edit.is_none());
        assert!(workspace.working_drag.is_none());
    }

    #[test]
    fn f9d1_workspace_alignment_is_preference_only_and_persists() {
        use maxcraft_core::{Quaternion,Transform,Vec3 as WorldVec3};
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let mut workspace=Workspace::initial();
        let rotation=Quaternion::from_axis_angle(WorldVec3::X,std::f64::consts::FRAC_PI_2).unwrap();
        let transform=Transform::new(WorldVec3::new(1.,2.,3.).unwrap(),rotation,WorldVec3::ONE);
        let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
            name:"Reference",transform,params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else {panic!("box");};
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&[id]}).unwrap();
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        assert!(workspace.sample_operation_enabled("Set Working Pivot from Selection"));
        workspace.dispatch("Set Working Pivot from Selection");
        let settings=workspace.dialogs.reference_settings();
        assert!(settings.show_pivot);
        assert_eq!(settings.real_pivot_position().unwrap(),transform.translation());
        assert!(settings.real_coordinate_frame(7).unwrap().orientation().unwrap().rotate(WorldVec3::Y).unwrap().distance(WorldVec3::Z).unwrap()<1e-8);
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.capture_view_preferences();
        let record=workspace.docking.view_preferences();
        assert_eq!(Preferences::decode(&record.encode()),Some(record));
        workspace.dispatch("Reset Working Pivot");
        assert_eq!(workspace.dialogs.reference_settings().real_pivot_position().unwrap(),WorldVec3::ZERO);
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn viewport_center_working_toggle_defaults_center_but_allows_override() {
        let mut workspace = Workspace::initial();
        workspace.dispatch("Use Working Pivot");
        assert!(workspace.dialogs.reference_settings().use_pivot);
        assert_eq!(workspace.toolbar.selection_tools().center,crate::real_center::COORDINATE_CENTER);
        let mut tools = workspace.toolbar.selection_tools();
        tools.center = 1;
        workspace.toolbar.restore_selection_tools(tools);
        workspace.dispatch("Show Working Pivot");
        assert_eq!(workspace.toolbar.selection_tools().center,1);
        workspace.dispatch("Use Working Pivot");
        assert!(!workspace.dialogs.reference_settings().use_pivot);
        assert_eq!(workspace.toolbar.selection_tools().center,1);
    }

    #[test]
    fn viewport_reference_pick_preserves_selection_and_history() {
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Move");
        let mut tools=workspace.toolbar.selection_tools();
        tools.coordinates=crate::real_reference::PICK;
        workspace.toolbar.restore_selection_tools(tools);
        let create=|workspace:&mut Workspace,name,transform| {
            let maxcraft_scene::SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
                name,transform,params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            id
        };
        let id=create(&mut workspace,"Target",maxcraft_core::Transform::IDENTITY);
        let reference=create(&mut workspace,"Reference",maxcraft_core::Transform::new(
            maxcraft_core::Vec3::new(3.,0.,0.).unwrap(),maxcraft_core::Quaternion::from_axis_angle(maxcraft_core::Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),maxcraft_core::Vec3::ONE));
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        workspace.picking_reference=true;
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let point=rect.center()+Vec2::new(120.,0.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pressed|egui::Event::PointerButton {
            pos:point,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(point),button(true)]);
        render(&mut workspace,vec![button(false)]);
        assert_eq!(workspace.picked_reference,Some(reference));
        assert_eq!(workspace.pick_history.menu(workspace.scene_adapter.state(),Some(reference)).recent,vec![(reference,"Reference".to_owned())]);
        assert!(!workspace.picking_reference);
        assert!(workspace.real_move.is_none());
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.capture_view_preferences();
        assert_eq!(workspace.docking.view_preferences().selection_tools.coordinates,crate::real_reference::PICK);
    }

    #[test]
    fn viewport_constraint_direct_move_respects_lock_and_one_transaction() {
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Move");
        workspace.views[0].selection.axis=0;
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name:"Constraint box",transform:maxcraft_core::Transform::IDENTITY,
            params:maxcraft_geometry::BoxParams {width:6.,length:6.,..Default::default()}.into(),
        }).unwrap() else {panic!("box");};
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SetSelectionLocked {locked:true}).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start=rect.center()+Vec2::new(80.,-70.);
        let end=start+Vec2::new(40.,-30.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        assert_eq!(crate::real_viewport::pick_point(workspace.scene_adapter.state(),workspace.views[0],rect,start).unwrap(),crate::real_viewport::PointPick::Blocked);
        assert_eq!(crate::real_viewport::pick_transform_surface(workspace.scene_adapter.state(),workspace.views[0],rect,start).unwrap(),crate::real_viewport::PointPick::Hit(id));
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        assert_eq!(drag.handle,maxcraft_viewport::GizmoHandle::Axis(maxcraft_viewport::GizmoAxis::X));
        let next=drag.candidate().unwrap().1;
        assert!(next.translation().distance(maxcraft_core::Vec3::X).unwrap()<1e-8);
        assert_eq!(workspace.scene_adapter.state(),&before);
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),next);
        assert!(workspace.scene_adapter.state().selection_locked());
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&before);
    }

    #[test]
    fn viewport_constraint_shortcuts_and_persisted_view_settings() {
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        let initial=workspace.views[1].selection.axis;
        for (key,expected) in [(egui::Key::F5,0),(egui::Key::F6,1),(egui::Key::F7,2),
            (egui::Key::F8,3),(egui::Key::F8,5),(egui::Key::F8,4),(egui::Key::F8,3)]
        {
            for pressed in [true,false] {
                let input=egui::RawInput {
                    screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(1280.,900.))),
                    events:vec![egui::Event::Key {key,physical_key:Some(key),pressed,repeat:false,modifiers:egui::Modifiers::NONE}],
                    ..Default::default()
                };
                let _=ctx.run(input,|ctx| {workspace.render(ctx);});
            }
            assert_eq!(workspace.views[0].selection.axis,expected);
            assert_eq!(workspace.views[1].selection.axis,initial);
        }
        workspace.capture_view_preferences();
        let preferences=workspace.docking.view_preferences();
        assert_eq!(Preferences::decode(&preferences.encode()),Some(preferences));
        assert_eq!(preferences.views[0].selection.axis,3);
        workspace.views[0].selection.axis=crate::viewport_constraints::FREE;
        workspace.restore_view_preferences();
        assert_eq!(workspace.views[0].selection.axis,3);
    }

    #[test]
    fn viewport_scale_gizmo_center_commits_once_and_undoes() {
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Scale");
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name:"Scale box",transform:maxcraft_core::Transform::IDENTITY,
            params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else {panic!("box");};
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start=rect.center();
        let end=start-Vec2::new(0.,theme::GIZMO_PREVIEW_LENGTH);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let baseline=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        assert_eq!(drag.handle,maxcraft_viewport::GizmoHandle::Uniform);
        assert_eq!(workspace.views[0].selection.axis,crate::viewport_constraints::FREE);
        assert_eq!(drag.scale_factors(),Some([2.;3]));
        let transform=drag.candidate().unwrap().1;
        assert_eq!(transform.scale().to_array(),[2.;3]);
        assert!(workspace.real_region_drag.is_none());
        assert_eq!(workspace.scene_adapter.state(),&baseline);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        render(&mut workspace,vec![button(end,false)]);
        assert!(workspace.real_move.is_none());
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),transform);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&baseline);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),transform);
    }

    #[test]
    fn f8_audit_stale_heterogeneous_release_does_not_commit() {
        use maxcraft_core::{Quaternion,Transform,Vec3 as WorldVec3};
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Move");
        let mut tools=workspace.toolbar.selection_tools();
        tools.coordinates=4;
        workspace.toolbar.restore_selection_tools(tools);
        let q=Quaternion::from_axis_angle(WorldVec3::Z,std::f64::consts::FRAC_PI_2).unwrap();
        let mut ids=Vec::new();
        for (x,rotation) in [(-2.,Quaternion::IDENTITY),(2.,q)] {
            let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
                name:"Box",transform:Transform::new(WorldVec3::new(x,0.,0.).unwrap(),rotation,WorldVec3::ONE),
                params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            ids.push(id);
        }
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&ids}).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before=workspace.scene_adapter.state().clone();
        let camera=crate::real_viewport::camera_for(workspace.views[0],crate::real_viewport::viewport_size(rect).unwrap()).unwrap();
        let pivot=before.world_matrix(ids[1]).unwrap().transform_point(WorldVec3::ZERO).unwrap();
        let projected=camera.project(pivot).unwrap().unwrap().position();
        let start=rect.min+Vec2::new(projected.x() as f32,projected.y() as f32-34.);
        let end=start-Vec2::new(0.,40.);
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        assert_eq!(drag.target_id(),ids[1]);
        assert_eq!(drag.root_operations().unwrap().len(),2);
        assert!(drag.preview().is_some());
        assert_eq!(workspace.scene_adapter.state(),&before);
        // An external edit invalidates the captured revision, even if the
        // same selection and tool are still active.
        workspace.scene_adapter_mut().execute(SceneCommand::RenameNode {id:ids[0],name:"Changed during drag"}).unwrap();
        let changed=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![button(end,false)]);
        assert!(workspace.real_move.is_none());
        assert_eq!(workspace.scene_adapter.revision(),revision);
        assert_eq!(workspace.scene_adapter.state(),&changed);
    }


    #[test]
    fn viewport_heterogeneous_local_move_commits_one_transaction() {
        use maxcraft_core::{Quaternion,Transform,Vec3 as WorldVec3};
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Move");
        let mut tools=workspace.toolbar.selection_tools();
        tools.coordinates=4;
        workspace.toolbar.restore_selection_tools(tools);
        let q=Quaternion::from_axis_angle(WorldVec3::Z,std::f64::consts::FRAC_PI_2).unwrap();
        let mut ids=Vec::new();
        for (x,rotation) in [(-2.,Quaternion::IDENTITY),(2.,q)] {
            let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
                name:"Box",transform:Transform::new(WorldVec3::new(x,0.,0.).unwrap(),rotation,WorldVec3::ONE),
                params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            ids.push(id);
        }
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&ids}).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before=workspace.scene_adapter.state().clone();
        let camera=crate::real_viewport::camera_for(workspace.views[0],crate::real_viewport::viewport_size(rect).unwrap()).unwrap();
        let pivot=before.world_matrix(ids[1]).unwrap().transform_point(WorldVec3::ZERO).unwrap();
        let projected=camera.project(pivot).unwrap().unwrap().position();
        let start=rect.min+Vec2::new(projected.x() as f32,projected.y() as f32-34.);
        let end=start-Vec2::new(0.,40.);
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        assert_eq!(drag.target_id(),ids[1]);
        assert_eq!(drag.root_operations().unwrap().len(),2);
        let preview=drag.preview().unwrap().0.clone();
        assert_eq!(workspace.scene_adapter.state(),&before);
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert_eq!(workspace.scene_adapter.state(),&preview);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&before);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state(),&preview);
    }

    #[test]
    fn viewport_multi_reference_local_move_commits_once() {
        use maxcraft_core::{Quaternion,Transform,Vec3 as WorldVec3};
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Move");
        let mut tools=workspace.toolbar.selection_tools();
        tools.coordinates=4;
        workspace.toolbar.restore_selection_tools(tools);
        let q=Quaternion::from_axis_angle(WorldVec3::Z,std::f64::consts::FRAC_PI_2).unwrap();
        let mut ids=Vec::new();
        for x in [-2.,2.] {
            let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
                name:"Box",transform:Transform::new(WorldVec3::new(x,0.,0.).unwrap(),q,WorldVec3::ONE),
                params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            ids.push(id);
        }
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&ids}).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start=rect.center()-Vec2::new(0.,34.);
        let end=start-Vec2::new(0.,40.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        let delta=drag.selection_displacement().unwrap();
        assert!(delta.distance(WorldVec3::Y).unwrap()<1e-8);
        assert_eq!(workspace.views[0].selection.axis,0);
        let preview=drag.preview().unwrap().0.clone();
        assert_eq!(workspace.scene_adapter.state(),&before);
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert_eq!(workspace.scene_adapter.state(),&preview);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&before);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state(),&preview);
    }

    #[test]
    fn viewport_multi_scale_gizmo_commits_once() {
        use maxcraft_core::{Quaternion,Transform,Vec3 as WorldVec3};
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Scale");
        let mut tools=workspace.toolbar.selection_tools();
        tools.coordinates=2;
        tools.center=1;
        workspace.toolbar.restore_selection_tools(tools);
        let mut ids=Vec::new();
        for x in [-2.,2.] {
            let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
                name:"Box",transform:Transform::new(WorldVec3::new(x,0.,0.).unwrap(),Quaternion::IDENTITY,WorldVec3::ONE),
                params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            ids.push(id);
        }
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&ids}).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start=rect.center();
        let end=start-Vec2::new(0.,theme::GIZMO_PREVIEW_LENGTH);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        assert!(drag.selection_scale().is_some());
        let preview=drag.preview().unwrap().0.clone();
        assert_eq!(workspace.scene_adapter.state(),&before);
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert_eq!(workspace.scene_adapter.state(),&preview);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&before);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state(),&preview);
    }

    #[test]
    fn viewport_multi_rotate_gizmo_commits_once() {
        use maxcraft_core::{Quaternion,Transform,Vec3 as WorldVec3};
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Rotate");
        let mut tools=workspace.toolbar.selection_tools();
        tools.coordinates=2;
        tools.center=1;
        workspace.toolbar.restore_selection_tools(tools);
        let mut ids=Vec::new();
        for x in [-2.,2.] {
            let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
                name:"Box",transform:Transform::new(WorldVec3::new(x,0.,0.).unwrap(),Quaternion::IDENTITY,WorldVec3::ONE),
                params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            ids.push(id);
        }
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&ids}).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let c=rect.center();
        let start=c+Vec2::new(30.,-30.);
        let end=c+Vec2::new(-30.,-30.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        assert!(drag.selection_rotation().is_some());
        let preview=drag.preview().unwrap().0.clone();
        assert_eq!(workspace.scene_adapter.state(),&before);
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert_eq!(workspace.scene_adapter.state(),&preview);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&before);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state(),&preview);
    }

    #[test]
    fn viewport_rotate_gizmo_accumulates_samples_and_commits_once() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.views[0] = ViewState::new(ViewKind::Top);
        workspace.cube_visibility = CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Rotate");
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name:"Rotate box",transform:maxcraft_core::Transform::IDENTITY,
            params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let c=rect.center();
        // Integer offsets keep the four quarter-turn samples exactly symmetric.
        let d=30.0;
        let points=[c+Vec2::new(d,-d),c+Vec2::new(-d,-d),c+Vec2::new(-d,d),c+Vec2::new(d,d)];
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {
                egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));
            });
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let baseline=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(points[0]),button(points[0],true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(points[1])]);
        assert_eq!(workspace.real_move.as_ref().unwrap().drag.handle,maxcraft_viewport::GizmoHandle::Ring(maxcraft_viewport::GizmoAxis::Z));
        assert_eq!(workspace.views[0].selection.axis,2);
        render(&mut workspace,[points[2],points[3],points[0],points[1]].into_iter().map(egui::Event::PointerMoved).collect());
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        assert!((drag.angle().unwrap().to_degrees()-450.).abs()<1e-5);
        let transform=drag.candidate().unwrap().1;
        assert!(transform.rotation().rotate(maxcraft_core::Vec3::X).unwrap().distance(maxcraft_core::Vec3::Y).unwrap()<1e-8);
        assert!(workspace.real_region_drag.is_none());
        assert_eq!(workspace.scene_adapter.state(),&baseline);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        render(&mut workspace,vec![button(points[1],false)]);
        assert!(workspace.real_move.is_none());
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),transform);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&baseline);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),transform);
    }

    #[test]
    fn viewport_pivot_mode_routes_release_to_independent_edit() {
        use maxcraft_scene::PivotEdit;
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.panel = 2;
        workspace.active_view = 0;
        workspace.views[0] = ViewState::new(ViewKind::Top);
        workspace.cube_visibility = CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Move");
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name:"Pivot box",transform:maxcraft_core::Transform::IDENTITY,
            params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        workspace.set_pivot_edit(Some(PivotEdit::PivotOnly));
        assert_eq!(workspace.active_pivot_edit(),Some(PivotEdit::PivotOnly));
        assert!(!workspace.sample_operation_enabled("Transform Type-In"));
        let rect = Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start = rect.center()+Vec2::new(34.,0.);
        let end = start+Vec2::new(40.,0.);
        let render = |workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),
                events,..Default::default()
            };
            let _ = ctx.run(input,|ctx| {
                egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));
            });
        };
        let button = |pos,pressed| egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before = workspace.scene_adapter.state().clone();
        let revision = workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let active = workspace.real_move.as_ref().unwrap();
        let (_,transform) = active.drag.candidate().unwrap();
        assert_eq!(active.drag.edit(),Some(PivotEdit::PivotOnly));
        assert!((transform.translation().x()-1.0).abs()<1e-8);
        assert_eq!(workspace.scene_adapter.state(),&before);
        render(&mut workspace,vec![button(end,false)]);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),transform);
        assert_eq!(workspace.scene_adapter.state().geometry_matrix(id).unwrap(),before.geometry_matrix(id).unwrap());
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&before);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),transform);
        workspace.panel = 1;
        assert!(workspace.active_pivot_edit().is_none());
    }

    #[test]
    fn viewport_multi_move_gizmo_commits_and_undoes_one_transaction() {
        use maxcraft_core::{Quaternion, Transform, Vec3 as WorldVec3};
        use maxcraft_scene::{SceneCommand, SceneCommandOutcome, SelectionMode};
        let ctx=egui::Context::default();
        let mut workspace=Workspace::initial();
        workspace.active_view=0;
        workspace.views[0]=ViewState::new(ViewKind::Top);
        workspace.cube_visibility=CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Move");
        let mut tools=workspace.toolbar.selection_tools();
        tools.coordinates=2;
        workspace.toolbar.restore_selection_tools(tools);
        let mut ids=Vec::new();
        for x in [-2.,2.] {
            let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
                name:"Box",transform:Transform::new(WorldVec3::new(x,0.,0.).unwrap(),Quaternion::IDENTITY,WorldVec3::ONE),
                params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            ids.push(id);
        }
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&ids}).unwrap();
        let rect=Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start=rect.center()+Vec2::new(34.,0.);
        let end=start+Vec2::new(40.,0.);
        let render=|workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events,..Default::default()};
            let _=ctx.run(input,|ctx| {egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));});
        };
        let button=|pos,pressed|egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let drag=&workspace.real_move.as_ref().unwrap().drag;
        let delta=drag.selection_displacement().unwrap();
        assert!(delta.distance(WorldVec3::X).unwrap()<1e-8);
        let preview=drag.preview().unwrap().0.clone();
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        render(&mut workspace,vec![button(end,false)]);
        assert!(workspace.real_move.is_none());
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert_eq!(workspace.scene_adapter.state(),&preview);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&before);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state(),&preview);
        // Escape cancels the next multi-selection candidate.
        let revision=workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(end),button(end,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end+Vec2::new(30.,0.))]);
        assert!(workspace.real_move.as_ref().and_then(|active|active.drag.selection_displacement()).is_some());
        render(&mut workspace,vec![egui::Event::Key {
            key:egui::Key::Escape,physical_key:Some(egui::Key::Escape),pressed:true,
            repeat:false,modifiers:egui::Modifiers::NONE,
        }]);
        render(&mut workspace,vec![button(end+Vec2::new(30.,0.),false)]);
        assert!(workspace.real_move.is_none());
        assert_eq!(workspace.scene_adapter.state(),&preview);
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn viewport_move_gizmo_previews_and_commits_one_transaction() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.views[0] = ViewState::new(ViewKind::Top);
        workspace.cube_visibility = CubeVisibility::Hidden;
        workspace.toolbar.select_mode("Move");
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Move box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[id],
        }).unwrap();
        let rect = Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let start = rect.center()+Vec2::new(34.,0.);
        let end = start+Vec2::new(40.,0.);
        let render = |workspace:&mut Workspace,events:Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),
                events,..Default::default()
            };
            let _ = ctx.run(input,|ctx| {
                egui::CentralPanel::default().show(ctx,|ui|workspace.draw_view(ui,rect,0));
            });
        };
        let button = |pos,pressed| egui::Event::PointerButton {
            pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before = workspace.scene_adapter.state().clone();
        let revision = workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        let active = workspace.real_move.as_ref().unwrap();
        assert_eq!(workspace.views[0].selection.axis,0);
        let (_,transform) = active.drag.candidate().unwrap();
        assert!((transform.translation().x()-1.0).abs()<1e-8);
        assert!(workspace.real_region_drag.is_none());
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
        render(&mut workspace,vec![button(end,false)]);
        assert!(workspace.real_move.is_none());
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),transform);
        assert_eq!(workspace.scene_adapter.revision(),revision+1);
        assert!(workspace.scene_adapter.state().is_selected(id));
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state(),&before);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state().node(id).unwrap().local_transform(),transform);

        // A second drag followed by Escape is discarded, even when the
        // physical pointer is released afterward.
        let baseline = workspace.scene_adapter.state().clone();
        let revision = workspace.scene_adapter.revision();
        render(&mut workspace,vec![egui::Event::PointerMoved(end),button(end,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end+Vec2::new(30.,0.))]);
        assert!(workspace.real_move.as_ref().and_then(|active|active.drag.candidate()).is_some());
        render(&mut workspace,vec![egui::Event::Key {
            key:egui::Key::Escape,physical_key:Some(egui::Key::Escape),pressed:true,
            repeat:false,modifiers:egui::Modifiers::NONE,
        }]);
        assert!(workspace.real_move.is_none());
        render(&mut workspace,vec![button(end+Vec2::new(30.,0.),false)]);
        assert_eq!(workspace.scene_adapter.state(),&baseline);
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn viewport_paint_region_commits_continuous_stroke_on_release() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.cube_visibility = CubeVisibility::Hidden;
        let mut tools = workspace.toolbar.selection_tools();
        tools.region = 4;
        tools.crossing = true;
        workspace.toolbar.restore_selection_tools(tools);
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Paint box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        let rect = Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let c = rect.center();
        let start = c-Vec2::new(100.,0.);
        let end = c+Vec2::new(100.,0.);
        let render = |workspace: &mut Workspace, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),
                events, ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| workspace.draw_view(ui,rect,0));
            });
        };
        let button = |pos,pressed| egui::Event::PointerButton {
            pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before = workspace.scene_adapter.summary();
        render(&mut workspace,vec![egui::Event::PointerMoved(start),button(start,true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(end)]);
        assert!(workspace.real_lasso.as_ref().is_some_and(|stroke| stroke.paint));
        assert_eq!(workspace.scene_adapter.summary(),before);
        render(&mut workspace,vec![button(end,false)]);
        assert!(workspace.real_lasso.is_none());
        assert!(workspace.scene_adapter.state().is_selected(id));
        assert!(!workspace.maximized);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state().selection_count(),0);
        workspace.scene_adapter.redo();
        assert!(workspace.scene_adapter.state().is_selected(id));
    }

    #[test]
    fn viewport_lasso_region_commits_only_on_release_and_undoes_as_batch() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.cube_visibility = CubeVisibility::Hidden;
        let mut tools = workspace.toolbar.selection_tools();
        tools.region = 3;
        tools.crossing = false;
        workspace.toolbar.restore_selection_tools(tools);
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Lasso box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        let rect = Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let c = rect.center();
        let points = [c+Vec2::new(-100.,-100.),c+Vec2::new(100.,-100.),c+Vec2::new(100.,100.),c+Vec2::new(-100.,100.)];
        let render = |workspace: &mut Workspace, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),
                events, ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| workspace.draw_view(ui,rect,0));
            });
        };
        let button = |pos,pressed| egui::Event::PointerButton {
            pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
        };
        render(&mut workspace,vec![]);
        let before = workspace.scene_adapter.summary();
        render(&mut workspace,vec![egui::Event::PointerMoved(points[0]),button(points[0],true)]);
        render(&mut workspace,vec![egui::Event::PointerMoved(points[1])]);
        assert!(workspace.real_lasso.is_some());
        render(&mut workspace,vec![egui::Event::PointerMoved(points[2]),egui::Event::PointerMoved(points[3])]);
        assert_eq!(workspace.scene_adapter.summary(),before);
        render(&mut workspace,vec![button(points[3],false)]);
        assert!(workspace.real_lasso.is_none());
        assert!(workspace.scene_adapter.state().is_selected(id));
        assert!(!workspace.maximized);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state().selection_count(),0);
        workspace.scene_adapter.redo();
        assert!(workspace.scene_adapter.state().is_selected(id));
    }

    #[test]
    fn viewport_fence_region_closes_once_and_undoes_as_batch() {
        let mut workspace = Workspace::initial();
        let mut tools = workspace.toolbar.selection_tools();
        tools.region = 2;
        workspace.toolbar.restore_selection_tools(tools);
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Fence box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        let rect = Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let c = rect.center();
        let points = [c+Vec2::new(-100.,-100.),c+Vec2::new(100.,-100.),c+Vec2::new(100.,100.),c+Vec2::new(-100.,100.)];
        let before = workspace.scene_adapter.summary();
        for point in points {
            workspace.fence_click(0,rect,point,false,maxcraft_scene::SelectionMode::Replace);
            assert_eq!(workspace.scene_adapter.summary(),before);
        }
        workspace.fence_click(0,rect,points[3],true,maxcraft_scene::SelectionMode::Replace);
        assert!(workspace.real_fence.is_none());
        assert!(workspace.scene_adapter.state().is_selected(id));
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state().selection_count(),0);
        workspace.scene_adapter.redo();
        assert!(workspace.scene_adapter.state().is_selected(id));
    }

    #[test]
    fn viewport_fence_region_rejects_invalid_shape_without_selection_change() {
        let mut workspace = Workspace::initial();
        let rect = Rect::from_min_size(Pos2::new(20.,20.),Vec2::new(600.,400.));
        let c = rect.center();
        let points = [c+Vec2::new(-100.,-100.),c+Vec2::new(100.,100.),c+Vec2::new(100.,-100.),c+Vec2::new(-100.,100.)];
        let before = workspace.scene_adapter.summary();
        for point in points {
            workspace.fence_click(0,rect,point,false,maxcraft_scene::SelectionMode::Replace);
        }
        workspace.fence_click(0,rect,points[0],false,maxcraft_scene::SelectionMode::Replace);
        assert!(workspace.real_fence.is_none());
        assert_eq!(workspace.scene_adapter.summary(),before);
        assert_eq!(workspace.viewport_fit_status,Some("Viewport selection unavailable"));
    }

    #[test]
    fn viewport_circular_region_preserves_origin_and_clamps_endpoint() {
        use crate::real_viewport::RegionArea;
        let rect = Rect::from_min_size(Pos2::new(20.0, 30.0), Vec2::new(600.0, 400.0));
        let start = rect.center();
        assert_eq!(RealRegionKind::Circle.area(start, start + Vec2::new(30.0, 40.0), rect),
            RegionArea::Circle { center: start, radius: 50.0 });
        assert_eq!(RealRegionKind::Circle.area(start, Pos2::new(rect.right() + 100.0, start.y), rect),
            RegionArea::Circle { center: start, radius: 300.0 });
        assert_eq!(RealRegionKind::from_key("Circular Selection Region"), Some(RealRegionKind::Circle));
        assert_eq!(RealRegionKind::from_key("Lasso Selection Region"), None);
    }

    #[test]
    fn viewport_circular_region_commits_on_release_and_undoes_once() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.cube_visibility = CubeVisibility::Hidden;
        let mut tools = workspace.toolbar.selection_tools();
        tools.region = 1;
        workspace.toolbar.restore_selection_tools(tools);
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Circular region box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(600.0, 400.0));
        let start = rect.center();
        // Pure horizontal drag must be valid for a circle (unlike a rectangle).
        let end = start + Vec2::new(100.0, 0.0);
        let render = |workspace: &mut Workspace, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                events, ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| workspace.draw_view(ui, rect, 0));
            });
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
        };
        render(&mut workspace, vec![]);
        let before = workspace.scene_adapter.summary();
        render(&mut workspace, vec![egui::Event::PointerMoved(start), button(start, true)]);
        render(&mut workspace, vec![egui::Event::PointerMoved(end)]);
        assert_eq!(workspace.scene_adapter.summary(), before);
        assert!(workspace.real_region_drag.is_some_and(|drag| drag.kind == RealRegionKind::Circle));
        render(&mut workspace, vec![button(end, false)]);
        assert!(workspace.scene_adapter.state().is_selected(id));
        assert!(workspace.real_region_drag.is_none());
        assert!(!workspace.maximized);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state().selection_count(), 0);
        workspace.scene_adapter.redo();
        assert!(workspace.scene_adapter.state().is_selected(id));
    }

    #[test]
    fn viewport_rectangular_region_commits_one_batch_on_release() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.cube_visibility = CubeVisibility::Hidden;
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Region box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(600.0, 400.0));
        let start = rect.center() - Vec2::splat(100.0);
        let end = rect.center() + Vec2::splat(100.0);
        let render = |workspace: &mut Workspace, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                events, ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| workspace.draw_view(ui, rect, 0));
            });
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
        };
        render(&mut workspace, vec![]);
        let before = workspace.scene_adapter.summary();
        render(&mut workspace, vec![egui::Event::PointerMoved(start), button(start, true)]);
        render(&mut workspace, vec![egui::Event::PointerMoved(end)]);
        assert_eq!(workspace.scene_adapter.summary(), before);
        assert!(workspace.real_region_drag.is_some());
        render(&mut workspace, vec![button(end, false)]);
        assert!(workspace.scene_adapter.state().is_selected(id));
        assert!(workspace.real_region_drag.is_none());
        assert!(!workspace.maximized);
        workspace.scene_adapter.undo();
        assert_eq!(workspace.scene_adapter.state().selection_count(), 0);
    }

    #[test]
    fn viewport_modifier_click_updates_shared_selection_and_focus() {
        use maxcraft_scene::{NodeKind, SceneCommand, SceneCommandOutcome, SelectionMode};
        let mut workspace = Workspace::initial();
        let SceneCommandOutcome::NodeCreated(other) = workspace.scene_adapter_mut().execute(SceneCommand::CreateNode {
            name: "Other", kind: NodeKind::Geometry, transform: maxcraft_core::Transform::IDENTITY,
        }).unwrap() else { panic!("other"); };
        let SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
            name: "Pick box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[other] }).unwrap();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
        let background = rect.min + Vec2::new(40.0, 60.0);
        workspace.pick_viewport_point(0, rect, rect.center(), SelectionMode::Add);
        assert_eq!(workspace.scene_adapter.state().selection_count(), 2);
        assert!(workspace.explorer.has_real_focus(&workspace.scene_adapter));
        let before = workspace.scene_adapter.summary();
        let revision = workspace.scene_adapter.revision();
        for mode in [SelectionMode::Add, SelectionMode::Remove] {
            workspace.pick_viewport_point(0, rect, background, mode);
        }
        workspace.pick_viewport_point(0, rect, rect.center(), SelectionMode::Add);
        assert_eq!(workspace.scene_adapter.summary(), before);
        assert_eq!(workspace.scene_adapter.revision(), revision);
        workspace.pick_viewport_point(0, rect, rect.center(), SelectionMode::Remove);
        assert_eq!(workspace.scene_adapter.state().selected_nodes().collect::<Vec<_>>(), vec![other]);
        assert!(workspace.explorer.has_real_focus(&workspace.scene_adapter));
        workspace.scene_adapter.undo();
        assert!(workspace.scene_adapter.state().is_selected(id));
        assert_eq!(workspace.scene_adapter.state().selection_count(), 2);
        workspace.scene_adapter.redo();
        assert_eq!(workspace.scene_adapter.state().selected_nodes().collect::<Vec<_>>(), vec![other]);
        workspace.pick_viewport_point(0, rect, rect.center(), SelectionMode::Replace);
        workspace.pick_viewport_point(0, rect, rect.center(), SelectionMode::Remove);
        assert_eq!(workspace.scene_adapter.state().selection_count(), 0);
        assert!(!workspace.explorer.has_real_focus(&workspace.scene_adapter));
    }

    #[test]
    fn viewport_modified_primary_release_adds_and_removes_without_maximize() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.cube_visibility = CubeVisibility::Hidden;
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Trackpad modifier box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(600.0, 400.0));
        let point = rect.center();
        let render = |workspace: &mut Workspace, modifiers: egui::Modifiers, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                modifiers, events, ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| workspace.draw_view(ui, rect, 0));
            });
        };
        let button = |pressed, modifiers| egui::Event::PointerButton {
            pos: point, button: egui::PointerButton::Primary, pressed, modifiers,
        };
        render(&mut workspace, egui::Modifiers::NONE, vec![]);
        let before = workspace.scene_adapter.summary();
        render(&mut workspace, egui::Modifiers::COMMAND, vec![egui::Event::PointerMoved(point)]);
        render(&mut workspace, egui::Modifiers::COMMAND, vec![button(true, egui::Modifiers::COMMAND)]);
        assert_eq!(workspace.scene_adapter.summary(), before);
        render(&mut workspace, egui::Modifiers::COMMAND, vec![button(false, egui::Modifiers::COMMAND)]);
        assert!(workspace.scene_adapter.state().is_selected(id));
        let selected = workspace.scene_adapter.summary();
        render(&mut workspace, egui::Modifiers::ALT, vec![button(true, egui::Modifiers::ALT)]);
        assert_eq!(workspace.scene_adapter.summary(), selected);
        render(&mut workspace, egui::Modifiers::ALT, vec![button(false, egui::Modifiers::ALT)]);
        assert_eq!(workspace.scene_adapter.state().selection_count(), 0);
        assert!(!workspace.maximized);
        assert_eq!(workspace.active_view, 0);
    }

    #[test]
    fn viewport_primary_press_release_selects_once_and_motion_does_not() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        workspace.cube_visibility = CubeVisibility::Hidden;
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Trackpad box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(600.0, 400.0));
        let point = rect.center();
        let render = |workspace: &mut Workspace, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                events, ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| workspace.draw_view(ui, rect, 0));
            });
        };
        let button = |pressed| egui::Event::PointerButton {
            pos: point, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
        };
        render(&mut workspace, vec![]);
        let before = workspace.scene_adapter.summary();
        render(&mut workspace, vec![egui::Event::PointerMoved(point)]);
        assert_eq!(workspace.scene_adapter.summary(), before);
        render(&mut workspace, vec![button(true)]);
        assert_eq!(workspace.scene_adapter.summary(), before);
        render(&mut workspace, vec![button(false)]);
        assert!(workspace.scene_adapter.state().is_selected(id));
        let selected = workspace.scene_adapter.summary();
        render(&mut workspace, vec![egui::Event::PointerMoved(point + Vec2::new(1.0, 0.0))]);
        assert_eq!(workspace.scene_adapter.summary(), selected);
        assert_eq!(workspace.active_view, 0);
    }

    #[test]
    fn viewport_cache_releases_slots_not_drawn_in_current_layout() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut workspace = Workspace::initial();
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name: "Cache audit box", transform: maxcraft_core::Transform::IDENTITY,
            params: maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap();
        for view in &mut workspace.views {
            view.shading = "Shaded";
            view.display.enabled = true;
        }
        let render = |workspace: &mut Workspace| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| { workspace.render(ctx); });
        };
        render(&mut workspace);
        assert!(workspace.shaded_cache.iter().all(|cache| cache.has_resources()));
        workspace.active_view = 3;
        workspace.maximized = true;
        render(&mut workspace);
        assert!(workspace.shaded_cache[..3].iter().all(|cache| !cache.has_resources()));
        assert!(workspace.shaded_cache[3].has_resources());
        workspace.maximized = false;
        workspace.docking.set_viewport(crate::viewport_layout::ViewportLayout::for_kind(LayoutKind::Vertical));
        render(&mut workspace);
        assert!(workspace.shaded_cache[0].has_resources());
        assert!(!workspace.shaded_cache[1].has_resources() && !workspace.shaded_cache[2].has_resources());
        assert!(workspace.shaded_cache[3].has_resources());
        workspace.views[3].display.enabled = false;
        render(&mut workspace);
        assert!(!workspace.shaded_cache[3].has_resources());
    }

    #[test]
    fn scene_audit_render_does_not_mutate_real_document_or_hidden_samples() {
        use maxcraft_core::Transform;
        use maxcraft_scene::{NodeKind, SceneCommand};
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut workspace = Workspace::initial();
        let index = workspace.active_view;
        workspace.views[index].selection.sample = true;
        workspace.views[index].display.enabled = true;
        workspace.selection_samples[index].select_action("Select All", 0);
        let samples = workspace.selection_samples[index].selected_count();
        let names: Vec<_> = (0..96).map(|i| format!("Node{i:03}")).collect();
        let commands: Vec<_> = names.iter().map(|name| SceneCommand::CreateNode {
            name, kind: NodeKind::Geometry, transform: Transform::IDENTITY,
        }).collect();
        workspace.scene_adapter_mut().execute_group(maxcraft_core::CommandKey::new("maxcraft.audit.create_nodes").unwrap(), &commands).unwrap();
        workspace.dispatch("Select All");
        let before = workspace.scene_adapter().state().clone();
        let summary = workspace.scene_adapter().summary();
        for locale in Locale::ALL {
            workspace.locale = locale;
            for frame in 0..4 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1024.0, 720.0))),
                    events: vec![egui::Event::PointerMoved(Pos2::new(350.0 + frame as f32 * 25.0, 310.0))],
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| { workspace.render(ctx); });
                assert_eq!(workspace.scene_adapter().state(), &before);
                assert_eq!(workspace.scene_adapter().summary(), summary);
                assert_eq!(workspace.selection_samples[index].selected_count(), samples);
            }
        }
    }

    #[test]
    fn scene_audit_command_availability_and_sample_isolation() {
        use maxcraft_core::Transform;
        use maxcraft_scene::{NodeKind, SceneCommand};
        let mut workspace = Workspace::initial();
        let index = workspace.active_view;
        workspace.views[index].selection.sample = true;
        workspace.views[index].display.enabled = true;
        workspace.selection_samples[index].select_action("Select All", 0);
        let sample_count = workspace.selection_samples[index].selected_count();
        assert!(sample_count > 0);
        assert!(!workspace.sample_operation_enabled("Hide Selection"));
        assert!(!workspace.sample_operation_enabled("Set Working Pivot from Selection"));
        workspace.dispatch("Hide Selection");
        workspace.dispatch("Reset Selection Sample");
        assert_eq!(workspace.selection_samples[index].selected_count(), sample_count);
        workspace.scene_adapter_mut().execute(SceneCommand::CreateNode {
            name: "Real", kind: NodeKind::Geometry, transform: Transform::IDENTITY,
        }).unwrap();
        workspace.dispatch("Select All");
        assert_eq!(workspace.scene_adapter().state().selection_count(), 1);
        assert!(workspace.sample_operation_enabled("Object Properties"));
        workspace.dispatch("Object Properties");
        assert!(workspace.explorer.has_real_focus(&workspace.scene_adapter));
        let before = workspace.scene_adapter().state().clone();
        workspace.explorer.set_samples(true);
        assert!(workspace.sample_operation_enabled("Hide Selection"));
        workspace.dispatch("Select None");
        assert_eq!(workspace.selection_samples[index].selected_count(), 0);
        assert_eq!(workspace.scene_adapter().state(), &before);
        workspace.explorer.set_samples(false);
        workspace.dispatch("Undo");
        assert_eq!(workspace.scene_adapter().state().selection_count(), 0);
        assert_eq!(workspace.selection_samples[index].selected_count(), 0);
    }

    #[test]
    fn real_edit_dispatch_routes_history_and_dialogs_without_samples() {
        use maxcraft_core::Transform;
        use maxcraft_scene::{NodeKind, SceneCommand, SceneCommandOutcome, SelectionMode};
        let mut workspace = Workspace::initial();
        assert!(!workspace.sample_operation_enabled("Undo"));
        assert!(!workspace.sample_operation_enabled("Transform Type-In"));
        let SceneCommandOutcome::NodeCreated(id) = workspace.scene_adapter_mut().execute(SceneCommand::CreateNode {
            name: "Real", kind: NodeKind::Geometry, transform: Transform::IDENTITY,
        }).unwrap() else { panic!("expected node"); };
        workspace.dispatch("Undo");
        assert_eq!(workspace.scene_adapter().state().node_count(), 0);
        workspace.dispatch("Redo");
        assert!(workspace.scene_adapter().state().node(id).is_some());
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[id] }).unwrap();
        workspace.dispatch("Transform Type-In");
        assert!(workspace.real_edit.is_open());
        assert!(!workspace.type_in.is_open());
        assert!(!workspace.sample_operation_enabled("Undo"));
        let before = workspace.scene_adapter().state().clone();
        workspace.dispatch("Undo");
        assert_eq!(workspace.scene_adapter().state(), &before);
        workspace.real_edit.close();
        workspace.dispatch("Undo");
        assert_eq!(workspace.scene_adapter().state().selection_count(), 0);
    }

    #[test]
    fn real_selection_dispatch_and_filter_are_independent_of_sample_preferences() {
        use maxcraft_core::Transform;
        use maxcraft_scene::{NodeKind, SceneCommand, SelectionFilter};
        let mut workspace = Workspace::initial();
        let tools = workspace.toolbar.selection_tools();
        for (name, kind) in [("A", NodeKind::Geometry), ("B", NodeKind::Camera)] {
            workspace.scene_adapter_mut().execute(SceneCommand::CreateNode {
                name, kind, transform: Transform::IDENTITY,
            }).unwrap();
        }
        workspace.dispatch("Select All");
        assert_eq!(workspace.scene_adapter().state().selection_count(), 2);
        assert!(workspace.selection_status().contains("Selected scene nodes: 2"));
        assert_eq!(workspace.selection_samples[workspace.active_view].selected_count(), 0);
        workspace.real_selection.set_filter(&mut workspace.scene_adapter, SelectionFilter::Kind(NodeKind::Camera));
        workspace.sync_selection_center();
        let current=workspace.toolbar.selection_tools();
        // Selection count may change the center, not the sample filter.
        assert_eq!(current.filter,tools.filter);
        assert_eq!(current.coordinates,tools.coordinates);
        let before = workspace.scene_adapter().state().clone();
        let layout = workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Selection profile", layout));
        assert!(workspace.switch_profile(0));
        assert!(workspace.switch_profile(1));
        assert_eq!(workspace.scene_adapter().state(), &before);
        workspace.dispatch("Select None");
        assert_eq!(workspace.scene_adapter().state().selection_count(), 0);
    }

    #[test]
    fn real_zoom_extents_dispatch_and_view_history_are_independent() {
        use maxcraft_core::{Quaternion, Transform, Vec3};
        use maxcraft_geometry::PrimitiveKind;
        use maxcraft_scene::SceneCommand;
        let mut workspace = Workspace::initial();
        workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
            name: "Remote", transform: Transform::new(Vec3::new(1000.0, -1000.0, 100.0).unwrap(), Quaternion::IDENTITY, Vec3::ONE),
            params: PrimitiveKind::Box.default_params(),
        }).unwrap();
        workspace.active_view = 0;
        let scene = workspace.scene_adapter().state().clone();
        let before = workspace.views;
        workspace.dispatch("Zoom Extents");
        assert!(workspace.views[0].pose.framing().is_some());
        assert_eq!(workspace.views[1..], before[1..]);
        let fitted = workspace.views[0];
        workspace.dispatch("Undo View Change");
        assert_eq!(workspace.views[0], before[0]);
        workspace.dispatch("Redo View Change");
        assert_eq!(workspace.views[0], fitted);
        workspace.views[2].display.enabled = false;
        workspace.dispatch("Zoom Extents All");
        assert!(workspace.views[1].pose.framing().is_some());
        assert!(workspace.views[3].pose.framing().is_some());
        assert!(workspace.views[2].pose.framing().is_none());
        assert_eq!(workspace.scene_adapter().state(), &scene);
    }

    #[test]
    fn real_zoom_extents_without_geometry_leaves_all_views_unchanged() {
        let mut workspace = Workspace::initial();
        let before = workspace.views;
        workspace.dispatch("Zoom Extents Selected");
        assert_eq!(workspace.views, before);
        assert_eq!(workspace.viewport_fit_status, Some("No eligible geometry to frame"));
        workspace.dispatch("Zoom Extents All");
        assert_eq!(workspace.views, before);
    }

    #[test]
    fn real_zoom_extents_failure_preserves_cameras_and_history() {
        use maxcraft_core::{Quaternion, Transform, Vec3};
        use maxcraft_geometry::{BoxParams, PrimitiveKind};
        use maxcraft_scene::SceneCommand;
        let mut workspace = Workspace::initial();
        workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
            name: "Box", transform: Transform::IDENTITY, params: PrimitiveKind::Box.default_params(),
        }).unwrap();
        workspace.dispatch("Zoom Extents All");
        let before = workspace.views;
        workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
            name: "Extreme",
            transform: Transform::new(Vec3::ZERO, Quaternion::IDENTITY, Vec3::new(f64::MAX, 1.0, 1.0).unwrap()),
            params: BoxParams { width: 4.0, ..Default::default() }.into(),
        }).unwrap();
        let scene = workspace.scene_adapter().state().clone();
        workspace.dispatch("Zoom Extents All");
        assert_eq!(workspace.views, before);
        assert_eq!(workspace.viewport_fit_status, Some("Cannot frame real geometry"));
        assert_eq!(workspace.scene_adapter().state(), &scene);
        workspace.dispatch("Undo View Change");
        assert!(workspace.views[workspace.active_view].pose.framing().is_none());
    }

    #[test]
    fn real_zoom_extents_anchor_survives_sample_zoom_extents() {
        use maxcraft_core::Transform;
        use maxcraft_geometry::PrimitiveKind;
        use maxcraft_scene::SceneCommand;
        let mut workspace = Workspace::initial();
        workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
            name: "Box", transform: Transform::IDENTITY, params: PrimitiveKind::Box.default_params(),
        }).unwrap();
        workspace.dispatch("Zoom Extents");
        let index = workspace.active_view;
        let anchor = workspace.views[index].pose.framing();
        assert!(anchor.is_some());
        workspace.explorer.set_samples(true);
        workspace.dispatch("Zoom Extents");
        assert!(workspace.views[index].pose.framing().is_none());
        workspace.explorer.set_samples(false);
        workspace.sync_camera_source();
        assert_eq!(workspace.views[index].pose.framing(), anchor);
    }

    #[test]
    fn camera_source_switch_preserves_pose_home_saved_and_shared_display() {
        let mut workspace = Workspace::initial();
        let index = 3;
        workspace.active_view = index;
        workspace.views[index].pose.set_framing(maxcraft_viewport::Framing::new(maxcraft_core::Vec3::new(100.0, 50.0, 20.0).unwrap(), 30.0).unwrap());
        workspace.views[index].screen_mode = true;
        workspace.views[index].screen_pose.adjust(Mode::Pan, Vec2::new(20.0, 10.0), 400.0);
        workspace.dispatch("Set Current View as Home");
        workspace.dispatch("Save Active View");
        let real = CameraState::from_view(workspace.views[index]);
        workspace.explorer.set_samples(true);
        workspace.sync_camera_source();
        assert!(workspace.views[index].pose.framing().is_none());
        assert!(!workspace.views[index].screen_mode);
        assert!(workspace.views[index].saved.is_none());
        workspace.change_view_kind(index, ViewKind::Left);
        workspace.views[index].pose.adjust(Mode::Zoom, Vec2::new(0.0, -50.0), 400.0);
        workspace.views[index].shading = "Graphite";
        workspace.views[index].grid = false;
        workspace.dispatch("Set Current View as Home");
        workspace.dispatch("Save Active View");
        let samples = CameraState::from_view(workspace.views[index]);
        workspace.explorer.set_samples(false);
        workspace.sync_camera_source();
        assert_eq!(CameraState::from_view(workspace.views[index]), real);
        assert!(!workspace.views[index].grid);
        workspace.explorer.set_samples(true);
        workspace.sync_camera_source();
        assert_eq!(CameraState::from_view(workspace.views[index]), samples);
    }

    #[test]
    fn camera_source_histories_keep_undo_and_redo_independent() {
        let mut workspace = Workspace::initial();
        workspace.active_view = 0;
        let initial = Snapshot::from_view(workspace.views[0]);
        workspace.change_view_kind(0, ViewKind::Front);
        let real = Snapshot::from_view(workspace.views[0]);
        workspace.dispatch("Undo View Change");
        assert_eq!(Snapshot::from_view(workspace.views[0]), initial);
        workspace.explorer.set_samples(true);
        workspace.sync_camera_source();
        workspace.change_view_kind(0, ViewKind::Right);
        let samples = Snapshot::from_view(workspace.views[0]);
        workspace.dispatch("Undo View Change");
        assert_eq!(Snapshot::from_view(workspace.views[0]), initial);
        workspace.explorer.set_samples(false);
        workspace.dispatch("Redo View Change");
        assert_eq!(Snapshot::from_view(workspace.views[0]), real);
        workspace.explorer.set_samples(true);
        workspace.dispatch("Redo View Change");
        assert_eq!(Snapshot::from_view(workspace.views[0]), samples);
    }

    #[test]
    fn camera_banks_capture_canonical_real_even_in_samples_and_restore() {
        let mut workspace = Workspace::initial();
        workspace.change_view_kind(0, ViewKind::Back);
        let real = CameraState::from_view(workspace.views[0]);
        workspace.explorer.set_samples(true);
        workspace.sync_camera_source();
        workspace.change_view_kind(0, ViewKind::Right);
        workspace.dispatch("Save Active View");
        let samples = CameraState::from_view(workspace.views[0]);
        workspace.capture_view_preferences();
        let prefs = workspace.docking.view_preferences();
        assert_eq!(CameraState::from_view(prefs.views[0]), real);
        assert_eq!(prefs.sample_cameras.unwrap()[0], samples);
        let mut restored = Workspace::initial();
        restored.docking.set_view_preferences(Preferences::decode(&prefs.encode()).unwrap());
        restored.restore_view_preferences();
        assert_eq!(CameraState::from_view(restored.views[0]), real);
        restored.explorer.set_samples(true);
        restored.sync_camera_source();
        assert_eq!(CameraState::from_view(restored.views[0]), samples);
        restored.restore_view_preferences();
        assert_eq!(CameraState::from_view(restored.views[0]), samples);
        restored.explorer.set_samples(false);
        restored.sync_camera_source();
        assert_eq!(CameraState::from_view(restored.views[0]), real);
    }

    #[test]
    fn camera_banks_restore_legacy_and_do_not_rewrite_unchanged_preferences() {
        let mut workspace = Workspace::initial();
        let mut legacy = Preferences::default();
        legacy.views[0].pose.set_framing(maxcraft_viewport::Framing::new(maxcraft_core::Vec3::new(100.0, 20.0, 10.0).unwrap(), 15.0).unwrap());
        legacy.views[0].pose.adjust(Mode::Pan, Vec2::new(20.0, 10.0), 400.0);
        workspace.docking.set_view_preferences(legacy);
        workspace.restore_view_preferences();
        workspace.capture_view_preferences();
        assert_eq!(workspace.docking.view_preferences(), legacy);
        workspace.explorer.set_samples(true);
        workspace.sync_camera_source();
        assert!(workspace.views[0].pose.framing().is_none());
        assert_eq!(workspace.views[0].pose.camera_components(), legacy.views[0].pose.camera_components());
    }

    #[test]
    fn camera_banks_are_independent_across_workspace_profiles() {
        let mut workspace = Workspace::initial();
        let current = workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Cameras", current));
        workspace.change_view_kind(0, ViewKind::Back);
        let real = CameraState::from_view(workspace.views[0]);
        workspace.explorer.set_samples(true);
        workspace.sync_camera_source();
        workspace.change_view_kind(0, ViewKind::Right);
        let samples = CameraState::from_view(workspace.views[0]);
        assert!(workspace.switch_profile(0));
        assert_eq!(workspace.views[0].kind, ViewKind::Top);
        assert!(workspace.switch_profile(1));
        assert_eq!(CameraState::from_view(workspace.views[0]), samples);
        workspace.explorer.set_samples(false);
        workspace.sync_camera_source();
        assert_eq!(CameraState::from_view(workspace.views[0]), real);
    }

    #[test]
    fn camera_banks_survive_saved_workspace_round_trip() {
        let mut workspace = Workspace::initial();
        workspace.change_view_kind(0, ViewKind::Back);
        let real = CameraState::from_view(workspace.views[0]);
        workspace.explorer.set_samples(true);
        workspace.sync_camera_source();
        workspace.change_view_kind(0, ViewKind::Right);
        workspace.dispatch("Save Active View");
        let samples = CameraState::from_view(workspace.views[0]);
        workspace.capture_view_preferences();
        let encoded = workspace.docking.encode(workspace.visibility());
        let (docking, visible) = Docking::decode(&encoded).unwrap();
        let mut restored = Workspace::initial();
        restored.apply_profile_layout(docking, visible);
        assert_eq!(CameraState::from_view(restored.views[0]), real);
        restored.explorer.set_samples(true);
        restored.sync_camera_source();
        assert_eq!(CameraState::from_view(restored.views[0]), samples);
    }

    #[test]
    fn real_manage_layers_dispatch_does_not_require_or_open_a_sample() {
        let mut workspace = Workspace::initial();
        workspace.scene = false;
        assert!(workspace.sample_operation_enabled("Manage Layers"));
        assert!(!workspace.sample_operation_enabled("Object Properties"));
        let before = workspace.scene_adapter().state().clone();
        workspace.dispatch("Manage Layers");
        assert!(workspace.scene);
        assert!(!workspace.explorer.is_samples());
        assert!(workspace.object_dialog.is_none());
        assert_eq!(workspace.scene_adapter().state(), &before);
    }

    #[test]
    fn lateral_explorer_scrolls_full_content_in_short_panels() {
        for locale in Locale::ALL {
            for left in [true, false] {
                let ctx = egui::Context::default();
                theme::apply(&ctx);
                let mut workspace = Workspace::initial();
                workspace.locale = locale;
                // Exercise the same bounded scroll builder used by both
                // lateral docking paths, with the actual explorer content.
                for frame in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(800.0, 220.0),
                        )),
                        ..Default::default()
                    };
                    let _ = ctx.run(input, |ctx| {
                        let panel = if left {
                            egui::SidePanel::left("explorer_scroll_test")
                        } else {
                            egui::SidePanel::right("explorer_scroll_test")
                        };
                        panel.exact_width(theme::EXPLORER_WIDTH).show(ctx, |ui| {
                            workspace.dock_handle(ui, locale, DockPanel::Explorer);
                            let width = ui.available_width().max(0.0);
                            let height = ui.available_height().max(0.0);
                            let mut scroll = Workspace::side_explorer_scroll(ui);
                            if frame == 2 {
                                // Request the bottom directly; this headless
                                // test does not depend on OS trackpad events.
                                scroll = scroll.vertical_scroll_offset(10_000.0);
                            }
                            let result = scroll.show(ui, |ui| {
                                ui.set_max_width(width);
                                workspace.show_explorer(ui, locale);
                            });
                            assert!(result.inner_rect.height() <= height + 1.0);
                            assert!(result.inner_rect.width() <= width + 1.0);
                            assert!(result.content_size.y > result.inner_rect.height());
                            if frame == 2 {
                                assert!(result.state.offset.y > 0.0);
                                let bottom = result.content_size.y - result.inner_rect.height();
                                assert!((result.state.offset.y - bottom).abs() <= 1.0);
                            }
                        });
                    });
                }
            }
        }
    }

    #[test]
    fn functional_scene_starts_empty_independently_of_preview_samples() {
        let workspace = Workspace::initial();
        let summary = workspace.scene_adapter().summary();
        assert_eq!(summary.node_count, 0);
        assert_eq!(summary.layer_count, 1);
        assert_eq!(summary.selection_count, 0);
        assert_eq!(summary.undo_key, None);
        assert_eq!(workspace.scene_adapter().history_capacity(), 64);
        assert_eq!(workspace.selection_samples[0].selected_count(), 0);
        assert_eq!(workspace.status(), "Scene engine ready - preview UI");
    }

    #[test]
    fn workspace_profile_switch_does_not_replace_functional_scene_or_history() {
        use maxcraft_core::Transform;
        use maxcraft_scene::{NodeKind, SceneCommand, SceneCommandOutcome};
        let mut workspace = Workspace::initial();
        let outcome = workspace.scene_adapter_mut().execute(SceneCommand::CreateNode {
            name: "Real node",
            kind: NodeKind::Geometry,
            transform: Transform::IDENTITY,
        }).unwrap();
        let SceneCommandOutcome::NodeCreated(id) = outcome else {
            panic!("expected node identity");
        };
        let before = workspace.scene_adapter().state().clone();
        let summary = workspace.scene_adapter().summary();
        let layout = workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Scene adapter test", layout));
        assert!(workspace.switch_profile(0));
        assert!(workspace.switch_profile(1));
        assert_eq!(workspace.scene_adapter().state(), &before);
        assert_eq!(workspace.scene_adapter().summary(), summary);
        assert!(workspace.scene_adapter().state().node(id).is_some());
        assert!(workspace.scene_adapter_mut().undo().is_some());
        assert_eq!(workspace.scene_adapter().summary().node_count, 0);
    }

    #[test]
    fn layout_storage_and_runtime_locale_do_not_serialize_scene_data() {
        use maxcraft_core::Transform;
        use maxcraft_scene::{NodeKind, SceneCommand};
        use std::{cell::RefCell, rc::Rc};
        let mut workspace = Workspace::initial();
        workspace.load_layout(None);
        workspace.scene_adapter_mut().execute(SceneCommand::CreateNode {
            name: "Scene data not layout",
            kind: NodeKind::Geometry,
            transform: Transform::IDENTITY,
        }).unwrap();
        let before = workspace.scene_adapter().state().clone();
        let writes = Rc::new(RefCell::new(Vec::<String>::new()));
        let captured = Rc::clone(&writes);
        workspace.layout_writer = Some(Box::new(move |value| {
            captured.borrow_mut().push(value.to_owned());
            true
        }));
        workspace.locale = Locale::Es;
        workspace.persist_layout();
        assert_eq!(workspace.scene_adapter().state(), &before);
        assert_eq!(workspace.status(), "Motor de escena listo - interfaz de prueba");
        assert_eq!(writes.borrow().len(), 1);
        let stored = writes.borrow()[0].clone();
        assert!(!stored.contains("Scene data not layout"));
        let mut reopened = Workspace::initial();
        reopened.load_layout(Some(&stored));
        assert_eq!(reopened.locale, Locale::Es);
        assert_eq!(reopened.scene_adapter().summary().node_count, 0);
        assert_eq!(reopened.scene_adapter().summary().undo_key, None);
    }

    #[test]
    fn language_changes_persist_without_writing_invalid_storage() {
        use std::{cell::RefCell, rc::Rc};
        let writes = Rc::new(RefCell::new(Vec::<String>::new()));
        let mut workspace = Workspace::initial();
        workspace.load_layout(None);
        let captured = Rc::clone(&writes);
        workspace.layout_writer = Some(Box::new(move |value| {
            captured.borrow_mut().push(value.to_owned());
            true
        }));
        workspace.locale = Locale::Es;
        workspace.persist_layout();
        assert_eq!(writes.borrow().len(), 1);
        let stored = writes.borrow()[0].clone();
        let mut reopened = Workspace::initial();
        reopened.load_layout(Some(&stored));
        assert_eq!(reopened.locale, Locale::Es);
        assert_eq!(reopened.profiles.locale, Locale::Es);
        workspace.persist_layout();
        assert_eq!(writes.borrow().len(), 1);

        let mut blocked = Workspace::initial();
        blocked.load_layout(Some("unreadable workspace"));
        let captured = Rc::clone(&writes);
        blocked.layout_writer = Some(Box::new(move |value| {
            captured.borrow_mut().push(value.to_owned());
            true
        }));
        blocked.locale = Locale::Es;
        blocked.persist_layout();
        assert!(blocked.layout_storage_blocked && blocked.layout_storage_error);
        assert_eq!(writes.borrow().len(), 1);
    }

    #[test]
    fn expert_mode_preserves_panel_visibility_and_profile_display() {
        let mut workspace = Workspace::initial();
        let original = workspace.visibility();
        workspace.dispatch("Expert Mode");
        assert!(workspace.expert_mode);
        assert_eq!(workspace.visibility(), original);
        workspace.dispatch("Expert Mode");
        assert!(!workspace.expert_mode);
        assert_eq!(workspace.visibility(), original);
        let current = workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Display test", current));
        workspace.dispatch("Show Safe Frames");
        workspace.dispatch("Disable Viewport");
        assert!(workspace.views[3].display.safe_frames);
        assert!(!workspace.views[3].display.enabled);
        assert!(workspace.switch_profile(0));
        assert!(workspace.views[3].display.enabled);
        assert!(!workspace.views[3].display.safe_frames);
        assert!(workspace.switch_profile(1));
        assert!(!workspace.views[3].display.enabled);
        assert!(workspace.views[3].display.safe_frames);
    }

    fn f9c_create(workspace:&mut Workspace,name:&str)->maxcraft_core::NodeId {
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::CreatePrimitive {
            name,transform:maxcraft_core::Transform::IDENTITY,params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else {panic!("box");};
        id
    }

    #[test]
    fn f9c_tool_switch_recall_and_constant_without_scene_edits() {
        use crate::real_reference::{PICK,PickRequest};
        let mut workspace=Workspace::initial();
        let a=f9c_create(&mut workspace,"A");
        let b=f9c_create(&mut workspace,"B");
        let target=f9c_create(&mut workspace,"Target");
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::SelectNodes {
            mode:maxcraft_scene::SelectionMode::Replace,ids:&[target],
        }).unwrap();
        let before=workspace.scene_adapter.state().clone();
        let revision=workspace.scene_adapter.revision();
        workspace.dispatch("Select and Move");
        assert!(workspace.choose_pick_reference(a));
        workspace.dispatch("Select and Rotate");
        assert!(workspace.choose_pick_reference(b));
        workspace.dispatch("Select and Move");
        assert_eq!(workspace.toolbar.selection_tools().coordinates,PICK);
        assert_eq!(workspace.picked_reference,Some(a));
        workspace.dispatch("Select and Rotate");
        assert_eq!(workspace.picked_reference,Some(b));
        workspace.request_pick(PickRequest::Recent(a));
        assert_eq!(workspace.picked_reference,Some(a));
        assert!(!workspace.picking_reference);
        workspace.dialogs.restore_constant_reference(true);
        workspace.apply_constant_reference();
        workspace.dispatch("Select and Scale");
        assert_eq!(workspace.toolbar.selection_tools().coordinates,PICK);
        assert_eq!(workspace.picked_reference,Some(a));
        workspace.request_pick(PickRequest::Recent(b));
        workspace.dispatch("Select and Move");
        assert_eq!(workspace.picked_reference,Some(b));
        assert_eq!(workspace.scene_adapter.state(),&before);
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn f9c_missing_reference_never_falls_back_and_undo_restores_identity() {
        use crate::real_reference::PickRequest;
        let mut workspace=Workspace::initial();
        let a=f9c_create(&mut workspace,"A");
        let b=f9c_create(&mut workspace,"B");
        workspace.dispatch("Select and Move");
        assert!(workspace.choose_pick_reference(b));
        assert!(workspace.choose_pick_reference(a));
        workspace.scene_adapter_mut().execute(maxcraft_scene::SceneCommand::RemoveNode {id:a}).unwrap();
        let revision=workspace.scene_adapter.revision();
        workspace.request_pick(PickRequest::Recent(a));
        assert_eq!(workspace.picked_reference,Some(a));
        assert_eq!(workspace.scene_adapter.revision(),revision);
        let menu=workspace.pick_history.menu(workspace.scene_adapter.state(),workspace.picked_reference);
        assert!(menu.active.is_none());
        assert_eq!(menu.recent,vec![(b,"B".to_owned())]);
        workspace.dispatch("Select and Rotate");
        workspace.dispatch("Select and Move");
        assert!(!workspace.picking_reference);
        workspace.scene_adapter.undo();
        let menu=workspace.pick_history.menu(workspace.scene_adapter.state(),workspace.picked_reference);
        assert_eq!(menu.active,Some((a,"A".to_owned())));
        workspace.request_pick(PickRequest::Recent(a));
        assert!(!workspace.picking_reference);
        workspace.scene_adapter.redo();
        assert!(workspace.pick_history.menu(workspace.scene_adapter.state(),workspace.picked_reference).active.is_none());
    }

    #[test]
    fn f9c_workspace_slots_are_independent_but_recent_list_is_shared() {
        let mut workspace=Workspace::initial();
        let a=f9c_create(&mut workspace,"A");
        let b=f9c_create(&mut workspace,"B");
        workspace.dispatch("Select and Move");
        assert!(workspace.choose_pick_reference(a));
        workspace.capture_view_preferences();
        let layout=workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Pick profile",layout));
        assert!(workspace.choose_pick_reference(b));
        workspace.dialogs.restore_constant_reference(true);
        workspace.apply_constant_reference();
        assert!(workspace.switch_profile(0));
        assert!(!workspace.toolbar.constant_reference());
        assert_eq!(workspace.picked_reference,Some(a));
        assert!(workspace.switch_profile(1));
        assert!(workspace.toolbar.constant_reference());
        assert_eq!(workspace.picked_reference,Some(b));
        assert_eq!(workspace.pick_history.menu(workspace.scene_adapter.state(),Some(b)).recent.len(),2);
        // Persisted profiles deliberately omit document-specific identities.
        let restored=crate::workspace_profiles::Profiles::decode(&workspace.profiles.encode()).unwrap();
        assert_eq!(restored.pick_slots(),[None;3]);
    }

    #[test]
    fn f9c_replaced_scene_clears_all_document_reference_ids() {
        let mut workspace=Workspace::initial();
        let a=f9c_create(&mut workspace,"Original");
        workspace.dispatch("Select and Move");
        assert!(workspace.choose_pick_reference(a));
        workspace.capture_view_preferences();
        let layout=workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Other Pick profile",layout));
        *workspace.scene_adapter_mut()=crate::SceneAdapter::initial();
        let b=f9c_create(&mut workspace,"Replacement");
        assert_eq!(a,b);
        workspace.sync_pick_session();
        assert_eq!(workspace.picked_reference,None);
        assert!(workspace.pick_history.menu(workspace.scene_adapter.state(),None).recent.is_empty());
        assert_eq!(workspace.profiles.pick_slots(),[None;3]);
        // A stale menu request must not select the same numeric ID in
        // the replacement scene, even after the session is synchronized.
        workspace.request_pick(crate::real_reference::PickRequest::Recent(a));
        assert_eq!(workspace.picked_reference,None);
        assert!(workspace.switch_profile(0));
        assert_eq!(workspace.picked_reference,None);
        assert_eq!(workspace.profiles.pick_slots(),[None;3]);
    }

    #[test]
    fn f9c_reselect_pick_starts_new_pick_without_erasing_history() {
        use crate::real_reference::PickRequest;
        let mut workspace=Workspace::initial();
        let a=f9c_create(&mut workspace,"A");
        workspace.dispatch("Select and Move");
        assert!(workspace.choose_pick_reference(a));
        let revision=workspace.scene_adapter.revision();
        workspace.request_pick(PickRequest::New);
        assert!(workspace.picking_reference);
        assert_eq!(workspace.picked_reference,Some(a));
        assert_eq!(workspace.pick_history.menu(workspace.scene_adapter.state(),Some(a)).recent.len(),1);
        // Escape cancellation retains the prior reference and list.
        let ctx=egui::Context::default();
        let input=egui::RawInput {screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.,600.))),events:vec![egui::Event::Key {key:egui::Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:egui::Modifiers::NONE}],..Default::default()};
        let _=ctx.run(input,|ctx| {workspace.render(ctx);});
        assert!(!workspace.picking_reference);
        assert_eq!(workspace.picked_reference,Some(a));
        assert_eq!(workspace.scene_adapter.revision(),revision);
    }

    #[test]
    fn f9b_real_selection_count_tracks_undo_redo_and_constant() {
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let mut workspace=Workspace::initial();
        workspace.dispatch("Select and Rotate");
        let mut ids=Vec::new();
        for name in ["A","B","C"] {
            let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
                name,transform:maxcraft_core::Transform::IDENTITY,params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            ids.push(id);
        }
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&ids[..1]}).unwrap();
        workspace.sync_selection_center();
        assert_eq!(workspace.toolbar.selection_tools().center,0);
        workspace.toolbar.set_center(2);
        workspace.dispatch("Select All");
        assert_eq!(workspace.scene_adapter.state().selection_count(),3);
        assert_eq!(workspace.toolbar.selection_tools().center,1);
        workspace.toolbar.set_center(0);
        let revision=workspace.scene_adapter.revision();
        assert!(!workspace.sync_selection_center());
        assert_eq!(workspace.scene_adapter.revision(),revision);
        workspace.dispatch("Undo");
        workspace.sync_selection_center();
        assert_eq!(workspace.scene_adapter.state().selection_count(),1);
        assert_eq!(workspace.toolbar.selection_tools().center,2);
        workspace.dispatch("Redo");
        workspace.sync_selection_center();
        assert_eq!(workspace.scene_adapter.state().selection_count(),3);
        assert_eq!(workspace.toolbar.selection_tools().center,0);
        workspace.dialogs.restore_constant_reference(true);
        workspace.apply_constant_reference();
        workspace.toolbar.set_center(2);
        workspace.dispatch("Select None");
        assert_eq!(workspace.toolbar.selection_tools().center,2);
        workspace.dispatch("Undo");
        workspace.sync_selection_center();
        assert_eq!(workspace.toolbar.selection_tools().center,2);
        workspace.dispatch("Select and Move");
        assert_eq!(workspace.toolbar.selection_tools().center,2);
    }

    #[test]
    fn f9b_workspace_round_trip_preserves_both_center_classes() {
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let mut workspace=Workspace::initial();
        let initial=workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Center test",initial));
        let mut ids=Vec::new();
        for name in ["A","B"] {
            let SceneCommandOutcome::NodeCreated(id)=workspace.scene_adapter_mut().execute(SceneCommand::CreatePrimitive {
                name,transform:maxcraft_core::Transform::IDENTITY,params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            ids.push(id);
        }
        workspace.dispatch("Select and Scale");
        workspace.toolbar.set_center(2);
        workspace.dispatch("Select All");
        workspace.toolbar.set_center(0);
        workspace.capture_view_preferences();
        let record=workspace.docking.view_preferences();
        assert_eq!(Preferences::decode(&record.encode()),Some(record));
        assert!(workspace.switch_profile(0));
        assert_eq!(workspace.toolbar.selection_tools().center,1);
        assert!(workspace.switch_profile(1));
        assert_eq!(workspace.toolbar.selection_tools().center,0);
        workspace.scene_adapter_mut().execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&ids[..1]}).unwrap();
        workspace.sync_selection_center();
        assert_eq!(workspace.toolbar.selection_tools().center,2);
        workspace.dispatch("Select All");
        assert_eq!(workspace.toolbar.selection_tools().center,0);
    }

    #[test]
    fn f9a_dispatch_restores_references_and_pick_state() {
        let mut workspace=Workspace::initial();
        workspace.dispatch("Select and Move");
        workspace.toolbar.set_reference_index(2);
        workspace.toolbar.set_center(2);
        workspace.dispatch("Select and Rotate");
        workspace.toolbar.set_reference_index(crate::real_reference::PICK);
        workspace.toolbar.set_center(0);
        workspace.dispatch("Select and Move");
        assert_eq!(workspace.toolbar.selection_tools().coordinates,2);
        assert_eq!(workspace.toolbar.selection_tools().center,2);
        assert!(!workspace.picking_reference);
        workspace.dispatch("Select and Rotate");
        assert_eq!(workspace.toolbar.selection_tools().coordinates,crate::real_reference::PICK);
        assert!(workspace.picking_reference);
        assert!(workspace.real_move.is_none());
        assert_eq!(workspace.toolbar.selection_tools().center,0);
    }

    #[test]
    fn f9a_workspace_profiles_and_constant_survive_persistence() {
        let mut workspace=Workspace::initial();
        let original=workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Reference test",original));
        workspace.dispatch("Select and Move");
        workspace.toolbar.set_reference_index(2);
        workspace.toolbar.set_center(2);
        workspace.dispatch("Select and Rotate");
        workspace.toolbar.set_reference_index(4);
        workspace.toolbar.set_center(0);
        workspace.capture_view_preferences();
        let record=workspace.docking.view_preferences();
        assert_eq!(Preferences::decode(&record.encode()),Some(record));
        assert!(workspace.switch_profile(0));
        assert!(!workspace.toolbar.constant_reference());
        assert_eq!(workspace.toolbar.selection_tools().coordinates,0);
        workspace.dialogs.restore_constant_reference(true);
        workspace.apply_constant_reference();
        assert!(workspace.toolbar.constant_reference());
        workspace.dispatch("Select and Scale");
        workspace.toolbar.set_reference_index(3);
        workspace.toolbar.set_center(1);
        assert!(workspace.switch_profile(1));
        assert!(!workspace.toolbar.constant_reference());
        assert!(!workspace.dialogs.constant_reference());
        workspace.dispatch("Select and Move");
        assert_eq!(workspace.toolbar.selection_tools().coordinates,2);
        assert_eq!(workspace.toolbar.selection_tools().center,2);
        workspace.dispatch("Select and Rotate");
        assert_eq!(workspace.toolbar.selection_tools().coordinates,4);
        assert_eq!(workspace.toolbar.selection_tools().center,0);
        assert!(workspace.switch_profile(0));
        assert!(workspace.toolbar.constant_reference());
        assert!(workspace.dialogs.constant_reference());
        workspace.dispatch("Select and Move");
        assert_eq!(workspace.toolbar.selection_tools().coordinates,3);
        assert_eq!(workspace.toolbar.selection_tools().center,1);
    }

    #[test]
    fn viewport_preferences_are_independent_across_profiles() {
        let mut workspace = Workspace::initial();
        let current = workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Viewport test", current));
        workspace.views[0].grid = false;
        workspace.views[0].axes = false;
        workspace.cube_visibility = CubeVisibility::All;
        workspace.dispatch("Configure Viewports");
        assert!(workspace.viewport_configuration.is_open());
        assert!(workspace.switch_profile(0));
        assert!(!workspace.viewport_configuration.is_open());
        assert!(workspace.views[0].grid && workspace.views[0].axes);
        assert_eq!(workspace.cube_visibility, CubeVisibility::Active);
        assert!(workspace.switch_profile(1));
        assert!(!workspace.views[0].grid && !workspace.views[0].axes);
        assert_eq!(workspace.cube_visibility, CubeVisibility::All);
    }

    #[test]
    fn switching_profiles_resets_docking_widget_ids_and_restores_layout() {
        let mut workspace = Workspace::initial();
        let current = workspace.docking.encode(workspace.visibility());
        assert!(workspace.profiles.create("Modeling", current));
        workspace.dispatch("Float Command Panel");
        let previous = workspace.layout_id("command_panel");
        assert!(workspace.switch_profile(0));
        assert_eq!(workspace.docking.command(), Placement::Right);
        assert_ne!(workspace.layout_id("command_panel"), previous);
        assert!(workspace.switch_profile(1));
        assert_eq!(workspace.docking.command(), Placement::Floating);
        workspace.dispatch("Lock UI Layout");
        assert!(!workspace.switch_profile(0));
    }

    #[test]
    fn name_and_color_row_stays_compact_and_within_width() {
        for locale in Locale::ALL {
            for width in [180.0_f32, 230.0, 285.0, 420.0] {
                let ctx = egui::Context::default();
                theme::apply(&ctx);
                let mut workspace = Workspace::initial();
                workspace.locale = locale;
                workspace.object_name = "Long object name ".repeat(20);
                for _ in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 900.0))),
                        ..Default::default()
                    };
                    let _ = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                                ui.set_max_width(width);
                                let available = ui.available_width();
                                let top = ui.cursor().min.y;
                                let row = workspace.name_and_color(ui);
                                assert!(row.rect.width() <= available + 1.0,
                                    "{locale:?} width {width}: {:?}", row.rect);
                                assert!(row.rect.height() <= 2.0 * theme::PRIMITIVE_BUTTON_HEIGHT,
                                    "{locale:?} width {width}: {:?}", row.rect);
                                assert!(ui.cursor().min.y - top <= 2.0 * theme::PRIMITIVE_BUTTON_HEIGHT + ui.spacing().item_spacing.y,
                                    "{locale:?} width {width}: excessive vertical allocation");
                            });
                        });
                    });
                }
            }
        }
    }

    #[test]
    fn workspace_selector_keeps_viewports_stable_across_theme_changes() {
        for locale in Locale::ALL {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut workspace = Workspace::initial();
            workspace.locale = locale;
            let size = Vec2::new(1024.0, 720.0);
            let mut baseline = Rect::NOTHING;
            for frame in 0..36 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events: vec![egui::Event::PointerMoved(Pos2::new(100.0 + frame as f32 * 20.0, 320.0))],
                    ..Default::default()
                };
                let mut rect = Rect::NOTHING;
                let _ = ctx.run(input, |ctx| {
                    if frame == 12 { ThemeChoice::Light.apply(ctx); }
                    if frame == 24 { ThemeChoice::Dark.apply(ctx); }
                    rect = workspace.render(ctx);
                });
                assert!(rect.width() >= size.x * 0.30);
                assert!(rect.height() >= size.y * 0.30);
                if frame == 8 {
                    baseline = rect;
                } else if frame > 8 {
                    assert!((rect.size() - baseline.size()).length() <= 2.0, "{locale:?} frame {frame}: {rect:?}");
                }
            }
        }
    }

    #[test]
    fn settings_dialog_dispatch_preserves_viewport_layout() {
        for locale in Locale::ALL {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut workspace = Workspace::initial();
            workspace.locale = locale;
            let size = Vec2::new(1024.0, 720.0);
            let mut baseline = Rect::NOTHING;
            for frame in 0..59 {
                if frame == 10 { workspace.dispatch("Grid and Snap Settings"); }
                if frame == 17 { workspace.dispatch("Units Setup..."); }
                if frame == 24 { workspace.dispatch("Time Configuration"); }
                if frame == 26 { workspace.dispatch("Render Setup..."); }
                if frame == 29 { workspace.dispatch("Effects..."); }
                if frame == 30 { workspace.dispatch("Compact Material Editor"); }
                if frame == 31 { workspace.dispatch("Slate Material Editor"); }
                if frame == 32 { workspace.dispatch("Preferences..."); }
                if frame == 35 { workspace.dispatch("Customize User Interface..."); }
                if frame == 38 { workspace.dispatch("Menu Editor"); }
                if frame == 41 { workspace.dispatch("Hotkey Editor"); }
                if frame == 44 { workspace.dispatch("Track View - Curve Editor"); }
                if frame == 47 { workspace.dispatch("Track View - Dope Sheet"); }
                if frame == 50 { workspace.dispatch("Schematic View"); }
                if frame == 53 { workspace.dispatch("Script Editor"); }
                if frame == 56 { workspace.dispatch("Script Listener"); }
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events: vec![egui::Event::PointerMoved(Pos2::new(500.0, 300.0 + frame as f32))],
                    ..Default::default()
                };
                let mut rect = Rect::NOTHING;
                let _ = ctx.run(input, |ctx| { rect = workspace.render(ctx); });
                if frame == 8 { baseline = rect; }
                if frame > 8 {
                    assert!((rect.size() - baseline.size()).length() <= 2.0);
                }
                if frame >= 10 { assert!(workspace.dialogs.is_open()); }
            }
        }
    }

    #[test]
    fn other_command_panels_preserve_viewport_layout() {
        for locale in Locale::ALL {
            for panel in 1..6 {
                let ctx = egui::Context::default();
                theme::apply(&ctx);
                let mut workspace = Workspace::initial();
                workspace.locale = locale;
                workspace.panel = panel;
                let size = Vec2::new(1024.0, 720.0);
                let mut baseline: Option<Vec2> = None;
                for frame in 0..24 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        events: vec![egui::Event::PointerMoved(Pos2::new(760.0 + frame as f32 * 5.0, 300.0))],
                        ..Default::default()
                    };
                    let mut rect = Rect::NOTHING;
                    let _ = ctx.run(input, |ctx| { rect = workspace.render(ctx); });
                    assert!(rect.width() >= size.x * 0.30);
                    if frame == 8 {
                        baseline = Some(rect.size());
                    } else if let Some(expected) = baseline {
                        assert!((rect.size() - expected).length() <= 2.0, "{locale:?} panel {panel}: {rect:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn create_box_parameters_preserve_viewport_layout() {
        for locale in Locale::ALL {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut workspace = Workspace::initial();
            workspace.locale = locale;
            workspace.dispatch("Box");
            let size = Vec2::new(1024.0, 720.0);
            let mut baseline: Option<Vec2> = None;
            for frame in 0..32 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events: vec![egui::Event::PointerMoved(Pos2::new(760.0 + frame as f32 * 5.0, 300.0))],
                    ..Default::default()
                };
                let mut rect = Rect::NOTHING;
                let _ = ctx.run(input, |ctx| { rect = workspace.render(ctx); });
                assert!(rect.width() >= size.x * 0.30);
                if frame == 8 {
                    baseline = Some(rect.size());
                } else if let Some(expected) = baseline {
                    assert!((rect.size() - expected).length() <= 2.0);
                }
            }
            workspace.dispatch("Chamfer Box");
            assert_eq!(workspace.geometry_group, "Extended Primitives");
            assert_eq!(workspace.primitive, Some("Chamfer Box"));
        }
    }

    #[test]
    fn full_ribbon_preserves_viewport_size_on_pointer_motion() {
        for locale in Locale::ALL {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut workspace = Workspace::initial();
            workspace.locale = locale;
            workspace.ribbon = true;
            workspace.ribbon_ui.full_for_test();
            let size = Vec2::new(1024.0, 720.0);
            let mut baseline: Option<Vec2> = None;
            for frame in 0..32 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events: vec![egui::Event::PointerMoved(Pos2::new(250.0 + frame as f32 * 10.0, 350.0))],
                    ..Default::default()
                };
                let mut rect = Rect::NOTHING;
                let _ = ctx.run(input, |ctx| {
                    rect = workspace.render(ctx);
                });
                assert!(rect.width() >= size.x * 0.30);
                assert!(rect.height() >= size.y * 0.30);
                if frame == 8 {
                    baseline = Some(rect.size());
                } else if let Some(expected) = baseline {
                    assert!((rect.size() - expected).length() <= 2.0);
                }
            }
        }
    }

    #[test]
    fn geometry_restore_resets_widget_ids_and_hover_does_not_change_saved_size() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut workspace = Workspace::initial();
        workspace.docking.remember_dimension(DockPanel::Explorer, false, false, 250.0);
        let previous_id = workspace.layout_id("scene_explorer");
        workspace.dispatch("Save Session Workspace");
        workspace.dispatch("Restore Default Workspace");
        assert_ne!(workspace.layout_id("scene_explorer"), previous_id);
        assert_eq!(workspace.docking.dimension(DockPanel::Explorer, false, false), None);
        workspace.dispatch("Restore Session Workspace");
        assert_eq!(workspace.docking.dimension(DockPanel::Explorer, false, false), Some(250.0));
        let encoded = workspace.docking.encode(workspace.visibility());
        for frame in 0..20 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1024.0, 720.0))),
                events: vec![egui::Event::PointerMoved(Pos2::new(100.0 + frame as f32 * 35.0, 320.0))],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| { workspace.render(ctx); });
            assert_eq!(workspace.docking.encode(workspace.visibility()), encoded);
        }
    }

    #[test]
    fn docking_changes_keep_viewports_stable_without_pointer_press() {
        for locale in Locale::ALL {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut workspace = Workspace::initial();
            workspace.locale = locale;
            let size = Vec2::new(1024.0, 720.0);
            for action in [
                "Dock Scene Explorer Right",
                "Float Command Panel",
                "Float Scene Explorer",
                "Dock Command Panel Left",
                "Dock Scene Explorer Top",
                "Dock Command Panel Bottom",
                "Group Dock Panels",
                "Separate Dock Panels",
                "Restore Default Workspace",
            ] {
                workspace.dispatch(action);
                let mut baseline = Rect::NOTHING;
                for frame in 0..24 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        events: vec![egui::Event::PointerMoved(Pos2::new(100.0 + frame as f32 * 35.0, 320.0))],
                        ..Default::default()
                    };
                    let mut rect = Rect::NOTHING;
                    let _ = ctx.run(input, |ctx| { rect = workspace.render(ctx); });
                    assert!(rect.width() >= size.x * 0.30, "{action}: {rect:?}");
                    assert!(rect.height() >= size.y * 0.20, "{action}: {rect:?}");
                    if frame == 8 {
                        baseline = rect;
                    } else if frame > 8 {
                        assert!((rect.size() - baseline.size()).length() <= 2.0, "{action}: {rect:?}");
                    }
                }
            }
            assert_eq!(workspace.docking.explorer(), Placement::Left);
            assert_eq!(workspace.docking.command(), Placement::Right);
        }
    }

    #[test]
    fn native_dpi_changes_preserve_logical_workspace_and_saved_geometry() {
        for locale in Locale::ALL {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut workspace = Workspace::initial();
            workspace.locale = locale;
            workspace.docking.remember_dimension(DockPanel::Explorer, false, false, 250.0);
            let encoded = workspace.docking.encode(workspace.visibility());
            let size = Vec2::new(1024.0, 720.0);
            for native in [1.0, 1.25, 1.5, 1.75, 2.0, 1.0] {
                let mut baseline = Rect::NOTHING;
                for frame in 0..16 {
                    let mut input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        events: vec![egui::Event::PointerMoved(Pos2::new(100.0 + frame as f32 * 50.0, 320.0))],
                        ..Default::default()
                    };
                    input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(native);
                    let mut rect = Rect::NOTHING;
                    let _ = ctx.run(input, |ctx| {
                        assert_eq!(ctx.pixels_per_point(), native);
                        rect = workspace.render(ctx);
                    });
                    assert!(rect.width() >= size.x * 0.30);
                    assert!(rect.height() >= size.y * 0.20);
                    assert_eq!(workspace.docking.encode(workspace.visibility()), encoded);
                    if frame == 8 {
                        baseline = rect;
                    } else if frame > 8 {
                        assert!((rect.size() - baseline.size()).length() <= 2.0, "{locale:?} DPI {native}: {rect:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn pointer_movement_does_not_shrink_central_viewports() {
        for locale in Locale::ALL {
            for size in [Vec2::new(1440.0, 900.0), Vec2::new(1024.0, 720.0)] {
                let ctx = egui::Context::default();
                theme::apply(&ctx);
                let mut workspace = Workspace::initial();
                workspace.locale = locale;
                let mut baseline = None;
                for frame in 0..80 {
                    let pointer = Pos2::new(
                        size.x * (0.12 + 0.84 * (frame % 17) as f32 / 16.0),
                        size.y * (0.18 + 0.60 * (frame % 13) as f32 / 12.0),
                    );
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        events: vec![egui::Event::PointerMoved(pointer)],
                        ..Default::default()
                    };
                    let mut rect = Rect::NOTHING;
                    let _ = ctx.run(input, |ctx| {
                        rect = workspace.render(ctx);
                    });
                    assert!(rect.width() >= size.x * 0.30, "{locale:?} frame {frame}: {rect:?}");
                    // Allow initial egui layout/scrollbar measurement to settle.
                    if frame == 8 {
                        baseline = Some(rect.width());
                    } else if let Some(width) = baseline {
                        assert!((rect.width() - width).abs() <= 2.0,
                            "{locale:?} frame {frame}: baseline {width}, now {}", rect.width());
                    }
                }
            }
        }
    }
}
