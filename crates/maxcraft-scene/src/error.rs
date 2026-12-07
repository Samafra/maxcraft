//! Stable scene error codes, independent of presentation language.

use maxcraft_core::{CoreError, LayerId, NodeId};
use maxcraft_geometry::GeometryError;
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
    LayerNotFound(LayerId),
    DuplicateLayer(LayerId),
    DuplicateLayerName,
    DefaultLayerProtected,
    CurrentLayerProtected,
    LayerNotEmpty(LayerId),
    SelectionLocked,
    NodeNotSelectable(NodeId),
    SelectionSetNotFound,
    DuplicateSelectionSetName,
    Geometry(GeometryError),
    GeometryRequiresNodeKind(NodeId),
    NodeAlreadyHasGeometry(NodeId),
    NodeHasNoGeometry(NodeId),
    IncompatibleRotationParent(NodeId),
    IncompatibleSelectionScale(NodeId),
    InvalidScaleFrame,
    InvalidScaleFactors,
    InvalidSelectionTransformBatch,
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
            Self::LayerNotFound(_) => "scene.layer_not_found",
            Self::DuplicateLayer(_) => "scene.duplicate_layer",
            Self::DuplicateLayerName => "scene.duplicate_layer_name",
            Self::DefaultLayerProtected => "scene.default_layer_protected",
            Self::CurrentLayerProtected => "scene.current_layer_protected",
            Self::LayerNotEmpty(_) => "scene.layer_not_empty",
            Self::SelectionLocked => "scene.selection_locked",
            Self::NodeNotSelectable(_) => "scene.node_not_selectable",
            Self::SelectionSetNotFound => "scene.selection_set_not_found",
            Self::DuplicateSelectionSetName => "scene.duplicate_selection_set_name",
            Self::Geometry(error) => error.code(),
            Self::GeometryRequiresNodeKind(_) => "scene.geometry_requires_node_kind",
            Self::NodeAlreadyHasGeometry(_) => "scene.node_already_has_geometry",
            Self::NodeHasNoGeometry(_) => "scene.node_has_no_geometry",
            Self::IncompatibleRotationParent(_) => "scene.incompatible_rotation_parent",
            Self::IncompatibleSelectionScale(_) => "scene.incompatible_selection_scale",
            Self::InvalidScaleFrame => "scene.invalid_scale_frame",
            Self::InvalidScaleFactors => "scene.invalid_scale_factors",
            Self::InvalidSelectionTransformBatch => "scene.invalid_selection_transform_batch",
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
            Self::NodeNotFound(id) | Self::DuplicateNode(id) | Self::HierarchyCycle(id) | Self::NodeHasChildren(id) | Self::NodeNotSelectable(id) | Self::GeometryRequiresNodeKind(id) | Self::NodeAlreadyHasGeometry(id) | Self::NodeHasNoGeometry(id) | Self::IncompatibleRotationParent(id) | Self::IncompatibleSelectionScale(id) => {
                write!(formatter, "{}: {}", self.code(), id.get())
            }
            Self::LayerNotFound(id) | Self::DuplicateLayer(id) | Self::LayerNotEmpty(id) => {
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
            Self::Geometry(error) => Some(error),
            _ => None,
        }
    }
}
