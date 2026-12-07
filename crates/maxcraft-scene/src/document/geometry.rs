//! Explicit primitive ownership, independent of UI, file IO and rendering.
use super::{checked_name, Bounds, EvaluatedPrimitive, NodeKind, PrimitiveParams, Scene, SceneError, SceneResult, SceneState};
use maxcraft_core::{NodeId, Transform};

impl SceneState {
    /// Local mesh bounds, not including transforms or descendants.
    pub fn local_bounds(&self, id: NodeId) -> SceneResult<Option<Bounds>> {
        Ok(self.require_node(id)?.local_bounds())
    }

    /// Exact axis-aligned bounds of the sampled mesh vertices after the
    /// complete parent chain transform. No descendants, visibility filtering,
    /// or analytic surface extrema. Metadata-only nodes have no bounds.
    pub fn world_bounds(&self, id: NodeId) -> SceneResult<Option<Bounds>> {
        let Some(geometry) = self.require_node(id)?.geometry() else {
            return Ok(None);
        };
        let matrix = self.geometry_matrix(id)?;
        let mut points = geometry.mesh().vertices().iter().copied();
        let Some(first) = points.next() else {
            return Ok(None);
        };
        let mut bounds = Bounds::from_point(matrix.transform_point(first).map_err(SceneError::Math)?);
        for point in points {
            bounds = bounds.include(matrix.transform_point(point).map_err(SceneError::Math)?);
        }
        Ok(Some(bounds))
    }

    pub(super) fn insert_primitive(&mut self, id: NodeId, name: String, transform: Transform, geometry: EvaluatedPrimitive) -> SceneResult<()> {
        self.insert_node(id, name, NodeKind::Geometry, transform)?;
        // The freshly inserted node is present by construction.
        self.node_mut(id)?.set_geometry(Some(geometry));
        Ok(())
    }

    /// Explicit attachment to a metadata-only geometry node. Existing
    /// selection, layer, hierarchy, name and transform remain unchanged.
    pub(super) fn attach_primitive(&mut self, id: NodeId, params: PrimitiveParams) -> SceneResult<()> {
        let node = self.require_node(id)?;
        if node.kind() != NodeKind::Geometry {
            return Err(SceneError::GeometryRequiresNodeKind(id));
        }
        if node.geometry().is_some() {
            return Err(SceneError::NodeAlreadyHasGeometry(id));
        }
        let geometry = params.evaluate().map_err(SceneError::Geometry)?;
        self.node_mut(id)?.set_geometry(Some(geometry));
        Ok(())
    }

    /// Evaluate completely before replacing the immutable payload. Preserve
    /// type identity and every metadata field. Same values are allowed.
    pub(super) fn set_primitive_params(&mut self, id: NodeId, params: PrimitiveParams) -> SceneResult<()> {
        let current = self.require_node(id)?.geometry().ok_or(SceneError::NodeHasNoGeometry(id))?;
        if current.kind() != params.kind() {
            return Err(SceneError::Geometry(maxcraft_geometry::GeometryError::PrimitiveKindMismatch));
        }
        let replacement = params.evaluate().map_err(SceneError::Geometry)?;
        self.node_mut(id)?.set_geometry(Some(replacement));
        Ok(())
    }

    /// Explicitly remove the payload, retaining the Geometry category.
    pub(super) fn detach_geometry(&mut self, id: NodeId) -> SceneResult<()> {
        let node = self.node_mut(id)?;
        if node.geometry().is_none() {
            return Err(SceneError::NodeHasNoGeometry(id));
        }
        node.set_geometry(None);
        Ok(())
    }
}

impl Scene {
    /// Direct creation validates name and geometry before reserving an ID.
    /// The new root belongs to the current layer, without auto-selection.
    pub fn create_primitive(&mut self, name: &str, transform: Transform, params: PrimitiveParams) -> SceneResult<NodeId> {
        let name = checked_name(name)?;
        let geometry = params.evaluate().map_err(SceneError::Geometry)?;
        let id = self.node_ids.allocate()?;
        self.state.insert_primitive(id, name, transform, geometry)?;
        Ok(id)
    }

    pub fn attach_primitive(&mut self, id: NodeId, params: PrimitiveParams) -> SceneResult<()> {
        self.state.attach_primitive(id, params)
    }

    pub fn set_primitive_params(&mut self, id: NodeId, params: PrimitiveParams) -> SceneResult<()> {
        self.state.set_primitive_params(id, params)
    }

    pub fn detach_geometry(&mut self, id: NodeId) -> SceneResult<()> {
        self.state.detach_geometry(id)
    }
}
