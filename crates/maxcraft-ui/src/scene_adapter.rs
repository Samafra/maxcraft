//! Boundary between presentation and the real scene engine.
//! No egui state, screen coordinates, sample indices or translated dispatch.
//! Read projections are derived on demand from the single live engine state.

use maxcraft_core::{CommandKey, CoreError, HistoryError, LayerId, NodeId, SceneId, Transform, Vec3};
use maxcraft_i18n::Locale;
use maxcraft_scene::{
    EffectiveProperties, LayerProperties, NodeKind, NodeProperties, Scene, SceneCommand,
    SceneCommandOutcome, SceneError, SceneHistory, SceneResult, SceneState, SelectionQuery,
};
use std::collections::BTreeMap;

/// Borrowed explorer row: stable typed IDs, not viewport sample slots.
/// Names are document data. Only category labels are localized at display time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneNodeRow<'a> {
    pub id: NodeId,
    pub name: &'a str,
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub layer: LayerId,
    pub layer_name: &'a str,
    pub local_transform: Transform,
    pub properties: NodeProperties,
    pub effective: EffectiveProperties,
    pub selected: bool,
    pub selectable: bool,
}

/// Layer row independent of sorting, column widths and collapse preferences.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneLayerRow<'a> {
    pub id: LayerId,
    pub name: &'a str,
    pub properties: LayerProperties,
    pub node_count: usize,
    pub is_default: bool,
    pub is_current: bool,
}

/// Counts and history availability, derived from the same live document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneSummary {
    pub id: SceneId,
    pub node_count: usize,
    pub layer_count: usize,
    pub selection_count: usize,
    pub selection_locked: bool,
    pub undo_key: Option<CommandKey>,
    pub redo_key: Option<CommandKey>,
}

/// Owns the sole functional scene session for its workspace.
/// Existing sample objects are not copied into this document; they represent
/// independent illustrative viewports, not real geometry or shared entities.
pub struct SceneAdapter {
    history: SceneHistory,
    revision: u64,
    // Unique for this adapter's lifetime, even if a replacement document
    // uses the same scene ID and node allocation sequence.
    session:std::sync::Arc<()>,
}

impl SceneAdapter {
    /// Preserve the input scene and its identity allocation high-water marks.
    pub fn new(scene: Scene, history_capacity: usize) -> Self {
        Self {
            history: scene.into_history(history_capacity),
            revision: 0,
            session:std::sync::Arc::new(()),
        }
    }

    pub(crate) fn initial() -> Self {
        // Each Workspace owns its own document scope. The constant name and
        // nonzero ID are valid by the existing engine contracts.
        let id = SceneId::from_raw(1).expect("nonzero initial scene identity");
        let scene = Scene::new(id, "Untitled").expect("valid initial scene");
        Self::new(scene, 64)
    }

    pub fn state(&self) -> &SceneState {
        self.history.state()
    }

    pub(crate) fn revision(&self) -> u64 { self.revision }

    pub(crate) fn session(&self)->&std::sync::Arc<()> {&self.session}

    pub fn summary(&self) -> SceneSummary {
        let state = self.state();
        SceneSummary {
            id: state.id(),
            node_count: state.node_count(),
            layer_count: state.layer_count(),
            selection_count: state.selection_count(),
            selection_locked: state.selection_locked(),
            undo_key: self.history.undo_key(),
            redo_key: self.history.redo_key(),
        }
    }

    /// Query in engine ID order. Do not silently hide frozen or hidden rows:
    /// explorers need to inspect them, independently of selection eligibility.
    pub fn node_rows(&self, query: SelectionQuery<'_>) -> SceneResult<Vec<SceneNodeRow<'_>>> {
        let state = self.state();
        state.query_nodes(query)?.into_iter().map(|id| {
            let node = state.node(id).ok_or(SceneError::NodeNotFound(id))?;
            let layer = state.layer(node.layer()).ok_or(SceneError::LayerNotFound(node.layer()))?;
            Ok(SceneNodeRow {
                id,
                name: node.name(),
                kind: node.kind(),
                parent: node.parent(),
                layer: layer.id(),
                layer_name: layer.name(),
                local_transform: node.local_transform(),
                properties: node.properties(),
                effective: state.effective_properties(id)?,
                selected: state.is_selected(id),
                selectable: state.is_selectable(id)?,
            })
        }).collect()
    }

    /// Count memberships in a single pass rather than scanning all objects
    /// once per layer. Empty layers remain present in ascending ID order.
    pub fn layer_rows(&self) -> Vec<SceneLayerRow<'_>> {
        let state = self.state();
        let mut counts = BTreeMap::<LayerId, usize>::new();
        for node in state.nodes() {
            *counts.entry(node.layer()).or_default() += 1;
        }
        state.layers().map(|layer| SceneLayerRow {
            id: layer.id(),
            name: layer.name(),
            properties: layer.properties(),
            node_count: counts.get(&layer.id()).copied().unwrap_or(0),
            is_default: layer.id() == state.default_layer(),
            is_current: layer.id() == state.current_layer(),
        }).collect()
    }

