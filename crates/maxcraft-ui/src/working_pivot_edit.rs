//! Working Pivot gestures operate on a preference pose, never on a scene node.
//! Reuse the same projection, handle picking and signed rotation solver as
//! object transforms, with immutable press data and detached candidates.
use crate::viewport_reference::WorldFrame;
use crate::viewport_rotate::{Rotation,reduced_angle};
use maxcraft_core::{Quaternion,Vec2,Vec3};
use maxcraft_viewport::{axis_delta,plane_delta,GizmoFrame,GizmoHandle,GizmoMode,ProjectedGizmo,ViewProjection,ViewportResult};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Edit {
    pub(crate) mode:GizmoMode,
    // Placement temporarily replaces the gizmo without losing either tool's reference.
    pub(crate) placement:bool,
    // Opt-in per edit session; positioning alone remains the default.
    pub(crate) align_normal:bool,
    pub(crate) target:maxcraft_viewport::PlacementTarget,
    // Move and Rotate recall their own reference within this edit session.
    local:[bool;2],
}

impl Default for Edit {
    fn default()->Self {Self {mode:GizmoMode::Move,placement:false,align_normal:false,target:Default::default(),local:[true;2]}}
}

impl Edit {
    fn slot(self)->usize {usize::from(self.mode==GizmoMode::Rotate)}
    pub(crate) fn local(self)->bool {self.local[self.slot()]}
    pub(crate) fn set_local(&mut self,value:bool) {let slot=self.slot();self.local[slot]=value;}

    pub(crate) fn frame(self,pose:WorldFrame)->ViewportResult<GizmoFrame> {
        let origin=pose.origin()?;
        if !self.local() {return Ok(GizmoFrame::world(origin));}
        let rotation=pose.orientation()?;
        GizmoFrame::new(origin,rotation.rotate(Vec3::X)?,rotation.rotate(Vec3::Y)?,rotation.rotate(Vec3::Z)?)
    }
}

/// Position and orient a detached pose. Rotate the previous local Z
/// onto the geometric normal by the shortest arc, avoiding arbitrary
/// roll around the new normal. Opposite normals have infinitely many
/// shortest arcs; use the previous local X as a deterministic tie break.
pub(crate) fn place_aligned(pose: WorldFrame, origin: Vec3, normal: Vec3) -> ViewportResult<Option<WorldFrame>> {
    let Some(positioned) = pose.with_origin(origin) else { return Ok(None); };
    let normal = normal.normalized()?;
    let rotation = pose.orientation()?;
    let z = rotation.rotate(Vec3::Z)?.normalized()?;
    let cross = z.cross(normal)?;
    let sine = cross.length()?;
    let cosine = z.dot(normal)?.clamp(-1.0, 1.0);
    // Keep an already aligned pose bit-for-bit, including its Euler
    // representation, rather than introducing a quantization change.
    if sine <= 1e-12 && cosine >= 0.0 {
        return Ok(Some(positioned));
    }
    let delta = if sine <= 1e-12 {
        Quaternion::from_axis_angle(rotation.rotate(Vec3::X)?, std::f64::consts::PI)?
    } else {
        Quaternion::from_axis_angle(cross, sine.atan2(cosine))?
    };
    Ok(positioned.with_orientation(delta.try_mul(rotation)?))
}

/// Single read-only resolver shared by hover and physical press. No
/// candidate can mutate the reference settings or the document here.
pub(crate) fn placement_pose(state:&maxcraft_scene::SceneState,view:crate::viewport_controls::ViewState,
    rect:eframe::egui::Rect,point:eframe::egui::Pos2,edit:Edit,pose:WorldFrame)
    ->ViewportResult<Option<WorldFrame>>
{
    use maxcraft_viewport::PlacementTarget;
    let (origin,normal)=if edit.target!=PlacementTarget::Surface {
        let Some(hit)=crate::real_viewport::pick_working_feature(state,view,rect,point,edit.target,edit.align_normal)?
            else {return Ok(None);};
        hit
    } else if edit.align_normal {
        let Some((origin,normal))=crate::real_viewport::pick_working_surface_normal(state,view,rect,point)?
            else {return Ok(None);};
        (origin,Some(normal))
    } else {
        let Some(origin)=crate::real_viewport::pick_working_surface(state,view,rect,point)?
            else {return Ok(None);};
        (origin,None)
    };
    match normal {
        Some(normal)=>place_aligned(pose,origin,normal),
        None=>Ok(pose.with_origin(origin)),
    }
}

pub(crate) struct Drag {
    original:WorldFrame,
    frame:GizmoFrame,
    view:ViewProjection,
    start:Vec2,
    pub(crate) handle:GizmoHandle,
    rotation:Option<Rotation>,
    candidate:Option<WorldFrame>,
}

