//! World-space translation of a selected forest. This module has no
//! dependency on the viewport, camera, input device or UI.
use super::{SceneCommand, SceneHistory, SceneState};
use crate::{SceneError, SceneResult};
use maxcraft_core::{CommandKey, HistoryError, NodeId, Transform, Vec3};

impl SceneState {
    /// Return the selected geometry roots, in ascending ID order.
    /// A selected descendant inherits its selected ancestor's motion,
    /// even through intermediate unselected nodes. Validate every selected
    /// node before excluding descendants; never silently drop a bad target.
    pub fn selected_transform_roots(&self) -> SceneResult<Vec<NodeId>> {
        let mut roots = Vec::new();
        for id in self.selected_nodes() {
            let node = self.require_node(id)?;
            if !self.is_selectable(id)? {
                return Err(SceneError::NodeNotSelectable(id));
            }
            if node.geometry().is_none() {
                return Err(SceneError::NodeHasNoGeometry(id));
            }
            if !self.ancestors(id)?.into_iter().any(|ancestor| self.is_selected(ancestor)) {
                roots.push(id);
            }
        }
        Ok(roots)
    }

    /// Build one detached preview and its ordered local TRS changes from
    /// the original scene. Each independent root receives the same world
    /// displacement, converted through its own effective parent inverse.
    /// No selected descendant is transformed twice. Geometry offsets,
    /// child-link offsets, rotations, scales and selection stay unchanged.
    ///
    /// The caller must discard this result if its original scene changes.
    /// Empty and exact no-op moves return an unchanged snapshot and no edits.
    pub fn preview_selection_move(
        &self,
        displacement: Vec3,
    ) -> SceneResult<(Self, Vec<(NodeId, Transform)>)> {
        let roots = self.selected_transform_roots()?;
        let mut preview = self.clone();
        let mut changes = Vec::with_capacity(roots.len());
        for id in roots {
            let old = self.require_node(id)?.local_transform();
            let inverse = self.parent_matrix(id)?.inverse().map_err(SceneError::Math)?;
            let local = inverse.transform_direction(displacement).map_err(SceneError::Math)?;
            let position = old.translation().try_add(local).map_err(SceneError::Math)?;
            let next = Transform::new(position, old.rotation(), old.scale());
            next.to_matrix().map_err(SceneError::Math)?;
            if next != old {
                preview.set_node_transform(id, next)?;
                changes.push((id, next));
            }
        }
        // Validate the final state, including every affected descendant,
        // before exposing either the snapshot or any local changes.
        for &(id, _) in &changes {
            preview.validate_transform_branch(id)?;
        }
        Ok((preview, changes))
    }
}

impl SceneHistory {
    /// Commit the same candidate as the detached preview, in one existing
    /// Move history entry. A failed or empty edit preserves both stacks.
    /// Selection lock protects membership, not transforms.
    pub fn move_selection_world(
        &mut self,
        displacement: Vec3,
    ) -> Result<bool, HistoryError<SceneError>> {
        let key = CommandKey::new("maxcraft.scene.move_nodes").expect("static command key");
        let (_, changes) = self.state().preview_selection_move(displacement)
            .map_err(|source| HistoryError::Rejected { index: 0, command: key, source })?;
        if changes.is_empty() {
            return Ok(false);
        }
        let commands: Vec<_> = changes.into_iter().map(|(id, transform)| {
            SceneCommand::SetNodeTransform { id, transform }
        }).collect();
        self.execute_group(key, &commands)?;
        Ok(true)
    }
}
