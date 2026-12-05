//! Document ownership, deterministic node registry and scoped identities.

use crate::node::checked_name;
use crate::{Node, NodeKind, SceneError, SceneResult};
use maxcraft_core::{id::NodeTag, IdAllocator, NodeId, SceneId, Transform};
use std::collections::{btree_map::Entry, BTreeMap};

/// Independent snapshot of logical scene data. No allocator, shared mutable
/// aliases or external resources are copied. The future history layer can
/// preserve this state without rewinding the owning document's ID allocator.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneState {
    id: SceneId,
    name: String,
    nodes: BTreeMap<NodeId, Node>,
}

impl SceneState {
    pub const fn id(&self) -> SceneId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    /// Deterministic iteration in ascending ID order, not name or z-order.
    pub fn nodes(&self) -> impl ExactSizeIterator<Item = &Node> + DoubleEndedIterator {
        self.nodes.values()
    }

    fn node_mut(&mut self, id: NodeId) -> SceneResult<&mut Node> {
        self.nodes.get_mut(&id).ok_or(SceneError::NodeNotFound(id))
    }
}

/// One in-memory document. Scene IDs are supplied by the owning application,
/// which must enforce their uniqueness. Node IDs are local to this document.
/// Deliberately not Clone: cloning an allocator would permit reused IDs.
///
/// ```compile_fail
/// use maxcraft_core::SceneId;
/// use maxcraft_scene::Scene;
/// let scene = Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap();
/// let _duplicate = scene.clone();
/// ```
#[derive(Debug)]
pub struct Scene {
    state: SceneState,
    node_ids: IdAllocator<NodeTag>,
}

impl Scene {
    pub fn new(id: SceneId, name: &str) -> SceneResult<Self> {
        Ok(Self {
            state: SceneState {
                id,
                name: checked_name(name)?,
                nodes: BTreeMap::new(),
            },
            node_ids: IdAllocator::new(),
        })
    }

    pub fn state(&self) -> &SceneState {
        &self.state
    }

    pub fn rename(&mut self, name: &str) -> SceneResult<()> {
        self.state.name = checked_name(name)?;
        Ok(())
    }

    /// Inspect the allocator high-water mark without allowing caller mutation.
    /// None means exhaustion. File persistence will be introduced separately.
    pub fn next_node_raw(&self) -> Option<u64> {
        self.node_ids.next_raw()
    }

    /// Allocate a new node only after validating its name. Duplicate display
    /// names are allowed; identity is based on NodeId, not on the name.
    pub fn create_node(
        &mut self,
        name: &str,
        kind: NodeKind,
        transform: Transform,
    ) -> SceneResult<NodeId> {
        let name = checked_name(name)?;
        let id = self.node_ids.allocate()?;
        // Never overwrite an existing entity, even if a future allocator
        // integration violates the invariant. An allocated ID stays consumed.
        match self.state.nodes.entry(id) {
            Entry::Vacant(entry) => {
                entry.insert(Node::new(id, name, kind, transform));
                Ok(id)
            }
            Entry::Occupied(_) => Err(SceneError::DuplicateNode(id)),
        }
    }

    pub fn rename_node(&mut self, id: NodeId, name: &str) -> SceneResult<()> {
        let name = checked_name(name)?;
        self.state.node_mut(id)?.rename(name);
        Ok(())
    }

    pub fn set_node_transform(&mut self, id: NodeId, transform: Transform) -> SceneResult<()> {
        self.state.node_mut(id)?.set_transform(transform);
        Ok(())
    }

    /// Change category metadata only; this does not convert geometry or
    /// allocate a camera/light payload.
    pub fn set_node_kind(&mut self, id: NodeId, kind: NodeKind) -> SceneResult<()> {
        self.state.node_mut(id)?.set_kind(kind);
        Ok(())
    }

    /// Remove one root node and return its data. There is intentionally no
    /// public insertion by raw ID, nor a public snapshot replacement method.
    pub fn remove_node(&mut self, id: NodeId) -> SceneResult<Node> {
        self.state.nodes.remove(&id).ok_or(SceneError::NodeNotFound(id))
    }

    /// Empty the registry without rewinding identities or replacing the scene.
    pub fn clear_nodes(&mut self) {
        self.state.nodes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::CoreError;

    #[test]
    fn exhausted_allocator_preserves_scene_and_never_wraps() {
        let mut scene = Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap();
        scene.node_ids.reserve_through(NodeId::from_raw(u64::MAX - 1).unwrap());
        let last = scene.create_node("Last", NodeKind::Empty, Transform::IDENTITY).unwrap();
        assert_eq!(last.get(), u64::MAX);
        let before = scene.state().clone();
        assert_eq!(scene.next_node_raw(), None);
        assert_eq!(
            scene.create_node("Overflow", NodeKind::Empty, Transform::IDENTITY),
            Err(SceneError::Identity(CoreError::IdExhausted))
        );
        assert_eq!(scene.state(), &before);
        scene.clear_nodes();
        assert_eq!(scene.next_node_raw(), None);
    }

    #[test]
    fn defensive_collision_does_not_replace_existing_node() {
        let mut scene = Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap();
        let id = NodeId::from_raw(1).unwrap();
        // Deliberately simulate a broken future import/allocator integration.
        scene.state.nodes.insert(
            id,
            Node::new(id, "Original".to_owned(), NodeKind::Empty, Transform::IDENTITY),
        );
        let before = scene.state().clone();
        assert_eq!(
            scene.create_node("Collision", NodeKind::Camera, Transform::IDENTITY),
            Err(SceneError::DuplicateNode(id))
        );
        assert_eq!(scene.state(), &before);
        assert_eq!(scene.next_node_raw(), Some(2));
    }
}