impl Drag {
    pub(crate) fn new(pose:WorldFrame,edit:Edit,view:ViewProjection,hit:(GizmoHandle,Vec2),gizmo:&ProjectedGizmo,pixels:f64)->ViewportResult<Option<Self>> {
        let (handle,start)=hit;
        let frame=edit.frame(pose)?;
        let rotation=match (edit.mode,handle) {
            (GizmoMode::Rotate,GizmoHandle::Ring(axis))=>{
                let Some(rotation)=Rotation::new(view,frame,axis,start,gizmo,pixels)? else {return Ok(None);};
                Some(rotation)
            }
            (GizmoMode::Move,GizmoHandle::Axis(axis)) if axis_delta(view,frame,axis,start,start)?.is_some()=>None,
            (GizmoMode::Move,GizmoHandle::Plane(plane)) if plane_delta(view,frame,plane,start,start)?.is_some()=>None,
            _=>return Ok(None),
        };
        Ok(Some(Self {original:pose,frame,view,start,handle,rotation,candidate:Some(pose)}))
    }

    pub(crate) fn update(&mut self,end:Vec2)->ViewportResult<()> {
        self.candidate=None;
        let size=self.view.size();
        if end.x()<0. || end.y()<0. || end.x()>size.width() || end.y()>size.height() {
            if let Some(rotation)=&mut self.rotation {rotation.invalidate();}
            return Ok(());
        }
        self.candidate=if let Some(rotation)=&mut self.rotation {
            let Some(angle)=rotation.sample(end)? else {return Ok(());};
            let GizmoHandle::Ring(axis)=self.handle else {return Ok(());};
            let angle=reduced_angle(angle);
            if angle==0. {Some(self.original)}
            else {
                let delta=Quaternion::from_axis_angle(self.frame.axis(axis),angle)?;
                self.original.with_orientation(delta.try_mul(self.original.orientation()?)?)
            }
        } else {
            let displacement=match self.handle {
                GizmoHandle::Axis(axis)=>axis_delta(self.view,self.frame,axis,self.start,end)?,
                GizmoHandle::Plane(plane)=>plane_delta(self.view,self.frame,plane,self.start,end)?,
                _=>None,
            };
            match displacement {
                Some(delta)=>self.original.with_origin(self.original.origin()?.try_add(delta)?),
                None=>None,
            }
        };
        Ok(())
    }

    pub(crate) fn frame(&self)->GizmoFrame {self.frame}
    pub(crate) fn candidate(&self)->Option<WorldFrame> {self.candidate}
    pub(crate) fn angle(&self)->Option<f64> {self.rotation.as_ref().and_then(Rotation::angle)}
    pub(crate) fn invalidate(&mut self) {
        self.candidate=None;
        if let Some(rotation)=&mut self.rotation {rotation.invalidate();}
    }
    pub(crate) fn is_rotation(&self)->bool {self.rotation.is_some()}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport_reference::Settings;
    use maxcraft_viewport::{Camera,Projection,ViewportSize,project_gizmo,GizmoAxis};
    fn p(x:f64,y:f64)->Vec2 {Vec2::new(x,y).unwrap()}
    fn view()->ViewProjection {
        Camera::look_at(Vec3::new(0.,0.,10.).unwrap(),Vec3::ZERO,Vec3::Y,Projection::Orthographic {height:10.},0.1,100.).unwrap()
            .prepare(ViewportSize::new(600.,400.).unwrap()).unwrap()
    }
    #[test]
    fn f9d2b2_alignment_preserves_existing_roll_when_already_aligned() {
        let pose = WorldFrame::default().with_orientation(
            Quaternion::from_axis_angle(Vec3::Z, 0.7).unwrap()).unwrap();
        let next = place_aligned(pose, Vec3::X, Vec3::Z).unwrap().unwrap();
        assert_eq!(next, pose.with_origin(Vec3::X).unwrap());
        assert!(!Edit::default().align_normal);
    }

    #[test]
    fn f9d2b2_alignment_maps_local_z_to_oblique_normal() {
        let pose = WorldFrame::default().with_orientation(
            Quaternion::from_axis_angle(Vec3::Z, 0.7).unwrap()).unwrap();
        let normal = Vec3::new(1.0, -2.0, 3.0).unwrap().normalized().unwrap();
        let origin = Vec3::new(4.0, -2.0, 1.0).unwrap();
        let next = place_aligned(pose, origin, normal).unwrap().unwrap();
        assert_eq!(next.origin().unwrap(), origin);
        let rotation = next.orientation().unwrap();
        assert!(rotation.rotate(Vec3::Z).unwrap().distance(normal).unwrap() < 3e-5);
        let x = rotation.rotate(Vec3::X).unwrap();
        let y = rotation.rotate(Vec3::Y).unwrap();
        assert!(x.cross(y).unwrap().distance(rotation.rotate(Vec3::Z).unwrap()).unwrap() < 1e-10);
        assert!(x.dot(normal).unwrap().abs() < 3e-5);
    }

