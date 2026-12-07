//! Document ownership, deterministic node registry and scoped identities.

use crate::node::checked_name;
use crate::{EffectiveProperties, Layer, LayerProperties, Node, NodeKind, NodeProperties, SceneError, SceneResult};
use maxcraft_core::{id::{LayerTag, NodeTag}, IdAllocator, LayerId, Matrix4, NodeId, SceneId, Transform};
use maxcraft_core::Bounds;
use maxcraft_geometry::{EvaluatedPrimitive, PrimitiveParams};
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};

mod selection;
mod history;
mod geometry;
mod pivot;
mod selection_transform;
pub use selection_transform::RootTransform;
pub use pivot::PivotEdit;
pub use history::{SceneCommand, SceneCommandOutcome, SceneHistory};
pub use selection::{NameMatch, SelectionFilter, SelectionMode, SelectionQuery};

/// Independent snapshot of logical scene data. No allocator, shared mutable
/// aliases or external resources are copied. The history layer can
/// preserve this state without rewinding the owning document's ID allocator.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneState {
    id: SceneId,
    name: String,
    nodes: BTreeMap<NodeId, Node>,
    layers: BTreeMap<LayerId, Layer>,
    default_layer: LayerId,
    current_layer: LayerId,
    selection: selection::SelectionState,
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

    /// Derive an isolated display snapshot with one candidate transform.
    /// No identity allocation, live scene mutation or history operation is
    /// performed. Immutable evaluated geometry remains shared through Arc.
    pub fn preview_node_transform(&self, id: NodeId, transform: Transform) -> SceneResult<Self> {
        transform.to_matrix().map_err(SceneError::Math)?;
        let mut preview = self.clone();
        preview.set_node_transform(id, transform)?;
        // Validate the changed branch, including descendants whose world
        // matrices inherit the candidate translation.
        preview.validate_transform_branch(id)?;
        Ok(preview)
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
        for node in ancestors.into_iter().rev() {
            world = world.try_mul(self.local_matrix(node)?).map_err(SceneError::Math)?;
            let offset = self.require_node(node)?.child_offset();
            if offset != Matrix4::IDENTITY {
                world = world.try_mul(offset).map_err(SceneError::Math)?;
            }
        }
        world.try_mul(self.local_matrix(id)?).map_err(SceneError::Math)
    }

    /// Effective parent frame includes the parent's compensated child link.
    pub fn parent_matrix(&self, id: NodeId) -> SceneResult<Matrix4> {
        match self.require_node(id)?.parent() {
            Some(parent) => self.world_matrix(parent)?
                .try_mul(self.require_node(parent)?.child_offset()).map_err(SceneError::Math),
            None => Ok(Matrix4::IDENTITY),
        }
    }

    /// Mesh-to-world matrix, intentionally distinct from the node pivot.
    pub fn geometry_matrix(&self, id: NodeId) -> SceneResult<Matrix4> {
        let world = self.world_matrix(id)?;
        let offset = self.require_node(id)?.geometry_offset();
        if offset == Matrix4::IDENTITY { Ok(world) }
        else { world.try_mul(offset).map_err(SceneError::Math) }
    }

    /// Rotation-only hierarchy composition for gizmos, excluding scale
    /// and shear while accounting for the compensated child frame.
    pub fn world_orientation(&self, id: NodeId) -> SceneResult<maxcraft_core::Quaternion> {
        let mut orientation = self.parent_orientation(id)?;
        orientation = orientation.try_mul(self.require_node(id)?.local_transform().rotation())
            .map_err(SceneError::Math)?;
        Ok(orientation)
    }

    pub fn parent_orientation(&self, id: NodeId) -> SceneResult<maxcraft_core::Quaternion> {
        let mut orientation = maxcraft_core::Quaternion::IDENTITY;
        for ancestor in self.ancestors(id)?.into_iter().rev() {
            let node = self.require_node(ancestor)?;
            orientation = orientation.try_mul(node.local_transform().rotation()).map_err(SceneError::Math)?
                .try_mul(node.child_orientation_offset()).map_err(SceneError::Math)?;
        }
        Ok(orientation)
    }

    fn validate_transform_branch(&self, id: NodeId) -> SceneResult<()> {
        self.validate_transform_forest(std::iter::once(id))
    }

    /// Validate disjoint changed branches with one adjacency index. Reuse
    /// each parent's effective child frame rather than walking all of its
    /// ancestors twice for every affected descendant. Multiplication order
    /// matches world_matrix, including independent pivot compensation.
    /// No work or allocation is necessary when there are no changed roots.
    fn validate_transform_forest(&self, roots: impl IntoIterator<Item=NodeId>) -> SceneResult<()> {
        let mut roots=roots.into_iter().peekable();
        if roots.peek().is_none() {return Ok(());}
        let mut adjacency: BTreeMap<NodeId,Vec<NodeId>>=BTreeMap::new();
        for node in self.nodes() {
            if let Some(parent)=node.parent() {
                adjacency.entry(parent).or_default().push(node.id());
            }
        }
        let mut seen=BTreeSet::new();
        for root in roots {
            let mut stack:Vec<(NodeId,Option<Matrix4>)>=vec![(root,None)];
            while let Some((id,parent_frame))=stack.pop() {
                if !seen.insert(id) {return Err(SceneError::HierarchyCycle(id));}
                let node=self.require_node(id)?;
                let world=match parent_frame {
                    Some(matrix)=>matrix.try_mul(self.local_matrix(id)?).map_err(SceneError::Math)?,
                    None=>self.world_matrix(id)?,
                };
                let geometry=node.geometry_offset();
                if geometry!=Matrix4::IDENTITY {
                    world.try_mul(geometry).map_err(SceneError::Math)?;
                }
                // Validate child links even for leaves: a subsequent
                // attachment must not inherit an invalid affine frame.
                let child_frame=world.try_mul(node.child_offset()).map_err(SceneError::Math)?;
                if let Some(children)=adjacency.get(&id) {
                    // Preserve deterministic ascending child traversal.
                    let matrix=if node.child_offset()==Matrix4::IDENTITY {world} else {child_frame};
                    for &child in children.iter().rev() {
                        stack.push((child,Some(matrix)));
                    }
                }
            }
        }
        Ok(())
    }

    pub const fn default_layer(&self) -> LayerId {
        self.default_layer
    }

    pub const fn current_layer(&self) -> LayerId {
        self.current_layer
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.get(&id)
    }

    pub fn layers(&self) -> impl ExactSizeIterator<Item = &Layer> + DoubleEndedIterator {
        self.layers.values()
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    fn require_layer(&self, id: LayerId) -> SceneResult<&Layer> {
        self.layer(id).ok_or(SceneError::LayerNotFound(id))
    }

    /// Exact, case-sensitive lookup using a previously normalized name.
    pub fn layer_by_name(&self, name: &str) -> Option<&Layer> {
        self.layers().find(|layer| layer.name() == name)
    }

    /// Membership is independent of the transform hierarchy.
    pub fn layer_nodes(&self, id: LayerId) -> SceneResult<Vec<NodeId>> {
        self.require_layer(id)?;
        Ok(self.nodes().filter(|node| node.layer() == id).map(Node::id).collect())
    }

    /// Combine individual flags with the object's own layer. Parent nodes
    /// do not implicitly pass visibility, freezing or color to children.
    pub fn effective_properties(&self, id: NodeId) -> SceneResult<EffectiveProperties> {
        let node = self.require_node(id)?;
        let layer = self.require_layer(node.layer())?.properties();
        let own = node.properties();
        Ok(EffectiveProperties {
            hidden: own.hidden || layer.hidden,
            frozen: own.frozen || layer.frozen,
            color: own.color.unwrap_or(layer.color),
        })
    }

    fn layer_mut(&mut self, id: LayerId) -> SceneResult<&mut Layer> {
        self.layers.get_mut(&id).ok_or(SceneError::LayerNotFound(id))
    }

    fn rename(&mut self, name: &str) -> SceneResult<()> {
        self.name = checked_name(name)?;
        Ok(())
    }

    fn rename_node(&mut self, id: NodeId, name: &str) -> SceneResult<()> {
        let name = checked_name(name)?;
        self.node_mut(id)?.rename(name);
        Ok(())
    }

    fn set_node_transform(&mut self, id: NodeId, transform: Transform) -> SceneResult<()> {
        self.node_mut(id)?.set_transform(transform);
        Ok(())
    }

    fn set_node_kind(&mut self, id: NodeId, kind: NodeKind) -> SceneResult<()> {
        let node = self.node_mut(id)?;
        // Never silently discard a real mesh through a metadata operation.
        if node.geometry().is_some() && kind != NodeKind::Geometry {
            return Err(SceneError::GeometryRequiresNodeKind(id));
        }
        node.set_kind(kind);
        self.prune_selection();
        Ok(())
    }

    fn rename_layer(&mut self, id: LayerId, name: &str) -> SceneResult<()> {
        self.require_layer(id)?;
        if id == self.default_layer {
            return Err(SceneError::DefaultLayerProtected);
        }
        let name = checked_name(name)?;
        if self.layer_by_name(&name).is_some_and(|layer| layer.id() != id) {
            return Err(SceneError::DuplicateLayerName);
        }
        self.layer_mut(id)?.rename(name);
        Ok(())
    }

    fn set_current_layer(&mut self, id: LayerId) -> SceneResult<()> {
        self.require_layer(id)?;
        self.current_layer = id;
        Ok(())
    }

    fn set_layer_properties(&mut self, id: LayerId, properties: LayerProperties) -> SceneResult<()> {
        self.layer_mut(id)?.set_properties(properties);
        self.prune_selection();
        Ok(())
    }

    fn set_node_layer(&mut self, node: NodeId, layer: LayerId) -> SceneResult<()> {
        self.require_layer(layer)?;
        self.node_mut(node)?.set_layer(layer);
        self.prune_selection();
        Ok(())
    }

    fn set_node_properties(&mut self, id: NodeId, properties: NodeProperties) -> SceneResult<()> {
        self.node_mut(id)?.set_properties(properties);
        self.prune_selection();
        Ok(())
    }

    fn remove_layer(&mut self, id: LayerId) -> SceneResult<Layer> {
        self.require_layer(id)?;
        if id == self.default_layer {
            return Err(SceneError::DefaultLayerProtected);
        }
        if id == self.current_layer {
            return Err(SceneError::CurrentLayerProtected);
        }
        if self.nodes().any(|node| node.layer() == id) {
            return Err(SceneError::LayerNotEmpty(id));
        }
        self.layers.remove(&id).ok_or(SceneError::LayerNotFound(id))
    }

    fn set_parent(&mut self, id: NodeId, parent: Option<NodeId>) -> SceneResult<()> {
        self.require_node(id)?;
        if let Some(parent) = parent {
            if id == parent || self.ancestors(parent)?.contains(&id) {
                return Err(SceneError::HierarchyCycle(id));
            }
        }
        self.node_mut(id)?.set_parent(parent);
        Ok(())
    }

    fn remove_node(&mut self, id: NodeId) -> SceneResult<Node> {
        if !self.children(id)?.is_empty() {
            return Err(SceneError::NodeHasChildren(id));
        }
        let removed = self.nodes.remove(&id).ok_or(SceneError::NodeNotFound(id))?;
        self.forget_deleted_nodes();
        Ok(removed)
    }

    fn remove_subtree(&mut self, id: NodeId) -> SceneResult<Vec<Node>> {
        let descendants = self.descendants(id)?;
        let removed = std::iter::once(id).chain(descendants)
            .filter_map(|node| self.nodes.remove(&node))
            .collect();
        self.forget_deleted_nodes();
        Ok(removed)
    }

    fn clear_nodes(&mut self) {
        self.nodes.clear();
        self.forget_deleted_nodes();
    }

    // IDs are allocated by the document or history session, never by snapshots.
    fn insert_node(&mut self, id: NodeId, name: String, kind: NodeKind, transform: Transform) -> SceneResult<()> {
        let layer = self.current_layer;
        self.require_layer(layer)?;
        match self.nodes.entry(id) {
            Entry::Vacant(entry) => {
                entry.insert(Node::new(id, name, kind, transform, layer));
                Ok(())
            }
            Entry::Occupied(_) => Err(SceneError::DuplicateNode(id)),
        }
    }

    fn checked_layer_name(&self, name: &str) -> SceneResult<String> {
        let name = checked_name(name)?;
        if self.layer_by_name(&name).is_some() {
            return Err(SceneError::DuplicateLayerName);
        }
        Ok(name)
    }

    fn insert_layer(&mut self, id: LayerId, name: String, properties: LayerProperties) -> SceneResult<()> {
        match self.layers.entry(id) {
            Entry::Vacant(entry) => {
                entry.insert(Layer::new(id, name, properties));
                Ok(())
            }
            Entry::Occupied(_) => Err(SceneError::DuplicateLayer(id)),
        }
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
    layer_ids: IdAllocator<LayerTag>,
}

impl Scene {
    pub fn new(id: SceneId, name: &str) -> SceneResult<Self> {
        let name = checked_name(name)?;
        let mut layer_ids = IdAllocator::new();
        // Name "0" is the reserved data name, not the numeric LayerId.
        let default_layer = layer_ids.allocate()?;
        let layer = Layer::new(default_layer, "0".to_owned(), LayerProperties::default());
        Ok(Self {
            state: SceneState {
                id,
                name,
                nodes: BTreeMap::new(),
                layers: BTreeMap::from([(default_layer, layer)]),
                default_layer,
                current_layer: default_layer,
                selection: selection::SelectionState::default(),
            },
            node_ids: IdAllocator::new(),
            layer_ids,
        })
    }

    /// Transfer the document and its allocators into a transactional session.
    pub fn into_history(self, capacity: usize) -> SceneHistory {
        SceneHistory::new(self, capacity)
    }

    pub fn state(&self) -> &SceneState {
        &self.state
    }

    pub fn rename(&mut self, name: &str) -> SceneResult<()> {
        self.state.rename(name)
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
        self.state.insert_node(id, name, kind, transform)?;
        Ok(id)
    }

    pub fn rename_node(&mut self, id: NodeId, name: &str) -> SceneResult<()> {
        self.state.rename_node(id, name)
    }

    pub fn set_node_transform(&mut self, id: NodeId, transform: Transform) -> SceneResult<()> {
        self.state.set_node_transform(id, transform)
    }

    /// Change category metadata only. A node with a primitive must first
    /// explicitly detach its geometry before changing to another category.
    pub fn set_node_kind(&mut self, id: NodeId, kind: NodeKind) -> SceneResult<()> {
        self.state.set_node_kind(id, kind)
    }

    pub fn next_layer_raw(&self) -> Option<u64> {
        self.layer_ids.next_raw()
    }

    /// Validate names before allocation; names are unique after trimming.
    /// New layers are not automatically made current.
    pub fn create_layer(&mut self, name: &str, properties: LayerProperties) -> SceneResult<LayerId> {
        let name = self.state.checked_layer_name(name)?;
        let id = self.layer_ids.allocate()?;
        self.state.insert_layer(id, name, properties)?;
        Ok(id)
    }

    pub fn rename_layer(&mut self, id: LayerId, name: &str) -> SceneResult<()> {
        self.state.rename_layer(id, name)
    }

    pub fn set_current_layer(&mut self, id: LayerId) -> SceneResult<()> {
        self.state.set_current_layer(id)
    }

    pub fn set_layer_properties(&mut self, id: LayerId, properties: LayerProperties) -> SceneResult<()> {
        self.state.set_layer_properties(id, properties)
    }

    /// Move only the specified node. Does not move children or change
    /// its transform, local property flags, or individual color override.
    pub fn set_node_layer(&mut self, node: NodeId, layer: LayerId) -> SceneResult<()> {
        self.state.set_node_layer(node, layer)
    }

    pub fn set_node_properties(&mut self, id: NodeId, properties: NodeProperties) -> SceneResult<()> {
        self.state.set_node_properties(id, properties)
    }

    /// Only empty, non-current, non-default layers can be removed.
    /// Move their members and switch current layer explicitly first.
    pub fn remove_layer(&mut self, id: LayerId) -> SceneResult<Layer> {
        self.state.remove_layer(id)
    }

    /// Link, unlink or reparent while preserving the node's local TRS.
    /// Its world transform can change. Validate the proposed chain before
    /// touching any state. Preserve-world reparenting needs a separate
    /// affine local transform contract and is not approximated here.
    pub fn set_parent(&mut self, id: NodeId, parent: Option<NodeId>) -> SceneResult<()> {
        self.state.set_parent(id, parent)
    }

    /// Remove one leaf (root or child). Never implicitly delete or detach
    /// descendants; callers must explicitly choose remove_subtree instead.
    pub fn remove_node(&mut self, id: NodeId) -> SceneResult<Node> {
        self.state.remove_node(id)
    }

    /// Explicit recursive deletion, returned in deterministic preorder
    /// (starting node first). Compute the complete removal set before
    /// mutation; public invariants ensure every listed node exists.
    pub fn remove_subtree(&mut self, id: NodeId) -> SceneResult<Vec<Node>> {
        self.state.remove_subtree(id)
    }

    /// Empty the node registry, retaining all layers, current layer and both allocators.
    pub fn clear_nodes(&mut self) {
        self.state.clear_nodes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::CoreError;

    #[test]
    fn layer_allocator_exhaustion_preserves_state() {
        let mut scene = Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap();
        scene.layer_ids.reserve_through(LayerId::from_raw(u64::MAX - 1).unwrap());
        let last = scene.create_layer("Last", LayerProperties::default()).unwrap();
        assert_eq!(last.get(), u64::MAX);
        let before = scene.state().clone();
        assert_eq!(scene.next_layer_raw(), None);
        assert_eq!(scene.create_layer("Overflow", LayerProperties::default()), Err(SceneError::Identity(CoreError::IdExhausted)));
        assert_eq!(scene.state(), &before);
        scene.remove_layer(last).unwrap();
        assert_eq!(scene.next_layer_raw(), None);
    }

    #[test]
    fn layer_allocator_collision_does_not_replace_existing_layer() {
        let mut scene = Scene::new(SceneId::from_raw(1).unwrap(), "Scene").unwrap();
        let id = LayerId::from_raw(2).unwrap();
        scene.state.layers.insert(id, Layer::new(id, "Original".to_owned(), LayerProperties::default()));
        let before = scene.state().clone();
        assert_eq!(scene.create_layer("Collision", LayerProperties::default()), Err(SceneError::DuplicateLayer(id)));
        assert_eq!(scene.state(), &before);
        assert_eq!(scene.next_layer_raw(), Some(3));
    }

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
        let layer = scene.state.default_layer;
        scene.state.nodes.insert(
            id,
            Node::new(id, "Original".to_owned(), NodeKind::Empty, Transform::IDENTITY, layer),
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