    /// Forward typed requests and preserve the original error and outcome.
    /// Never change presentation state or maintain a second scene history.
    pub fn execute(&mut self, command: SceneCommand<'_>) -> Result<SceneCommandOutcome, HistoryError<SceneError>> {
        let result = self.history.execute(command);
        if result.is_ok() { self.revision = self.revision.wrapping_add(1); }
        result
    }

    pub fn execute_group(&mut self, key: CommandKey, commands: &[SceneCommand<'_>]) -> Result<Vec<SceneCommandOutcome>, HistoryError<SceneError>> {
        let result = self.history.execute_group(key, commands);
        if result.is_ok() { self.revision = self.revision.wrapping_add(1); }
        result
    }

    /// The engine owns candidate validation and grouped history. Only an
    /// effective successful commit advances the shared viewport revision.
    pub(crate) fn move_selection_world(&mut self, displacement: Vec3) -> Result<bool, HistoryError<SceneError>> {
        let result = self.history.move_selection_world(displacement);
        if matches!(result, Ok(true)) { self.revision = self.revision.wrapping_add(1); }
        result
    }

    pub(crate) fn rotate_selection_world(&mut self, axis: Vec3, radians: f64, center: Option<Vec3>) -> Result<bool, HistoryError<SceneError>> {
        let result = self.history.rotate_selection_world(axis,radians,center);
        if matches!(result, Ok(true)) { self.revision = self.revision.wrapping_add(1); }
        result
    }

    pub(crate) fn scale_selection_world(&mut self, axes: [Vec3;3], factors: [f64;3], center: Option<Vec3>) -> Result<bool, HistoryError<SceneError>> {
        let result = self.history.scale_selection_world(axes,factors,center);
        if matches!(result, Ok(true)) { self.revision = self.revision.wrapping_add(1); }
        result
    }

    pub(crate) fn transform_selection_roots(&mut self,operations:&[(NodeId,maxcraft_scene::RootTransform)]) -> Result<bool,HistoryError<SceneError>> {
        let result=self.history.transform_selection_roots(operations);
        if matches!(result,Ok(true)) {self.revision=self.revision.wrapping_add(1);}
        result
    }

    pub fn undo(&mut self) -> Option<CommandKey> {
        let result = self.history.undo();
        if result.is_some() { self.revision = self.revision.wrapping_add(1); }
        result
    }

    pub fn redo(&mut self) -> Option<CommandKey> {
        let result = self.history.redo();
        if result.is_some() { self.revision = self.revision.wrapping_add(1); }
        result
    }

    pub fn history_capacity(&self) -> usize {
        self.history.capacity()
    }

    pub fn set_history_capacity(&mut self, capacity: usize) {
        self.history.set_capacity(capacity);
    }

    pub fn clear_history(&mut self) {
        self.history.clear_history();
    }
}

/// Existing category keys are reused, especially "Lights" rather than
/// "Light", whose existing translation describes the light UI theme.
pub fn node_kind_text(locale: Locale, kind: NodeKind) -> &'static str {
    locale.text(match kind {
        NodeKind::Empty => "Empty node",
        NodeKind::Geometry => "Geometry",
        NodeKind::Shape => "Shapes",
        NodeKind::Light => "Lights",
        NodeKind::Camera => "Cameras",
        NodeKind::Helper => "Helpers",
        NodeKind::SpaceWarp => "Space Warps",
        NodeKind::System => "Systems",
    })
}

fn core_error_key(error: CoreError) -> &'static str {
    match error {
        CoreError::NonFiniteInput => "Non-finite numeric input",
        CoreError::NonFiniteResult => "Non-finite numeric result",
        CoreError::DivisionByZero => "Division by zero",
        CoreError::ZeroLength => "Zero-length vector",
        CoreError::IdExhausted => "Scene identities exhausted",
        CoreError::SingularMatrix => "Singular matrix",
        CoreError::NonAffineMatrix => "Non-affine matrix",
        CoreError::InvalidBounds => "Invalid bounds",
        CoreError::InvalidInterpolation => "Invalid interpolation",
    }
}

