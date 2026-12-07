//! World-space transforms of a selected forest. This module has no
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

/// Validate the independent engine's public input, even when it did
/// not originate in a viewport. A scale frame is orthonormal and proper.
fn check_scale_frame(axes: [Vec3;3], factors: [f64;3]) -> SceneResult<()> {
    let [x,y,z] = axes;
    for axis in axes {
        if (axis.length().map_err(SceneError::Math)?-1.0).abs()>1e-8 {
            return Err(SceneError::InvalidScaleFrame);
        }
    }
    if x.dot(y).map_err(SceneError::Math)?.abs()>1e-8
        || x.dot(z).map_err(SceneError::Math)?.abs()>1e-8
        || y.dot(z).map_err(SceneError::Math)?.abs()>1e-8
        || x.cross(y).map_err(SceneError::Math)?.distance(z).map_err(SceneError::Math)?>1e-8 {
        return Err(SceneError::InvalidScaleFrame);
    }
    if factors.iter().any(|f| !f.is_finite() || !(1e-4..=1e4).contains(f)) {
        return Err(SceneError::InvalidScaleFactors);
    }
    Ok(())
}

/// Resolve the factor of each original local basis column. Mixing
/// eigenspaces of unequal factors would introduce shear or change rotation.
fn local_scale_factors(parent: Matrix4, rotation: Quaternion, axes: [Vec3;3], factors: [f64;3]) -> SceneResult<Option<[f64;3]>> {
    let mut local = [1.0;3];
    for (i,direction) in [Vec3::X,Vec3::Y,Vec3::Z].into_iter().enumerate() {
        let column = parent.transform_direction(rotation.rotate(direction).map_err(SceneError::Math)?)
            .map_err(SceneError::Math)?.normalized().map_err(SceneError::Math)?;
        let mut components = [0.0;3];
        for (j,axis) in axes.into_iter().enumerate() {
            components[j] = column.dot(axis).map_err(SceneError::Math)?.abs();
        }
        let dominant = (0..3).max_by(|&a,&b|components[a].total_cmp(&components[b])).expect("three axes");
        let factor = factors[dominant];
        let mut other = 0.0_f64;
        for (component,f) in components.into_iter().zip(factors) {
            if f != factor { other = other.hypot(component); }
        }
        if other > 1e-8 { return Ok(None); }
        local[i] = factor;
    }
    Ok(Some(local))
}

/// One requested world-space edit of an independent selected root.
/// Callers resolve their own reference directions and centers; the scene
/// engine does not depend on camera, toolbar, Euler conventions or egui.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RootTransform {
    Move { displacement: Vec3 },
    Rotate { axis: Vec3, radians: f64, center: Option<Vec3> },
    Scale { axes: [Vec3;3], factors: [f64;3], center: Option<Vec3> },
}

impl RootTransform {
    fn history_key(self) -> CommandKey {
        let name = match self {
            Self::Move {..} => "maxcraft.scene.move_nodes",
            Self::Rotate {..} => "maxcraft.scene.rotate_nodes",
            Self::Scale {..} => "maxcraft.scene.scale_nodes",
        };
        CommandKey::new(name).expect("static command key")
    }
}

/// Preserve the established full-turn and finite-angle behavior.
fn checked_rotation(axis: Vec3, radians: f64) -> SceneResult<(Vec3,f64)> {
    if !radians.is_finite() { return Err(SceneError::Math(CoreError::NonFiniteInput)); }
    let axis = axis.normalized().map_err(SceneError::Math)?;
    let angle = radians % std::f64::consts::TAU;
    let angle = if angle > std::f64::consts::PI { angle-std::f64::consts::TAU }
        else if angle < -std::f64::consts::PI { angle+std::f64::consts::TAU } else { angle };
    Ok((axis,angle))
}

impl SceneState {
    fn moved_root(&self,id:NodeId,displacement:Vec3) -> SceneResult<Transform> {
        let old = self.require_node(id)?.local_transform();
        let inverse = self.parent_matrix(id)?.inverse().map_err(SceneError::Math)?;
        let local = inverse.transform_direction(displacement).map_err(SceneError::Math)?;
        let position = old.translation().try_add(local).map_err(SceneError::Math)?;
        let next = Transform::new(position, old.rotation(), old.scale());
        next.to_matrix().map_err(SceneError::Math)?;
        Ok(next)
    }

