//! Real-scene Create/Modify forms. Drafts are presentation state only;
//! the SceneAdapter is the sole owner of committed document and history.
use crate::{history_error_text, scene_error_text, SceneAdapter};
use eframe::egui::{self, Vec2};
use maxcraft_core::{HistoryError, NodeId, Quaternion, Transform, Vec3};
use maxcraft_geometry::{GeoSphereBase, PrimitiveEstimate, PrimitiveKind, PrimitiveParams};
use maxcraft_i18n::Locale;
use maxcraft_scene::{NameMatch, NodeKind, SceneCommand, SceneCommandOutcome, SceneError, SceneState, SelectionMode, SelectionQuery};
use maxcraft_theme as theme;

type CommandResult = Result<SceneCommandOutcome, HistoryError<SceneError>>;

fn label(kind: PrimitiveKind) -> &'static str {
    match kind {
        PrimitiveKind::Box => "Box",
        PrimitiveKind::Plane => "Plane",
        PrimitiveKind::Cylinder => "Cylinder",
        PrimitiveKind::Cone => "Cone",
        PrimitiveKind::Sphere => "Sphere",
        PrimitiveKind::GeoSphere => "GeoSphere",
        PrimitiveKind::Tube => "Tube",
        PrimitiveKind::Torus => "Torus",
        PrimitiveKind::Pyramid => "Pyramid",
        PrimitiveKind::Teapot => "Teapot",
    }
}

pub(crate) fn kind_for_label(key: &str) -> Option<PrimitiveKind> {
    PrimitiveKind::ALL.into_iter().find(|&kind| label(kind) == key)
}

/// Names are document data, independent of the current UI language.
/// Reuse the first free suffix; compare case-insensitively for ASCII names.
fn next_name(state: &SceneState, kind: PrimitiveKind) -> String {
    let used: std::collections::BTreeSet<_> = state.nodes().map(|n| n.name().to_ascii_lowercase()).collect();
    // At most node_count distinct occupied names; one extra suffix must be free.
    for index in 1..=state.node_count().saturating_add(1) {
        let name = format!("{}{:03}", label(kind), index);
        if !used.contains(&name.to_ascii_lowercase()) {
            return name;
        }
    }
    unreachable!("finite document has a free suffix")
}

/// Creation and selection share one history entry. Exact-name query is
/// safe because the generated name is unique in the current document.
/// If selection is locked, filtered or the active layer is ineligible,
/// create without changing the existing selection.
fn commit_create(scene: &mut SceneAdapter, params: PrimitiveParams, position: Vec3) -> CommandResult {
    let state = scene.state();
    let name = next_name(state, params.kind());
    let selectable = !state.selection_locked()
        && state.selection_filter().allows(NodeKind::Geometry)
        && state.layer(state.current_layer()).is_some_and(|layer| {
            let properties = layer.properties();
            !properties.hidden && !properties.frozen
        });
    let command = SceneCommand::CreatePrimitive {
        name: &name,
        transform: Transform::new(position, Quaternion::IDENTITY, Vec3::ONE),
        params,
    };
    if selectable {
        let outcomes = scene.execute_group(command.key(), &[command, SceneCommand::SelectQuery {
            mode: SelectionMode::Replace,
            query: SelectionQuery::Name { text: &name, matching: NameMatch::Exact },
        }])?;
        Ok(outcomes[0])
    } else {
        scene.execute(command)
    }
}

