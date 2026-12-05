//! Document ownership, deterministic node registry and scoped identities.

use crate::node::checked_name;
use crate::{Node, NodeKind, SceneError, SceneResult};
use maxcraft_core::{id::NodeTag, IdAllocator, Matrix4, NodeId, SceneId, Transform};
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};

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

    /// Roots in ascending node ID order.
    pub fn roots(&self) -> impl Iterator<Item = &Node> {
        self.nodes().filter(|node| node.parent().is_none())
    }

    /// Direct children in ascending ID order. Validate the parent even if
    /// there are no children, so missing nodes cannot masquerade as leaves.
    pub fn children(&self, parent: NodeId) -> SceneResult<Vec<NodeId>> {
        self.require_node(parent)?;
        Ok(self.nodes()
            .filter(|node| node.parent() == Some(parent))
            .map(Node::id)
            .collect())
    }

    fn require_node(&self, id: NodeId) -> SceneResult<&Node> {
        self.node(id).ok_or(SceneError::NodeNotFound(id))
    }

    /// Immediate parent first, then its parent, ending at the root.
    /// Iterative traversal avoids recursion on deep scenes and checks cycles
    /// defensively even though public mutations forbid them.
    pub fn ancestors(&self, id: NodeId) -> SceneResult<Vec<NodeId>> {
        let mut seen = BTreeSet::from([id]);
        let mut next = self.require_node(id)?.parent();
        let mut result = Vec::new();
        while let Some(parent) = next {
            if !seen.insert(parent) {
                return Err(SceneError::HierarchyCycle(parent));
            }
            result.push(parent);
            next = self.require_node(parent)?.parent();
        }
        Ok(result)
    }

    /// Depth-first preorder, excluding the starting node. Siblings ordered
    /// by ascending ID. Build adjacency once, rather than scan the complete
    /// registry for every descendant.
    pub fn descendants(&self, id: NodeId) -> SceneResult<Vec<NodeId>> {
        self.require_node(id)?;
        let mut adjacency: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for node in self.nodes() {
            if let Some(parent) = node.parent() {
                adjacency.entry(parent).or_default().push(node.id());
            }
        }
        let mut stack = vec![id];
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        while let Some(current) = stack.pop() {
            if !seen.insert(current) {
                return Err(SceneError::HierarchyCycle(current));
            }
            if current != id {
                result.push(current);
            }
            if let Some(children) = adjacency.get(&current) {
                stack.extend(children.iter().rev().copied());
            }
        }
        Ok(result)
    }

    pub fn local_matrix(&self, id: NodeId) -> SceneResult<Matrix4> {
        self.require_node(id)?.local_transform().to_matrix().map_err(SceneError::Math)
    }

    /// World = root local * ... * parent local * node local. Keep a general
    /// affine matrix to preserve shear caused by nonuniform ancestor scales.
    /// No cached world data, so edits are visible immediately.
    pub fn world_matrix(&self, id: NodeId) -> SceneResult<Matrix4> {
        let ancestors = self.ancestors(id)?;
        let mut world = Matrix4::IDENTITY;
        for node in ancestors.into_iter().rev().chain(std::iter::once(id)) {
            world = world.try_mul(self.local_matrix(node)?).map_err(SceneError::Math)?;
        }
        Ok(world)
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

    /// Link, unlink or reparent while preserving the node's local TRS.
    /// Its world transform can change. Validate the proposed chain before
    /// touching any state. Preserve-world reparenting needs a separate
    /// affine local transform contract and is not approximated here.
    pub fn set_parent(&mut self, id: NodeId, parent: Option<NodeId>) -> SceneResult<()> {
        self.state.require_node(id)?;
        if let Some(parent) = parent {
            if id == parent || self.state.ancestors(parent)?.contains(&id) {
                return Err(SceneError::HierarchyCycle(id));
            }
        }
        self.state.node_mut(id)?.set_parent(parent);
        Ok(())
    }

    /// Remove one leaf (root or child). Never implicitly delete or detach
    /// descendants; callers must explicitly choose remove_subtree instead.
    pub fn remove_node(&mut self, id: NodeId) -> SceneResult<Node> {
        if !self.state.children(id)?.is_empty() {
            return Err(SceneError::NodeHasChildren(id));
        }
        self.state.nodes.remove(&id).ok_or(SceneError::NodeNotFound(id))
    }

    /// Explicit recursive deletion, returned in deterministic preorder
    /// (starting node first). Compute the complete removal set before
    /// mutation; public invariants ensure every listed node exists.
    pub fn remove_subtree(&mut self, id: NodeId) -> SceneResult<Vec<Node>> {
        let descendants = self.state.descendants(id)?;
        Ok(std::iter::once(id).chain(descendants)
            .filter_map(|node| self.state.nodes.remove(&node))
            .collect())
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
