//! Stable scene error codes, independent of presentation language.

use maxcraft_core::{CoreError, NodeId};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SceneError {
    InvalidName,
    NodeNotFound(NodeId),
    DuplicateNode(NodeId),
    Identity(CoreError),
    Math(CoreError),
    HierarchyCycle(NodeId),
    NodeHasChildren(NodeId),
}

pub type SceneResult<T> = Result<T, SceneError>;

impl SceneError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidName => "scene.invalid_name",
            Self::NodeNotFound(_) => "scene.node_not_found",
            Self::DuplicateNode(_) => "scene.duplicate_node",
            Self::Identity(error) | Self::Math(error) => error.code(),
            Self::HierarchyCycle(_) => "scene.hierarchy_cycle",
            Self::NodeHasChildren(_) => "scene.node_has_children",
        }
    }
}

impl From<CoreError> for SceneError {
    fn from(error: CoreError) -> Self {
        Self::Identity(error)
    }
}

impl fmt::Display for SceneError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NodeNotFound(id) | Self::DuplicateNode(id) | Self::HierarchyCycle(id) | Self::NodeHasChildren(id) => {
                write!(formatter, "{}: {}", self.code(), id.get())
            }
            _ => formatter.write_str(self.code()),
        }
    }
}

impl std::error::Error for SceneError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Identity(error) | Self::Math(error) => Some(error),
            _ => None,
        }
    }
}
