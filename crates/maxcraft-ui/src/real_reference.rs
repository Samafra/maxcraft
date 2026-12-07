//! Real object coordinate orientations. The independent real_center module
//! resolves the transform origin after the basis is selected.
use maxcraft_core::{NodeId,Quaternion,Vec3};
use maxcraft_scene::SceneState;
use maxcraft_viewport::{GizmoFrame,GizmoMode,ViewProjection,ViewportError,ViewportResult};
use crate::{viewport_controls::ViewKind,viewport_reference::Settings};

pub(crate) const PICK:usize=8;

/// Compose the hierarchy's rotations without incorporating scale or shear.
/// The transform solvers still validate the full parent matrix separately.
fn orientation(scene:&SceneState,mut id:Option<NodeId>) -> ViewportResult<Quaternion> {
    let mut result=Quaternion::IDENTITY;
    while let Some(current)=id {
        let node=scene.node(current).ok_or(ViewportError::CoordinateRange)?;
        result=node.local_transform().rotation().try_mul(result)?;
        id=node.parent();
    }
    Ok(result)
}

fn quaternion_frame(pivot:Vec3,q:Quaternion) -> ViewportResult<GizmoFrame> {
    GizmoFrame::new(pivot,q.rotate(Vec3::X)?,q.rotate(Vec3::Y)?,q.rotate(Vec3::Z)?)
}

fn screen_frame(pivot:Vec3,camera:ViewProjection) -> ViewportResult<GizmoFrame> {
    let inverse=camera.view_matrix().inverse()?;
    GizmoFrame::new(pivot,inverse.transform_direction(Vec3::X)?,
        inverse.transform_direction(Vec3::Y)?,inverse.transform_direction(Vec3::Z)?)
}

/// Resolve the existing stable toolbar index. No fallback to a misleading
/// World frame when a Pick reference has not been chosen or was deleted.
pub(crate) fn resolve(scene:&SceneState,id:NodeId,pivot:Vec3,mode:GizmoMode,
    source:(usize,Settings,Option<NodeId>),camera:(ViewKind,ViewProjection)) -> ViewportResult<Option<GizmoFrame>> {
    let (index,settings,picked)=source;
    let (kind,view)=camera;
    let node=scene.node(id).ok_or(ViewportError::CoordinateRange)?;
    let index=if settings.use_pivot {7} else {index};
    let frame=match index {
        0 if kind!=ViewKind::Perspective => screen_frame(pivot,view)?,
        0|2 => GizmoFrame::world(pivot),
        1 => screen_frame(pivot,view)?,
        3 => quaternion_frame(pivot,orientation(scene,node.parent())?)?,
        4 => quaternion_frame(pivot,orientation(scene,Some(id))?)?,
        5 if mode!=GizmoMode::Rotate => quaternion_frame(pivot,orientation(scene,node.parent())?)?,
        5 => {
            // R = Rz Ry Rx. The instantaneous X axis is Rz Ry X,
            // Y is Rz Y, and Z is Z, all expressed through the parent.
            let [_,y,z]=crate::scene_edit::rotation_degrees(node.local_transform().rotation()).map(f64::to_radians);
            let rz=Quaternion::from_axis_angle(Vec3::Z,z)?;
            let ry=Quaternion::from_axis_angle(Vec3::Y,y)?;
            let parent=orientation(scene,node.parent())?;
            GizmoFrame::rotation_axes(pivot,[
                parent.rotate(rz.rotate(ry.rotate(Vec3::X)?)?)?,
                parent.rotate(rz.rotate(Vec3::Y)?)?,
                parent.rotate(Vec3::Z)?,
            ])?
        }
        6|7 => {
            let frame=settings.coordinate_frame(index).ok_or(ViewportError::CoordinateRange)?;
            quaternion_frame(pivot,Quaternion::from_axis_angle(Vec3::Z,frame.radians_f64())?)?
        }
        PICK => {
            let Some(reference)=picked.filter(|&id|scene.node(id).is_some()) else {return Ok(None);};
            quaternion_frame(pivot,orientation(scene,Some(reference))?)?
        }
        _ => return Ok(None),
    };
    Ok(Some(frame))
}
