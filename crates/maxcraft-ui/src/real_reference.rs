//! Real object coordinate orientations. The independent real_center module
//! resolves the transform origin after the basis is selected.
use maxcraft_core::{NodeId,Quaternion,Vec3};
use maxcraft_scene::SceneState;
use maxcraft_viewport::{GizmoFrame,GizmoMode,ViewProjection,ViewportError,ViewportResult};
use crate::{viewport_controls::ViewKind,viewport_reference::Settings};

pub(crate) const PICK:usize=8;

/// Document-session-only references. IDs are not persisted in workspace
/// settings: a fresh document may allocate the same numeric IDs.
#[derive(Default)]
pub(crate) struct PickHistory {
    recent:Vec<NodeId>,
    slots:[Option<NodeId>;3],
    session:Option<std::sync::Arc<()>>,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum PickRequest { New, Recent(NodeId) }

/// A detached menu model: rendering the toolbar cannot modify the scene.
#[derive(Default)]
pub(crate) struct PickMenu {
    pub(crate) active:Option<(NodeId,String)>,
    pub(crate) recent:Vec<(NodeId,String)>,
    pub(crate) request:Option<PickRequest>,
}

impl PickHistory {
    /// Bind on first use. A replacement adapter invalidates every cached
    /// identity, even when its numeric SceneId and NodeIds match.
    pub(crate) fn sync_session(&mut self,session:&std::sync::Arc<()>)->bool {
        let changed=self.session.as_ref().is_some_and(|previous|!std::sync::Arc::ptr_eq(previous,session));
        if changed {
            self.recent.clear();
            self.slots.fill(None);
        }
        if self.session.as_ref().is_none_or(|previous|!std::sync::Arc::ptr_eq(previous,session)) {
            self.session=Some(session.clone());
        }
        changed
    }

    pub(crate) fn reference(&self,slot:usize)->Option<NodeId> {self.slots[slot]}

    pub(crate) fn contains_recent(&self,id:NodeId)->bool {self.recent.contains(&id)}

    pub(crate) fn slots(&self)->[Option<NodeId>;3] {self.slots}

    pub(crate) fn restore_slots(&mut self,slots:[Option<NodeId>;3]) {self.slots=slots;}

    pub(crate) fn synchronize(&mut self,slot:usize) {
        let picked=self.slots[slot];
        self.slots.fill(picked);
    }

    /// Keep a bounded MRU list by identity. Missing nodes are retained
    /// inside the four-entry capacity, but never exposed as valid items.
    /// Undo can restore the very same identity; the allocator never reuses it.
    pub(crate) fn choose(&mut self,scene:&SceneState,id:NodeId,slot:usize,constant:bool)->bool {
        if scene.node(id).is_none() {return false;}
        self.recent.retain(|&other|other!=id);
        self.recent.insert(0,id);
        self.recent.truncate(4);
        self.slots[slot]=Some(id);
        if constant {self.synchronize(slot);}
        true
    }

    fn label(scene:&SceneState,id:NodeId)->Option<(NodeId,String)> {
        let node=scene.node(id)?;
        let name=node.name();
        let duplicate=scene.nodes().filter(|other|other.name()==name).take(2).count()>1;
        Some((id,if duplicate {format!("{name} (#{})",id.get())} else {name.to_owned()}))
    }

