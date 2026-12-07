//! Real Move manipulator: immutable target, frozen press geometry and
//! detached candidate scene. No egui history or incremental mutation.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_core::{Matrix4, NodeId, Transform, Vec2 as WorldVec2, Vec3};
use maxcraft_scene::SceneState;
use maxcraft_viewport::{axis_delta, plane_delta, project_gizmo, GizmoAxis, GizmoFrame, GizmoHandle, GizmoMode, ProjectedGizmo, ViewProjection, ViewportError, ViewportResult};
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Target {
    pub(crate) id: NodeId,
    original: Transform,
    parent_inverse: Matrix4,
    frame: GizmoFrame,
}

impl Target {
    /// F.2 supports a single eligible real geometry node. Selection lock
    /// protects membership, not transformation of the locked selection.
    pub(crate) fn from_scene(scene: &SceneState) -> ViewportResult<Option<Self>> {
        if scene.selection_count() != 1 { return Ok(None); }
        let Some(id) = scene.selected_nodes().next() else { return Ok(None); };
        let node = scene.node(id).ok_or(ViewportError::CoordinateRange)?;
        if node.geometry().is_none() || !scene.is_selectable(id).map_err(|_| ViewportError::CoordinateRange)? {
            return Ok(None);
        }
        let parent_inverse = match node.parent() {
            Some(parent) => scene.world_matrix(parent).map_err(|_| ViewportError::CoordinateRange)?.inverse()?,
            None => Matrix4::IDENTITY,
        };
        let pivot = scene.world_matrix(id).map_err(|_| ViewportError::CoordinateRange)?.transform_point(Vec3::ZERO)?;
        Ok(Some(Self { id, original: node.local_transform(), parent_inverse, frame: GizmoFrame::world(pivot) }))
    }

    pub(crate) fn project(self, view: ViewProjection, pixels: f64) -> ViewportResult<Option<ProjectedGizmo>> {
        project_gizmo(view,self.frame,GizmoMode::Move,pixels)
    }

    fn translated(self, world_delta: Vec3) -> ViewportResult<Transform> {
        // Translation is a direction, not a point: parent translation
        // must not enter this conversion. Preserve local rotation/scale.
        let local = self.parent_inverse.transform_direction(world_delta)?;
        let transform = Transform::new(self.original.translation().try_add(local)?,self.original.rotation(),self.original.scale());
        transform.to_matrix()?;
        Ok(transform)
    }
}

pub(crate) fn pixels(size: i32) -> f64 {
    f64::from(theme::GIZMO_PREVIEW_LENGTH) * (f64::from(size)/100.0).clamp(0.25,2.0)
}

pub(crate) fn local(rect: Rect, point: Pos2) -> ViewportResult<WorldVec2> {
    let point = point-rect.min;
    Ok(WorldVec2::new(f64::from(point.x),f64::from(point.y))?)
}

fn delta(view: ViewProjection,target: Target,handle: GizmoHandle,start: WorldVec2,end: WorldVec2) -> ViewportResult<Option<Vec3>> {
    match handle {
        GizmoHandle::Axis(axis) => axis_delta(view,target.frame,axis,start,end),
        GizmoHandle::Plane(plane) => plane_delta(view,target.frame,plane,start,end),
        _ => Ok(None),
    }
}

/// Frozen press data. The workspace owns cancellation and revision checks;
/// this type calculates candidates from the original transform every time.
pub(crate) struct Drag {
    target: Target,
    view: ViewProjection,
    start: WorldVec2,
    pub(crate) handle: GizmoHandle,
    preview: Option<(Transform, SceneState)>,
    valid: bool,
}

impl Drag {
    pub(crate) fn new(target: Target,view: ViewProjection,handle: GizmoHandle,start: WorldVec2) -> ViewportResult<Option<Self>> {
        if delta(view,target,handle,start,start)?.is_none() { return Ok(None); }
        Ok(Some(Self { target,view,start,handle,preview:None,valid:true }))
    }

    pub(crate) fn update(&mut self, scene: &SceneState, end: WorldVec2) -> ViewportResult<()> {
        self.valid = false;
        let Some(displacement) = delta(self.view,self.target,self.handle,self.start,end)? else {
            self.preview = None;
            return Ok(());
        };
        let next = self.target.translated(displacement)?;
        if next == self.target.original {
            self.preview = None;
        } else if self.preview.as_ref().is_none_or(|(transform,_)| *transform != next) {
            let state = scene.preview_node_transform(self.target.id,next).map_err(|_| ViewportError::CoordinateRange)?;
            self.preview = Some((next,state));
        }
        self.valid = true;
        Ok(())
    }

