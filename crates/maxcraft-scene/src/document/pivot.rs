//! Independent pivot and geometry edits. General affine compensation
//! preserves exact shape and hierarchy matrices without lossy TRS extraction.
use super::SceneState;
use crate::{SceneError, SceneResult};
use maxcraft_core::{NodeId, Transform};

/// Which part of the node receives a hypothetical new local TRS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PivotEdit {
    /// Move the node pivot while preserving its mesh and descendant frames.
    PivotOnly,
    /// Move the mesh while keeping the node pivot and descendants fixed.
    ObjectOnly,
}

impl SceneState {
    /// Prepare a detached candidate. The same operation is used by command
    /// history and future gesture previews, so a failed edit is atomic.
    pub fn preview_pivot_edit(
        &self,
        id: NodeId,
        transform: Transform,
        edit: PivotEdit,
    ) -> SceneResult<Self> {
        let node = self.require_node(id)?;
        let old = node.local_transform();
        if old == transform {
            return Ok(self.clone());
        }
        let old_matrix = old.to_matrix().map_err(SceneError::Math)?;
        let new_matrix = transform.to_matrix().map_err(SceneError::Math)?;
        // Both pivot frames must be invertible. Do not lose the ability
        // to compensate or undo a singular editing frame.
        let old_inverse = old_matrix.inverse().map_err(SceneError::Math)?;
        let new_inverse = new_matrix.inverse().map_err(SceneError::Math)?;
        let (geometry, children, orientation) = match edit {
            PivotEdit::PivotOnly => {
                let compensation = new_inverse.try_mul(old_matrix).map_err(SceneError::Math)?;
                (
                    compensation.try_mul(node.geometry_offset()).map_err(SceneError::Math)?,
                    compensation.try_mul(node.child_offset()).map_err(SceneError::Math)?,
                    transform.rotation().inverse().try_mul(old.rotation()).map_err(SceneError::Math)?
                        .try_mul(node.child_orientation_offset()).map_err(SceneError::Math)?,
                )
            }
            PivotEdit::ObjectOnly => {
                if node.geometry().is_none() {
                    return Err(SceneError::NodeHasNoGeometry(id));
                }
                let offset = old_inverse.try_mul(new_matrix).map_err(SceneError::Math)?
                    .try_mul(node.geometry_offset()).map_err(SceneError::Math)?;
                (offset, node.child_offset(), node.child_orientation_offset())
            }
        };
        let mut candidate = self.clone();
        let node = candidate.node_mut(id)?;
        node.set_offsets(geometry, children, orientation);
        if edit == PivotEdit::PivotOnly {
            node.set_transform(transform);
        }
        candidate.validate_transform_branch(id)?;
        Ok(candidate)
    }
}