    fn rotated_root(&self,id:NodeId,axis:Vec3,angle:f64,center:Option<Vec3>,world_rotation:Quaternion) -> SceneResult<Transform> {
        let inverse = self.parent_matrix(id)?.inverse().map_err(SceneError::Math)?;
        if !proper_similarity(inverse)? { return Err(SceneError::IncompatibleRotationParent(id)); }
        let old = self.require_node(id)?.local_transform();
        if angle.abs() <= 1e-10 { return Ok(old); }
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
        Ok(next)
    }

    fn scaled_root(&self,id:NodeId,axes:[Vec3;3],factors:[f64;3],center:Option<Vec3>) -> SceneResult<Transform> {
        let old = self.require_node(id)?.local_transform();
        let parent = self.parent_matrix(id)?;
        let inverse = parent.inverse().map_err(SceneError::Math)?;
        let local = local_scale_factors(parent,old.rotation(),axes,factors)?
            .ok_or(SceneError::IncompatibleSelectionScale(id))?;
        let old_scale = old.scale().to_array();
        let scaled = std::array::from_fn(|i|old_scale[i]*local[i]);
        if old_scale.contains(&0.0) || scaled.contains(&0.0) {
            return Err(SceneError::IncompatibleSelectionScale(id));
        }
        if factors == [1.0;3] {return Ok(old);}
        let translation = if let Some(center) = center {
            let origin = self.world_matrix(id)?.transform_point(Vec3::ZERO).map_err(SceneError::Math)?;
            let offset = origin.try_sub(center).map_err(SceneError::Math)?;
            let mut displacement = Vec3::ZERO;
            for (axis,factor) in axes.into_iter().zip(factors) {
                let amount = offset.dot(axis).map_err(SceneError::Math)?*(factor-1.0);
                displacement = displacement.try_add(axis.try_scale(amount).map_err(SceneError::Math)?).map_err(SceneError::Math)?;
            }
            old.translation().try_add(inverse.transform_direction(displacement).map_err(SceneError::Math)?).map_err(SceneError::Math)?
        } else {old.translation()};
        let next = Transform::new(translation,old.rotation(),Vec3::from_array(scaled).map_err(SceneError::Math)?);
        next.to_matrix().map_err(SceneError::Math)?;
        Ok(next)
    }

    /// The batch must cover exactly the current independent selected roots
    /// in ascending ID order. Reject missing, extra, repeated or descendant
    /// IDs and mixed operation kinds before exposing any candidate.
    /// Each operation is evaluated against the ORIGINAL scene, not against
    /// an incrementally transformed sibling. Geometry/child offsets and
    /// selection are preserved, and all affected branches are validated.
    pub fn preview_root_transforms(&self, operations: &[(NodeId,RootTransform)]) -> SceneResult<(Self,Vec<(NodeId,Transform)>)> {
        let roots = self.selected_transform_roots()?;
        if roots.len()!=operations.len() || roots.iter().zip(operations).any(|(id,(other,_))|id!=other) {
            return Err(SceneError::InvalidSelectionTransformBatch);
        }
        if let Some((_,first))=operations.first() {
            if operations.iter().any(|(_,op)|std::mem::discriminant(op)!=std::mem::discriminant(first)) {
                return Err(SceneError::InvalidSelectionTransformBatch);
            }
        }
        let mut preview=self.clone();
        let mut changes=Vec::with_capacity(roots.len());
        for &(id,operation) in operations {
            let next=match operation {
                RootTransform::Move {displacement} => self.moved_root(id,displacement)?,
                RootTransform::Rotate {axis,radians,center} => {
                    let (axis,angle)=checked_rotation(axis,radians)?;
                    let world_rotation=Quaternion::from_axis_angle(axis,angle).map_err(SceneError::Math)?;
                    self.rotated_root(id,axis,angle,center,world_rotation)?
                }
                RootTransform::Scale {axes,factors,center} => {
                    check_scale_frame(axes,factors)?;
                    self.scaled_root(id,axes,factors,center)?
                }
            };
            if next!=self.require_node(id)?.local_transform() {
                preview.set_node_transform(id,next)?;
                changes.push((id,next));
            }
        }
        for &(id,_) in &changes {preview.validate_transform_branch(id)?;}
        Ok((preview,changes))
    }

