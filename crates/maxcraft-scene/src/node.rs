//! Named, typed scene nodes. Category metadata is not evaluated geometry.

use crate::{SceneError, SceneResult};
use maxcraft_core::{NodeId, Transform};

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

/// Category only. Geometry, lights and cameras have no evaluated payload yet.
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
/// No parent or layer is defined in this increment; all nodes are roots.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    id: NodeId,
    name: String,
    kind: NodeKind,
    local_transform: Transform,
}

impl Node {
    pub(crate) fn new(
        id: NodeId,
        name: String,
        kind: NodeKind,
        local_transform: Transform,
    ) -> Self {
        Self {
            id,
            name,
            kind,
            local_transform,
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