    #[test]
    fn f9d2b2_alignment_opposite_normal_and_invalid_inputs() {
        let pose = WorldFrame::default().with_orientation(
            Quaternion::from_axis_angle(Vec3::Z, 0.7).unwrap()).unwrap();
        let normal = Vec3::Z.try_scale(-1.0).unwrap();
        let next = place_aligned(pose, Vec3::ZERO, normal).unwrap().unwrap();
        let rotation = next.orientation().unwrap();
        assert!(rotation.rotate(Vec3::Z).unwrap().distance(normal).unwrap() < 3e-5);
        assert!(rotation.rotate(Vec3::X).unwrap().distance(pose.orientation().unwrap().rotate(Vec3::X).unwrap()).unwrap() < 3e-5);
        assert_eq!(place_aligned(pose, Vec3::ZERO, normal).unwrap(), Some(next));
        assert!(place_aligned(pose, Vec3::ZERO, Vec3::ZERO).is_err());
        assert_eq!(place_aligned(pose, Vec3::new(1_000_001.0, 0.0, 0.0).unwrap(), Vec3::Z).unwrap(), None);
    }

    #[test]
    fn f9d2a_move_is_absolute_and_keeps_orientation() {
        let pose=Settings::decode("0,0,0,0,50,50,0,10,50,50,0,10,50,50,90").unwrap().real_coordinate_frame(7).unwrap();
        let mut edit=Edit::default();
        edit.set_local(false);
        let view=view();
        let gizmo=project_gizmo(view,edit.frame(pose).unwrap(),edit.mode,40.).unwrap().unwrap();
        let mut drag=Drag::new(pose,edit,view,(GizmoHandle::Axis(GizmoAxis::X),p(330.,200.)),&gizmo,40.).unwrap().unwrap();
        drag.update(p(370.,200.)).unwrap();
        let candidate=drag.candidate().unwrap();
        assert_eq!(candidate.origin().unwrap(),Vec3::X);
        assert_eq!(candidate.orientation().unwrap(),pose.orientation().unwrap());
        drag.update(p(330.,200.)).unwrap();
        assert_eq!(drag.candidate(),Some(pose));
        drag.update(p(700.,200.)).unwrap();
        assert!(drag.candidate().is_none());
    }
    #[test]
    fn f9d2a_rotate_preserves_origin_and_noop() {
        let pose=WorldFrame::default();
        let edit=Edit {mode:GizmoMode::Rotate,..Default::default()};
        let view=view();
        let gizmo=project_gizmo(view,edit.frame(pose).unwrap(),edit.mode,40.).unwrap().unwrap();
        let mut drag=Drag::new(pose,edit,view,(GizmoHandle::Ring(GizmoAxis::Z),p(340.,200.)),&gizmo,40.).unwrap().unwrap();
        drag.update(p(300.,160.)).unwrap();
        let next=drag.candidate().unwrap();
        assert_eq!(next.origin().unwrap(),pose.origin().unwrap());
        assert!(next.orientation().unwrap().rotate(Vec3::X).unwrap().distance(Vec3::Y).unwrap()<1e-8);
        drag.update(p(340.,200.)).unwrap();
        assert_eq!(drag.candidate(),Some(pose));
    }
    #[test]
    fn f9d2a_plane_and_local_axes_and_position_bounds() {
        use maxcraft_viewport::GizmoPlane;
        let pose=Settings::decode("0,0,0,0,50,50,0,10,50,50,0,10,50,50,90").unwrap().real_coordinate_frame(7).unwrap();
        let edit=Edit::default();
        let camera=view();
        let frame=edit.frame(pose).unwrap();
        assert!(frame.axis(GizmoAxis::X).distance(Vec3::Y).unwrap()<1e-8);
        let gizmo=project_gizmo(camera,frame,edit.mode,40.).unwrap().unwrap();
        let mut axis=Drag::new(pose,edit,camera,(GizmoHandle::Axis(GizmoAxis::X),p(300.,170.)),&gizmo,40.).unwrap().unwrap();
        axis.update(p(300.,130.)).unwrap();
        assert_eq!(axis.candidate().unwrap().origin().unwrap(),Vec3::Y);
        let mut plane=Drag::new(pose,edit,camera,(GizmoHandle::Plane(GizmoPlane::XY),p(285.,185.)),&gizmo,40.).unwrap().unwrap();
        plane.update(p(325.,145.)).unwrap();
        assert_eq!(plane.candidate().unwrap().origin().unwrap(),Vec3::new(1.,1.,0.).unwrap());
        assert!(pose.with_origin(Vec3::new(1_000_000.001,0.,0.).unwrap()).is_none());
        assert!(pose.with_origin(Vec3::new(-1_000_000.,0.,0.).unwrap()).is_some());
    }

    #[test]
    fn f9d2a_edit_reference_slots_do_not_share_world_choice() {
        let mut edit=Edit::default();
        assert!(edit.local());
        edit.set_local(false);
        edit.mode=GizmoMode::Rotate;
        assert!(edit.local());
        edit.mode=GizmoMode::Move;
        assert!(!edit.local());
    }
}
