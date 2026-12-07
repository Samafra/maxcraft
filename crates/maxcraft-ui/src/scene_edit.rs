//! Real document transform, hierarchy and history UI. All changes are
//! calculated before committing a single typed transaction to SceneAdapter.
use crate::{history_error_text, scene_error_text, SceneAdapter};
use crate::viewport_precision::TransformMode;
use eframe::egui;
use maxcraft_core::{CommandKey, CoreResult, HistoryError, NodeId, Quaternion, Transform, Vec3};
use maxcraft_i18n::Locale;
use maxcraft_scene::{SceneCommand, SceneError, SceneState};
use maxcraft_theme as theme;

pub(crate) fn handles(key: &str) -> bool {
    matches!(key, "Undo" | "Redo" | "Link" | "Unlink" | "Transform Type-In")
}

pub(crate) fn enabled(scene: &SceneAdapter, key: &str) -> bool {
    let state = scene.state();
    match key {
        "Undo" => scene.summary().undo_key.is_some(),
        "Redo" => scene.summary().redo_key.is_some(),
        "Link" => state.selection_count() > 0 && state.selection_count() < state.node_count(),
        "Unlink" => state.selected_nodes().any(|id| state.node(id).is_some_and(|node| node.parent().is_some())),
        "Transform Type-In" => state.selection_count() > 0,
        _ => false,
    }
}

/// All keys are stable engine identifiers; translations are display-only.
fn history_label(key: CommandKey) -> &'static str {
    match key.as_str() {
        "maxcraft.scene.rename_scene" => "Rename scene",
        "maxcraft.scene.create_node" => "Create scene node",
        "maxcraft.scene.create_primitive" => "Create primitive geometry",
        "maxcraft.scene.attach_primitive" => "Attach primitive geometry",
        "maxcraft.scene.set_primitive_params" => "Edit primitive parameters",
        "maxcraft.scene.detach_geometry" => "Detach primitive geometry",
        "maxcraft.scene.rename_node" => "Rename scene node",
        "maxcraft.scene.set_node_transform" => "Transform",
        "maxcraft.scene.set_node_kind" => "Change node category",
        "maxcraft.scene.set_parent" => "Change parent",
        "maxcraft.scene.remove_node" => "Delete scene node",
        "maxcraft.scene.remove_subtree" => "Delete scene subtree",
        "maxcraft.scene.clear_nodes" => "Clear scene nodes",
        "maxcraft.scene.create_layer" => "Create Layer",
        "maxcraft.scene.rename_layer" => "Rename Layer",
        "maxcraft.scene.set_current_layer" => "Set Current Layer",
        "maxcraft.scene.set_layer_properties" | "maxcraft.scene.edit_layer_properties" => "Layer Properties",
        "maxcraft.scene.set_node_layer" => "Assign layer",
        "maxcraft.scene.set_node_properties" | "maxcraft.scene.edit_node_properties" => "Object Properties",
        "maxcraft.scene.remove_layer" => "Delete Layer",
        "maxcraft.scene.set_selection_locked" => "Change selection lock",
        "maxcraft.scene.set_selection_filter" => "Selection Filter",
        "maxcraft.scene.select_nodes" => "Selection",
        "maxcraft.scene.select_query" => "Select by query",
        "maxcraft.scene.select_all" => "Select All",
        "maxcraft.scene.invert_selection" => "Select Invert",
        "maxcraft.scene.clear_selection" => "Select None",
        "maxcraft.scene.create_selection_set" => "Create selection set",
        "maxcraft.scene.update_selection_set" => "Update selection set",
        "maxcraft.scene.rename_selection_set" => "Rename selection set",
        "maxcraft.scene.remove_selection_set" => "Delete selection set",
        "maxcraft.scene.recall_selection_set" => "Recall selection set",
        "maxcraft.scene.move_nodes" => "Move",
        "maxcraft.scene.rotate_nodes" => "Rotate",
        "maxcraft.scene.scale_nodes" => "Scale",
        "maxcraft.scene.link_nodes" => "Link",
        "maxcraft.scene.unlink_nodes" => "Unlink",
        _ => "Scene transaction",
    }
}