/// Only a single selected node with a real primitive is editable.
fn selected_primitive(state: &SceneState) -> Option<(NodeId, PrimitiveParams)> {
    if state.selection_count() != 1 {
        return None;
    }
    let id = state.selected_nodes().next()?;
    Some((id, state.node(id)?.geometry()?.params()))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ModifyDraft {
    id: NodeId,
    original: PrimitiveParams,
    params: PrimitiveParams,
}

impl ModifyDraft {
    fn new(id: NodeId, params: PrimitiveParams) -> Self {
        Self { id, original: params, params }
    }

    fn matches(self, selected: Option<(NodeId, PrimitiveParams)>) -> bool {
        selected == Some((self.id, self.original))
    }

    /// Reject a stale draft rather than writing to another node. The
    /// caller synchronizes on every frame, including after Undo/Redo.
    fn apply(self, scene: &mut SceneAdapter) -> Option<CommandResult> {
        if !self.matches(selected_primitive(scene.state())) || self.params == self.original {
            return None;
        }
        Some(scene.execute(SceneCommand::SetPrimitiveParams { id: self.id, params: self.params }))
    }
}

#[derive(Default)]
pub(crate) struct PrimitiveUi {
    create: Option<PrimitiveParams>,
    position: [f64; 3],
    create_error: Option<HistoryError<SceneError>>,
    modify: Option<ModifyDraft>,
    modify_error: Option<HistoryError<SceneError>>,
}

impl PrimitiveUi {
    pub(crate) fn clear_modify(&mut self) {
        self.modify = None;
        self.modify_error = None;
    }

    fn sync_create(&mut self, kind: Option<PrimitiveKind>) {
        if self.create.map(PrimitiveParams::kind) != kind {
            self.create = kind.map(PrimitiveKind::default_params);
            self.position = [0.0; 3];
            self.create_error = None;
        }
    }

    fn sync_modify(&mut self, selected: Option<(NodeId, PrimitiveParams)>) {
        if !self.modify.is_some_and(|draft| draft.matches(selected)) {
            self.modify = selected.map(|(id, params)| ModifyDraft::new(id, params));
            self.modify_error = None;
        }
    }

    pub(crate) fn show_create(&mut self, ui: &mut egui::Ui, locale: Locale, kind: Option<PrimitiveKind>, scene: &mut SceneAdapter, enabled: bool) -> bool {
        self.sync_create(kind);
        let Some(params) = &mut self.create else {
            ui.weak(locale.text("Choose a supported real primitive"));
            return false;
        };
        let mut created = false;
        ui.push_id("real_primitive_create", |ui| {
            ui.weak(locale.text("Real geometry; wireframe and shaded in viewports"));
            egui::CollapsingHeader::new(locale.text("Name and Color")).default_open(true).show(ui, |ui| {
                ui.label(format!("{}: {}", locale.text("Name"), next_name(scene.state(), params.kind())));
                ui.weak(locale.text("Object color inherited from layer"));
            });
            ui.add_enabled_ui(enabled, |ui| {
                egui::CollapsingHeader::new(locale.text("Keyboard Entry")).default_open(true).show(ui, |ui| {
                    for (key, value) in ["X", "Y", "Z"].into_iter().zip(&mut self.position) {
                        number(ui, locale, key, value);
                    }
                });
                egui::CollapsingHeader::new(locale.text("Parameters")).default_open(true).show(ui, |ui| {
                    edit_params(ui, locale, params);
                });
                let estimate = params.estimate();
                estimate_ui(ui, locale, estimate);
                let position = Vec3::from_array(self.position);
                if position.is_err() {
                    ui.weak(locale.text("Non-finite numeric input"));
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(estimate.is_ok() && position.is_ok(), egui::Button::new(locale.text("Create"))).clicked() {
                        if let Ok(position) = position {
                            match commit_create(scene, *params, position) {
                                Ok(_) => { self.create_error = None; created = true; }
                                Err(error) => self.create_error = Some(error),
                            }
                        }
                    }
                    if ui.button(locale.text("Cancel")).clicked() {
                        *params = params.kind().default_params();
                        self.position = [0.0; 3];
                        self.create_error = None;
                    }
                });
            });
            if let Some(error) = &self.create_error {
                ui.label(history_error_text(locale, error));
            }
        });
        created
    }

    pub(crate) fn show_modify(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter, enabled: bool) {
        self.sync_modify(selected_primitive(scene.state()));
        let Some(draft) = &mut self.modify else {
            ui.weak(locale.text("Select one real primitive to edit"));
            return;
        };
        ui.push_id(("real_primitive_modify", draft.id.get()), |ui| {
            if let Some(node) = scene.state().node(draft.id) {
                ui.label(node.name());
            }
            ui.label(locale.text(label(draft.params.kind())));
            ui.add_enabled_ui(enabled, |ui| {
                egui::CollapsingHeader::new(locale.text("Parameters")).default_open(true).show(ui, |ui| {
                    edit_params(ui, locale, &mut draft.params);
                });
                let estimate = draft.params.estimate();
                estimate_ui(ui, locale, estimate);
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(estimate.is_ok() && draft.params != draft.original, egui::Button::new(locale.text("Apply"))).clicked() {
                        if let Some(result) = draft.apply(scene) {
                            match result {
                                Ok(_) => {
                                    draft.original = draft.params;
                                    self.modify_error = None;
                                }
                                Err(error) => self.modify_error = Some(error),
                            }
                        }
                    }
                    if ui.button(locale.text("Cancel")).clicked() {
                        draft.params = draft.original;
                        self.modify_error = None;
                    }
                });
            });
            if let Some(error) = &self.modify_error {
                ui.label(history_error_text(locale, error));
            }
        });
    }
}