/// Exhaustive mapping of typed errors, not parsing of diagnostic strings.
/// The caller still owns the original structured error and its identity data.
pub fn scene_error_text(locale: Locale, error: SceneError) -> &'static str {
    let key = match error {
        SceneError::InvalidName => "Invalid scene or object name",
        SceneError::NodeNotFound(_) => "Scene node not found",
        SceneError::DuplicateNode(_) => "Duplicate scene node identity",
        SceneError::Identity(error) | SceneError::Math(error) => core_error_key(error),
        SceneError::HierarchyCycle(_) => "Scene hierarchy would contain a cycle",
        SceneError::NodeHasChildren(_) => "Scene node has children",
        SceneError::LayerNotFound(_) => "Scene layer not found",
        SceneError::DuplicateLayer(_) => "Duplicate scene layer identity",
        SceneError::DuplicateLayerName => "Duplicate scene layer name",
        SceneError::DefaultLayerProtected => "Default scene layer is protected",
        SceneError::CurrentLayerProtected => "Current scene layer is protected",
        SceneError::LayerNotEmpty(_) => "Scene layer is not empty",
        SceneError::SelectionLocked => "Scene selection is locked",
        SceneError::NodeNotSelectable(_) => "Scene node is not selectable",
        SceneError::SelectionSetNotFound => "Scene selection set not found",
        SceneError::DuplicateSelectionSetName => "Duplicate scene selection set name",
        SceneError::Geometry(_) => "Primitive geometry evaluation failed",
        SceneError::GeometryRequiresNodeKind(_) => "Primitive requires a geometry node",
        SceneError::NodeAlreadyHasGeometry(_) => "Scene node already has geometry",
        SceneError::NodeHasNoGeometry(_) => "Scene node has no geometry",
        SceneError::IncompatibleRotationParent(_) => "Incompatible rotation parent frame",
        SceneError::IncompatibleSelectionScale(_) => "Incompatible selection scale",
        SceneError::InvalidScaleFrame => "Invalid scale reference frame",
        SceneError::InvalidScaleFactors => "Invalid scale factors",
        SceneError::InvalidSelectionTransformBatch => "Invalid selection transform batch",
    };
    locale.text(key)
}

/// Display a rejected operation's one-based position and translated reason.
/// No language-dependent command dispatch; stable keys remain in the error.
pub fn history_error_text(locale: Locale, error: &HistoryError<SceneError>) -> String {
    match error {
        HistoryError::EmptyTransaction => locale.text("Empty scene transaction").to_owned(),
        HistoryError::Rejected { index, source, .. } => format!(
            "{} ({} {}): {}",
            locale.text("Scene command rejected"),
            locale.text("Operation number"),
            index.saturating_add(1),
            scene_error_text(locale, *source),
        ),
    }
}

#[cfg(test)]
mod primitive_error_tests {
    use super::*;

    #[test]
    fn primitive_node_errors_are_localized() {
        let id = NodeId::from_raw(1).unwrap();
        for (error, english, spanish) in [
            (SceneError::GeometryRequiresNodeKind(id), "Primitive requires a geometry node", "La primitiva requiere un nodo de geometría"),
            (SceneError::NodeAlreadyHasGeometry(id), "Scene node already has geometry", "El nodo de escena ya tiene geometría"),
            (SceneError::NodeHasNoGeometry(id), "Scene node has no geometry", "El nodo de escena no tiene geometría"),
        ] {
            assert_eq!(scene_error_text(Locale::En, error), english);
            assert_eq!(scene_error_text(Locale::Es, error), spanish);
        }
        assert!(Locale::Es.has_translation("Primitive geometry evaluation failed"));
    }
}


#[cfg(test)]
mod revision_tests {
    use super::*;

    #[test]
    fn revision_changes_on_successful_commands_undo_and_redo() {
        let mut scene = SceneAdapter::initial();
        let initial = scene.revision();
        assert!(scene.undo().is_none());
        assert_eq!(scene.revision(), initial);
        assert!(scene.execute(SceneCommand::CreateNode {
            name: "", kind: NodeKind::Geometry, transform: Transform::IDENTITY,
        }).is_err());
        assert_eq!(scene.revision(), initial);
        scene.execute(SceneCommand::CreateNode {
            name: "One", kind: NodeKind::Geometry, transform: Transform::IDENTITY,
        }).unwrap();
        assert_eq!(scene.revision(), initial + 1);
        let commands = [
            SceneCommand::CreateNode { name: "Two", kind: NodeKind::Geometry, transform: Transform::IDENTITY },
            SceneCommand::CreateNode { name: "Three", kind: NodeKind::Geometry, transform: Transform::IDENTITY },
        ];
        scene.execute_group(CommandKey::new("maxcraft.test.revision").unwrap(), &commands).unwrap();
        assert_eq!(scene.revision(), initial + 2);
        assert!(scene.undo().is_some());
        assert_eq!(scene.revision(), initial + 3);
        assert!(scene.redo().is_some());
        assert_eq!(scene.revision(), initial + 4);
        scene.clear_history();
        assert_eq!(scene.revision(), initial + 4);
    }
}
