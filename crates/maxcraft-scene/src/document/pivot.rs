//! Independent pivot and geometry edits. General affine compensation
//! preserves exact shape and hierarchy matrices without lossy TRS extraction.
use super::SceneState;
use crate::{SceneError, SceneResult};
use maxcraft_core::{NodeId, Transform, Vec3};

/// Which part of the node receives a hypothetical new local TRS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PivotEdit {
    /// Move the node pivot while preserving its mesh and descendant frames.
    PivotOnly,
    /// Move the mesh while keeping the node pivot and descendants fixed.
    ObjectOnly,
    /// Rotate/scale descendant positions, not their linear transforms.
    HierarchyOnly,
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
        if edit == PivotEdit::HierarchyOnly {
            if old.rotation() == transform.rotation() && old.scale() == transform.scale() {
                return Ok(self.clone());
            }
            // Apply the hypothetical world linear delta to the links
            // relative to the selected root. The root itself is fixed.
            let parent = self.parent_matrix(id)?;
            let delta = parent.try_mul(new_matrix).map_err(SceneError::Math)?
                .try_mul(old_inverse).map_err(SceneError::Math)?
                .try_mul(parent.inverse().map_err(SceneError::Math)?).map_err(SceneError::Math)?;
            let origin = self.world_matrix(id)?.transform_point(Vec3::ZERO).map_err(SceneError::Math)?;
            let mut candidate = self.clone();
            // Preorder guarantees the effective parent has already been
            // repositioned before solving the child's local translation.
            for child in self.descendants(id)? {
                let previous = self.world_matrix(child)?.transform_point(Vec3::ZERO).map_err(SceneError::Math)?;
                let offset = previous.try_sub(origin).map_err(SceneError::Math)?;
                let desired = origin.try_add(delta.transform_direction(offset).map_err(SceneError::Math)?)
                    .map_err(SceneError::Math)?;
                let current = candidate.world_matrix(child)?.transform_point(Vec3::ZERO).map_err(SceneError::Math)?;
                // Skip insignificant differences so coincident links and
                // invariant axes do not create spurious history entries.
                if current.distance(desired).map_err(SceneError::Math)? <= 1e-10 {
                    continue;
                }
                let position = candidate.parent_matrix(child)?.inverse().map_err(SceneError::Math)?
                    .transform_point(desired).map_err(SceneError::Math)?;
                let node = candidate.node_mut(child)?;
                let transform = node.local_transform();
                node.set_transform(Transform::new(position,transform.rotation(),transform.scale()));
            }
            candidate.validate_transform_branch(id)?;
            return Ok(candidate);
        }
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
            PivotEdit::HierarchyOnly => unreachable!("handled above"),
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