fn mode_label(mode: TransformMode) -> &'static str {
    match mode {
        TransformMode::Move => "Move",
        TransformMode::Rotate => "Rotate",
        TransformMode::Scale => "Scale",
    }
}

fn transform_key(mode: TransformMode) -> CommandKey {
    CommandKey::new(match mode {
        TransformMode::Move => "maxcraft.scene.move_nodes",
        TransformMode::Rotate => "maxcraft.scene.rotate_nodes",
        TransformMode::Scale => "maxcraft.scene.scale_nodes",
    }).expect("static command key")
}

/// Euler input convention: apply X, then Y, then Z, in parent coordinates.
/// The engine stores only a unit quaternion, never a lossy Euler cache.
pub(crate) fn rotation_from_degrees(values: [f64; 3]) -> CoreResult<Quaternion> {
    let values = Vec3::from_array(values)?.to_array();
    let x = Quaternion::from_axis_angle(Vec3::X, values[0].to_radians())?;
    let y = Quaternion::from_axis_angle(Vec3::Y, values[1].to_radians())?;
    let z = Quaternion::from_axis_angle(Vec3::Z, values[2].to_radians())?;
    z.try_mul(y)?.try_mul(x)
}

/// One canonical Euler representation. At gimbal lock choose X = 0;
/// equivalent angle triples may be displayed after a rotation.
pub(crate) fn rotation_degrees(rotation: Quaternion) -> [f64; 3] {
    let [x, y, z, w] = rotation.to_array();
    let sin_y = (2.0 * (w * y - z * x)).clamp(-1.0, 1.0);
    let angles = if sin_y.abs() >= 1.0 - 1e-14 {
        [0.0, sin_y.signum() * std::f64::consts::FRAC_PI_2, 2.0 * z.atan2(w)]
    } else {
        [
            (2.0 * (w * x + y * z)).atan2(1.0 - 2.0 * (x * x + y * y)),
            sin_y.asin(),
            (2.0 * (w * z + x * y)).atan2(1.0 - 2.0 * (y * y + z * z)),
        ]
    };
    angles.map(f64::to_degrees)
}

fn values(transform: Transform, mode: TransformMode) -> [f64; 3] {
    match mode {
        TransformMode::Move => transform.translation().to_array(),
        TransformMode::Rotate => rotation_degrees(transform.rotation()),
        TransformMode::Scale => transform.scale().to_array(),
    }
}

fn neutral(mode: TransformMode) -> [f64; 3] {
    match mode {
        TransformMode::Scale => [1.0; 3],
        _ => [0.0; 3],
    }
}

fn transformed(old: Transform, mode: TransformMode, relative: bool, input: [f64; 3]) -> CoreResult<Transform> {
    // Reject non-finite values before constructing a new transform. Leave
    // unrelated components exactly intact, including quaternion signs.
    let vector = Vec3::from_array(input)?;
    if (relative && input == neutral(mode)) || (!relative && input == values(old, mode)) {
        return Ok(old);
    }
    let (translation, rotation, scale) = match mode {
        TransformMode::Move => (
            if relative { old.translation().try_add(vector)? } else { vector },
            old.rotation(), old.scale(),
        ),
        TransformMode::Rotate => {
            let delta = rotation_from_degrees(input)?;
            (old.translation(), if relative { delta.try_mul(old.rotation())? } else { delta }, old.scale())
        }
        TransformMode::Scale => {
            let scale = if relative {
                let previous = old.scale().to_array();
                Vec3::from_array(std::array::from_fn(|i| previous[i] * input[i]))?
            } else { vector };
            (old.translation(), old.rotation(), scale)
        }
    };
    let next = Transform::new(translation, rotation, scale);
    // A finite TRS is not necessarily a finite composed matrix.
    next.to_matrix()?;
    Ok(next)
}

enum EditError {
    Stale,
    Scene(SceneError),
    History(HistoryError<SceneError>),
}