    /// Handle compatibility is the intersection over independent roots.
    /// Use a representative nonidentity factor set to test a gizmo handle.
    pub fn selection_scale_supported(&self, axes: [Vec3;3], factors: [f64;3]) -> SceneResult<bool> {
        check_scale_frame(axes,factors)?;
        let roots = self.selected_transform_roots()?;
        if roots.is_empty() {return Ok(false);}
        for id in roots {
            let old = self.require_node(id)?.local_transform();
            let parent = self.parent_matrix(id)?;
            parent.inverse().map_err(SceneError::Math)?;
            if old.scale().to_array().contains(&0.0)
                || local_scale_factors(parent,old.rotation(),axes,factors)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Apply a common positive diagonal scale in an orthonormal world
    /// frame. None fixes each independent root's pivot; Some fixes the
    /// common center. Original rotation, scale signs and offsets survive.
    pub fn preview_selection_scale(
        &self, axes: [Vec3;3], factors: [f64;3], center: Option<Vec3>,
    ) -> SceneResult<(Self, Vec<(NodeId, Transform)>)> {
        check_scale_frame(axes,factors)?;
        let roots = self.selected_transform_roots()?;
        let mut preview = self.clone();
        let mut changes = Vec::with_capacity(roots.len());
        for id in roots {
            let next = self.scaled_root(id,axes,factors,center)?;
            let old = self.require_node(id)?.local_transform();
            if next != old {
                preview.set_node_transform(id,next)?;
                changes.push((id,next));
            }
        }
        for &(id,_) in &changes {preview.validate_transform_branch(id)?;}
        Ok((preview,changes))
    }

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
        let (axis,angle) = checked_rotation(axis,radians)?;
        let mut preview = self.clone();
        let mut changes = Vec::with_capacity(roots.len());
        let world_rotation = Quaternion::from_axis_angle(axis,angle).map_err(SceneError::Math)?;
        for id in roots {
            let next = self.rotated_root(id,axis,angle,center,world_rotation)?;
            let old = self.require_node(id)?.local_transform();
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
            let next = self.moved_root(id,displacement)?;
            let old = self.require_node(id)?.local_transform();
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
    /// Recompute the same complete batch at commit time, never accepting
    /// stale preview matrices as authoritative local transformations.
    /// The caller must additionally guard its captured document revision.
    pub fn transform_selection_roots(&mut self,operations:&[(NodeId,RootTransform)]) -> Result<bool,HistoryError<SceneError>> {
        let key=operations.first().map_or_else(
            ||CommandKey::new("maxcraft.scene.move_nodes").expect("static command key"),
            |(_,op)|op.history_key());
        let (_,changes)=self.state().preview_root_transforms(operations)
            .map_err(|source|HistoryError::Rejected {index:0,command:key,source})?;
        if changes.is_empty() {return Ok(false);}
        let commands:Vec<_>=changes.into_iter().map(|(id,transform)|SceneCommand::SetNodeTransform {id,transform}).collect();
        self.execute_group(key,&commands)?;
        Ok(true)
    }

    /// Commit all compatible roots in one Scale history entry.
    pub fn scale_selection_world(&mut self, axes: [Vec3;3], factors: [f64;3], center: Option<Vec3>) -> Result<bool, HistoryError<SceneError>> {
        let key = CommandKey::new("maxcraft.scene.scale_nodes").expect("static command key");
        let (_,changes) = self.state().preview_selection_scale(axes,factors,center)
            .map_err(|source| HistoryError::Rejected {index:0,command:key,source})?;
        if changes.is_empty() {return Ok(false);}
        let commands: Vec<_> = changes.into_iter().map(|(id,transform)| SceneCommand::SetNodeTransform {id,transform}).collect();
        self.execute_group(key,&commands)?;
        Ok(true)
    }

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
