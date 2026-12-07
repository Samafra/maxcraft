//! UI contract for special pivot editing and alignment requests.
use maxcraft_core::{Matrix4, NodeId, Quaternion, Transform, Vec3};
use maxcraft_scene::{PivotEdit, SceneState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action { Center, AlignObject, AlignWorld, Reset }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request { Toggle(PivotEdit), Action(Action) }

#[derive(Clone, Copy, Default)]
pub(crate) struct Controls {
    pub active: Option<PivotEdit>,
    pub enabled: bool,
    pub hierarchy: bool,
    pub actions: [bool; 4],
}

pub(crate) const MODES: [(PivotEdit, &str); 3] = [
    (PivotEdit::PivotOnly, "Affect Pivot Only"),
    (PivotEdit::ObjectOnly, "Affect Object Only"),
    (PivotEdit::HierarchyOnly, "Affect Hierarchy Only"),
];

pub(crate) fn label(edit: PivotEdit) -> &'static str {
    match edit {
        PivotEdit::PivotOnly => "Affect Pivot Only",
        PivotEdit::ObjectOnly => "Affect Object Only",
        PivotEdit::HierarchyOnly => "Affect Hierarchy Only",
    }
}

pub(crate) const ACTIONS: [Action; 4] = [
    Action::Center, Action::AlignObject, Action::AlignWorld, Action::Reset,
];

pub(crate) fn action_label(action: Action, edit: Option<PivotEdit>) -> &'static str {
    match (action, edit) {
        (Action::Center, Some(PivotEdit::ObjectOnly)) => "Center to Pivot",
        (Action::Center, _) => "Center to Object",
        (Action::AlignObject, Some(PivotEdit::ObjectOnly)) => "Align to Pivot",
        (Action::AlignObject, _) => "Align to Object",
        (Action::AlignWorld, _) => "Align to World",
        (Action::Reset, _) => "Reset Pivot",
    }
}

pub(crate) fn target(state: &SceneState) -> Option<NodeId> {
    if state.selection_count() != 1 { return None; }
    let id = state.selected_nodes().next()?;
    let node = state.node(id)?;
    if node.geometry().is_none() || !state.is_selectable(id).ok()? { return None; }
    node.local_transform().inverse_matrix().ok()?;
    state.parent_matrix(id).ok()?.inverse().ok()?;
    Some(id)
}

/// Extract a proper rotation from orthogonal, positively oriented columns.
/// Never silently approximate a sheared or reflected basis.
fn orientation(matrix: Matrix4) -> Option<Quaternion> {
    let x = matrix.transform_direction(Vec3::X).ok()?.normalized().ok()?;
    let y = matrix.transform_direction(Vec3::Y).ok()?.normalized().ok()?;
    let z = matrix.transform_direction(Vec3::Z).ok()?.normalized().ok()?;
    if x.dot(y).ok()?.abs() > 1e-8 || x.dot(z).ok()?.abs() > 1e-8
        || y.dot(z).ok()?.abs() > 1e-8 || x.cross(y).ok()?.distance(z).ok()? > 1e-8
    { return None; }
    // Standard largest-diagonal matrix-to-quaternion conversion.
    let [a,d,g] = x.to_array();
    let [b,e,h] = y.to_array();
    let [c,f,i] = z.to_array();
    let trace = a + e + i;
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(h-f)/s,(c-g)/s,(d-b)/s,s/4.0]
    } else if a > e && a > i {
        let s = (1.0+a-e-i).sqrt()*2.0;
        [s/4.0,(b+d)/s,(c+g)/s,(h-f)/s]
    } else if e > i {
        let s = (1.0+e-a-i).sqrt()*2.0;
        [(b+d)/s,s/4.0,(f+h)/s,(c-g)/s]
    } else {
        let s = (1.0+i-a-e).sqrt()*2.0;
        [(c+g)/s,(f+h)/s,s/4.0,(d-b)/s]
    };
    Quaternion::from_array(q).ok()
}

/// World alignment requires a proper-similarity effective parent.
fn world_rotation(state: &SceneState, id: NodeId) -> Option<Quaternion> {
    let parent = state.parent_matrix(id).ok()?;
    let [a,b,c] = [Vec3::X,Vec3::Y,Vec3::Z].map(|axis|parent.transform_direction(axis).and_then(|v|v.length()));
    let (a,b,c) = (a.ok()?,b.ok()?,c.ok()?);
    let largest = a.max(b).max(c);
    if largest <= 0.0 || (a/largest-b/largest).abs()>1e-8
        || (a/largest-c/largest).abs()>1e-8 { return None; }
    Some(orientation(parent)?.inverse())
}

