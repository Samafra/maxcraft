//! World-space translation of a selected forest. This module has no
//! dependency on the viewport, camera, input device or UI.
use super::{SceneCommand, SceneHistory, SceneState};
use crate::{SceneError, SceneResult};
use maxcraft_core::{CommandKey, CoreError, HistoryError, Matrix4, NodeId, Quaternion, Transform, Vec3};

/// A proper similarity parent allows a world rotation to remain local TRS.
fn proper_similarity(inverse: Matrix4) -> SceneResult<bool> {
    let [x,y,z] = [Vec3::X,Vec3::Y,Vec3::Z].map(|axis| inverse.transform_direction(axis));
    let (x,y,z) = (x.map_err(SceneError::Math)?,y.map_err(SceneError::Math)?,z.map_err(SceneError::Math)?);
    let (a,b,c) = (x.length().map_err(SceneError::Math)?,y.length().map_err(SceneError::Math)?,z.length().map_err(SceneError::Math)?);
    let max = a.max(b).max(c);
    if max <= 0.0 || (a/max-b/max).abs()>1e-8 || (a/max-c/max).abs()>1e-8 {
        return Ok(false);
    }
    let (x,y,z) = (x.normalized().map_err(SceneError::Math)?,y.normalized().map_err(SceneError::Math)?,z.normalized().map_err(SceneError::Math)?);
    Ok(x.dot(y).map_err(SceneError::Math)?.abs()<=1e-8
        && x.dot(z).map_err(SceneError::Math)?.abs()<=1e-8
        && y.dot(z).map_err(SceneError::Math)?.abs()<=1e-8
        && x.cross(y).map_err(SceneError::Math)?.distance(z).map_err(SceneError::Math)?<=1e-8)
}

impl SceneState {
    /// Preflight every independent selected root before offering rotation.
    pub fn selection_rotation_supported(&self) -> SceneResult<bool> {
        let roots = self.selected_transform_roots()?;
        if roots.is_empty() { return Ok(false); }
        for id in roots {
            let inverse = self.parent_matrix(id)?.inverse().map_err(SceneError::Math)?;
            if !proper_similarity(inverse)? { return Ok(false); }
        }
        Ok(true)
    }

    /// None rotates each independent root at its own pivot; Some uses a
    /// frozen common world center. Descendants inherit exactly once.
    pub fn preview_selection_rotate(
        &self, axis: Vec3, radians: f64, center: Option<Vec3>,
    ) -> SceneResult<(Self, Vec<(NodeId, Transform)>)> {
        let roots = self.selected_transform_roots()?;
        if !radians.is_finite() { return Err(SceneError::Math(CoreError::NonFiniteInput)); }
        let axis = axis.normalized().map_err(SceneError::Math)?;
        let angle = radians % std::f64::consts::TAU;
        let angle = if angle > std::f64::consts::PI { angle-std::f64::consts::TAU }
            else if angle < -std::f64::consts::PI { angle+std::f64::consts::TAU } else { angle };
        let mut preview = self.clone();
        let mut changes = Vec::with_capacity(roots.len());
        let world_rotation = Quaternion::from_axis_angle(axis,angle).map_err(SceneError::Math)?;
        for id in roots {
            let inverse = self.parent_matrix(id)?.inverse().map_err(SceneError::Math)?;
            if !proper_similarity(inverse)? { return Err(SceneError::IncompatibleRotationParent(id)); }
            if angle.abs() <= 1e-10 { continue; }
            let old = self.require_node(id)?.local_transform();
            let local_axis = inverse.transform_direction(axis).map_err(SceneError::Math)?.normalized().map_err(SceneError::Math)?;
            let local_rotation = Quaternion::from_axis_angle(local_axis,angle).map_err(SceneError::Math)?;
            let translation = if let Some(center) = center {
                let origin = self.world_matrix(id)?.transform_point(Vec3::ZERO).map_err(SceneError::Math)?;
                let offset = origin.try_sub(center).map_err(SceneError::Math)?;
                let displacement = world_rotation.rotate(offset).map_err(SceneError::Math)?.try_sub(offset).map_err(SceneError::Math)?;
                old.translation().try_add(inverse.transform_direction(displacement).map_err(SceneError::Math)?).map_err(SceneError::Math)?
            } else { old.translation() };
            let next = Transform::new(translation,local_rotation.try_mul(old.rotation()).map_err(SceneError::Math)?,old.scale());
            next.to_matrix().map_err(SceneError::Math)?;
            if next != old {
                preview.set_node_transform(id,next)?;
                changes.push((id,next));
            }
        }
        for &(id,_) in &changes { preview.validate_transform_branch(id)?; }
        Ok((preview,changes))
    }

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
    /// Commit the same candidate in one Rotate history entry.
    pub fn rotate_selection_world(&mut self, axis: Vec3, radians: f64, center: Option<Vec3>) -> Result<bool, HistoryError<SceneError>> {
        let key = CommandKey::new("maxcraft.scene.rotate_nodes").expect("static command key");
        let (_,changes) = self.state().preview_selection_rotate(axis,radians,center)
            .map_err(|source| HistoryError::Rejected {index:0,command:key,source})?;
        if changes.is_empty() { return Ok(false); }
        let commands: Vec<_> = changes.into_iter().map(|(id,transform)| SceneCommand::SetNodeTransform {id,transform}).collect();
        self.execute_group(key,&commands)?;
        Ok(true)
    }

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