fn number(ui: &mut egui::Ui, locale: Locale, key: &str, value: &mut f64) {
    ui.push_id(key, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text(key));
            ui.add_sized(Vec2::new(theme::PARAMETER_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT),
                egui::DragValue::new(value).speed(theme::PARAMETER_SPEED));
        });
    });
}

fn segments(ui: &mut egui::Ui, locale: Locale, key: &str, value: &mut usize) {
    ui.push_id(key, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text(key));
            // Allow zero to demonstrate validation and do not silently clamp
            // an invalid domain to a different valid descriptor.
            ui.add_sized(Vec2::new(theme::PARAMETER_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT),
                egui::DragValue::new(value).range(0..=maxcraft_geometry::MAX_PRIMITIVE_FACES).speed(1.0));
        });
    });
}

fn estimate_ui(ui: &mut egui::Ui, locale: Locale, estimate: maxcraft_geometry::GeometryResult<PrimitiveEstimate>) {
    match estimate {
        Ok(e) => {
            ui.label(format!("{}: {} · {}: {}", locale.text("Mesh vertices"), e.vertices, locale.text("Mesh faces"), e.faces));
            ui.label(format!("{}: {}", locale.text("Mesh triangles"), e.triangulated_faces));
        }
        Err(error) => {
            ui.label(scene_error_text(locale, SceneError::Geometry(error)));
            ui.weak(error.code());
        }
    }
}

