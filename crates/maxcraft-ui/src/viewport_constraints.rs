//! Typed mapping between existing persisted axis settings and the real
//! manipulators. XYZ means no explicit direct-drag restriction.
use maxcraft_viewport::{GizmoAxis, GizmoHandle, GizmoMode, GizmoPlane, ProjectedGizmo};

pub(crate) const FREE: usize = 6;

pub(crate) fn from_handle(handle:GizmoHandle) -> usize {
    match handle {
        GizmoHandle::Axis(GizmoAxis::X) | GizmoHandle::Ring(GizmoAxis::X) => 0,
        GizmoHandle::Axis(GizmoAxis::Y) | GizmoHandle::Ring(GizmoAxis::Y) => 1,
        GizmoHandle::Axis(GizmoAxis::Z) | GizmoHandle::Ring(GizmoAxis::Z) => 2,
        GizmoHandle::Plane(GizmoPlane::XY) => 3,
        GizmoHandle::Plane(GizmoPlane::XZ) => 4,
        GizmoHandle::Plane(GizmoPlane::YZ) => 5,
        GizmoHandle::Uniform => FREE,
    }
}

/// A planar rotation means rotation about the normal to that plane.
/// This is intentionally a single-ring operation, not a compound rotation.
pub(crate) fn handle(axis:usize,mode:GizmoMode) -> Option<GizmoHandle> {
    let base=match axis {
        0=>GizmoHandle::Axis(GizmoAxis::X),
        1=>GizmoHandle::Axis(GizmoAxis::Y),
        2=>GizmoHandle::Axis(GizmoAxis::Z),
        3=>GizmoHandle::Plane(GizmoPlane::XY),
        4=>GizmoHandle::Plane(GizmoPlane::XZ),
        5=>GizmoHandle::Plane(GizmoPlane::YZ),
        _=>return None,
    };
    if mode==GizmoMode::Rotate {
        match base {
            GizmoHandle::Axis(axis)=>Some(GizmoHandle::Ring(axis)),
            GizmoHandle::Plane(plane)=>Some(GizmoHandle::Ring(plane.normal_axis())),
            _=>None,
        }
    } else {Some(base)}
}

/// The current projected geometry has already excluded unavailable scale
/// handles and clipped/degenerate geometry. Do not invent a direct handle.
pub(crate) fn available(gizmo:&ProjectedGizmo,handle:GizmoHandle) -> bool {
    match handle {
        GizmoHandle::Plane(plane)=>gizmo.planes().iter().any(|q|q.plane==plane),
        GizmoHandle::Uniform=>gizmo.uniform_center().is_some(),
        _=>gizmo.segments().iter().any(|line|line.handle==handle),
    }
}

pub(crate) fn cycle_plane(axis:usize) -> usize {
    match axis {3=>5,5=>4,4=>3,_=>3}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_constraint_round_trips_axes_and_planes() {
        for axis in 0..FREE {
            for mode in [GizmoMode::Move,GizmoMode::Scale] {
                assert_eq!(from_handle(handle(axis,mode).unwrap()),axis);
            }
        }
        assert_eq!(from_handle(GizmoHandle::Uniform),FREE);
        assert!(handle(FREE,GizmoMode::Move).is_none());
        assert!(handle(FREE,GizmoMode::Scale).is_none());
        assert!(handle(FREE,GizmoMode::Rotate).is_none());
    }
    #[test]
    fn real_constraint_plane_rotation_uses_normal_and_cycle_is_stable() {
        for (axis,normal) in [(3,GizmoAxis::Z),(4,GizmoAxis::Y),(5,GizmoAxis::X)] {
            assert_eq!(handle(axis,GizmoMode::Rotate),Some(GizmoHandle::Ring(normal)));
        }
        assert_eq!(cycle_plane(FREE),3);
        assert_eq!(cycle_plane(3),5);
        assert_eq!(cycle_plane(5),4);
        assert_eq!(cycle_plane(4),3);
    }
}