impl EditError {
    fn text(&self, locale: Locale) -> String {
        match self {
            Self::Stale => locale.text("Scene changed; reopen the operation").to_owned(),
            Self::Scene(error) => scene_error_text(locale, *error).to_owned(),
            Self::History(error) => history_error_text(locale, error),
        }
    }
}

fn commit_transforms(scene: &mut SceneAdapter, baseline: &SceneState, mode: TransformMode, relative: bool, input: [f64; 3]) -> Result<(), EditError> {
    if scene.state() != baseline { return Err(EditError::Stale); }
    let mut commands = Vec::new();
    for id in baseline.selected_nodes() {
        let node = baseline.node(id).ok_or(EditError::Scene(SceneError::NodeNotFound(id)))?;
        let old = node.local_transform();
        let next = transformed(old, mode, relative, input).map_err(|error| EditError::Scene(SceneError::Math(error)))?;
        if next != old { commands.push(SceneCommand::SetNodeTransform { id, transform: next }); }
    }
    if !commands.is_empty() {
        scene.execute_group(transform_key(mode), &commands).map_err(EditError::History)?;
    }
    Ok(())
}

/// Center the pivot at the geometry's local bounds midpoint transformed
/// into the effective parent frame. Keep the existing rotation and scale.
fn centered_pivot(state: &SceneState) -> Option<(NodeId, Transform)> {
    if state.selection_count() != 1 { return None; }
    let id = state.selected_nodes().next()?;
    if !state.is_selectable(id).ok()? { return None; }
    let node = state.node(id)?;
    let old = node.local_transform();
    let bounds = node.local_bounds()?;
    let matrix = old.to_matrix().ok()?;
    matrix.inverse().ok()?;
    let position = matrix.try_mul(node.geometry_offset()).ok()?
        .transform_point(bounds.center().ok()?).ok()?;
    // Avoid accumulating tiny recentering errors and history entries.
    let distance = position.distance(old.translation()).ok()?;
    let next = if distance <= 1e-10 { old }
        else { Transform::new(position, old.rotation(), old.scale()) };
    Some((id, next))
}

pub(crate) fn can_center_pivot(scene: &SceneAdapter) -> bool {
    centered_pivot(scene.state()).is_some()
}

fn commit_parent(scene: &mut SceneAdapter, baseline: &SceneState, parent: Option<NodeId>) -> Result<(), EditError> {
    if scene.state() != baseline { return Err(EditError::Stale); }
    let commands: Vec<_> = baseline.selected_nodes().filter_map(|id| {
        baseline.node(id).filter(|node| node.parent() != parent)
            .map(|_| SceneCommand::SetParent { id, parent })
    }).collect();
    if !commands.is_empty() {
        let key = CommandKey::new(if parent.is_some() { "maxcraft.scene.link_nodes" } else { "maxcraft.scene.unlink_nodes" }).expect("static command key");
        scene.execute_group(key, &commands).map_err(EditError::History)?;
    }
    Ok(())
}

enum Operation {
    Transform { mode: TransformMode, relative: bool, absolute: [f64; 3], offset: [f64; 3] },
    Link { parent: Option<NodeId> },
}

struct Draft {
    // Snapshot also protects against membership/selection changes and stale
    // parent targets. The engine is still the authoritative mutation boundary.
    baseline: SceneState,
    operation: Operation,
}

#[derive(Default)]
pub(crate) struct EditUi {
    draft: Option<Draft>,
    error: Option<EditError>,
}

fn readout(ui: &mut egui::Ui, input: [f64; 3]) {
    ui.horizontal_wrapped(|ui| {
        for (axis, value) in ["X", "Y", "Z"].into_iter().zip(input) {
            ui.label(format!("{axis}: {value:.3}"));
        }
    });
}

pub(crate) fn inspect_transform(ui: &mut egui::Ui, locale: Locale, transform: Transform) {
    egui::CollapsingHeader::new(locale.text("Local transform")).show(ui, |ui| {
        for mode in [TransformMode::Move, TransformMode::Rotate, TransformMode::Scale] {
            ui.label(locale.text(mode_label(mode)));
            readout(ui, values(transform, mode));
        }
    });
}