    pub(crate) fn menu(&self,scene:&SceneState,active:Option<NodeId>)->PickMenu {
        PickMenu {
            active:active.and_then(|id|Self::label(scene,id)),
            recent:self.recent.iter().filter_map(|&id|Self::label(scene,id)).collect(),
            request:None,
        }
    }
}

/// Compose the hierarchy's rotations without incorporating scale or shear.
/// The transform solvers still validate the full parent matrix separately.
fn orientation(scene:&SceneState,id:Option<NodeId>) -> ViewportResult<Quaternion> {
    match id {
        Some(id) => scene.world_orientation(id).map_err(|_| ViewportError::CoordinateRange),
        None => Ok(Quaternion::IDENTITY),
    }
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
            let parent=scene.parent_orientation(id).map_err(|_| ViewportError::CoordinateRange)?;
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


/// Resolve a common signed axis frame only after every independent selected
/// root has supplied an equivalent orientation. Selected descendants inherit
/// their root's transformation; they do not get a second independent frame.
/// Gimbal rotation may have nonorthogonal axes: compare the three labeled
/// directions, rather than trying to recover an orthogonal quaternion.
pub(crate) fn resolve_selection(
    scene: &SceneState, pivot: Vec3, mode: GizmoMode,
    source: (usize, Settings, Option<NodeId>), camera: (ViewKind, ViewProjection),
) -> ViewportResult<Option<GizmoFrame>> {
    let roots = scene.selected_transform_roots().map_err(|_| ViewportError::CoordinateRange)?;
    let Some((&first, remaining)) = roots.split_first() else { return Ok(None); };
    let Some(common) = resolve(scene,first,pivot,mode,source,camera)? else {return Ok(None);};
    let index = if source.1.use_pivot { 7 } else {source.0};
    // The remaining reference systems do not depend on the target node.
    if !matches!(index, 3..=5) {return Ok(Some(common));}
    for &id in remaining {
        let Some(frame) = resolve(scene,id,pivot,mode,source,camera)? else {return Ok(None);};
        for axis in maxcraft_viewport::GizmoAxis::ALL {
            if frame.axis(axis).distance(common.axis(axis))? > 1e-8 {
                return Ok(None);
            }
        }
    }
    Ok(Some(common))
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::Transform;
    use maxcraft_scene::{SceneCommand,SceneCommandOutcome};

    fn create(scene:&mut crate::SceneAdapter,name:&str)->NodeId {
        let SceneCommandOutcome::NodeCreated(id)=scene.execute(SceneCommand::CreatePrimitive {
            name,transform:Transform::IDENTITY,params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
        }).unwrap() else {panic!("box");};
        id
    }

    #[test]
    fn f9c_recent_limit_order_dedup_and_eviction() {
        let mut scene=crate::SceneAdapter::initial();
        let mut history=PickHistory::default();
        let ids=["A","B","C","D","E"].map(|name|create(&mut scene,name));
        for id in ids {assert!(history.choose(scene.state(),id,0,false));}
        let recent=|history:&PickHistory|history.menu(scene.state(),None).recent.into_iter().map(|(id,_)|id).collect::<Vec<_>>();
        assert_eq!(recent(&history),vec![ids[4],ids[3],ids[2],ids[1]]);
        assert!(history.choose(scene.state(),ids[2],0,false));
        assert_eq!(recent(&history),vec![ids[2],ids[4],ids[3],ids[1]]);
        assert!(history.choose(scene.state(),ids[2],0,false));
        assert_eq!(recent(&history),vec![ids[2],ids[4],ids[3],ids[1]]);
        assert_eq!(history.reference(0),Some(ids[2]));
        assert!(!history.choose(scene.state(),NodeId::from_raw(999).unwrap(),0,false));
        assert_eq!(recent(&history),vec![ids[2],ids[4],ids[3],ids[1]]);
    }

    #[test]
    fn f9c_labels_track_rename_delete_undo_redo_and_duplicate_names() {
        let mut scene=crate::SceneAdapter::initial();
        let mut history=PickHistory::default();
        let a=create(&mut scene,"A");
        let b=create(&mut scene,"B");
        assert!(history.choose(scene.state(),a,0,false));
        assert!(history.choose(scene.state(),b,0,false));
        scene.execute(SceneCommand::RenameNode {id:a,name:"B"}).unwrap();
        let menu=history.menu(scene.state(),Some(a));
        assert_eq!(menu.active,Some((a,format!("B (#{})",a.get()))));
        assert_eq!(menu.recent[0],(b,format!("B (#{})",b.get())));
        scene.execute(SceneCommand::RemoveNode {id:a}).unwrap();
        let menu=history.menu(scene.state(),Some(a));
        assert!(menu.active.is_none());
        assert_eq!(menu.recent,vec![(b,"B".to_owned())]);
        assert!(!history.choose(scene.state(),a,0,false));
        scene.undo();
        assert_eq!(history.menu(scene.state(),Some(a)).active,Some((a,format!("B (#{})",a.get()))));
        scene.undo();
        assert_eq!(history.menu(scene.state(),Some(a)).active,Some((a,"A".to_owned())));
        scene.redo();
        scene.redo();
        assert!(history.menu(scene.state(),Some(a)).active.is_none());
        let c=create(&mut scene,"A");
        assert_ne!(a,c);
        assert!(history.menu(scene.state(),Some(a)).active.is_none());
    }

    #[test]
    fn f9c_independent_slots_and_constant_share_identity() {
        let mut scene=crate::SceneAdapter::initial();
        let [a,b,c]=["A","B","C"].map(|name|create(&mut scene,name));
        let mut history=PickHistory::default();
        for (slot,id) in [a,b,c].into_iter().enumerate() {
            assert!(history.choose(scene.state(),id,slot,false));
            assert_eq!(history.reference(slot),Some(id));
        }
        history.synchronize(1);
        assert_eq!(history.slots,[Some(b);3]);
        assert!(history.choose(scene.state(),a,2,true));
        assert_eq!(history.slots,[Some(a);3]);
        assert!(history.choose(scene.state(),c,0,false));
        assert_eq!(history.slots,[Some(c),Some(a),Some(a)]);
    }
}