    pub(crate) fn preview(&self) -> Option<(&SceneState,(NodeId,Transform))> {
        if !self.valid { return None; }
        self.preview.as_ref().map(|(transform,state)|(state,(self.target.id,*transform)))
    }

    /// The caller checks the document revision before using this command.
    /// No-op or invalid final endpoints never create a history record.
    pub(crate) fn candidate(&self) -> Option<(NodeId,Transform)> {
        self.preview().map(|(_,key)|key)
    }

    pub(crate) fn invalidate(&mut self) {
        self.valid = false;
        self.preview = None;
    }
}

fn screen(rect: Rect,p: WorldVec2) -> Pos2 {
    rect.min+Vec2::new(p.x() as f32,p.y() as f32)
}

fn color(axis: GizmoAxis) -> egui::Color32 {
    match axis { GizmoAxis::X => theme::AXIS_X, GizmoAxis::Y => theme::AXIS_YZ, GizmoAxis::Z => theme::AXIS_Z }
}

/// Use the projected skeleton for drawing and hit detection. Arrowheads
/// and labels are visual affordances around the existing segment endpoints.
pub(crate) fn paint(painter: &egui::Painter,rect: Rect,gizmo:&ProjectedGizmo,active:Option<GizmoHandle>) {
    let highlight = theme::SELECTION_PREVIEW_HIGHLIGHT;
    for quad in gizmo.planes() {
        let handle = GizmoHandle::Plane(quad.plane);
        let points = quad.corners.map(|p|screen(rect,p.position()));
        let ink = if active == Some(handle) { highlight } else { color(quad.plane.normal_axis()) };
        let fill = ink.gamma_multiply(if active == Some(handle) {0.35} else {0.12});
        painter.add(egui::Shape::convex_polygon(points.to_vec(),fill,Stroke::new(theme::SELECTION_SAMPLE_STROKE,ink)));
    }
    for line in gizmo.segments() {
        let GizmoHandle::Axis(axis) = line.handle else { continue; };
        let a = screen(rect,line.segment.start.position());
        let b = screen(rect,line.segment.end.position());
        let ink = if active == Some(line.handle) { highlight } else { color(axis) };
        let stroke = Stroke::new(theme::SELECTION_SAMPLE_STROKE,ink);
        painter.line_segment([a,b],stroke);
        let edge = b-a;
        let length = edge.length();
        if length >= 8.0 {
            let unit = edge/length;
            let normal = Vec2::new(-unit.y,unit.x);
            painter.add(egui::Shape::convex_polygon(vec![b,b-unit*8.0+normal*4.0,b-unit*8.0-normal*4.0],ink,Stroke::NONE));
            let label = match axis { GizmoAxis::X => "X", GizmoAxis::Y => "Y", GizmoAxis::Z => "Z" };
            painter.text(b+unit*8.0,egui::Align2::CENTER_CENTER,label,egui::FontId::proportional(theme::SMALL_TEXT_SIZE),ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SceneAdapter;
    use maxcraft_core::Quaternion;
    use maxcraft_geometry::PrimitiveKind;
    use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
    use maxcraft_viewport::{Camera,Projection,ViewportSize};

    fn v(x:f64,y:f64,z:f64) -> Vec3 { Vec3::new(x,y,z).unwrap() }
    fn p(x:f64,y:f64) -> WorldVec2 { WorldVec2::new(x,y).unwrap() }
    fn create(scene:&mut SceneAdapter,name:&str,transform:Transform) -> NodeId {
        let SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreatePrimitive {
            name,transform,params:PrimitiveKind::Box.default_params(),
        }).unwrap() else { panic!("primitive"); };
        id
    }
    fn select(scene:&mut SceneAdapter,ids:&[NodeId]) {
        scene.execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids}).unwrap();
    }
    fn view() -> ViewProjection {
        Camera::look_at(v(0.,0.,10.),Vec3::ZERO,Vec3::Y,Projection::Orthographic {height:10.},0.1,100.).unwrap()
            .prepare(ViewportSize::new(600.,400.).unwrap()).unwrap()
    }

    #[test]
    fn real_move_target_requires_one_geometry_and_allows_locked_selection() {
        let mut scene = SceneAdapter::initial();
        assert!(Target::from_scene(scene.state()).unwrap().is_none());
        let a=create(&mut scene,"A",Transform::IDENTITY);
        let b=create(&mut scene,"B",Transform::IDENTITY);
        select(&mut scene,&[a,b]);
        assert!(Target::from_scene(scene.state()).unwrap().is_none());
        select(&mut scene,&[a]);
        scene.execute(SceneCommand::SetSelectionLocked {locked:true}).unwrap();
        assert_eq!(Target::from_scene(scene.state()).unwrap().unwrap().id,a);
    }

    #[test]
    fn real_move_world_delta_converts_through_parent_and_preserves_trs() {
        let mut scene=SceneAdapter::initial();
        let parent=create(&mut scene,"Parent",Transform::new(v(2.,3.,4.),Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),v(2.,3.,4.)));
        let old=Transform::new(v(1.,2.,3.),Quaternion::from_axis_angle(Vec3::X,0.2).unwrap(),v(2.,1.,3.));
        let child=create(&mut scene,"Child",old);
        scene.execute(SceneCommand::SetParent {id:child,parent:Some(parent)}).unwrap();
        select(&mut scene,&[child]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let next=target.translated(v(6.,4.,8.)).unwrap();
        let expected=v(3.,0.,5.);
        assert!(next.translation().distance(expected).unwrap()<1e-10);
        assert_eq!(next.rotation(),old.rotation());
        assert_eq!(next.scale(),old.scale());
        let preview=scene.state().preview_node_transform(child,next).unwrap();
        let before=scene.state().world_matrix(child).unwrap().transform_point(Vec3::ZERO).unwrap();
        let after=preview.world_matrix(child).unwrap().transform_point(Vec3::ZERO).unwrap();
        assert!(after.try_sub(before).unwrap().distance(v(6.,4.,8.)).unwrap()<1e-10);
        assert_eq!(scene.state().node(child).unwrap().local_transform(),old);
    }

    #[test]
    fn real_move_preview_inherits_parent_translation_and_rejects_singular_parent() {
        let mut scene=SceneAdapter::initial();
        let parent=create(&mut scene,"Parent",Transform::IDENTITY);
        let child=create(&mut scene,"Child",Transform::new(v(1.,2.,3.),Quaternion::IDENTITY,Vec3::ONE));
        scene.execute(SceneCommand::SetParent {id:child,parent:Some(parent)}).unwrap();
        select(&mut scene,&[parent]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let next=target.translated(v(2.,3.,4.)).unwrap();
        let preview=scene.state().preview_node_transform(parent,next).unwrap();
        assert_eq!(preview.world_matrix(child).unwrap().transform_point(Vec3::ZERO).unwrap(),v(3.,5.,7.));
        assert_eq!(scene.state().world_matrix(child).unwrap().transform_point(Vec3::ZERO).unwrap(),v(1.,2.,3.));
        scene.execute(SceneCommand::SetNodeTransform {
            id:parent,transform:Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(0.,1.,1.)),
        }).unwrap();
        select(&mut scene,&[child]);
        assert!(Target::from_scene(scene.state()).is_err());
    }

    #[test]
    fn real_move_preview_is_absolute_read_only_and_returns_to_noop() {
        let mut scene=SceneAdapter::initial();
        let id=create(&mut scene,"Box",Transform::IDENTITY);
        select(&mut scene,&[id]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let mut drag=Drag::new(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(330.,200.)).unwrap().unwrap();
        let baseline=scene.state().clone();
        let revision=scene.revision();
        drag.update(scene.state(),p(370.,180.)).unwrap();
        let (preview,(_,next))=drag.preview().unwrap();
        assert!(next.translation().distance(Vec3::X).unwrap()<1e-10);
        assert_eq!(preview.node(id).unwrap().local_transform(),next);
        drag.update(scene.state(),p(410.,160.)).unwrap();
        assert!(drag.candidate().unwrap().1.translation().distance(v(2.,0.,0.)).unwrap()<1e-10);
        drag.update(scene.state(),p(330.,200.)).unwrap();
        assert!(drag.candidate().is_none());
        assert_eq!(scene.state(),&baseline);
        assert_eq!(scene.revision(),revision);
        drag.update(scene.state(),p(370.,200.)).unwrap();
        drag.invalidate();
        assert!(drag.preview().is_none());
    }
}