/// Expose only parameters actually implemented by the engine. Unimplemented
/// smooth/slice/UV/interactive creation controls remain in the sample UI.
fn edit_params(ui: &mut egui::Ui, locale: Locale, params: &mut PrimitiveParams) {
    macro_rules! fields {
        ($p:ident; $($key:literal => $field:ident),*; $($skey:literal => $sfield:ident),*) => {{
            $(number(ui, locale, $key, &mut $p.$field);)*
            $(segments(ui, locale, $skey, &mut $p.$sfield);)*
        }};
    }
    match params {
        PrimitiveParams::Box(p) => fields!(p; "Length"=>length,"Width"=>width,"Height"=>height; "Length Segs"=>y_segments,"Width Segs"=>x_segments,"Height Segs"=>z_segments),
        PrimitiveParams::Plane(p) => fields!(p; "Length"=>length,"Width"=>width; "Length Segs"=>y_segments,"Width Segs"=>x_segments),
        PrimitiveParams::Cylinder(p) => fields!(p; "Radius"=>radius,"Height"=>height; "Height Segments"=>height_segments,"Cap Segments"=>cap_segments,"Sides"=>sides),
        PrimitiveParams::Cone(p) => fields!(p; "Bottom Radius"=>bottom_radius,"Top Radius"=>top_radius,"Height"=>height; "Height Segments"=>height_segments,"Cap Segments"=>cap_segments,"Sides"=>sides),
        PrimitiveParams::Sphere(p) => fields!(p; "Radius"=>radius; "Longitude Segments"=>longitude_segments,"Latitude Segments"=>latitude_segments),
        PrimitiveParams::GeoSphere(p) => {
            fields!(p; "Radius"=>radius; "Subdivisions"=>subdivisions);
            ui.label(locale.text("Base Type"));
            ui.horizontal_wrapped(|ui| {
                for (base, key) in [(GeoSphereBase::Tetrahedron, "Tetra"), (GeoSphereBase::Octahedron, "Octa"), (GeoSphereBase::Icosahedron, "Icosa")] {
                    ui.radio_value(&mut p.base, base, locale.text(key));
                }
            });
        }
        PrimitiveParams::Tube(p) => fields!(p; "Outer Radius"=>outer_radius,"Inner Radius"=>inner_radius,"Height"=>height; "Height Segments"=>height_segments,"Cap Segments"=>cap_segments,"Sides"=>sides),
        PrimitiveParams::Torus(p) => fields!(p; "Major Radius"=>major_radius,"Minor Radius"=>minor_radius; "Major Segments"=>major_segments,"Minor Segments"=>minor_segments),
        PrimitiveParams::Pyramid(p) => fields!(p; "Width"=>width,"Depth"=>length,"Height"=>height; "Width Segs"=>x_segments,"Depth Segs"=>y_segments,"Height Segs"=>z_segments),
        PrimitiveParams::Teapot(p) => {
            fields!(p; "Radius"=>radius; "Segments"=>segments);
            for (key, flag) in [("Body", &mut p.parts.body), ("Lid", &mut p.parts.lid), ("Handle", &mut p.parts.handle), ("Spout", &mut p.parts.spout)] {
                ui.checkbox(flag, locale.text(key));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_geometry::{BoxParams, GeometryError, Axis};
    use maxcraft_scene::{LayerProperties, SelectionFilter};

    fn box_params(width: f64) -> PrimitiveParams {
        BoxParams { width, ..BoxParams::default() }.into()
    }

    fn create_box(scene: &mut SceneAdapter) -> NodeId {
        let SceneCommandOutcome::NodeCreated(id) = commit_create(scene, box_params(1.0), Vec3::ZERO).unwrap() else { panic!("expected node"); };
        id
    }

    #[test]
    fn supported_labels_are_exact_and_complete() {
        for kind in PrimitiveKind::ALL {
            assert_eq!(kind_for_label(label(kind)), Some(kind));
            assert!(Locale::Es.has_translation(label(kind)));
        }
        for key in ["TextPlus", "Chamfer Box", "box", ""] {
            assert_eq!(kind_for_label(key), None);
        }
    }

    #[test]
    fn creates_all_ten_types_at_xyz() {
        let mut scene = SceneAdapter::initial();
        let position = Vec3::new(1.0,2.0,3.0).unwrap();
        for kind in PrimitiveKind::ALL {
            let params = kind.default_params();
            let SceneCommandOutcome::NodeCreated(id) = commit_create(&mut scene, params, position).unwrap() else { panic!("expected node"); };
            let node = scene.state().node(id).unwrap();
            assert_eq!(node.geometry().unwrap().params(), params);
            assert_eq!(node.local_transform().translation(), position);
            assert_eq!(node.name(),format!("{}001",label(kind)));
            assert_eq!(scene.state().selected_nodes().collect::<Vec<_>>(), vec![id]);
        }
        assert_eq!(scene.state().node_count(),10);
    }

    #[test]
    fn names_avoid_existing_case_insensitive_collisions() {
        let mut scene = SceneAdapter::initial();
        scene.execute(SceneCommand::CreateNode { name:"box001", kind:NodeKind::Empty, transform:Transform::IDENTITY }).unwrap();
        let a = create_box(&mut scene);
        let b = create_box(&mut scene);
        assert_eq!(scene.state().node(a).unwrap().name(),"Box002");
        assert_eq!(scene.state().node(b).unwrap().name(),"Box003");
    }

    #[test]
    fn creation_and_selection_are_one_undo_redo() {
        let mut scene = SceneAdapter::initial();
        let a = create_box(&mut scene);
        let before = scene.state().clone();
        let b = create_box(&mut scene);
        let after = scene.state().clone();
        assert_ne!(a,b);
        scene.undo();
        assert_eq!(scene.state(),&before);
        scene.redo();
        assert_eq!(scene.state(),&after);
    }

    #[test]
    fn selection_lock_is_preserved() {
        let mut scene = SceneAdapter::initial();
        let a = create_box(&mut scene);
        scene.execute(SceneCommand::SetSelectionLocked { locked:true }).unwrap();
        let b = create_box(&mut scene);
        assert!(scene.state().selection_locked());
        assert!(scene.state().is_selected(a));
        assert!(!scene.state().is_selected(b));
    }

    #[test]
    fn selection_filter_is_respected() {
        let mut scene = SceneAdapter::initial();
        scene.execute(SceneCommand::SetSelectionFilter { filter:SelectionFilter::Kind(NodeKind::Camera) }).unwrap();
        create_box(&mut scene);
        assert_eq!(scene.state().selection_count(),0);
    }

    #[test]
    fn active_layer_and_ineligible_selection() {
        for props in [LayerProperties { hidden:true,..Default::default() }, LayerProperties { frozen:true,..Default::default() }] {
            let mut scene = SceneAdapter::initial();
            let previous = create_box(&mut scene);
            let SceneCommandOutcome::LayerCreated(layer) = scene.execute(SceneCommand::CreateLayer { name:"Other",properties:props }).unwrap() else { panic!("expected layer"); };
            scene.execute(SceneCommand::SetCurrentLayer { id:layer }).unwrap();
            let id = create_box(&mut scene);
            assert_eq!(scene.state().node(id).unwrap().layer(),layer);
            assert!(scene.state().is_selected(previous));
            assert!(!scene.state().is_selected(id));
        }
    }

    #[test]
    fn invalid_create_preserves_scene_and_history() {
        let mut scene = SceneAdapter::initial();
        create_box(&mut scene);
        let before = scene.state().clone();
        let summary = scene.summary();
        assert!(matches!(commit_create(&mut scene,box_params(0.0),Vec3::ZERO),
            Err(HistoryError::Rejected { source:SceneError::Geometry(GeometryError::InvalidDimension { axis:Axis::X }), .. })));
        assert_eq!(scene.state(),&before);
        assert_eq!(scene.summary(),summary);
    }

    #[test]
    fn no_single_primitive_for_metadata_or_multiple_selection() {
        let mut scene = SceneAdapter::initial();
        let SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreateNode { name:"Metadata",kind:NodeKind::Geometry,transform:Transform::IDENTITY }).unwrap() else { panic!("expected node"); };
        scene.execute(SceneCommand::SelectNodes { mode:SelectionMode::Replace,ids:&[id] }).unwrap();
        assert!(selected_primitive(scene.state()).is_none());
        let b = create_box(&mut scene);
        scene.execute(SceneCommand::SelectNodes { mode:SelectionMode::Add,ids:&[id] }).unwrap();
        assert!(selected_primitive(scene.state()).is_none());
        scene.execute(SceneCommand::SelectNodes { mode:SelectionMode::Replace,ids:&[b] }).unwrap();
        assert_eq!(selected_primitive(scene.state()),Some((b,box_params(1.0))));
    }

    #[test]
    fn modify_apply_and_undo_redo() {
        let mut scene = SceneAdapter::initial();
        let id = create_box(&mut scene);
        let before = scene.state().clone();
        let mut draft = ModifyDraft::new(id,box_params(1.0));
        draft.params = box_params(4.0);
        draft.apply(&mut scene).unwrap().unwrap();
        let after = scene.state().clone();
        assert_eq!(selected_primitive(scene.state()),Some((id,box_params(4.0))));
        scene.undo();
        assert_eq!(scene.state(),&before);
        scene.redo();
        assert_eq!(scene.state(),&after);
    }

    #[test]
    fn unchanged_and_stale_drafts_never_execute() {
        let mut scene = SceneAdapter::initial();
        let a = create_box(&mut scene);
        let mut draft = ModifyDraft::new(a,box_params(1.0));
        assert!(draft.apply(&mut scene).is_none());
        draft.params = box_params(5.0);
        create_box(&mut scene);
        let before = scene.state().clone();
        assert!(draft.apply(&mut scene).is_none());
        assert_eq!(scene.state(),&before);
    }

    #[test]
    fn invalid_modify_preserves_redo() {
        let mut scene = SceneAdapter::initial();
        let id = create_box(&mut scene);
        scene.execute(SceneCommand::SetPrimitiveParams { id,params:box_params(3.0) }).unwrap();
        scene.undo();
        let before = scene.state().clone();
        let summary = scene.summary();
        let mut draft = ModifyDraft::new(id,box_params(1.0));
        draft.params = box_params(0.0);
        assert!(draft.apply(&mut scene).unwrap().is_err());
        assert_eq!(scene.state(),&before);
        assert_eq!(scene.summary(),summary);
    }

    #[test]
    fn draft_sync_discards_edits_when_source_changes() {
        let mut scene = SceneAdapter::initial();
        let id = create_box(&mut scene);
        let mut ui = PrimitiveUi::default();
        ui.sync_modify(selected_primitive(scene.state()));
        ui.modify.as_mut().unwrap().params = box_params(7.0);
        ui.sync_modify(selected_primitive(scene.state()));
        assert_eq!(ui.modify.unwrap().params,box_params(7.0));
        scene.execute(SceneCommand::SetPrimitiveParams { id,params:box_params(2.0) }).unwrap();
        ui.sync_modify(selected_primitive(scene.state()));
        assert_eq!(ui.modify.unwrap().params,box_params(2.0));
        scene.undo();
        ui.sync_modify(selected_primitive(scene.state()));
        assert_eq!(ui.modify.unwrap().params,box_params(1.0));
        ui.clear_modify();
        assert!(ui.modify.is_none());
    }

    #[test]
    fn creation_drafts_reset_only_when_kind_changes() {
        let mut ui = PrimitiveUi::default();
        ui.sync_create(Some(PrimitiveKind::Box));
        ui.create = Some(box_params(3.0));
        ui.position = [1.0,2.0,3.0];
        ui.sync_create(Some(PrimitiveKind::Box));
        assert_eq!(ui.create,Some(box_params(3.0)));
        ui.sync_create(Some(PrimitiveKind::Sphere));
        assert_eq!(ui.create,Some(PrimitiveKind::Sphere.default_params()));
        assert_eq!(ui.position,[0.0;3]);
        ui.sync_create(None);
        assert!(ui.create.is_none());
    }

    #[test]
    fn all_forms_render_without_document_mutation() {
        let mut scene = SceneAdapter::initial();
        let mut forms = PrimitiveUi::default();
        let ctx = egui::Context::default();
        for locale in Locale::ALL {
            for kind in PrimitiveKind::ALL {
                let before = scene.state().clone();
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        assert!(!forms.show_create(ui,locale,Some(kind),&mut scene,true));
                    });
                });
                assert_eq!(scene.state(),&before);
                commit_create(&mut scene,kind.default_params(),Vec3::ZERO).unwrap();
                let before = scene.state().clone();
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        forms.show_modify(ui,locale,&mut scene,true);
                    });
                });
                assert_eq!(scene.state(),&before);
            }
        }
    }
}