impl EditUi {
    pub(crate) fn is_open(&self) -> bool { self.draft.is_some() }
    pub(crate) fn close(&mut self) { self.draft = None; self.error = None; }
    pub(crate) fn clear_message(&mut self) { self.error = None; }
    pub(crate) fn message(&self, locale: Locale) -> Option<String> { self.error.as_ref().map(|error| error.text(locale)) }

    /// One real viewport release uses the same history key and error
    /// presentation as the corresponding numeric transform. Reject stale or unchanged targets.
    pub(crate) fn commit_viewport_transform(&mut self, scene: &mut SceneAdapter, id: NodeId, transform: Transform, mode: TransformMode, edit: Option<maxcraft_scene::PivotEdit>) {
        self.error = None;
        let state = scene.state();
        if state.selection_count() != 1 || !state.is_selected(id) || !state.is_selectable(id).unwrap_or(false) {
            self.error = Some(EditError::Stale);
            return;
        }
        let Some(node) = state.node(id) else { self.error = Some(EditError::Stale); return; };
        if transform == node.local_transform() { return; }
        let command = match edit {
            Some(edit) => SceneCommand::EditPivot { id, transform, edit },
            None => SceneCommand::SetNodeTransform { id, transform },
        };
        self.error = scene.execute_group(transform_key(mode), &[command]).err().map(EditError::History);
    }

    /// A captured multi-selection release is distinct from a single local
    /// transform. The workspace checks revision, reference and gesture state.
    pub(crate) fn commit_viewport_root_transforms(&mut self,scene:&mut SceneAdapter,operations:&[(NodeId,maxcraft_scene::RootTransform)]) {
        self.error=None;
        if scene.state().selection_count()<2 {
            self.error=Some(EditError::Stale);
            return;
        }
        self.error=scene.transform_selection_roots(operations).err().map(EditError::History);
    }

    pub(crate) fn commit_viewport_selection_move(&mut self, scene: &mut SceneAdapter, displacement: Vec3) {
        self.error = None;
        if scene.state().selection_count() < 2 {
            self.error = Some(EditError::Stale);
            return;
        }
        self.error = scene.move_selection_world(displacement).err().map(EditError::History);
    }

    pub(crate) fn commit_viewport_selection_rotate(&mut self, scene: &mut SceneAdapter, axis: Vec3, radians: f64, center: Option<Vec3>) {
        self.error = None;
        if scene.state().selection_count() < 2 {
            self.error = Some(EditError::Stale);
            return;
        }
        self.error = scene.rotate_selection_world(axis,radians,center).err().map(EditError::History);
    }

    pub(crate) fn commit_viewport_selection_scale(&mut self, scene: &mut SceneAdapter, scale: crate::viewport_move::SelectionScale) {
        self.error = None;
        if scene.state().selection_count() < 2 {
            self.error = Some(EditError::Stale);
            return;
        }
        self.error = scene.scale_selection_world(scale.axes,scale.factors,scale.center).err().map(EditError::History);
    }

    pub(crate) fn center_pivot(&mut self, scene: &mut SceneAdapter) {
        self.error = None;
        let Some((id, transform)) = centered_pivot(scene.state()) else {
            self.error = Some(EditError::Stale);
            return;
        };
        if scene.state().node(id).is_some_and(|node| node.local_transform() == transform) { return; }
        self.error = scene.execute(SceneCommand::EditPivot {
            id, transform, edit: maxcraft_scene::PivotEdit::PivotOnly,
        }).err().map(EditError::History);
    }

    pub(crate) fn pivot_action(&mut self, scene: &mut SceneAdapter, action: crate::pivot_tools::Action, active: Option<maxcraft_scene::PivotEdit>) {
        use crate::pivot_tools::Action;
        if action == Action::Center && active != Some(maxcraft_scene::PivotEdit::ObjectOnly) {
            self.center_pivot(scene);
            return;
        }
        self.error = None;
        let Some((id, transform, edit)) = crate::pivot_tools::plan(scene.state(),action,active) else {
            self.error = Some(EditError::Stale);
            return;
        };
        if scene.state().node(id).is_some_and(|node| node.local_transform() == transform) { return; }
        self.error = scene.execute(SceneCommand::EditPivot {id,transform,edit}).err().map(EditError::History);
    }