fn same_rotation(a: Quaternion, b: Quaternion) -> bool {
    let dot: f64 = a.to_array().into_iter().zip(b.to_array()).map(|(x,y)|x*y).sum();
    (1.0-dot.abs()).abs() <= 1e-12
}

/// Reset restores the mesh-local origin and axes, preserving existing node
/// scale. This operation is independent of the selected special mode.
pub(crate) fn plan(state: &SceneState, action: Action, active: Option<PivotEdit>)
    -> Option<(NodeId, Transform, PivotEdit)> {
    let id = target(state)?;
    if active == Some(PivotEdit::HierarchyOnly) && action != Action::Reset { return None; }
    let node = state.node(id)?;
    let old = node.local_transform();
    let geometry = old.to_matrix().ok()?.try_mul(node.geometry_offset()).ok()?;
    let edit = if action == Action::Reset { PivotEdit::PivotOnly }
        else { active.unwrap_or(PivotEdit::PivotOnly) };
    let mut position = old.translation();
    let mut rotation = old.rotation();
    // Reject reflected node scales for orientation-sensitive alignment.
    if action != Action::Center && old.scale().to_array().iter().any(|&v| v <= 0.0) {
        return None;
    }
    match action {
        Action::Center => {
            let center = geometry.transform_point(node.local_bounds()?.center().ok()?).ok()?;
            position = if edit == PivotEdit::ObjectOnly {
                position.try_add(position.try_sub(center).ok()?).ok()?
            } else { center };
        }
        Action::AlignObject | Action::AlignWorld => {
            let desired = if action == Action::AlignWorld { world_rotation(state,id)? }
                else if edit == PivotEdit::ObjectOnly { old.rotation() }
                else { orientation(geometry)? };
            rotation = if edit == PivotEdit::ObjectOnly {
                desired.try_mul(orientation(geometry)?.inverse()).ok()?.try_mul(old.rotation()).ok()?
            } else { desired };
        }
        Action::Reset => {
            position = geometry.transform_point(Vec3::ZERO).ok()?;
            rotation = orientation(geometry)?;
        }
    }
    if position.distance(old.translation()).ok()? <= 1e-10 { position = old.translation(); }
    if same_rotation(rotation,old.rotation()) { rotation = old.rotation(); }
    Some((id,Transform::new(position,rotation,old.scale()),edit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SceneAdapter;
    use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};

    #[test]
    fn real_pivot_alignment_and_reset_preserve_geometry() {
        let mut scene = SceneAdapter::initial();
        let q = Quaternion::from_axis_angle(Vec3::Z,0.7).unwrap();
        let original = Transform::new(Vec3::X,q,Vec3::ONE);
        let SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreatePrimitive {
            name:"Box",transform:original,params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("box"); };
        scene.execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&[id]}).unwrap();
        let geometry = scene.state().geometry_matrix(id).unwrap();
        let (_,transform,edit) = plan(scene.state(),Action::AlignWorld,None).unwrap();
        assert_eq!(transform.rotation(),Quaternion::IDENTITY);
        scene.execute(SceneCommand::EditPivot {id,transform,edit}).unwrap();
        let (_,transform,edit) = plan(scene.state(),Action::Reset,Some(PivotEdit::ObjectOnly)).unwrap();
        assert_eq!(edit,PivotEdit::PivotOnly);
        assert!(same_rotation(transform.rotation(),q));
        scene.execute(SceneCommand::EditPivot {id,transform,edit}).unwrap();
        for axis in [Vec3::ZERO,Vec3::X,Vec3::Y,Vec3::Z] {
            let a = scene.state().geometry_matrix(id).unwrap().transform_point(axis).unwrap();
            let b = geometry.transform_point(axis).unwrap();
            assert!(a.distance(b).unwrap()<1e-8);
        }
        let (_,transform,edit) = plan(scene.state(),Action::Center,Some(PivotEdit::ObjectOnly)).unwrap();
        scene.execute(SceneCommand::EditPivot {id,transform,edit}).unwrap();
        let node = scene.state().node(id).unwrap();
        let center = node.local_bounds().unwrap().center().unwrap();
        let point = scene.state().geometry_matrix(id).unwrap().transform_point(center).unwrap();
        let pivot = scene.state().world_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap();
        assert!(point.distance(pivot).unwrap()<1e-8);
        assert!(plan(scene.state(),Action::AlignObject,Some(PivotEdit::HierarchyOnly)).is_none());
    }
}
