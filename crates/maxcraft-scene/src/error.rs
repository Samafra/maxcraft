//! Stable scene error codes, independent of presentation language.

use maxcraft_core::{CoreError, NodeId};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SceneError {
    InvalidName,
    NodeNotFound(NodeId),
    DuplicateNode(NodeId),
    Identity(CoreError),
}

pub type SceneResult<T> = Result<T, SceneError>;

impl SceneError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidName => "scene.invalid_name",
            Self::NodeNotFound(_) => "scene.node_not_found",
            Self::DuplicateNode(_) => "scene.duplicate_node",
            Self::Identity(error) => error.code(),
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
            Self::NodeNotFound(id) | Self::DuplicateNode(id) => {
                write!(formatter, "{}: {}", self.code(), id.get())
            }
            _ => formatter.write_str(self.code()),
        }
    }
}

impl std::error::Error for SceneError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Identity(error) => Some(error),
            _ => None,
        }
    }
}
