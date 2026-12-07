//! Resolve real transform centers independently from reference orientation.
//! In this phase a node's pivot is still its transformed local origin.
use maxcraft_core::{NodeId, Vec3};
use maxcraft_scene::SceneState;
use maxcraft_viewport::{GizmoMode, ViewportError, ViewportResult};

use crate::viewport_reference::Settings;

pub(crate) const COORDINATE_CENTER: usize = 2;

fn origin(scene: &SceneState, id: NodeId) -> ViewportResult<Vec3> {
    Ok(scene
        .world_matrix(id)
        .map_err(|_| ViewportError::CoordinateRange)?
        .transform_point(Vec3::ZERO)?)
}

/// A center determines the point fixed by a rotation or scale. It does
/// not alter the translation vector or the coordinate basis.
pub(crate) fn resolve(
    scene: &SceneState,
    id: NodeId,
    mode: GizmoMode,
    center: usize,
    source: (usize, Settings, Option<NodeId>),
) -> ViewportResult<Option<Vec3>> {
    let (reference, settings, picked) = source;
    let reference = if settings.use_pivot { 7 } else { reference };
    let pivot = origin(scene, id)?;
    let node = scene.node(id).ok_or(ViewportError::CoordinateRange)?;

    // Local always uses the local pivot. Gimbal rotation also preserves
    // the local origin so an Euler-axis edit cannot introduce an orbit.
    if mode == GizmoMode::Move
        || reference == 4
        || (reference == 5 && mode == GizmoMode::Rotate)
    {
        return Ok(Some(pivot));
    }

    match center {
        0 => Ok(Some(pivot)),
        1 => {
            let Some(bounds) = node.local_bounds() else {
                return Ok(None);
            };
            let matrix = scene.geometry_matrix(id).map_err(|_| ViewportError::CoordinateRange)?;
            Ok(Some(matrix.transform_point(bounds.center()?)?))
        }
        COORDINATE_CENTER => match reference {
            3 | 5 => match node.parent() {
                Some(parent) => Ok(Some(origin(scene, parent)?)),
                None => Ok(Some(Vec3::ZERO)),
            },
            7 => Ok(Some(settings.real_pivot_position()?)),
            crate::real_reference::PICK => match picked.filter(|&id| scene.node(id).is_some()) {
                Some(reference) => Ok(Some(origin(scene, reference)?)),
                None => Ok(None),
            },
            6 => Ok(Some(settings.real_coordinate_frame(6).ok_or(ViewportError::CoordinateRange)?.origin()?)),
            // View/Screen change orientation, not the global origin.
            0 | 1 | 2 => Ok(Some(Vec3::ZERO)),
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}


/// Coordinate Center is shared only when all independent roots resolve the
/// same origin. Equal parent orientations do not imply equal parent origins.
/// A different origin is deliberately not substituted with the first root.
pub(crate) fn selection_coordinate_center(
    scene: &SceneState, mode: GizmoMode,
    source: (usize, Settings, Option<NodeId>),
) -> ViewportResult<Option<Vec3>> {
    let roots = scene.selected_transform_roots().map_err(|_| ViewportError::CoordinateRange)?;
    let Some((&first, remaining)) = roots.split_first() else {return Ok(None);};
    let Some(common) = resolve(scene,first,mode,COORDINATE_CENTER,source)? else {return Ok(None);};
    let index = if source.1.use_pivot {7} else {source.0};
    if matches!(index,3|5) {
        for &id in remaining {
            if resolve(scene,id,mode,COORDINATE_CENTER,source)? != Some(common) {
                return Ok(None);
            }
        }
    }
    Ok(Some(common))
}
