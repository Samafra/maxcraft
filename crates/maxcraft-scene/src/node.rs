//! Named, typed scene nodes with optional evaluated primitive geometry.

use crate::{NodeProperties, SceneError, SceneResult};
use maxcraft_core::{Bounds, LayerId, NodeId, Transform};
use maxcraft_geometry::EvaluatedPrimitive;
use std::sync::Arc;

/// Maximum number of Unicode scalar values in a trimmed document or node name.
pub const MAX_NAME_CHARS: usize = 256;

/// Reject control characters before trimming, so a trailing newline is not
/// silently accepted. Names are user data, not translated catalog keys.
pub(crate) fn checked_name(name: &str) -> SceneResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || name.chars().any(char::is_control)
        || trimmed.chars().count() > MAX_NAME_CHARS
    {
        return Err(SceneError::InvalidName);
    }
    Ok(trimmed.to_owned())
}

/// Category metadata. Geometry nodes may have an evaluated primitive payload;
/// Empty is a named transform node without domain-specific content.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum NodeKind {
    #[default]
    Empty,
    Geometry,
    Shape,
    Light,
    Camera,
    Helper,
    SpaceWarp,
    System,
}

impl NodeKind {
    pub const ALL: [Self; 8] = [
        Self::Empty,
        Self::Geometry,
        Self::Shape,
        Self::Light,
        Self::Camera,
        Self::Helper,
        Self::SpaceWarp,
        Self::System,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Empty => "scene.node.empty",
            Self::Geometry => "scene.node.geometry",
            Self::Shape => "scene.node.shape",
            Self::Light => "scene.node.light",
            Self::Camera => "scene.node.camera",
            Self::Helper => "scene.node.helper",
            Self::SpaceWarp => "scene.node.space_warp",
            Self::System => "scene.node.system",
        }
    }
}

/// Read-only public view of one node. Only the owning scene can edit it.
/// Parent is optional; the local transform is relative to that parent.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    id: NodeId,
    name: String,
    kind: NodeKind,
    local_transform: Transform,
    parent: Option<NodeId>,
    layer: LayerId,
    properties: NodeProperties,
    // Immutable payloads are shared by history snapshots. Edits replace the
    // entire Arc; no interior mutation can change an older snapshot.
    geometry: Option<Arc<EvaluatedPrimitive>>,
}

impl Node {
    pub(crate) fn new(
        id: NodeId,
        name: String,
        kind: NodeKind,
        local_transform: Transform,
        layer: LayerId,
    ) -> Self {
        Self {
            id,
            name,
            kind,
            local_transform,
            parent: None,
            layer,
            properties: NodeProperties::default(),
            geometry: None,
        }
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn kind(&self) -> NodeKind {
        self.kind
    }

    pub const fn local_transform(&self) -> Transform {
        self.local_transform
    }

    /// None denotes a root node, not an artificial root entity.
    pub const fn parent(&self) -> Option<NodeId> {
        self.parent
    }

    pub const fn layer(&self) -> LayerId {
        self.layer
    }

    pub const fn properties(&self) -> NodeProperties {
        self.properties
    }

    /// Metadata-only geometry nodes deliberately return None.
    pub fn geometry(&self) -> Option<&EvaluatedPrimitive> {
        self.geometry.as_deref()
    }

    pub fn local_bounds(&self) -> Option<Bounds> {
        self.geometry().map(|geometry| *geometry.bounds())
    }

    pub(crate) fn set_geometry(&mut self, geometry: Option<EvaluatedPrimitive>) {
        self.geometry = geometry.map(Arc::new);
    }

    pub(crate) fn set_layer(&mut self, layer: LayerId) {
        self.layer = layer;
    }

    pub(crate) fn set_properties(&mut self, properties: NodeProperties) {
        self.properties = properties;
    }

    pub(crate) fn set_parent(&mut self, parent: Option<NodeId>) {
        self.parent = parent;
    }

    pub(crate) fn rename(&mut self, name: String) {
        self.name = name;
    }

    pub(crate) fn set_transform(&mut self, transform: Transform) {
        self.local_transform = transform;
    }

    pub(crate) fn set_kind(&mut self, kind: NodeKind) {
        self.kind = kind;
    }
}
