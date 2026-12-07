//! Transactional scene commands. Only this owning session reserves IDs;
//! snapshots and commands cannot allocate or expose mutable scene state.

use super::{checked_name, Scene, SceneState, SelectionFilter, SelectionMode, SelectionQuery};
use crate::{LayerProperties, NodeKind, NodeProperties, SceneError};
use maxcraft_geometry::PrimitiveParams;
use maxcraft_core::{
    id::{LayerTag, NodeTag}, Command, CommandKey, History, HistoryError,
    IdAllocator, LayerId, NodeId, Transform,
};

/// Typed requests, borrowing any input names and ID slices only for execution.
/// Creation never accepts a caller-supplied identity. All other references
/// are scoped to this session's document. No borrowed request is retained.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneCommand<'a> {
    RenameScene { name: &'a str },
    CreateNode { name: &'a str, kind: NodeKind, transform: Transform },
    CreatePrimitive { name: &'a str, transform: Transform, params: PrimitiveParams },
    AttachPrimitive { id: NodeId, params: PrimitiveParams },
    SetPrimitiveParams { id: NodeId, params: PrimitiveParams },
    DetachGeometry { id: NodeId },
    RenameNode { id: NodeId, name: &'a str },
    SetNodeTransform { id: NodeId, transform: Transform },
    EditPivot { id: NodeId, transform: Transform, edit: super::PivotEdit },
    SetNodeKind { id: NodeId, kind: NodeKind },
    SetParent { id: NodeId, parent: Option<NodeId> },
    RemoveNode { id: NodeId },
    RemoveSubtree { id: NodeId },
    ClearNodes,
    CreateLayer { name: &'a str, properties: LayerProperties },
    RenameLayer { id: LayerId, name: &'a str },
    SetCurrentLayer { id: LayerId },
    SetLayerProperties { id: LayerId, properties: LayerProperties },
    SetNodeLayer { node: NodeId, layer: LayerId },
    SetNodeProperties { id: NodeId, properties: NodeProperties },
    RemoveLayer { id: LayerId },
    SetSelectionLocked { locked: bool },
    SetSelectionFilter { filter: SelectionFilter },
    SelectNodes { mode: SelectionMode, ids: &'a [NodeId] },
    SelectQuery { mode: SelectionMode, query: SelectionQuery<'a> },
    SelectAll,
    InvertSelection,
    ClearSelection,
    CreateSelectionSet { name: &'a str },
    UpdateSelectionSet { name: &'a str },
    RenameSelectionSet { name: &'a str, new_name: &'a str },
    RemoveSelectionSet { name: &'a str },
    RecallSelectionSet { name: &'a str, mode: SelectionMode },
}

impl SceneCommand<'_> {
    /// Stable untranslated keys for history display. Separate from legacy UI
    /// menu dispatch; an adapter will provide localized presentation.
    pub fn key(&self) -> CommandKey {
        let key = match self {
            Self::RenameScene { .. } => "maxcraft.scene.rename_scene",
            Self::CreateNode { .. } => "maxcraft.scene.create_node",
            Self::CreatePrimitive { .. } => "maxcraft.scene.create_primitive",
            Self::AttachPrimitive { .. } => "maxcraft.scene.attach_primitive",
            Self::SetPrimitiveParams { .. } => "maxcraft.scene.set_primitive_params",
            Self::DetachGeometry { .. } => "maxcraft.scene.detach_geometry",
            Self::RenameNode { .. } => "maxcraft.scene.rename_node",
            Self::SetNodeTransform { .. } | Self::EditPivot { .. } => "maxcraft.scene.set_node_transform",
            Self::SetNodeKind { .. } => "maxcraft.scene.set_node_kind",
            Self::SetParent { .. } => "maxcraft.scene.set_parent",
            Self::RemoveNode { .. } => "maxcraft.scene.remove_node",
            Self::RemoveSubtree { .. } => "maxcraft.scene.remove_subtree",
            Self::ClearNodes => "maxcraft.scene.clear_nodes",
            Self::CreateLayer { .. } => "maxcraft.scene.create_layer",
            Self::RenameLayer { .. } => "maxcraft.scene.rename_layer",
            Self::SetCurrentLayer { .. } => "maxcraft.scene.set_current_layer",
            Self::SetLayerProperties { .. } => "maxcraft.scene.set_layer_properties",
            Self::SetNodeLayer { .. } => "maxcraft.scene.set_node_layer",
            Self::SetNodeProperties { .. } => "maxcraft.scene.set_node_properties",
            Self::RemoveLayer { .. } => "maxcraft.scene.remove_layer",
            Self::SetSelectionLocked { .. } => "maxcraft.scene.set_selection_locked",
            Self::SetSelectionFilter { .. } => "maxcraft.scene.set_selection_filter",
            Self::SelectNodes { .. } => "maxcraft.scene.select_nodes",
            Self::SelectQuery { .. } => "maxcraft.scene.select_query",
            Self::SelectAll => "maxcraft.scene.select_all",
            Self::InvertSelection => "maxcraft.scene.invert_selection",
            Self::ClearSelection => "maxcraft.scene.clear_selection",
            Self::CreateSelectionSet { .. } => "maxcraft.scene.create_selection_set",
            Self::UpdateSelectionSet { .. } => "maxcraft.scene.update_selection_set",
            Self::RenameSelectionSet { .. } => "maxcraft.scene.rename_selection_set",
            Self::RemoveSelectionSet { .. } => "maxcraft.scene.remove_selection_set",
            Self::RecallSelectionSet { .. } => "maxcraft.scene.recall_selection_set",
        };
        CommandKey::new(key).expect("static scene command key")
    }
}

/// One outcome per successful command; only creation returns a new ID.
/// Deleted data and all other changes are available in history snapshots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SceneCommandOutcome {
    Applied,
    NodeCreated(NodeId),
    LayerCreated(LayerId),
}

/// Prepared only by the owning session. Core receives a pure state mutation
/// with preallocated IDs, not an allocator or an external side effect.
struct PreparedCommand<'a> {
    command: SceneCommand<'a>,
    outcome: SceneCommandOutcome,
}

impl Command<SceneState> for PreparedCommand<'_> {
    type Error = SceneError;

    fn key(&self) -> CommandKey {
        self.command.key()
    }

    fn apply(&self, state: &mut SceneState) -> Result<(), SceneError> {
        match self.command {
            SceneCommand::RenameScene { name } => state.rename(name),
            SceneCommand::CreateNode { name, kind, transform } => {
                let SceneCommandOutcome::NodeCreated(id) = self.outcome else {
                    unreachable!("prepared node identity");
                };
                state.insert_node(id, checked_name(name)?, kind, transform)
            },
            SceneCommand::CreatePrimitive { name, transform, params } => {
                let SceneCommandOutcome::NodeCreated(id) = self.outcome else {
                    unreachable!("prepared primitive identity");
                };
                let name = checked_name(name)?;
                let geometry = params.evaluate().map_err(SceneError::Geometry)?;
                state.insert_primitive(id, name, transform, geometry)
            },
            SceneCommand::AttachPrimitive { id, params } => state.attach_primitive(id, params),
            SceneCommand::SetPrimitiveParams { id, params } => state.set_primitive_params(id, params),
            SceneCommand::DetachGeometry { id } => state.detach_geometry(id),
            SceneCommand::RenameNode { id, name } => state.rename_node(id, name),
            SceneCommand::SetNodeTransform { id, transform } => state.set_node_transform(id, transform),
            SceneCommand::EditPivot { id, transform, edit } => {
                *state = state.preview_pivot_edit(id, transform, edit)?;
                Ok(())
            },
            SceneCommand::SetNodeKind { id, kind } => state.set_node_kind(id, kind),
            SceneCommand::SetParent { id, parent } => state.set_parent(id, parent),
            SceneCommand::RemoveNode { id } => state.remove_node(id).map(|_| ()),
            SceneCommand::RemoveSubtree { id } => state.remove_subtree(id).map(|_| ()),
            SceneCommand::ClearNodes => {
                state.clear_nodes();
                Ok(())
            },
            SceneCommand::CreateLayer { name, properties } => {
                let SceneCommandOutcome::LayerCreated(id) = self.outcome else {
                    unreachable!("prepared layer identity");
                };
                let name = state.checked_layer_name(name)?;
                state.insert_layer(id, name, properties)
            },
            SceneCommand::RenameLayer { id, name } => state.rename_layer(id, name),
            SceneCommand::SetCurrentLayer { id } => state.set_current_layer(id),
            SceneCommand::SetLayerProperties { id, properties } => state.set_layer_properties(id, properties),
            SceneCommand::SetNodeLayer { node, layer } => state.set_node_layer(node, layer),
            SceneCommand::SetNodeProperties { id, properties } => state.set_node_properties(id, properties),
            SceneCommand::RemoveLayer { id } => state.remove_layer(id).map(|_| ()),
            SceneCommand::SetSelectionLocked { locked } => {
                state.set_selection_locked(locked);
                Ok(())
            },
            SceneCommand::SetSelectionFilter { filter } => state.set_selection_filter(filter),
            SceneCommand::SelectNodes { mode, ids } => state.select_nodes(mode, ids),
            SceneCommand::SelectQuery { mode, query } => state.select_query(mode, query),
            SceneCommand::SelectAll => state.select_all(),
            SceneCommand::InvertSelection => state.invert_selection(),
            SceneCommand::ClearSelection => state.clear_selection(),
            SceneCommand::CreateSelectionSet { name } => state.create_selection_set(name),
            SceneCommand::UpdateSelectionSet { name } => state.update_selection_set(name),
            SceneCommand::RenameSelectionSet { name, new_name } => state.rename_selection_set(name, new_name),
            SceneCommand::RemoveSelectionSet { name } => state.remove_selection_set(name).map(|_| ()),
            SceneCommand::RecallSelectionSet { name, mode } => state.recall_selection_set(name, mode),
        }
    }
}

/// Exclusive scene editing session backed by the Core snapshot history.
/// Owns the two monotonic allocators OUTSIDE History<SceneState>.
/// No public mutable access to state or allocator, no arbitrary commands.
/// Selection, locks, filters, named sets and layers are part of snapshots.
/// Undo/Redo restores them even if selection was locked in the live state.
pub struct SceneHistory {
    history: History<SceneState>,
    node_ids: IdAllocator<NodeTag>,
    layer_ids: IdAllocator<LayerTag>,
}

impl SceneHistory {
    /// Consume an existing document, preserving all its data and allocator
    /// high-water marks. Earlier direct edits are the initial baseline.
    pub fn new(scene: Scene, capacity: usize) -> Self {
        Self {
            history: History::new(scene.state, capacity),
            node_ids: scene.node_ids,
            layer_ids: scene.layer_ids,
        }
    }

    pub fn state(&self) -> &SceneState {
        self.history.state()
    }

    pub fn next_node_raw(&self) -> Option<u64> {
        self.node_ids.next_raw()
    }

    pub fn next_layer_raw(&self) -> Option<u64> {
        self.layer_ids.next_raw()
    }

    pub fn capacity(&self) -> usize {
        self.history.capacity()
    }

    pub fn undo_len(&self) -> usize {
        self.history.undo_len()
    }

    pub fn redo_len(&self) -> usize {
        self.history.redo_len()
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo_key(&self) -> Option<CommandKey> {
        self.history.undo_key()
    }

    pub fn redo_key(&self) -> Option<CommandKey> {
        self.history.redo_key()
    }

    pub fn set_capacity(&mut self, capacity: usize) {
        self.history.set_capacity(capacity);
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    pub fn undo(&mut self) -> Option<CommandKey> {
        self.history.undo()
    }

    pub fn redo(&mut self) -> Option<CommandKey> {
        self.history.redo()
    }

    /// End the session without rewinding identities; discard all history.
    pub fn into_scene(self) -> Scene {
        Scene {
            state: self.history.into_state(),
            node_ids: self.node_ids,
            layer_ids: self.layer_ids,
        }
    }

    /// Reserve once, before Core clones the live state. Even if validation
    /// later fails, reserved identities are never returned to the allocator.
    /// Exhaustion in preparation also leaves scene and history untouched.
    fn prepare<'a>(&mut self, command: SceneCommand<'a>, index: usize) -> Result<PreparedCommand<'a>, HistoryError<SceneError>> {
        let outcome = match command {
            SceneCommand::CreateNode { .. } | SceneCommand::CreatePrimitive { .. } => self.node_ids.allocate().map(SceneCommandOutcome::NodeCreated),
            SceneCommand::CreateLayer { .. } => self.layer_ids.allocate().map(SceneCommandOutcome::LayerCreated),
            _ => Ok(SceneCommandOutcome::Applied),
        }.map_err(|source| HistoryError::Rejected {
            index,
            command: command.key(),
            source: SceneError::Identity(source),
        })?;
        Ok(PreparedCommand { command, outcome })
    }

    pub fn execute(&mut self, command: SceneCommand<'_>) -> Result<SceneCommandOutcome, HistoryError<SceneError>> {
        let prepared = self.prepare(command, 0)?;
        self.history.execute(&prepared)?;
        Ok(prepared.outcome)
    }

    /// Reserve identities for all creation requests, then execute as one
    /// transaction. Later requests see earlier candidate changes; outcomes
    /// are published only on success. A rejected group may consume IDs even
    /// for creation requests after the failing operation. Empty groups fail.
    /// Use previously returned IDs for explicit references; queries can find
    /// newly created nodes within the group. No symbolic creation references.
    pub fn execute_group(&mut self, key: CommandKey, commands: &[SceneCommand<'_>]) -> Result<Vec<SceneCommandOutcome>, HistoryError<SceneError>> {
        let mut prepared = Vec::with_capacity(commands.len());
        for (index, &command) in commands.iter().enumerate() {
            prepared.push(self.prepare(command, index)?);
        }
        let refs: Vec<&dyn Command<SceneState, Error = SceneError>> = prepared.iter()
            .map(|command| command as &dyn Command<SceneState, Error = SceneError>)
            .collect();
        self.history.execute_group(key, &refs)?;
        Ok(prepared.into_iter().map(|command| command.outcome).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::{CoreError, SceneId};

    #[test]
    fn node_exhaustion_during_group_preparation_preserves_history() {
        let mut scene = Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap();
        scene.node_ids.reserve_through(NodeId::from_raw(u64::MAX - 1).unwrap());
        let mut history = scene.into_history(4);
        history.execute(SceneCommand::RenameScene { name: "Later" }).unwrap();
        history.undo();
        let before = history.state().clone();
        let create = SceneCommand::CreateNode { name: "Last", kind: NodeKind::Empty, transform: Transform::IDENTITY };
        assert_eq!(history.execute_group(CommandKey::new("test.exhaustion").unwrap(), &[create, create]),
            Err(HistoryError::Rejected { index: 1, command: create.key(), source: SceneError::Identity(CoreError::IdExhausted) }));
        assert_eq!(history.state(), &before);
        assert_eq!(history.next_node_raw(), None);
        assert_eq!((history.undo_len(), history.redo_len()), (0, 1));
        history.redo();
        assert_eq!(history.state().name(), "Later");
    }

    #[test]
    fn layer_exhaustion_does_not_rewind_other_reserved_ids() {
        let mut scene = Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap();
        scene.layer_ids.reserve_through(LayerId::from_raw(u64::MAX).unwrap());
        let mut history = scene.into_history(4);
        let before = history.state().clone();
        let node = SceneCommand::CreateNode { name: "Node", kind: NodeKind::Empty, transform: Transform::IDENTITY };
        let layer = SceneCommand::CreateLayer { name: "Layer", properties: LayerProperties::default() };
        assert_eq!(history.execute_group(CommandKey::new("test.exhaustion").unwrap(), &[node, layer]),
            Err(HistoryError::Rejected { index: 1, command: layer.key(), source: SceneError::Identity(CoreError::IdExhausted) }));
        assert_eq!(history.state(), &before);
        assert_eq!(history.next_node_raw(), Some(2));
        assert_eq!(history.next_layer_raw(), None);
        assert_eq!(history.undo_len(), 0);
        assert_eq!(history.execute(node).unwrap(), SceneCommandOutcome::NodeCreated(NodeId::from_raw(2).unwrap()));
    }
}