    fn open_transform(&mut self, scene: &SceneAdapter, mode: TransformMode) {
        let state = scene.state();
        let Some(node) = state.selected_nodes().next().and_then(|id| state.node(id)) else { return; };
        self.error = None;
        self.draft = Some(Draft {
            baseline: state.clone(),
            operation: Operation::Transform {
                mode, relative: state.selection_count() > 1,
                absolute: values(node.local_transform(), mode), offset: neutral(mode),
            },
        });
    }

    pub(crate) fn dispatch(&mut self, scene: &mut SceneAdapter, key: &str, mode: TransformMode) {
        if self.is_open() || !enabled(scene, key) { return; }
        self.error = None;
        match key {
            "Undo" => { scene.undo(); }
            "Redo" => { scene.redo(); }
            "Link" => {
                self.draft = Some(Draft { baseline: scene.state().clone(), operation: Operation::Link { parent: None } });
            }
            "Unlink" => {
                let baseline = scene.state().clone();
                self.error = commit_parent(scene, &baseline, None).err();
            }
            "Transform Type-In" => self.open_transform(scene, mode),
            _ => {}
        }
    }

    pub(crate) fn bottom(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &SceneAdapter, mode: TransformMode, editable: bool) {
        let summary = scene.summary();
        // Keep the accepted bottom row compact; full XYZ entry is explicit.
        if ui.add_enabled(editable && !self.is_open() && summary.selection_count > 0, egui::Button::new(locale.text("Transform Type-In"))).clicked() {
            self.open_transform(scene, mode);
        }
        if let Some(node) = scene.state().selected_nodes().next()
            .filter(|_| summary.selection_count == 1).and_then(|id| scene.state().node(id)) {
            ui.label(locale.text(mode_label(mode)));
            readout(ui, values(node.local_transform(), mode));
        }
        // Expose the next history entries, derived from the engine stack.
        ui.label(format!("{}: {}", locale.text("Undo"), summary.undo_key.map_or("-", |key| locale.text(history_label(key)))));
        ui.label(format!("{}: {}", locale.text("Redo"), summary.redo_key.map_or("-", |key| locale.text(history_label(key)))));
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, locale: Locale, scene: &mut SceneAdapter) {
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.close();
            return;
        }
        let Some(draft) = &mut self.draft else { return; };
        let stale = scene.state() != &draft.baseline;
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let screen = ctx.screen_rect().size();
        let title = match &draft.operation {
            Operation::Transform { mode, .. } => format!("{} - {}", locale.text("Transform Type-In"), locale.text(mode_label(*mode))),
            Operation::Link { .. } => locale.text("Link").to_owned(),
        };
        egui::Window::new(title).id(egui::Id::new("real_scene_edit"))
            .open(&mut open).collapsible(false).min_size(theme::dialog_min_size(screen))
            .max_size(theme::dialog_max_size(screen)).default_width(theme::dialog_default_width(screen, theme::DIALOG_WIDTH))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(theme::dialog_body_height(screen.y, ui.available_height())).show(ui, |ui| {
                    ui.weak(locale.text("Real scene"));
                    ui.label(format!("{}: {}", locale.text("Selected scene nodes"), draft.baseline.selection_count()));
                    if stale { ui.label(locale.text("Scene changed; reopen the operation")); }
                    let ready = match &mut draft.operation {
                        Operation::Transform { mode, relative, absolute, offset } => {
                            ui.weak(locale.text("Local coordinates relative to parent; no viewport geometry"));
                            ui.weak(locale.text(match mode {
                                TransformMode::Move => "Translation in scene units",
                                TransformMode::Rotate => "Rotation in degrees (X then Y then Z)",
                                TransformMode::Scale => "Scale factors (1 = 100%)",
                            }));
                            ui.horizontal_wrapped(|ui| {
                                ui.radio_value(relative, false, locale.text("Absolute"));
                                ui.radio_value(relative, true, locale.text("Offset"));
                            });
                            ui.weak(locale.text(if *relative { "Apply the same offset to each selected node" } else { "Set the same values on each selected node" }));
                            let input = if *relative { offset } else { absolute };
                            for (axis, value) in ["X", "Y", "Z"].into_iter().zip(input.iter_mut()) {
                                ui.horizontal(|ui| {
                                    ui.label(axis);
                                    ui.add_sized([theme::DIALOG_NUMBER_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT], egui::DragValue::new(value).speed(0.1).max_decimals(6));
                                });
                            }
                            input.iter().all(|value| value.is_finite())
                        }
                        Operation::Link { parent } => {
                            ui.weak(locale.text("Link and Unlink preserve local transforms; world transforms may change"));
                            ui.label(locale.text("Parent"));
                            let name = parent.and_then(|id| draft.baseline.node(id)).map_or_else(|| locale.text("Choose parent node").to_owned(), |node| format!("{} ({})", node.name(), node.id().get()));
                            egui::ComboBox::from_id_salt("real_link_parent").selected_text(name).show_ui(ui, |ui| {
                                for node in draft.baseline.nodes().filter(|node| !draft.baseline.is_selected(node.id())) {
                                    ui.selectable_value(parent, Some(node.id()), format!("{} ({})", node.name(), node.id().get()));
                                }
                            });
                            parent.is_some()
                        }
                    };
                    if let Some(error) = &self.error { ui.label(error.text(locale)); }
                    ui.horizontal_wrapped(|ui| {
                        apply = ui.add_enabled(ready && !stale, egui::Button::new(locale.text("Apply"))).clicked();
                        cancel = ui.button(locale.text("Cancel")).clicked();
                    });
                });
            });
        if apply {
            let result = match &draft.operation {
                Operation::Transform { mode, relative, absolute, offset } => commit_transforms(scene, &draft.baseline, *mode, *relative, if *relative { *offset } else { *absolute }),
                Operation::Link { parent } => commit_parent(scene, &draft.baseline, *parent),
            };
            match result {
                Ok(()) => self.close(),
                Err(error) => self.error = Some(error),
            }
        } else if cancel || !open {
            self.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_scene::{NodeKind, SceneCommandOutcome, SelectionMode};

    fn node(scene: &mut SceneAdapter, name: &str, transform: Transform) -> NodeId {
        let SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreateNode {
            name, kind: NodeKind::Geometry, transform,
        }).unwrap() else { panic!("expected node"); };
        id
    }

    fn select(scene: &mut SceneAdapter, ids: &[NodeId]) {
        scene.execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids }).unwrap();
    }

    fn close_vec(a: Vec3, b: Vec3) {
        assert!(a.distance(b).unwrap() < 1e-6);
    }

    #[test]
    fn real_pivot_center_button_preserves_geometry_and_undoes_once() {
        let mut scene = SceneAdapter::initial();
        let maxcraft_scene::SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreatePrimitive {
            name:"Box",transform:Transform::IDENTITY,
            params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        scene.execute(SceneCommand::SelectNodes {mode:maxcraft_scene::SelectionMode::Replace,ids:&[id]}).unwrap();
        let before = scene.state().clone();
        let geometry = before.geometry_matrix(id).unwrap();
        let center = before.node(id).unwrap().local_bounds().unwrap().center().unwrap();
        assert_ne!(center,Vec3::ZERO);
        assert!(can_center_pivot(&scene));
        let revision = scene.revision();
        let mut ui = EditUi::default();
        ui.center_pivot(&mut scene);
        assert_eq!(scene.revision(),revision+1);
        assert_eq!(scene.state().node(id).unwrap().local_transform().translation(),center);
        assert_eq!(scene.state().geometry_matrix(id).unwrap(),geometry);
        ui.center_pivot(&mut scene);
        assert_eq!(scene.revision(),revision+1);
        scene.undo();
        assert_eq!(scene.state(),&before);
        scene.redo();
        assert_eq!(scene.state().geometry_matrix(id).unwrap(),geometry);
    }

    #[test]
    fn translation_and_scale_preserve_other_components() {
        let start = Transform::new(Vec3::new(1.0, 2.0, 3.0).unwrap(), Quaternion::IDENTITY, Vec3::ONE);
        let moved = transformed(start, TransformMode::Move, true, [3.0, -2.0, 8.0]).unwrap();
        assert_eq!(moved.translation().to_array(), [4.0, 0.0, 11.0]);
        let scaled = transformed(moved, TransformMode::Scale, false, [2.0, -3.0, 0.0]).unwrap();
        assert_eq!(scaled.translation(), moved.translation());
        assert_eq!(scaled.rotation(), moved.rotation());
        assert_eq!(scaled.scale().to_array(), [2.0, -3.0, 0.0]);
        let scaled = transformed(scaled, TransformMode::Scale, true, [2.0, 0.5, 5.0]).unwrap();
        assert_eq!(scaled.scale().to_array(), [4.0, -1.5, 0.0]);
    }

    #[test]
    fn euler_rotation_roundtrip_and_gimbal_lock() {
        for input in [[20.0, 35.0, -45.0], [30.0, 90.0, 60.0], [30.0, -90.0, 60.0]] {
            let q = rotation_from_degrees(input).unwrap();
            let recovered = rotation_from_degrees(rotation_degrees(q)).unwrap();
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                close_vec(q.rotate(axis).unwrap(), recovered.rotate(axis).unwrap());
            }
        }
        let t = transformed(Transform::IDENTITY, TransformMode::Rotate, false, [0.0, 0.0, 90.0]).unwrap();
        close_vec(t.rotation().rotate(Vec3::X).unwrap(), Vec3::Y);
        let t = transformed(t, TransformMode::Rotate, true, [0.0, 0.0, 90.0]).unwrap();
        close_vec(t.rotation().rotate(Vec3::X).unwrap(), Vec3::X.try_scale(-1.0).unwrap());
    }

    #[test]
    fn multi_transform_single_undo_redo_and_local_hierarchy() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", Transform::IDENTITY);
        let b = node(&mut scene, "B", Transform::IDENTITY);
        scene.execute(SceneCommand::SetParent { id: b, parent: Some(a) }).unwrap();
        select(&mut scene, &[a,b]);
        let before = scene.state().clone();
        assert!(commit_transforms(&mut scene, &before, TransformMode::Move, true, [2.0, 0.0, 0.0]).is_ok());
        let after = scene.state().clone();
        assert_eq!(after.node(a).unwrap().local_transform().translation().x(), 2.0);
        assert_eq!(after.node(b).unwrap().local_transform().translation().x(), 2.0);
        assert_eq!(after.world_matrix(b).unwrap().transform_point(Vec3::ZERO).unwrap().x(), 4.0);
        assert_eq!(scene.undo().unwrap().as_str(), "maxcraft.scene.move_nodes");
        assert_eq!(scene.state(), &before);
        scene.redo();
        assert_eq!(scene.state(), &after);
    }

    #[test]
    fn invalid_or_stale_transform_leaves_entire_transaction_unchanged() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", Transform::IDENTITY);
        let b = node(&mut scene, "B", Transform::new(Vec3::ZERO, Quaternion::IDENTITY, Vec3::new(f64::MAX, 1.0, 1.0).unwrap()));
        select(&mut scene, &[a,b]);
        let before = scene.state().clone();
        let summary = scene.summary();
        assert!(commit_transforms(&mut scene, &before, TransformMode::Scale, true, [2.0, 1.0, 1.0]).is_err());
        assert_eq!(scene.state(), &before);
        assert_eq!(scene.summary(), summary);
        assert!(commit_transforms(&mut scene, &before, TransformMode::Move, false, [f64::NAN, 0.0, 0.0]).is_err());
        assert_eq!(scene.summary(), summary);
        select(&mut scene, &[a]);
        assert!(matches!(commit_transforms(&mut scene, &before, TransformMode::Move, true, [1.0, 0.0, 0.0]), Err(EditError::Stale)));
    }

    #[test]
    fn link_group_rejects_cycle_atomically_and_unlink_preserves_local() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", Transform::IDENTITY);
        let b = node(&mut scene, "B", Transform::IDENTITY);
        let c = node(&mut scene, "C", Transform::IDENTITY);
        scene.execute(SceneCommand::SetParent { id: c, parent: Some(b) }).unwrap();
        select(&mut scene, &[a,b]);
        let before = scene.state().clone();
        let summary = scene.summary();
        assert!(commit_parent(&mut scene, &before, Some(c)).is_err());
        assert_eq!(scene.state(), &before);
        assert_eq!(scene.summary(), summary);
        select(&mut scene, &[a]);
        let baseline = scene.state().clone();
        assert!(commit_parent(&mut scene, &baseline, Some(c)).is_ok());
        assert_eq!(scene.state().node(a).unwrap().parent(), Some(c));
        assert_eq!(scene.state().node(a).unwrap().local_transform(), Transform::IDENTITY);
        let baseline = scene.state().clone();
        assert!(commit_parent(&mut scene, &baseline, None).is_ok());
        assert_eq!(scene.state().node(a).unwrap().parent(), None);
        scene.undo();
        assert_eq!(scene.state(), &baseline);
    }

    #[test]
    fn locked_selection_allows_transform_and_history_restores_exact_lock() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", Transform::IDENTITY);
        select(&mut scene, &[a]);
        scene.execute(SceneCommand::SetSelectionLocked { locked: true }).unwrap();
        let before = scene.state().clone();
        assert!(commit_transforms(&mut scene, &before, TransformMode::Move, false, [1.0, 2.0, 3.0]).is_ok());
        assert!(scene.state().selection_locked());
        assert!(scene.state().is_selected(a));
        scene.undo();
        assert_eq!(scene.state(), &before);
        scene.undo();
        assert!(!scene.state().selection_locked());
        scene.redo();
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn unchanged_transform_cancel_and_history_availability() {
        let mut scene = SceneAdapter::initial();
        assert!(!enabled(&scene, "Undo"));
        assert!(!enabled(&scene, "Transform Type-In"));
        let a = node(&mut scene, "A", Transform::IDENTITY);
        select(&mut scene, &[a]);
        let baseline = scene.state().clone();
        let summary = scene.summary();
        assert!(commit_transforms(&mut scene, &baseline, TransformMode::Move, true, [0.0; 3]).is_ok());
        assert_eq!(scene.summary(), summary);
        let mut ui = EditUi::default();
        ui.dispatch(&mut scene, "Transform Type-In", TransformMode::Move);
        assert!(ui.is_open());
        ui.close();
        assert_eq!(scene.state(), &baseline);
        ui.dispatch(&mut scene, "Undo", TransformMode::Move);
        assert_eq!(scene.state().selection_count(), 0);
        assert!(enabled(&scene, "Redo"));
        ui.dispatch(&mut scene, "Redo", TransformMode::Move);
        assert_eq!(scene.state(), &baseline);
    }

    #[test]
    fn primitive_history_labels_are_localized() {
        for (key, english, spanish) in [
            ("maxcraft.scene.create_primitive", "Create primitive geometry", "Crear geometría primitiva"),
            ("maxcraft.scene.attach_primitive", "Attach primitive geometry", "Asociar geometría primitiva"),
            ("maxcraft.scene.set_primitive_params", "Edit primitive parameters", "Editar parámetros de primitiva"),
            ("maxcraft.scene.detach_geometry", "Detach primitive geometry", "Desasociar geometría primitiva"),
        ] {
            let label = history_label(CommandKey::new(key).unwrap());
            assert_eq!(Locale::En.text(label), english);
            assert_eq!(Locale::Es.text(label), spanish);
        }
    }
}
