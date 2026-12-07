//! Real transform manipulators: immutable target, frozen press geometry and
//! detached candidate scene. No egui history or incremental mutation.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_core::{Bounds, Matrix4, NodeId, Quaternion, Transform, Vec2 as WorldVec2, Vec3};
use crate::viewport_rotate::{Rotation,reduced_angle};
use crate::viewport_scale::{ScaleDrag,ScaleSpec};
use maxcraft_scene::{PivotEdit,RootTransform,SceneState};
use maxcraft_viewport::{axis_delta, plane_delta, project_gizmo, project_scale_feedback, GizmoAxis, GizmoFrame, GizmoHandle, GizmoMode, ProjectedGizmo, ViewProjection, ViewportError, ViewportResult};
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Target {
    pub(crate) id: NodeId,
    original: Transform,
    parent_inverse: Matrix4,
    object_origin: Vec3,
    frame: GizmoFrame,
    edit: Option<PivotEdit>,
    multiple: bool,
    individual_pivots: bool,
}

impl Target {
    /// F.2 supports a single eligible real geometry node. Selection lock
    /// protects membership, not transformation of the locked selection.
    pub(crate) fn from_scene(scene: &SceneState) -> ViewportResult<Option<Self>> {
        if scene.selection_count() != 1 { return Ok(None); }
        let Some(id) = scene.selected_nodes().next() else { return Ok(None); };
        Self::from_id(scene,id)
    }

    fn from_id(scene:&SceneState,id:NodeId) -> ViewportResult<Option<Self>> {
        let node = scene.node(id).ok_or(ViewportError::CoordinateRange)?;
        if node.geometry().is_none() || !scene.is_selectable(id).map_err(|_| ViewportError::CoordinateRange)? {
            return Ok(None);
        }
        let parent_inverse = scene.parent_matrix(id).map_err(|_| ViewportError::CoordinateRange)?.inverse()?;
        let pivot = scene.world_matrix(id).map_err(|_| ViewportError::CoordinateRange)?.transform_point(Vec3::ZERO)?;
        Ok(Some(Self { id, original: node.local_transform(), parent_inverse, object_origin: pivot, frame: GizmoFrame::world(pivot), edit: None, multiple: false, individual_pivots: false }))
    }

    /// Multi-selection Move has one common frame at the world bounds
    /// midpoint. The representative ID is only a stable frame/cache token;
    /// the scene engine applies the displacement to the entire selected forest.
    pub(crate) fn for_mode(scene: &SceneState, mode: GizmoMode) -> ViewportResult<Option<Self>> {
        if scene.selection_count() <= 1 {
            return Self::from_scene(scene);
        }
        if mode == GizmoMode::Rotate && !scene.selection_rotation_supported().map_err(|_| ViewportError::CoordinateRange)? {
            return Ok(None);
        }
        let roots = scene.selected_transform_roots().map_err(|_| ViewportError::CoordinateRange)?;
        let Some(&id) = roots.first() else { return Ok(None); };
        // Preflight every independent parent frame before advertising handles.
        for root in roots {
            scene.parent_matrix(root).map_err(|_| ViewportError::CoordinateRange)?.inverse()?;
        }
        let mut bounds: Option<Bounds> = None;
        for selected in scene.selected_nodes() {
            let b = scene.world_bounds(selected).map_err(|_| ViewportError::CoordinateRange)?
                .ok_or(ViewportError::CoordinateRange)?;
            bounds = Some(bounds.map_or(b, |current| current.union(b)));
        }
        let pivot = bounds.ok_or(ViewportError::CoordinateRange)?.center()?;
        Ok(Some(Self {
            id, original: Transform::IDENTITY, parent_inverse: Matrix4::IDENTITY,
            object_origin: pivot, frame: GizmoFrame::world(pivot), edit: None, multiple: true, individual_pivots: false,
        }))
    }

    /// Keep the established shared gizmo when the reference and center
    /// coincide. Otherwise resolve every independent root, with no arbitrary
    /// first-object frame. A shared Selection Center is still the bounds
    /// midpoint; Local and Gimbal Rotate use each root's own pivot.
    pub(crate) fn group(scene:&SceneState,mode:GizmoMode,edit:Option<PivotEdit>,
        source:(usize,crate::viewport_reference::Settings,Option<NodeId>),
        camera:(crate::viewport_controls::ViewKind,ViewProjection),center:usize) -> ViewportResult<Vec<Self>> {
        let Some(base)=Self::for_mode(scene,mode)? else {return Ok(Vec::new());};
        let base=base.with_edit(edit);
        let shared=match base.with_reference(scene,mode,source,camera)? {
            Some(target)=>target.with_center(scene,mode,center,source)?,
            None=>None,
        };
        if let Some(target)=shared {return Ok(vec![target]);}
        let reference=if source.1.use_pivot {7} else {source.0};
        if !base.multiple || edit.is_some() || !matches!(reference,3..=5) {
            return Ok(Vec::new());
        }
        let mut targets=Vec::new();
        for id in scene.selected_transform_roots().map_err(|_|ViewportError::CoordinateRange)? {
            let Some(target)=Self::from_id(scene,id)? else {return Ok(Vec::new());};
            let Some(mut target)=target.with_reference(scene,mode,source,camera)? else {return Ok(Vec::new());};
            let individual=mode==GizmoMode::Move || reference==4 || (reference==5 && mode==GizmoMode::Rotate) || center==0;
            let pivot=if individual {target.object_origin}
                else if center==1 {base.object_origin}
                else {
                    let Some(pivot)=crate::real_center::resolve(scene,id,mode,center,source)? else {return Ok(Vec::new());};
                    pivot
                };
            target.frame=target.frame.with_pivot(pivot);
            target.individual_pivots=individual;
            targets.push(target);
        }
        Ok(targets)
    }

    /// Direct surface dragging may start on any eligible selected member,
    /// not just on the representative root.
    pub(crate) fn accepts_hit(self, scene: &SceneState, id: NodeId) -> bool {
        if self.multiple {
            scene.is_selected(id) && scene.is_selectable(id).unwrap_or(false)
        } else {
            self.id == id
        }
    }

    /// Special editing modes retain the node's own pivot as their center.
    /// The normal reference orientation is still selectable.
    pub(crate) fn with_edit(self, edit: Option<PivotEdit>) -> Self {
        Self { edit, ..self }
    }

    pub(crate) fn with_reference(self,scene:&SceneState,mode:GizmoMode,
        source:(usize,crate::viewport_reference::Settings,Option<NodeId>),
        camera:(crate::viewport_controls::ViewKind,ViewProjection)) -> ViewportResult<Option<Self>> {
        if self.multiple {
            if self.edit.is_some() {return Ok(None);}
            return Ok(crate::real_reference::resolve_selection(scene,self.frame.pivot(),mode,source,camera)?
                .map(|frame|Self {frame,..self}));
        }
        Ok(crate::real_reference::resolve(scene,self.id,self.frame.pivot(),mode,source,camera)?
            .map(|frame|Self {frame,..self}))
    }

    /// The selected center is independent of the reference orientation.
    pub(crate) fn with_center(
        self, scene: &SceneState, mode: GizmoMode, center: usize,
        source: (usize, crate::viewport_reference::Settings, Option<NodeId>),
    ) -> ViewportResult<Option<Self>> {
        if self.multiple && mode != GizmoMode::Move {
            // Like single-target Local, independent roots use their own
            // pivots regardless of the center selector. Gimbal Rotate also
            // keeps local origins fixed. The shared ring is a gesture anchor.
            let reference = if source.1.use_pivot {7} else {source.0};
            if reference == 4 || (reference == 5 && mode == GizmoMode::Rotate) {
                return Ok(Some(Self {frame:self.frame.with_pivot(self.object_origin),individual_pivots:true,..self}));
            }
            let (pivot,individual_pivots) = match center {
                0 => (self.object_origin,true),
                1 => (self.object_origin,false),
                crate::real_center::COORDINATE_CENTER => {
                    let Some(pivot) = crate::real_center::selection_coordinate_center(scene,mode,source)? else {return Ok(None);};
                    (pivot,false)
                }
                _ => return Ok(None),
            };
            return Ok(Some(Self {frame:self.frame.with_pivot(pivot),individual_pivots,..self}));
        }
        if self.multiple || self.edit.is_some() {
            return Ok(Some(Self { frame: self.frame.with_pivot(self.object_origin), ..self }));
        }
        Ok(crate::real_center::resolve(scene, self.id, mode, center, source)?
            .map(|pivot| Self { frame: self.frame.with_pivot(pivot), ..self }))
    }

    /// Keep a captured orientation; Rotate and Scale also keep the
    /// captured center fixed even when the object orbits around it.
    pub(crate) fn with_frozen_frame(self, frame: GizmoFrame, mode: GizmoMode) -> Self {
        let frame = if mode == GizmoMode::Move { frame.with_pivot(self.object_origin) } else { frame };
        Self { frame, ..self }
    }

    /// A world rotation remains a local TRS with unchanged scale only
    /// under a proper similarity parent. Reject shear/nonuniform scale
    /// and reflections rather than silently distorting the geometry.
    fn rotation_supported(self) -> ViewportResult<bool> {
        let basis = [Vec3::X,Vec3::Y,Vec3::Z].map(|axis| self.parent_inverse.transform_direction(axis));
        let [x,y,z] = basis;
        let (x,y,z) = (x?,y?,z?);
        let (a,b,c) = (x.length()?,y.length()?,z.length()?);
        let max = a.max(b).max(c);
        if max <= 0.0 || (a/max-b/max).abs()>1e-8 || (a/max-c/max).abs()>1e-8 {
            return Ok(false);
        }
        let (x,y,z) = (x.normalized()?,y.normalized()?,z.normalized()?);
        Ok(x.dot(y)?.abs()<=1e-8 && x.dot(z)?.abs()<=1e-8
            && y.dot(z)?.abs()<=1e-8 && x.cross(y)?.distance(z)?<=1e-8)
    }

    pub(crate) fn project(self, view: ViewProjection, mode: GizmoMode, pixels: f64) -> ViewportResult<Option<ProjectedGizmo>> {
        if (self.multiple && (mode == GizmoMode::Scale || self.edit.is_some()))
            || (mode == GizmoMode::Rotate && !self.rotation_supported()?)
            || (mode == GizmoMode::Move && self.edit == Some(PivotEdit::HierarchyOnly))
            || (mode == GizmoMode::Scale && self.edit == Some(PivotEdit::PivotOnly))
        { return Ok(None); }
        project_gizmo(view,self.frame,mode,pixels)
    }

    /// Unscaled object basis in world space, including its ancestors.
    /// World diagonal scaling is expressible without changing orientation
    /// only when each column belongs to a single factor eigenspace.
    fn scale_basis(self) -> ViewportResult<[Vec3;3]> {
        let parent = self.parent_inverse.inverse()?;
        let basis = [Vec3::X,Vec3::Y,Vec3::Z].map(|axis| {
            parent.transform_direction(self.original.rotation().rotate(axis)?)
        });
        let [x,y,z] = basis;
        let reference=GizmoAxis::ALL.map(|axis|self.frame.axis(axis));
        // Express each unscaled local column in the selected orthonormal
        // reference frame before the eigenspace compatibility test.
        let components=|v:Vec3| -> ViewportResult<Vec3> {
            Ok(Vec3::new(v.dot(reference[0])?,v.dot(reference[1])?,v.dot(reference[2])?)?)
        };
        Ok([components(x?)?,components(y?)?,components(z?)?])
    }

    pub(crate) fn project_scale(self,view:ViewProjection,pixels:f64,squash:bool) -> ViewportResult<Option<ProjectedGizmo>> {
        self.project_scale_feedback(view,pixels,squash,[1.0;3])
    }

    pub(crate) fn project_scale_feedback(self,view:ViewProjection,pixels:f64,squash:bool,factors:[f64;3]) -> ViewportResult<Option<ProjectedGizmo>> {
        if self.multiple || self.edit == Some(PivotEdit::PivotOnly) || self.original.scale().to_array().contains(&0.0) {return Ok(None);}
        let basis=self.scale_basis()?;
        let Some(mut gizmo)=project_scale_feedback(view,self.frame,pixels,factors)? else {return Ok(None);};
        gizmo.retain_handles(|handle|ScaleSpec::new(handle,squash,basis).ok().flatten().is_some());
        if gizmo.uniform_center().is_none() && gizmo.segments().is_empty() && gizmo.planes().is_empty() {
            return Ok(None);
        }
        Ok(Some(gizmo))
    }

    /// Multi-selection handles must be representable by every independent
    /// root. Use a representative factor of two to check the eigenspaces.
    pub(crate) fn project_scale_for_scene(self,scene:&SceneState,view:ViewProjection,pixels:f64,squash:bool,factors:[f64;3]) -> ViewportResult<Option<ProjectedGizmo>> {
        if !self.multiple {
            return if factors==[1.0;3] {self.project_scale(view,pixels,squash)}
                else {self.project_scale_feedback(view,pixels,squash,factors)};
        }
        if self.edit.is_some() {return Ok(None);}
        let axes=GizmoAxis::ALL.map(|axis|self.frame.axis(axis));
        let Some(mut gizmo)=project_scale_feedback(view,self.frame,pixels,factors)? else {return Ok(None);};
        gizmo.retain_handles(|handle| {
            let Some(spec)=ScaleSpec::new(handle,squash,[Vec3::X,Vec3::Y,Vec3::Z]).ok().flatten() else {return false;};
            let Ok(test)=spec.world_factors(2.0) else {return false;};
            scene.selection_scale_supported(axes,test).unwrap_or(false)
        });
        if gizmo.uniform_center().is_none() && gizmo.segments().is_empty() && gizmo.planes().is_empty() {
            return Ok(None);
        }
        Ok(Some(gizmo))
    }

    fn rotated(self, axis: GizmoAxis, angle: f64) -> ViewportResult<Transform> {
        if !self.rotation_supported()? { return Err(ViewportError::CoordinateRange); }
        let angle = reduced_angle(angle);
        if angle == 0.0 { return Ok(self.original); }
        let local = self.parent_inverse.transform_direction(self.frame.axis(axis))?.normalized()?;
        let delta = Quaternion::from_axis_angle(local,angle)?;
        // A proper-similarity parent guarantees that the quaternion
        // change implements the requested world rotation. Translate the
        // object origin along its orbit about the selected center.
        let translation = if self.object_origin == self.frame.pivot() {
            self.original.translation()
        } else {
            let offset = self.object_origin.try_sub(self.frame.pivot())?;
            let world_rotation = Quaternion::from_axis_angle(self.frame.axis(axis), angle)?;
            let displacement = world_rotation.rotate(offset)?.try_sub(offset)?;
            self.translation_after(displacement)?
        };
        let transform = Transform::new(translation,delta.try_mul(self.original.rotation())?,self.original.scale());
        transform.to_matrix()?;
        Ok(transform)
    }

    fn translation_after(self, displacement: Vec3) -> ViewportResult<Vec3> {
        Ok(self.original.translation().try_add(self.parent_inverse.transform_direction(displacement)?)?)
    }

    /// Keep the selected center fixed under the same world scaling
    /// applied to the object's compatible local scale components.
    fn scale_about_center(self, scaled: Transform, factors: [f64;3]) -> ViewportResult<Transform> {
        if factors == [1.0;3] || self.object_origin == self.frame.pivot() {
            return Ok(scaled);
        }
        let offset = self.object_origin.try_sub(self.frame.pivot())?;
        let mut displacement = Vec3::ZERO;
        for (axis, factor) in GizmoAxis::ALL.into_iter().zip(factors) {
            let direction = self.frame.axis(axis);
            let amount = offset.dot(direction)? * (factor - 1.0);
            displacement = displacement.try_add(direction.try_scale(amount)?)?;
        }
        let transform = Transform::new(self.translation_after(displacement)?, scaled.rotation(), scaled.scale());
        transform.to_matrix()?;
        Ok(transform)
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

/// Project each available gizmo; intersect mathematical scale compatibility
/// across the entire group, not just roots visible in this camera.
pub(crate) fn project_group(targets:&[Target],scene:&SceneState,view:ViewProjection,mode:GizmoMode,
    pixels:f64,squash:bool,factors:[f64;3]) -> Vec<(Target,ProjectedGizmo)> {
    // Precompute the intersection once instead of repeating it for
    // every projected root. Offscreen roots participate equally.
    let compatible=if targets.len()>1 && mode==GizmoMode::Scale {
        let handles=[
            GizmoHandle::Axis(GizmoAxis::X),GizmoHandle::Axis(GizmoAxis::Y),GizmoHandle::Axis(GizmoAxis::Z),
            GizmoHandle::Plane(maxcraft_viewport::GizmoPlane::XY),
            GizmoHandle::Plane(maxcraft_viewport::GizmoPlane::XZ),
            GizmoHandle::Plane(maxcraft_viewport::GizmoPlane::YZ),GizmoHandle::Uniform,
        ];
        let mut compatible=handles.to_vec();
        for member in targets {
            if member.original.scale().to_array().contains(&0.0) {
                compatible.clear();
                break;
            }
            let Ok(basis)=member.scale_basis() else {
                compatible.clear();
                break;
            };
            // The basis is independent of the handle. Compute it once
            // per root, then intersect the remaining compatible handles.
            compatible.retain(|&handle|ScaleSpec::new(handle,squash,basis).ok().flatten().is_some());
            if compatible.is_empty() {break;}
        }
        Some(compatible)
    } else {None};
    let mut result=Vec::new();
    for &target in targets {
        let projected=if mode==GizmoMode::Scale {
            target.project_scale_for_scene(scene,view,pixels,squash,factors)
                .ok().flatten().or_else(||target.project_scale_for_scene(scene,view,pixels,squash,[1.;3]).ok().flatten())
        } else {target.project(view,mode,pixels).ok().flatten()};
        let Some(mut gizmo)=projected else {continue;};
        if let Some(compatible)=&compatible {
            gizmo.retain_handles(|handle|compatible.contains(&handle));
            if gizmo.uniform_center().is_none() && gizmo.segments().is_empty() && gizmo.planes().is_empty() {continue;}
        }
        result.push((target,gizmo));
    }
    result
}

/// Nearest projected handle wins; sorted root order breaks exact ties.
pub(crate) fn group_hit(gizmos:&[(Target,ProjectedGizmo)],point:WorldVec2,tolerance:f64) -> Option<(NodeId,GizmoHandle)> {
    gizmos.iter().filter_map(|(target,gizmo)|gizmo.hit_test(point,tolerance).ok().flatten()
        .map(|hit|(target.id,hit))).min_by(|(a,x),(b,y)|x.distance.total_cmp(&y.distance).then_with(||a.cmp(b)))
        .map(|(id,hit)|(id,hit.handle))
}

/// Resolve a selected descendant's direct surface gesture to its root.
pub(crate) fn group_surface(gizmos:&[(Target,ProjectedGizmo)],scene:&SceneState,id:NodeId,handle:GizmoHandle) -> Option<(NodeId,GizmoHandle)> {
    if !scene.is_selected(id) || !scene.is_selectable(id).unwrap_or(false) {return None;}
    let ancestors=scene.ancestors(id).ok()?;
    gizmos.iter().find(|(target,gizmo)|(target.accepts_hit(scene,id) || ancestors.contains(&target.id))
        && crate::viewport_constraints::available(gizmo,handle)).map(|(target,_)|(target.id,handle))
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

/// Typed multi-selection Scale release, independent of the cache key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SelectionScale {
    pub(crate) axes: [Vec3;3],
    pub(crate) factors: [f64;3],
    pub(crate) center: Option<Vec3>,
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
    rotation: Option<Rotation>,
    scale: Option<ScaleDrag>,
    root_targets: Vec<Target>,
    root_operations: Vec<(NodeId,RootTransform)>,
}

impl Drag {
    pub(crate) fn new(target: Target,view: ViewProjection,handle: GizmoHandle,start: WorldVec2) -> ViewportResult<Option<Self>> {
        if (target.multiple && target.edit.is_some()) || target.edit == Some(PivotEdit::HierarchyOnly) || delta(view,target,handle,start,start)?.is_none() { return Ok(None); }
        Ok(Some(Self { target,view,start,handle,preview:None,valid:true,rotation:None,scale:None,root_targets:Vec::new(),root_operations:Vec::new() }))
    }

    pub(crate) fn new_rotation(target: Target,view: ViewProjection,handle: GizmoHandle,start: WorldVec2,
        gizmo: &ProjectedGizmo,pixels: f64) -> ViewportResult<Option<Self>> {
        let GizmoHandle::Ring(axis) = handle else { return Ok(None); };
        if (target.multiple && target.edit.is_some()) || !target.rotation_supported()? { return Ok(None); }
        let Some(rotation) = Rotation::new(view,target.frame,axis,start,gizmo,pixels)? else { return Ok(None); };
        Ok(Some(Self {target,view,start,handle,preview:None,valid:true,rotation:Some(rotation),scale:None,root_targets:Vec::new(),root_operations:Vec::new()}))
    }

    pub(crate) fn new_scale(target:Target,view:ViewProjection,handle:GizmoHandle,start:WorldVec2,
        gizmo:&ProjectedGizmo,pixels:f64,squash:bool) -> ViewportResult<Option<Self>> {
        if (target.multiple && target.edit.is_some()) || target.edit == Some(PivotEdit::PivotOnly) || target.original.scale().to_array().contains(&0.0) {return Ok(None);}
        // The shared gizmo has already been filtered against every root.
        let basis=if target.multiple {
            if !crate::viewport_constraints::available(gizmo,handle) {return Ok(None);}
            [Vec3::X,Vec3::Y,Vec3::Z]
        } else {target.scale_basis()?};
        let Some(spec)=ScaleSpec::new(handle,squash,basis)? else {return Ok(None);};
        let Some(scale)=ScaleDrag::new(spec,handle,view,target.frame,start,gizmo,pixels)? else {return Ok(None);};
        Ok(Some(Self {target,view,start,handle,preview:None,valid:true,rotation:None,scale:Some(scale),root_targets:Vec::new(),root_operations:Vec::new()}))
    }

    /// Keep all independent root frames from the physical press. The
    /// initiating gizmo solves one scalar angle, scale or local displacement.
    pub(crate) fn with_group(mut self,targets:Vec<Target>) -> Self {
        if targets.len()>1 {self.root_targets=targets;}
        self
    }

    pub(crate) fn target_id(&self) -> NodeId {self.target.id}

    pub(crate) fn group_targets(&self,visible:&SceneState,mode:GizmoMode) -> Vec<Target> {
        self.root_targets.iter().copied().map(|mut target| {
            if mode==GizmoMode::Move {
                let pivot=visible.world_matrix(target.id).and_then(|m|m.transform_point(Vec3::ZERO).map_err(maxcraft_scene::SceneError::Math));
                target.frame=target.frame.with_pivot(pivot.unwrap_or(target.frame.pivot()));
            }
            target
        }).collect()
    }

    pub(crate) fn root_operations(&self) -> Option<&[(NodeId,RootTransform)]> {
        self.preview()?;
        (!self.root_operations.is_empty()).then_some(self.root_operations.as_slice())
    }

    fn update_group(&mut self,scene:&SceneState,end:WorldVec2) -> ViewportResult<()> {
        self.root_operations.clear();
        // Keep a cache token for the exact initiating gesture. Root frames
        // are frozen and the workspace clears caches at gesture capture.
        let (key,operations)=if let Some(scale)=&mut self.scale {
            if scale.sample(end)?.is_none() {self.preview=None;return Ok(());}
            let factors=scale.factors().ok_or(ViewportError::CoordinateRange)?;
            let ops=self.root_targets.iter().map(|t|(t.id,RootTransform::Scale {
                axes:GizmoAxis::ALL.map(|axis|t.frame.axis(axis)),factors,
                center:(!t.individual_pivots).then_some(t.frame.pivot()),
            })).collect::<Vec<_>>();
            (Transform::new(Vec3::ZERO,Quaternion::IDENTITY,Vec3::from_array(factors)?),ops)
        } else if let Some(rotation)=&mut self.rotation {
            let Some(angle)=rotation.sample(end)? else {self.preview=None;return Ok(());};
            let angle=reduced_angle(angle);
            let GizmoHandle::Ring(axis)=self.handle else {return Err(ViewportError::CoordinateRange);};
            let ops=self.root_targets.iter().map(|t|(t.id,RootTransform::Rotate {
                axis:t.frame.axis(axis),radians:angle,center:(!t.individual_pivots).then_some(t.frame.pivot()),
            })).collect::<Vec<_>>();
            (Transform::new(Vec3::new(angle,0.,0.)?,Quaternion::IDENTITY,Vec3::ONE),ops)
        } else {
            let Some(world)=delta(self.view,self.target,self.handle,self.start,end)? else {self.preview=None;return Ok(());};
            // Project only onto the captured labeled axis/plane, keeping
            // inactive components exactly zero even under roundoff.
            let mut values=[0.;3];
            for (i,axis) in GizmoAxis::ALL.into_iter().enumerate() {
                let active=match self.handle {
                    GizmoHandle::Axis(a)=>a==axis,
                    GizmoHandle::Plane(plane)=>plane.axes().contains(&axis),
                    _=>false,
                };
                if active {values[i]=world.dot(self.target.frame.axis(axis))?;}
            }
            let components=Vec3::from_array(values)?;
            let mut ops=Vec::with_capacity(self.root_targets.len());
            for target in &self.root_targets {
                let mut displacement=Vec3::ZERO;
                for (axis,component) in GizmoAxis::ALL.into_iter().zip(components.to_array()) {
                    displacement=displacement.try_add(target.frame.axis(axis).try_scale(component)?)?;
                }
                ops.push((target.id,RootTransform::Move {displacement}));
            }
            (Transform::new(components,Quaternion::IDENTITY,Vec3::ONE),ops)
        };
        if self.preview.as_ref().is_none_or(|(previous,_)|*previous!=key) {
            let (state,changes)=scene.preview_root_transforms(&operations).map_err(|_|ViewportError::CoordinateRange)?;
            self.preview=if changes.is_empty() {None} else {Some((key,state))};
        }
        self.root_operations=operations;
        self.valid=true;
        Ok(())
    }

    pub(crate) fn scale_factors(&self) -> Option<[f64;3]> {
        if !self.valid {return None;}
        self.scale.as_ref().and_then(ScaleDrag::factors)
    }

    pub(crate) fn frame(&self) -> GizmoFrame { self.target.frame }

    pub(crate) fn edit(&self) -> Option<PivotEdit> { self.target.edit }

    pub(crate) fn is_rotation(&self) -> bool { self.rotation.is_some() }

    pub(crate) fn angle(&self) -> Option<f64> {
        self.rotation.as_ref().and_then(Rotation::angle)
    }

    /// Consume intermediate rotation samples without rebuilding the scene
    /// for each input event. Only the final sample needs a render snapshot.
    pub(crate) fn sample_rotation(&mut self, end: WorldVec2) -> ViewportResult<()> {
        if let Some(rotation) = &mut self.rotation { let _ = rotation.sample(end)?; }
        Ok(())
    }

    pub(crate) fn update(&mut self, scene: &SceneState, end: WorldVec2) -> ViewportResult<()> {
        self.valid = false;
        if !self.root_targets.is_empty() {return self.update_group(scene,end);}
        if self.target.multiple {
            if let Some(scale) = &mut self.scale {
                if scale.sample(end)?.is_none() {self.preview=None;return Ok(());}
                let factors=scale.factors().ok_or(ViewportError::CoordinateRange)?;
                if factors==[1.0;3] {self.preview=None;self.valid=true;return Ok(());}
                let axes=GizmoAxis::ALL.map(|axis|self.target.frame.axis(axis));
                let center=(!self.target.individual_pivots).then_some(self.target.frame.pivot());
                // Within one gesture the axes and center are frozen. The
                // workspace clears preview caches when a new gesture starts.
                let key=Transform::new(center.unwrap_or(Vec3::ZERO),Quaternion::IDENTITY,Vec3::from_array(factors)?);
                if self.preview.as_ref().is_none_or(|(previous,_)| *previous!=key) {
                    let (state,changes)=scene.preview_selection_scale(axes,factors,center)
                        .map_err(|_|ViewportError::CoordinateRange)?;
                    self.preview=if changes.is_empty() {None} else {Some((key,state))};
                }
                self.valid=true;
                return Ok(());
            }
            if let Some(rotation) = &mut self.rotation {
                let Some(angle) = rotation.sample(end)? else {self.preview=None;return Ok(());};
                let angle = reduced_angle(angle);
                let GizmoHandle::Ring(axis) = self.handle else {return Err(ViewportError::CoordinateRange);};
                if angle == 0.0 {self.preview=None;self.valid=true;return Ok(());}
                let axis = self.target.frame.axis(axis);
                let center = (!self.target.individual_pivots).then_some(self.target.frame.pivot());
                // Encode the rotation and center policy, not one member's
                // local TRS. Individual pivots differ from common zero.
                let key = Transform::new(center.unwrap_or(Vec3::ZERO),Quaternion::from_axis_angle(axis,angle)?,
                    if center.is_some() {Vec3::ONE} else {Vec3::ZERO});
                if self.preview.as_ref().is_none_or(|(previous,_)| *previous != key) {
                    let (state,changes) = scene.preview_selection_rotate(axis,angle,center)
                        .map_err(|_| ViewportError::CoordinateRange)?;
                    self.preview = if changes.is_empty() {None} else {Some((key,state))};
                }
                self.valid=true;
                return Ok(());
            }
            let Some(displacement) = delta(self.view, self.target, self.handle, self.start, end)? else {
                self.preview = None;
                return Ok(());
            };
            // The cache key contains the exact WORLD displacement, not the
            // local TRS of an arbitrary member (which may round to no change).
            // A multi-selection cannot share a revision with a single target.
            let key = Transform::new(displacement, Quaternion::IDENTITY, Vec3::ONE);
            if self.preview.as_ref().is_none_or(|(previous, _)| *previous != key) {
                let (state, changes) = scene.preview_selection_move(displacement)
                    .map_err(|_| ViewportError::CoordinateRange)?;
                self.preview = if changes.is_empty() { None } else { Some((key, state)) };
            }
            self.valid = true;
            return Ok(());
        }
        let next = if let Some(rotation) = &mut self.rotation {
            let Some(angle) = rotation.sample(end)? else { self.preview=None; return Ok(()); };
            let GizmoHandle::Ring(axis) = self.handle else { return Err(ViewportError::CoordinateRange); };
            self.target.rotated(axis,angle)?
        } else if let Some(scale) = &mut self.scale {
            let Some(factor)=scale.sample(end)? else {self.preview=None;return Ok(());};
            let scaled = scale.transform(self.target.original,factor)?;
            let factors = scale.factors().ok_or(ViewportError::CoordinateRange)?;
            self.target.scale_about_center(scaled, factors)?
        } else {
            let Some(displacement) = delta(self.view,self.target,self.handle,self.start,end)? else {
                self.preview = None;
                return Ok(());
            };
            self.target.translated(displacement)?
        };
        if next == self.target.original {
            self.preview = None;
        } else if self.preview.as_ref().is_none_or(|(transform,_)| *transform != next) {
            let state = match self.target.edit {
                Some(edit) => scene.preview_pivot_edit(self.target.id, next, edit),
                None => scene.preview_node_transform(self.target.id, next),
            }.map_err(|_| ViewportError::CoordinateRange)?;
            // Only a hierarchy edit can produce an unchanged snapshot
            // from a changed TRS (e.g. coincident links). Avoid comparing
            // the entire document during every ordinary pointer update.
            self.preview = if self.target.edit == Some(PivotEdit::HierarchyOnly) && state == *scene {
                None
            } else {
                Some((next,state))
            };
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
        if self.target.multiple || !self.root_targets.is_empty() { return None; }
        self.preview().map(|(_,key)|key)
    }

    /// Separate release payload: never interpret a world delta as local TRS.
    pub(crate) fn selection_displacement(&self) -> Option<Vec3> {
        if !self.target.multiple || self.rotation.is_some() || self.scale.is_some() { return None; }
        self.preview().map(|(_, (_, key))| key.translation())
    }

    /// Typed rotation release payload, distinct from the cache token.
    pub(crate) fn selection_rotation(&self) -> Option<(Vec3,f64,Option<Vec3>)> {
        if !self.target.multiple {return None;}
        self.preview()?;
        let GizmoHandle::Ring(axis) = self.handle else {return None;};
        Some((self.target.frame.axis(axis),reduced_angle(self.rotation.as_ref()?.angle()?),
            (!self.target.individual_pivots).then_some(self.target.frame.pivot())))
    }

    pub(crate) fn selection_scale(&self) -> Option<SelectionScale> {
        if !self.target.multiple {return None;}
        self.preview()?;
        Some(SelectionScale {
            axes:GizmoAxis::ALL.map(|axis|self.target.frame.axis(axis)),
            factors:self.scale.as_ref()?.factors()?,
            center:(!self.target.individual_pivots).then_some(self.target.frame.pivot()),
        })
    }

    pub(crate) fn invalidate(&mut self) {
        self.valid = false;
        self.preview = None;
        self.root_operations.clear();
        if let Some(rotation) = &mut self.rotation { rotation.invalidate(); }
        if let Some(scale) = &mut self.scale { scale.invalidate(); }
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
pub(crate) fn paint(painter: &egui::Painter,rect: Rect,gizmo:&ProjectedGizmo,active:Option<GizmoHandle>,angle:Option<f64>,scale:Option<[f64;3]>,mode:GizmoMode) {
    let highlight = theme::SELECTION_PREVIEW_HIGHLIGHT;
    // Draw the highlighted ring last so overlapping projected rings do
    // not obscure the captured axis. Keep the same geometry for picking.
    for selected in [false,true] {
        for line in gizmo.segments() {
            let GizmoHandle::Ring(axis) = line.handle else { continue; };
            if (active == Some(line.handle)) != selected { continue; }
            let ink = if selected {highlight} else {color(axis)};
            painter.line_segment([screen(rect,line.segment.start.position()),screen(rect,line.segment.end.position())],
                Stroke::new(theme::SELECTION_SAMPLE_STROKE,ink));
        }
    }
    let label = if let (Some(GizmoHandle::Ring(axis)),Some(angle)) = (active,angle) {
        let axis = match axis {GizmoAxis::X=>"X",GizmoAxis::Y=>"Y",GizmoAxis::Z=>"Z"};
        Some(format!("{axis}: {:+.1}°",angle.to_degrees()))
    } else {
        scale.map(|[x,y,z]|format!("X: {:.1}%  Y: {:.1}%  Z: {:.1}%",x*100.0,y*100.0,z*100.0))
    };
    if let Some(label) = label {
        let background = theme::VIEW_OVERLAY_BACKING;
        let galley = painter.layout_no_wrap(label,egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::viewport_contrast_ink(background));
        let pad = Vec2::splat(theme::VIEW_MENU_INSET);
        let size = galley.size()+pad*2.0;
        if size.x < rect.width() && size.y < rect.height() {
            let pos = screen(rect,gizmo.pivot().position())+Vec2::new(12.0,12.0);
            let pos = Pos2::new(pos.x.clamp(rect.left(),rect.right()-size.x),pos.y.clamp(rect.top(),rect.bottom()-size.y));
            painter.rect_filled(Rect::from_min_size(pos,size),0.0,background);
            painter.galley(pos+pad,galley,theme::viewport_contrast_ink(background));
        }
    }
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
            if mode == GizmoMode::Scale {
                painter.rect_filled(Rect::from_center_size(b,Vec2::splat(7.0)),0.0,ink);
            } else {
                let normal = Vec2::new(-unit.y,unit.x);
                painter.add(egui::Shape::convex_polygon(vec![b,b-unit*8.0+normal*4.0,b-unit*8.0-normal*4.0],ink,Stroke::NONE));
            }
            let label = match axis { GizmoAxis::X => "X", GizmoAxis::Y => "Y", GizmoAxis::Z => "Z" };
            painter.text(b+unit*8.0,egui::Align2::CENTER_CENTER,label,egui::FontId::proportional(theme::SMALL_TEXT_SIZE),ink);
        }
    }
    if let Some(center)=gizmo.uniform_center() {
        let ink = if active == Some(GizmoHandle::Uniform) {highlight} else {theme::TEXT};
        let center=screen(rect,center.position());
        painter.circle_filled(center,theme::GIZMO_PREVIEW_HIT,ink.gamma_multiply(0.35));
        painter.circle_stroke(center,theme::GIZMO_PREVIEW_HIT,Stroke::new(theme::SELECTION_SAMPLE_STROKE,ink));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SceneAdapter;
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
    fn real_pivot_special_drags_use_detached_independent_edits() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene,"Box",Transform::IDENTITY);
        select(&mut scene,&[id]);
        let before = scene.state().clone();
        let target = Target::from_scene(scene.state()).unwrap().unwrap();
        for edit in [PivotEdit::PivotOnly,PivotEdit::ObjectOnly] {
            let target = target.with_edit(Some(edit));
            let mut drag = Drag::new(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(330.,200.)).unwrap().unwrap();
            drag.update(scene.state(),p(370.,200.)).unwrap();
            assert_eq!(drag.edit(),Some(edit));
            let (preview,(_,transform)) = drag.preview().unwrap();
            assert!(transform.translation().distance(Vec3::X).unwrap()<1e-8);
            if edit == PivotEdit::PivotOnly {
                assert_eq!(preview.geometry_matrix(id).unwrap(),before.geometry_matrix(id).unwrap());
                assert_eq!(preview.node(id).unwrap().local_transform(),transform);
                assert!(target.project_scale(view(),40.,false).unwrap().is_none());
            } else {
                assert_eq!(preview.world_matrix(id).unwrap(),before.world_matrix(id).unwrap());
                assert!(preview.geometry_matrix(id).unwrap().transform_point(Vec3::ZERO).unwrap().distance(Vec3::X).unwrap()<1e-8);
            }
            assert_eq!(scene.state(),&before);
        }
        let target = target.with_edit(Some(PivotEdit::HierarchyOnly));
        assert!(Drag::new(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(330.,200.)).unwrap().is_none());
    }

    #[test]
    fn real_center_rotation_about_world_origin_and_selection_center() {
        let mut scene = SceneAdapter::initial();
        let original = Transform::new(v(2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE);
        let id = create(&mut scene,"Box",original);
        select(&mut scene,&[id]);
        let base = Target::from_scene(scene.state()).unwrap().unwrap();
        let source = (2,Default::default(),None);
        let pivot = base.with_center(scene.state(),GizmoMode::Rotate,0,source).unwrap().unwrap();
        assert_eq!(pivot.frame.pivot(),v(2.,0.,0.));
        let target = base.with_center(scene.state(),GizmoMode::Rotate,2,source).unwrap().unwrap();
        assert_eq!(target.frame.pivot(),Vec3::ZERO);
        let next = target.rotated(GizmoAxis::Z,std::f64::consts::FRAC_PI_2).unwrap();
        assert!(next.translation().distance(v(0.,2.,0.)).unwrap()<1e-8);
        assert_eq!(next.scale(),original.scale());
        assert_eq!(target.rotated(GizmoAxis::Z,std::f64::consts::TAU).unwrap(),original);
        let center = base.with_center(scene.state(),GizmoMode::Rotate,1,source).unwrap().unwrap();
        let local = scene.state().node(id).unwrap().local_bounds().unwrap().center().unwrap();
        let world = scene.state().world_matrix(id).unwrap().transform_point(local).unwrap();
        assert_eq!(center.frame.pivot(),world);
        let next = center.rotated(GizmoAxis::X,0.8).unwrap();
        assert!(next.to_matrix().unwrap().transform_point(local).unwrap().distance(world).unwrap()<1e-8);
        assert_eq!(scene.state().node(id).unwrap().local_transform(),original);
    }

    #[test]
    fn real_center_scale_and_squash_keep_the_selected_point_fixed() {
        let mut scene = SceneAdapter::initial();
        let original = Transform::new(v(2.,3.,4.),Quaternion::IDENTITY,v(1.,2.,3.));
        let id = create(&mut scene,"Box",original);
        select(&mut scene,&[id]);
        let base = Target::from_scene(scene.state()).unwrap().unwrap();
        let target = base.with_center(scene.state(),GizmoMode::Scale,2,(2,Default::default(),None)).unwrap().unwrap();
        let spec = ScaleSpec::new(GizmoHandle::Uniform,false,target.scale_basis().unwrap()).unwrap().unwrap();
        let next = target.scale_about_center(spec.transform(original,2.).unwrap(),spec.world_factors(2.).unwrap()).unwrap();
        assert_eq!(next.translation(),v(4.,6.,8.));
        assert_eq!(next.scale(),v(2.,4.,6.));
        let spec = ScaleSpec::new(GizmoHandle::Axis(GizmoAxis::X),true,target.scale_basis().unwrap()).unwrap().unwrap();
        let next = target.scale_about_center(spec.transform(original,4.).unwrap(),spec.world_factors(4.).unwrap()).unwrap();
        assert_eq!(next.translation(),v(8.,1.5,2.));
        assert_eq!(next.scale(),v(4.,1.,1.5));
        assert_eq!(target.scale_about_center(original,[1.;3]).unwrap(),original);
        assert_eq!(next.rotation(),original.rotation());
        assert_eq!(scene.state().node(id).unwrap().local_transform(),original);
    }

    #[test]
    fn f9d1_grid_and_working_frames_resolve_3d_axes_and_centers() {
        let mut scene=SceneAdapter::initial();
        let a=create(&mut scene,"A",Transform::new(v(2.,2.,3.),Quaternion::IDENTITY,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(3.,2.,3.),Quaternion::IDENTITY,Vec3::ONE));
        select(&mut scene,&[a,b]);
        let settings=crate::viewport_reference::Settings::decode(
            "1,0,0,0,50,50,0,1,50,50,0,2,50,50,0,7000,8000,9000,1000,2000,3000,90000,0,0,4000,5000,6000,0,90000,0,7000,8000,9000,0,90000,0"
        ).unwrap();
        let camera=(crate::viewport_controls::ViewKind::Top,view());
        for mode in [GizmoMode::Move,GizmoMode::Rotate,GizmoMode::Scale] {
            let targets=Target::group(scene.state(),mode,None,(6,settings,None),camera,2).unwrap();
            assert_eq!(targets.len(),1);
            let frame=targets[0].frame;
            assert!(frame.axis(GizmoAxis::Y).distance(Vec3::Z).unwrap()<1e-8);
            if mode!=GizmoMode::Move {assert_eq!(frame.pivot(),v(1.,2.,3.));}
            let targets=Target::group(scene.state(),mode,None,(7,settings,None),camera,2).unwrap();
            assert_eq!(targets.len(),1);
            let frame=targets[0].frame;
            assert!(frame.axis(GizmoAxis::Z).distance(Vec3::X).unwrap()<1e-8);
            if mode!=GizmoMode::Move {assert_eq!(frame.pivot(),v(7.,8.,9.));}
        }
        let mut override_settings=settings;
        override_settings.use_pivot=true;
        let target=Target::group(scene.state(),GizmoMode::Rotate,None,(2,override_settings,None),camera,2).unwrap()[0];
        assert_eq!(target.frame.pivot(),v(7.,8.,9.));
        assert!(target.frame.axis(GizmoAxis::Z).distance(Vec3::X).unwrap()<1e-8);
        let before=scene.state().clone();
        // The resolved three-dimensional frame is usable by the
        // existing detached multi-object rotation engine.
        let (preview,changes)=before.preview_selection_rotate(target.frame.axis(GizmoAxis::Z),0.3,Some(target.frame.pivot())).unwrap();
        assert_eq!(changes.len(),2);
        assert_ne!(preview,before);
        assert_eq!(scene.state(),&before);
    }

    #[test]
    fn real_center_parent_pick_working_and_local_policy() {
        let mut scene = SceneAdapter::initial();
        let parent = create(&mut scene,"Parent",Transform::new(v(3.,1.,0.),
            Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),v(2.,2.,2.)));
        let original = Transform::new(Vec3::X,Quaternion::IDENTITY,Vec3::ONE);
        let id = create(&mut scene,"Child",original);
        scene.execute(SceneCommand::SetParent {id,parent:Some(parent)}).unwrap();
        select(&mut scene,&[id]);
        let base = Target::from_scene(scene.state()).unwrap().unwrap();
        let parent_center = base.with_center(scene.state(),GizmoMode::Rotate,2,(3,Default::default(),None)).unwrap().unwrap();
        assert_eq!(parent_center.frame.pivot(),v(3.,1.,0.));
        let next = parent_center.rotated(GizmoAxis::Z,std::f64::consts::FRAC_PI_2).unwrap();
        assert!(next.translation().distance(Vec3::Y).unwrap()<1e-8);
        let picked = base.with_center(scene.state(),GizmoMode::Rotate,2,(8,Default::default(),Some(parent))).unwrap().unwrap();
        assert_eq!(picked.frame.pivot(),parent_center.frame.pivot());
        assert!(base.with_center(scene.state(),GizmoMode::Rotate,2,(8,Default::default(),None)).unwrap().is_none());
        let settings = crate::viewport_reference::Settings::decode("0,0,0,0,50,50,0,10,50,50,0,10,50,50,0,1250,-500,3000").unwrap();
        let working = base.with_center(scene.state(),GizmoMode::Scale,2,(7,settings,None)).unwrap().unwrap();
        assert_eq!(working.frame.pivot(),v(1.25,-0.5,3.));
        for mode in [GizmoMode::Move,GizmoMode::Rotate,GizmoMode::Scale] {
            let local = base.with_center(scene.state(),mode,2,(4,settings,None)).unwrap().unwrap();
            assert_eq!(local.frame.pivot(),base.frame.pivot());
        }
        let moved = base.with_center(scene.state(),GizmoMode::Move,2,(2,settings,None)).unwrap().unwrap();
        assert_eq!(moved.frame.pivot(),base.frame.pivot());
        let frozen = base.with_frozen_frame(parent_center.frame,GizmoMode::Rotate);
        assert_eq!(frozen.frame,parent_center.frame);
    }

    #[test]
    fn real_reference_local_move_and_scale_follow_rotated_axes() {
        use crate::viewport_controls::ViewKind;
        let mut scene=SceneAdapter::initial();
        let original=Transform::new(Vec3::ZERO,Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),v(2.,3.,4.));
        let id=create(&mut scene,"Rotated box",original);
        select(&mut scene,&[id]);
        let base=Target::from_scene(scene.state()).unwrap().unwrap();
        let source=(4,Default::default(),None);
        let camera=(ViewKind::Top,view());
        let target=base.with_reference(scene.state(),GizmoMode::Move,source,camera).unwrap().unwrap();
        assert!(target.frame.axis(GizmoAxis::X).distance(Vec3::Y).unwrap()<1e-8);
        let mut drag=Drag::new(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(300.,170.)).unwrap().unwrap();
        drag.update(scene.state(),p(320.,130.)).unwrap();
        let next=drag.candidate().unwrap().1;
        assert!(next.translation().distance(Vec3::Y).unwrap()<1e-8);
        assert_eq!(next.rotation(),original.rotation());
        let target=base.with_reference(scene.state(),GizmoMode::Scale,source,camera).unwrap().unwrap();
        let gizmo=target.project_scale(view(),40.,false).unwrap().unwrap();
        let mut drag=Drag::new_scale(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(300.,170.),&gizmo,40.,false).unwrap().unwrap();
        drag.update(scene.state(),p(300.,140.)).unwrap();
        assert!(drag.candidate().unwrap().1.scale().distance(v(4.,3.,4.)).unwrap()<1e-8);
        assert_eq!(scene.state().node(id).unwrap().local_transform(),original);
    }

    #[test]
    fn real_reference_parent_pick_and_gimbal_frames() {
        use crate::viewport_controls::ViewKind;
        let mut scene=SceneAdapter::initial();
        let parent=create(&mut scene,"Parent",Transform::new(Vec3::ZERO,
            Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),v(2.,2.,2.)));
        let original=Transform::new(Vec3::ZERO,Quaternion::from_axis_angle(Vec3::Y,std::f64::consts::FRAC_PI_4).unwrap(),Vec3::ONE);
        let id=create(&mut scene,"Child",original);
        scene.execute(SceneCommand::SetParent {id,parent:Some(parent)}).unwrap();
        select(&mut scene,&[id]);
        let base=Target::from_scene(scene.state()).unwrap().unwrap();
        let camera=(ViewKind::Top,view());
        let parent_target=base.with_reference(scene.state(),GizmoMode::Move,(3,Default::default(),None),camera).unwrap().unwrap();
        assert!(parent_target.frame.axis(GizmoAxis::X).distance(Vec3::Y).unwrap()<1e-8);
        let picked=base.with_reference(scene.state(),GizmoMode::Move,(8,Default::default(),Some(parent)),camera).unwrap().unwrap();
        assert_eq!(picked.frame,parent_target.frame);
        assert!(base.with_reference(scene.state(),GizmoMode::Move,(8,Default::default(),None),camera).unwrap().is_none());
        let gimbal_move=base.with_reference(scene.state(),GizmoMode::Move,(5,Default::default(),None),camera).unwrap().unwrap();
        assert_eq!(gimbal_move.frame,parent_target.frame);
        let gimbal=base.with_reference(scene.state(),GizmoMode::Rotate,(5,Default::default(),None),camera).unwrap().unwrap();
        assert!((gimbal.frame.axis(GizmoAxis::X).dot(gimbal.frame.axis(GizmoAxis::Z)).unwrap().abs()-0.5_f64.sqrt()).abs()<1e-8);
        assert!(gimbal.project(view(),GizmoMode::Rotate,40.).unwrap().is_some());
        // Rotating the Y gimbal axis changes the canonical Y component.
        let next=gimbal.rotated(GizmoAxis::Y,0.2).unwrap();
        let euler=crate::scene_edit::rotation_degrees(next.rotation());
        assert!(euler[0].abs()<1e-8 && euler[2].abs()<1e-8);
        assert!((euler[1]-(std::f64::consts::FRAC_PI_4+0.2).to_degrees()).abs()<1e-8);
    }

    #[test]
    fn real_reference_view_screen_world_and_planar_settings() {
        use crate::viewport_controls::ViewKind;
        let mut scene=SceneAdapter::initial();
        let id=create(&mut scene,"Box",Transform::IDENTITY);
        select(&mut scene,&[id]);
        let base=Target::from_scene(scene.state()).unwrap().unwrap();
        let front=Camera::look_at(v(0.,-10.,0.),Vec3::ZERO,Vec3::Z,Projection::Orthographic {height:10.},0.1,100.).unwrap()
            .prepare(ViewportSize::new(600.,400.).unwrap()).unwrap();
        let f=base.with_reference(scene.state(),GizmoMode::Move,(0,Default::default(),None),(ViewKind::Front,front)).unwrap().unwrap();
        assert!(f.frame.axis(GizmoAxis::Y).distance(Vec3::Z).unwrap()<1e-8);
        let perspective=base.with_reference(scene.state(),GizmoMode::Move,(0,Default::default(),None),(ViewKind::Perspective,front)).unwrap().unwrap();
        assert_eq!(perspective.frame,GizmoFrame::world(Vec3::ZERO));
        let screen=base.with_reference(scene.state(),GizmoMode::Move,(1,Default::default(),None),(ViewKind::Perspective,front)).unwrap().unwrap();
        assert_eq!(screen.frame,f.frame);
        let settings=crate::viewport_reference::Settings::decode("1,0,0,0,50,50,90,10,50,50,0,10,50,50,-90").unwrap();
        let grid=base.with_reference(scene.state(),GizmoMode::Move,(6,settings,None),(ViewKind::Top,view())).unwrap().unwrap();
        assert!(grid.frame.axis(GizmoAxis::X).distance(Vec3::Y).unwrap()<1e-8);
        let working=base.with_reference(scene.state(),GizmoMode::Move,(7,settings,None),(ViewKind::Top,view())).unwrap().unwrap();
        assert!(working.frame.axis(GizmoAxis::X).distance(v(0.,-1.,0.)).unwrap()<1e-8);
    }

    #[test]
    fn real_scale_drag_axis_plane_squash_and_invalid_endpoint() {
        use maxcraft_viewport::GizmoPlane;
        let mut scene=SceneAdapter::initial();
        let id=create(&mut scene,"Box",Transform::IDENTITY);
        select(&mut scene,&[id]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let gizmo=target.project_scale(view(),40.,false).unwrap().unwrap();
        let baseline=scene.state().clone();
        let mut axis=Drag::new_scale(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(330.,200.),&gizmo,40.,false).unwrap().unwrap();
        axis.update(scene.state(),p(360.,200.)).unwrap();
        assert!(axis.candidate().unwrap().1.scale().distance(v(2.,1.,1.)).unwrap()<1e-8);
        axis.update(scene.state(),p(270.,200.)).unwrap();
        assert!(axis.candidate().is_none());
        assert!(axis.scale_factors().is_none());
        axis.update(scene.state(),p(330.,200.)).unwrap();
        assert!(axis.candidate().is_none());
        let mut plane=Drag::new_scale(target,view(),GizmoHandle::Plane(GizmoPlane::XY),p(312.,188.),&gizmo,40.,false).unwrap().unwrap();
        plane.update(scene.state(),p(324.,176.)).unwrap();
        assert!(plane.candidate().unwrap().1.scale().distance(v(2.,2.,1.)).unwrap()<1e-8);
        let squash=target.project_scale(view(),40.,true).unwrap().unwrap();
        assert!(squash.uniform_center().is_none());
        let mut drag=Drag::new_scale(target,view(),GizmoHandle::Plane(GizmoPlane::XY),p(312.,188.),&squash,40.,true).unwrap().unwrap();
        drag.update(scene.state(),p(324.,176.)).unwrap();
        assert!(drag.candidate().unwrap().1.scale().distance(v(2.,2.,0.25)).unwrap()<1e-8);
        assert_eq!(scene.state(),&baseline);
    }

    #[test]
    fn real_scale_hierarchy_maps_world_axes_and_previews_descendants() {
        let mut scene=SceneAdapter::initial();
        let parent=create(&mut scene,"Parent",Transform::new(Vec3::ZERO,
            Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),v(2.,3.,4.)));
        let old=Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(1.,2.,3.));
        let child=create(&mut scene,"Child",old);
        let grandchild=create(&mut scene,"Grandchild",Transform::new(Vec3::Y,Quaternion::IDENTITY,Vec3::ONE));
        scene.execute(SceneCommand::SetParent {id:child,parent:Some(parent)}).unwrap();
        scene.execute(SceneCommand::SetParent {id:grandchild,parent:Some(child)}).unwrap();
        select(&mut scene,&[child]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let gizmo=target.project_scale(view(),40.,false).unwrap().unwrap();
        let mut drag=Drag::new_scale(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(330.,200.),&gizmo,40.,false).unwrap().unwrap();
        drag.update(scene.state(),p(360.,200.)).unwrap();
        let (preview,(_,next))=drag.preview().unwrap();
        assert!(next.scale().distance(v(1.,4.,3.)).unwrap()<1e-8);
        let before=scene.state().world_matrix(grandchild).unwrap().transform_point(Vec3::ZERO).unwrap();
        let after=preview.world_matrix(grandchild).unwrap().transform_point(Vec3::ZERO).unwrap();
        assert!(before.distance(v(-6.,0.,0.)).unwrap()<1e-8);
        assert!(after.distance(v(-12.,0.,0.)).unwrap()<1e-8);
        assert_eq!(scene.state().node(child).unwrap().local_transform(),old);
    }

    #[test]
    fn real_scale_target_filters_incompatible_world_handles() {
        use maxcraft_viewport::GizmoPlane;
        let mut scene=SceneAdapter::initial();
        let old=Transform::new(Vec3::ZERO,Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_4).unwrap(),v(2.,3.,4.));
        let id=create(&mut scene,"Rotated box",old);
        select(&mut scene,&[id]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let gizmo=target.project_scale(view(),40.,false).unwrap().unwrap();
        assert!(gizmo.uniform_center().is_some());
        assert!(gizmo.segments().is_empty());
        assert_eq!(gizmo.planes().len(),1);
        assert_eq!(gizmo.planes()[0].plane,GizmoPlane::XY);
        assert!(gizmo.hit_test(p(335.,200.),7.).unwrap().is_none());
        let mut drag=Drag::new_scale(target,view(),GizmoHandle::Uniform,p(300.,200.),&gizmo,40.,false).unwrap().unwrap();
        drag.update(scene.state(),p(300.,160.)).unwrap();
        let next=drag.candidate().unwrap().1;
        assert_eq!(next.rotation(),old.rotation());
        assert_eq!(next.scale().to_array(),[4.,6.,8.]);
    }

    #[test]
    fn real_rotate_accumulates_turns_and_preserves_original_components() {
        let mut scene=SceneAdapter::initial();
        let original=Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(2.,3.,4.));
        let id=create(&mut scene,"Box",original);
        select(&mut scene,&[id]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let gizmo=target.project(view(),GizmoMode::Rotate,40.).unwrap().unwrap();
        let center=p(300.,200.);
        let points=[p(340.,200.),p(300.,160.),p(260.,200.),p(300.,240.)];
        let mut drag=Drag::new_rotation(target,view(),GizmoHandle::Ring(GizmoAxis::Z),points[0],&gizmo,40.).unwrap().unwrap();
        let baseline=scene.state().clone();
        for point in [points[1],points[2],points[3],points[0]] {
            drag.update(scene.state(),point).unwrap();
        }
        assert!((drag.angle().unwrap()-std::f64::consts::TAU).abs()<1e-8);
        assert!(drag.candidate().is_none());
        drag.update(scene.state(),points[1]).unwrap();
        let next=drag.candidate().unwrap().1;
        assert!((drag.angle().unwrap()-5.0*std::f64::consts::FRAC_PI_2).abs()<1e-8);
        assert!(next.rotation().rotate(Vec3::X).unwrap().distance(Vec3::Y).unwrap()<1e-8);
        assert_eq!(next.translation(),original.translation());
        assert_eq!(next.scale(),original.scale());
        assert_eq!(scene.state(),&baseline);
        drag.update(scene.state(),center).unwrap();
        assert!(drag.candidate().is_none());
        drag.update(scene.state(),points[2]).unwrap();
        assert!(drag.candidate().is_none());
    }

    #[test]
    fn real_rotate_negative_and_edge_on_tangent() {
        let mut scene=SceneAdapter::initial();
        let id=create(&mut scene,"Box",Transform::IDENTITY);
        select(&mut scene,&[id]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let gizmo=target.project(view(),GizmoMode::Rotate,40.).unwrap().unwrap();
        let mut drag=Drag::new_rotation(target,view(),GizmoHandle::Ring(GizmoAxis::Z),p(340.,200.),&gizmo,40.).unwrap().unwrap();
        drag.update(scene.state(),p(300.,240.)).unwrap();
        assert!((drag.angle().unwrap()+std::f64::consts::FRAC_PI_2).abs()<1e-8);
        let mut edge=Drag::new_rotation(target,view(),GizmoHandle::Ring(GizmoAxis::X),p(300.,180.),&gizmo,40.).unwrap().unwrap();
        edge.update(scene.state(),p(300.,160.)).unwrap();
        let angle=edge.angle().unwrap();
        assert!((angle.abs()-0.5).abs()<1e-8);
        assert!(edge.candidate().is_some());
        edge.update(scene.state(),p(300.,180.)).unwrap();
        assert!(edge.candidate().is_none());
    }

    #[test]
    fn real_rotate_world_rotation_respects_compatible_parent_and_rejects_shear() {
        let mut scene=SceneAdapter::initial();
        let parent=create(&mut scene,"Parent",Transform::new(v(1.,2.,3.),
            Quaternion::from_axis_angle(Vec3::X,std::f64::consts::FRAC_PI_2).unwrap(),v(2.,2.,2.)));
        let old=Transform::new(v(1.,2.,3.),Quaternion::from_axis_angle(Vec3::Y,0.2).unwrap(),v(1.,2.,3.));
        let child=create(&mut scene,"Child",old);
        scene.execute(SceneCommand::SetParent {id:child,parent:Some(parent)}).unwrap();
        select(&mut scene,&[child]);
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        let angle=std::f64::consts::FRAC_PI_2;
        let next=target.rotated(GizmoAxis::Z,angle).unwrap();
        assert_eq!(next.translation(),old.translation());
        assert_eq!(next.scale(),old.scale());
        let before=scene.state().world_matrix(child).unwrap();
        let preview=scene.state().preview_node_transform(child,next).unwrap();
        let after=preview.world_matrix(child).unwrap();
        let world_delta=Quaternion::from_axis_angle(Vec3::Z,angle).unwrap();
        for axis in [Vec3::X,Vec3::Y,Vec3::Z] {
            let expected=world_delta.rotate(before.transform_direction(axis).unwrap()).unwrap();
            assert!(after.transform_direction(axis).unwrap().distance(expected).unwrap()<1e-8);
        }
        assert!(after.transform_point(Vec3::ZERO).unwrap().distance(before.transform_point(Vec3::ZERO).unwrap()).unwrap()<1e-8);
        scene.execute(SceneCommand::SetNodeTransform {id:parent,transform:Transform::new(Vec3::ZERO,Quaternion::IDENTITY,v(2.,1.,1.))}).unwrap();
        let target=Target::from_scene(scene.state()).unwrap().unwrap();
        assert!(target.project(view(),GizmoMode::Rotate,40.).unwrap().is_none());
        assert!(target.rotated(GizmoAxis::Z,angle).is_err());
        assert!(target.project(view(),GizmoMode::Move,40.).unwrap().is_some());
    }

    #[test]
    fn multi_scale_shared_handles_and_detached_release() {
        let mut scene=SceneAdapter::initial();
        let a=create(&mut scene,"A",Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        select(&mut scene,&[a,b]);
        let before=scene.state().clone();
        let settings=crate::viewport_reference::Settings::default();
        for center in [0,1,2] {
            let target=Target::for_mode(&before,GizmoMode::Scale).unwrap().unwrap()
                .with_center(&before,GizmoMode::Scale,center,(2,settings,None)).unwrap().unwrap();
            let gizmo=target.project_scale_for_scene(&before,view(),40.,false,[1.0;3]).unwrap().unwrap();
            let mut drag=Drag::new_scale(target,view(),GizmoHandle::Uniform,p(300.,200.),&gizmo,40.,false).unwrap().unwrap();
            drag.update(&before,p(300.,160.)).unwrap();
            let payload=drag.selection_scale().unwrap();
            assert_eq!(payload.factors,[2.0;3]);
            assert!(drag.selection_displacement().is_none() && drag.selection_rotation().is_none());
            assert!(drag.candidate().is_none());
            let preview=drag.preview().unwrap().0;
            let expected=if let Some(c)=payload.center {
                c.try_add(v(2.,0.,0.).try_sub(c).unwrap().try_scale(2.).unwrap()).unwrap()
            } else {v(2.,0.,0.)};
            assert!(preview.node(b).unwrap().local_transform().translation().distance(expected).unwrap()<1e-8);
            assert_eq!(preview.node(b).unwrap().local_transform().scale().to_array(),[2.;3]);
            assert_eq!(scene.state(),&before);
            drag.update(&before,p(300.,200.)).unwrap();
            assert!(drag.selection_scale().is_none());
            drag.invalidate();
            assert!(drag.preview().is_none());
        }
    }

    #[test]
    fn multi_scale_intersects_compatible_handles() {
        let mut scene=SceneAdapter::initial();
        let a=create(&mut scene,"A",Transform::IDENTITY);
        let b=create(&mut scene,"B",Transform::new(Vec3::ZERO,
            Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_4).unwrap(),Vec3::ONE));
        select(&mut scene,&[a,b]);
        let target=Target::for_mode(scene.state(),GizmoMode::Scale).unwrap().unwrap();
        let gizmo=target.project_scale_for_scene(scene.state(),view(),40.,false,[1.0;3]).unwrap().unwrap();
        assert!(gizmo.uniform_center().is_some());
        assert!(!crate::viewport_constraints::available(&gizmo,GizmoHandle::Axis(GizmoAxis::X)));
        assert!(crate::viewport_constraints::available(&gizmo,GizmoHandle::Plane(maxcraft_viewport::GizmoPlane::XY)));
        let squash=target.project_scale_for_scene(scene.state(),view(),40.,true,[1.0;3]).unwrap().unwrap();
        assert!(squash.uniform_center().is_none());
        let mut drag=Drag::new_scale(target,view(),GizmoHandle::Plane(maxcraft_viewport::GizmoPlane::XY),p(312.,188.),&squash,40.,true).unwrap().unwrap();
        drag.update(scene.state(),p(324.,176.)).unwrap();
        let payload=drag.selection_scale().unwrap();
        assert!((payload.factors.iter().product::<f64>()-1.0).abs()<1e-8);
    }

    #[test]
    fn multi_rotate_centers_and_detached_release() {
        let mut scene=SceneAdapter::initial();
        let a=create(&mut scene,"A",Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        select(&mut scene,&[a,b]);
        let before=scene.state().clone();
        let settings=crate::viewport_reference::Settings::default();
        for center in [0,1,2] {
            let target=Target::for_mode(&before,GizmoMode::Rotate).unwrap().unwrap()
                .with_reference(&before,GizmoMode::Rotate,(2,settings,None),(crate::viewport_controls::ViewKind::Top,view())).unwrap().unwrap()
                .with_center(&before,GizmoMode::Rotate,center,(2,settings,None)).unwrap().unwrap();
            let gizmo=target.project(view(),GizmoMode::Rotate,40.).unwrap().unwrap();
            let mut drag=Drag::new_rotation(target,view(),GizmoHandle::Ring(GizmoAxis::Z),p(340.,200.),&gizmo,40.).unwrap().unwrap();
            drag.update(&before,p(300.,160.)).unwrap();
            let (axis,angle,pivot)=drag.selection_rotation().unwrap();
            assert!(drag.selection_displacement().is_none());
            assert!(drag.candidate().is_none());
            assert_eq!(axis,Vec3::Z);
            assert!((angle-std::f64::consts::FRAC_PI_2).abs()<1e-8);
            // Default Box bounds need not be centered on its Z pivot.
            // Compare the actual frozen center and expected world orbit.
            if center==0 { assert!(pivot.is_none()); }
            else if center==2 { assert_eq!(pivot,Some(Vec3::ZERO)); }
            else { assert_eq!(pivot,Some(target.frame.pivot())); }
            let (preview,_)=drag.preview().unwrap();
            let expected=if let Some(c)=pivot {
                c.try_add(Quaternion::from_axis_angle(axis,angle).unwrap().rotate(v(2.,0.,0.).try_sub(c).unwrap()).unwrap()).unwrap()
            } else {v(2.,0.,0.)};
            assert!(preview.node(b).unwrap().local_transform().translation().distance(expected).unwrap()<1e-8);
            assert_eq!(scene.state(),&before);
            drag.invalidate();
            assert!(drag.selection_rotation().is_none());
        }
    }

    #[test]
    fn multi_move_frame_and_detached_delta_preserve_selection() {
        let mut scene = SceneAdapter::initial();
        let a = create(&mut scene,"A",Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let b = create(&mut scene,"B",Transform::new(v(2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        select(&mut scene,&[a,b]);
        scene.execute(SceneCommand::SetSelectionLocked {locked:true}).unwrap();
        let before = scene.state().clone();
        let revision = scene.revision();
        assert!(Target::for_mode(&before,GizmoMode::Rotate).unwrap().is_some());
        assert!(Target::for_mode(&before,GizmoMode::Scale).unwrap().is_some());
        let target = Target::for_mode(&before,GizmoMode::Move).unwrap().unwrap();
        assert!(target.accepts_hit(&before,a) && target.accepts_hit(&before,b));
        assert!(target.frame.pivot().x().abs()<1e-10);
        let mut drag = Drag::new(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(330.,200.)).unwrap().unwrap();
        drag.update(&before,p(370.,200.)).unwrap();
        let delta = drag.selection_displacement().unwrap();
        assert!(delta.distance(Vec3::X).unwrap()<1e-10);
        assert!(drag.candidate().is_none());
        let (preview,_) = drag.preview().unwrap();
        for id in [a,b] {
            let old = before.node(id).unwrap().local_transform().translation();
            let new = preview.node(id).unwrap().local_transform().translation();
            assert!(new.try_sub(old).unwrap().distance(delta).unwrap()<1e-10);
        }
        assert_eq!(scene.state(),&before);
        assert_eq!(scene.revision(),revision);
        drag.update(&before,p(330.,200.)).unwrap();
        assert!(drag.preview().is_none());
        assert!(drag.selection_displacement().is_none());
        drag.update(&before,p(370.,200.)).unwrap();
        drag.invalidate();
        assert!(drag.selection_displacement().is_none());
        assert!(scene.move_selection_world(delta).unwrap());
        assert_eq!(scene.revision(),revision+1);
        assert!(!scene.move_selection_world(Vec3::ZERO).unwrap());
        assert_eq!(scene.revision(),revision+1);
        scene.undo();
        assert_eq!(scene.state(),&before);
    }

    #[test]
    fn f8_audit_offscreen_incompatible_root_filters_visible_handles() {
        let mut scene=SceneAdapter::initial();
        let parent=create(&mut scene,"Parent",Transform::new(v(100.,0.,0.),
            Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),Vec3::ONE));
        let a=create(&mut scene,"A",Transform::IDENTITY);
        let b=create(&mut scene,"B",Transform::new(Vec3::ZERO,
            Quaternion::from_axis_angle(Vec3::Y,std::f64::consts::FRAC_PI_4).unwrap(),Vec3::ONE));
        scene.execute(SceneCommand::SetParent {id:b,parent:Some(parent)}).unwrap();
        select(&mut scene,&[a,b]);
        let targets=Target::group(scene.state(),GizmoMode::Scale,None,(3,Default::default(),None),
            (crate::viewport_controls::ViewKind::Top,view()),0).unwrap();
        assert_eq!(targets.len(),2);
        let gizmos=project_group(&targets,scene.state(),view(),GizmoMode::Scale,40.,false,[1.;3]);
        assert_eq!(gizmos.len(),1);
        assert_eq!(gizmos[0].0.id,a);
        let g=&gizmos[0].1;
        assert!(g.uniform_center().is_some());
        assert!(!crate::viewport_constraints::available(g,GizmoHandle::Axis(GizmoAxis::X)));
        assert!(crate::viewport_constraints::available(g,GizmoHandle::Axis(GizmoAxis::Y)));
        assert!(!crate::viewport_constraints::available(g,GizmoHandle::Plane(maxcraft_viewport::GizmoPlane::XY)));
    }

    #[test]
    fn heterogeneous_local_move_uses_captured_gizmo_and_independent_axes() {
        let mut scene=SceneAdapter::initial();
        let a=create(&mut scene,"A",Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(2.,0.,0.),Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),Vec3::ONE));
        select(&mut scene,&[a,b]);
        scene.execute(SceneCommand::SetSelectionLocked {locked:true}).unwrap();
        let before=scene.state().clone();
        let source=(4,Default::default(),None);
        let camera=(crate::viewport_controls::ViewKind::Top,view());
        let targets=Target::group(&before,GizmoMode::Move,None,source,camera,0).unwrap();
        assert_eq!(targets.len(),2);
        let gizmos=project_group(&targets,&before,view(),GizmoMode::Move,40.,false,[1.;3]);
        assert_eq!(gizmos.len(),2);
        let handle=GizmoHandle::Axis(GizmoAxis::X);
        let start=p(380.,170.);
        assert_eq!(group_hit(&gizmos,start,3.),Some((b,handle)));
        let mut drag=Drag::new(targets[1],view(),handle,start).unwrap().unwrap().with_group(targets);
        drag.update(&before,p(380.,130.)).unwrap();
        let ops=drag.root_operations().unwrap();
        for ((id,op),(expected,direction)) in ops.iter().zip([(a,Vec3::X),(b,Vec3::Y)]) {
            assert_eq!(*id,expected);
            let RootTransform::Move {displacement}=op else {panic!("move");};
            assert!(displacement.distance(direction).unwrap()<1e-8);
        }
        let preview=drag.preview().unwrap().0.clone();
        assert_eq!(scene.state(),&before);
        assert!(drag.candidate().is_none() && drag.selection_displacement().is_none());
        let display=drag.group_targets(&preview,GizmoMode::Move);
        assert!(display[0].frame.pivot().distance(v(-1.,0.,0.)).unwrap()<1e-8);
        assert!(display[1].frame.pivot().distance(v(2.,1.,0.)).unwrap()<1e-8);
        let revision=scene.revision();
        assert!(scene.transform_selection_roots(ops).unwrap());
        assert_eq!(scene.revision(),revision+1);
        assert_eq!(scene.state(),&preview);
        scene.undo();
        assert_eq!(scene.state(),&before);
        scene.redo();
        assert_eq!(scene.state(),&preview);
        drag.invalidate();
        assert!(drag.root_operations().is_none());
    }

    #[test]
    fn heterogeneous_local_rotate_freezes_each_axis_and_pivot() {
        let mut scene=SceneAdapter::initial();
        let q=Quaternion::from_axis_angle(Vec3::X,std::f64::consts::FRAC_PI_2).unwrap();
        let a=create(&mut scene,"A",Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(2.,0.,0.),q,Vec3::ONE));
        select(&mut scene,&[a,b]);
        let before=scene.state().clone();
        let targets=Target::group(&before,GizmoMode::Rotate,None,(4,Default::default(),None),
            (crate::viewport_controls::ViewKind::Top,view()),2).unwrap();
        assert_eq!(targets.len(),2);
        assert!(targets.iter().all(|t|t.individual_pivots));
        let gizmos=project_group(&targets,&before,view(),GizmoMode::Rotate,40.,false,[1.;3]);
        let mut drag=Drag::new_rotation(targets[0],view(),GizmoHandle::Ring(GizmoAxis::Z),p(260.,200.),&gizmos[0].1,40.).unwrap().unwrap().with_group(targets.clone());
        drag.update(&before,p(220.,160.)).unwrap();
        let ops=drag.root_operations().unwrap();
        let preview=drag.preview().unwrap().0;
        for (i,(id,op)) in ops.iter().enumerate() {
            let RootTransform::Rotate {axis,radians,center}=op else {panic!("rotate");};
            assert_eq!(*center,None);
            assert!(axis.distance(targets[i].frame.axis(GizmoAxis::Z)).unwrap()<1e-8);
            assert!((radians.abs()-std::f64::consts::FRAC_PI_2).abs()<1e-8);
            let old=before.node(*id).unwrap().local_transform();
            let next=preview.node(*id).unwrap().local_transform();
            assert_eq!(old.translation(),next.translation());
            assert_eq!(old.scale(),next.scale());
        }
        assert!(targets[1].frame.axis(GizmoAxis::Z).distance(v(0.,-1.,0.)).unwrap()<1e-8);
        assert_eq!(drag.group_targets(preview,GizmoMode::Rotate),targets);
        assert!(drag.selection_rotation().is_none() && drag.candidate().is_none());
        assert_eq!(scene.state().node(a),before.node(a));
        assert_eq!(scene.state().node(b),before.node(b));
    }

    #[test]
    fn heterogeneous_local_scale_and_squash_preserve_root_centers() {
        let mut scene=SceneAdapter::initial();
        let q=Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap();
        let a=create(&mut scene,"A",Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(2.,0.,0.),q,Vec3::ONE));
        select(&mut scene,&[a,b]);
        let before=scene.state().clone();
        let targets=Target::group(&before,GizmoMode::Scale,None,(4,Default::default(),None),
            (crate::viewport_controls::ViewKind::Top,view()),1).unwrap();
        let handle=GizmoHandle::Axis(GizmoAxis::X);
        for squash in [false,true] {
            let gizmos=project_group(&targets,&before,view(),GizmoMode::Scale,40.,squash,[1.;3]);
            assert_eq!(gizmos.len(),2);
            assert!(gizmos.iter().all(|(_,g)|crate::viewport_constraints::available(g,handle)));
            let mut drag=Drag::new_scale(targets[0],view(),handle,p(250.,200.),&gizmos[0].1,40.,squash).unwrap().unwrap().with_group(targets.clone());
            drag.update(&before,p(280.,200.)).unwrap();
            let factors=drag.scale_factors().unwrap();
            assert!((factors[0]-2.).abs()<1e-8);
            if squash {assert!((factors.iter().product::<f64>()-1.).abs()<1e-8);}
            let preview=drag.preview().unwrap().0;
            for id in [a,b] {
                let old=before.node(id).unwrap().local_transform();
                let next=preview.node(id).unwrap().local_transform();
                assert_eq!(old.translation(),next.translation());
                assert_eq!(old.rotation(),next.rotation());
                assert!(next.scale().distance(Vec3::from_array(factors).unwrap()).unwrap()<1e-8);
            }
            assert!(drag.root_operations().is_some() && drag.selection_scale().is_none());
            drag.update(&before,p(250.,200.)).unwrap();
            assert!(drag.root_operations().is_none());
        }
    }

    #[test]
    fn heterogeneous_parent_coordinate_origins_and_descendant_routing() {
        let mut scene=SceneAdapter::initial();
        let p1=create(&mut scene,"Parent A",Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let p2=create(&mut scene,"Parent B",Transform::new(v(2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let a=create(&mut scene,"A",Transform::IDENTITY);
        let b=create(&mut scene,"B",Transform::IDENTITY);
        let child=create(&mut scene,"Child",Transform::IDENTITY);
        scene.execute(SceneCommand::SetParent {id:a,parent:Some(p1)}).unwrap();
        scene.execute(SceneCommand::SetParent {id:b,parent:Some(p2)}).unwrap();
        scene.execute(SceneCommand::SetParent {id:child,parent:Some(a)}).unwrap();
        select(&mut scene,&[a,b,child]);
        let state=scene.state();
        let targets=Target::group(state,GizmoMode::Scale,None,(3,Default::default(),None),
            (crate::viewport_controls::ViewKind::Top,view()),2).unwrap();
        assert_eq!(targets.len(),2);
        assert_eq!(targets[0].id,a);
        assert_eq!(targets[1].id,b);
        assert_eq!(targets[0].frame.pivot(),v(-2.,0.,0.));
        assert_eq!(targets[1].frame.pivot(),v(2.,0.,0.));
        assert!(!targets[0].individual_pivots && !targets[1].individual_pivots);
        let gizmos=project_group(&targets,state,view(),GizmoMode::Scale,40.,false,[1.;3]);
        let handle=GizmoHandle::Axis(GizmoAxis::X);
        assert_eq!(group_surface(&gizmos,state,child,handle),Some((a,handle)));
        assert_eq!(group_surface(&gizmos,state,p1,handle),None);
        let mut drag=Drag::new_scale(targets[0],view(),GizmoHandle::Uniform,p(220.,200.),&gizmos[0].1,40.,false).unwrap().unwrap().with_group(targets);
        drag.update(state,p(220.,160.)).unwrap();
        let ops=drag.root_operations().unwrap();
        for ((id,op),(expected,center)) in ops.iter().zip([(a,v(-2.,0.,0.)),(b,v(2.,0.,0.))]) {
            assert_eq!(*id,expected);
            let RootTransform::Scale {center:actual,..}=op else {panic!("scale");};
            assert_eq!(*actual,Some(center));
        }
        assert_eq!(drag.preview().unwrap().0.node(child),state.node(child));
    }

    #[test]
    fn heterogeneous_gimbal_axes_and_scale_handle_intersection() {
        let mut scene=SceneAdapter::initial();
        let parent=create(&mut scene,"P",Transform::new(Vec3::ZERO,
            Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap(),Vec3::ONE));
        let a=create(&mut scene,"A",Transform::new(v(-2.,0.,0.),Quaternion::IDENTITY,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(2.,0.,0.),Quaternion::from_axis_angle(Vec3::Y,std::f64::consts::FRAC_PI_4).unwrap(),Vec3::ONE));
        scene.execute(SceneCommand::SetParent {id:b,parent:Some(parent)}).unwrap();
        select(&mut scene,&[a,b]);
        let camera=(crate::viewport_controls::ViewKind::Top,view());
        let targets=Target::group(scene.state(),GizmoMode::Rotate,None,(5,Default::default(),None),camera,1).unwrap();
        assert_eq!(targets.len(),2);
        assert!(targets.iter().all(|t|t.individual_pivots));
        assert!((targets[1].frame.axis(GizmoAxis::X).dot(targets[1].frame.axis(GizmoAxis::Z)).unwrap().abs()-0.5_f64.sqrt()).abs()<1e-8);
        let targets=Target::group(scene.state(),GizmoMode::Scale,None,(5,Default::default(),None),camera,0).unwrap();
        let gizmos=project_group(&targets,scene.state(),view(),GizmoMode::Scale,40.,false,[1.;3]);
        assert!(!gizmos.is_empty());
        for (_,g) in gizmos {
            assert!(g.uniform_center().is_some());
            assert!(!crate::viewport_constraints::available(&g,GizmoHandle::Axis(GizmoAxis::X)));
        }
        let settings=crate::viewport_reference::Settings::decode("0,0,1,0,50,50,0,10,50,50,0,10,50,50,0").unwrap();
        assert_eq!(Target::group(scene.state(),GizmoMode::Move,None,(4,settings,None),camera,0).unwrap().len(),1);
        assert!(Target::group(scene.state(),GizmoMode::Move,Some(PivotEdit::PivotOnly),(4,Default::default(),None),camera,0).unwrap().is_empty());
    }

    #[test]
    fn multi_reference_local_equal_axes_and_individual_centers() {
        let mut scene=SceneAdapter::initial();
        let q=Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap();
        let a=create(&mut scene,"A",Transform::new(v(-2.,0.,0.),q,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(2.,0.,0.),q,Vec3::ONE));
        select(&mut scene,&[a,b]);
        let before=scene.state().clone();
        let source=(4,Default::default(),None);
        let camera=(crate::viewport_controls::ViewKind::Top,view());
        for mode in [GizmoMode::Move,GizmoMode::Rotate,GizmoMode::Scale] {
            let target=Target::for_mode(&before,mode).unwrap().unwrap()
                .with_reference(&before,mode,source,camera).unwrap().unwrap();
            assert!(target.frame.axis(GizmoAxis::X).distance(Vec3::Y).unwrap()<1e-8);
            for center in [0,1,2] {
                let centered=target.with_center(&before,mode,center,source).unwrap().unwrap();
                if mode!=GizmoMode::Move {assert!(centered.individual_pivots);}
            }
        }
        let target=Target::for_mode(&before,GizmoMode::Move).unwrap().unwrap()
            .with_reference(&before,GizmoMode::Move,source,camera).unwrap().unwrap();
        let mut drag=Drag::new(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(300.,170.)).unwrap().unwrap();
        drag.update(&before,p(320.,130.)).unwrap();
        let delta=drag.selection_displacement().unwrap();
        assert!(delta.distance(Vec3::Y).unwrap()<1e-8);
        let preview=drag.preview().unwrap().0;
        for id in [a,b] {
            let old=before.node(id).unwrap().local_transform().translation();
            let next=preview.node(id).unwrap().local_transform().translation();
            assert!(next.try_sub(old).unwrap().distance(delta).unwrap()<1e-8);
        }
        let target=Target::for_mode(&before,GizmoMode::Scale).unwrap().unwrap()
            .with_reference(&before,GizmoMode::Scale,source,camera).unwrap().unwrap()
            .with_center(&before,GizmoMode::Scale,1,source).unwrap().unwrap();
        let gizmo=target.project_scale_for_scene(&before,view(),40.,false,[1.;3]).unwrap().unwrap();
        let mut drag=Drag::new_scale(target,view(),GizmoHandle::Axis(GizmoAxis::X),p(300.,170.),&gizmo,40.,false).unwrap().unwrap();
        drag.update(&before,p(300.,140.)).unwrap();
        let payload=drag.selection_scale().unwrap();
        assert_eq!(payload.center,None);
        let preview=drag.preview().unwrap().0;
        for id in [a,b] {
            let old=before.node(id).unwrap().local_transform();
            let next=preview.node(id).unwrap().local_transform();
            assert_eq!(next.translation(),old.translation());
            assert!(next.scale().distance(v(2.,1.,1.)).unwrap()<1e-8);
        }
        assert_eq!(scene.state(),&before);
    }

    #[test]
    fn multi_reference_parent_origins_must_agree_for_coordinate_center() {
        let mut scene=SceneAdapter::initial();
        let q=Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap();
        let p1=create(&mut scene,"Parent A",Transform::new(v(-2.,0.,0.),q,Vec3::ONE));
        let p2=create(&mut scene,"Parent B",Transform::new(v(2.,0.,0.),q,Vec3::ONE));
        let a=create(&mut scene,"A",Transform::IDENTITY);
        let b=create(&mut scene,"B",Transform::IDENTITY);
        scene.execute(SceneCommand::SetParent {id:a,parent:Some(p1)}).unwrap();
        scene.execute(SceneCommand::SetParent {id:b,parent:Some(p2)}).unwrap();
        select(&mut scene,&[a,b]);
        let source=(3,Default::default(),None);
        let camera=(crate::viewport_controls::ViewKind::Top,view());
        for mode in [GizmoMode::Move,GizmoMode::Rotate,GizmoMode::Scale] {
            let target=Target::for_mode(scene.state(),mode).unwrap().unwrap()
                .with_reference(scene.state(),mode,source,camera).unwrap().unwrap();
            assert!(target.frame.axis(GizmoAxis::X).distance(Vec3::Y).unwrap()<1e-8);
            assert!(target.with_center(scene.state(),mode,0,source).unwrap().is_some());
            assert!(target.with_center(scene.state(),mode,1,source).unwrap().is_some());
            assert_eq!(target.with_center(scene.state(),mode,2,source).unwrap().is_some(),mode==GizmoMode::Move);
        }
        scene.execute(SceneCommand::SetParent {id:b,parent:Some(p1)}).unwrap();
        let target=Target::for_mode(scene.state(),GizmoMode::Rotate).unwrap().unwrap()
            .with_reference(scene.state(),GizmoMode::Rotate,source,camera).unwrap().unwrap()
            .with_center(scene.state(),GizmoMode::Rotate,2,source).unwrap().unwrap();
        let expected=scene.state().world_matrix(p1).unwrap().transform_point(Vec3::ZERO).unwrap();
        assert_eq!(target.frame.pivot(),expected);
    }

    #[test]
    fn multi_reference_gimbal_preserves_labeled_axes_and_pivots() {
        let mut scene=SceneAdapter::initial();
        let q=Quaternion::from_axis_angle(Vec3::Y,std::f64::consts::FRAC_PI_4).unwrap();
        let a=create(&mut scene,"A",Transform::new(v(-2.,0.,0.),q,Vec3::ONE));
        let b=create(&mut scene,"B",Transform::new(v(2.,0.,0.),q,Vec3::ONE));
        select(&mut scene,&[a,b]);
        let before=scene.state().clone();
        let source=(5,Default::default(),None);
        let camera=(crate::viewport_controls::ViewKind::Top,view());
        let target=Target::for_mode(&before,GizmoMode::Rotate).unwrap().unwrap()
            .with_reference(&before,GizmoMode::Rotate,source,camera).unwrap().unwrap()
            .with_center(&before,GizmoMode::Rotate,2,source).unwrap().unwrap();
        assert!(target.individual_pivots);
        let x=target.frame.axis(GizmoAxis::X);
        let z=target.frame.axis(GizmoAxis::Z);
        assert!((x.dot(z).unwrap().abs()-0.5_f64.sqrt()).abs()<1e-8);
        let (preview,changes)=before.preview_selection_rotate(target.frame.axis(GizmoAxis::Y),0.2,None).unwrap();
        assert_eq!(changes.len(),2);
        for id in [a,b] {
            let old=before.node(id).unwrap().local_transform();
            let next=preview.node(id).unwrap().local_transform();
            let euler=crate::scene_edit::rotation_degrees(next.rotation());
            assert!((euler[1]-(std::f64::consts::FRAC_PI_4+0.2).to_degrees()).abs()<1e-8);
            assert!(euler[0].abs()<1e-8 && euler[2].abs()<1e-8);
            assert_eq!(next.translation(),old.translation());
        }
        let move_target=Target::for_mode(&before,GizmoMode::Move).unwrap().unwrap()
            .with_reference(&before,GizmoMode::Move,source,camera).unwrap().unwrap();
        assert_eq!(move_target.frame.axis(GizmoAxis::X),Vec3::X);
    }

    #[test]
    fn multi_reference_shared_resolver_rejects_mixed_axes_and_working_override_preserved() {
        let mut scene=SceneAdapter::initial();
        let q=Quaternion::from_axis_angle(Vec3::Z,std::f64::consts::FRAC_PI_2).unwrap();
        let p=create(&mut scene,"Parent",Transform::new(Vec3::ZERO,q,Vec3::ONE));
        let a=create(&mut scene,"A",Transform::IDENTITY);
        let b=create(&mut scene,"B",Transform::IDENTITY);
        scene.execute(SceneCommand::SetParent {id:b,parent:Some(p)}).unwrap();
        select(&mut scene,&[a,b]);
        let camera=(crate::viewport_controls::ViewKind::Top,view());
        for mode in [GizmoMode::Move,GizmoMode::Rotate,GizmoMode::Scale] {
            let target=Target::for_mode(scene.state(),mode).unwrap().unwrap();
            for index in [3,4,5] {
                assert!(target.with_reference(scene.state(),mode,(index,Default::default(),None),camera).unwrap().is_none());
                assert_eq!(Target::group(scene.state(),mode,None,(index,Default::default(),None),camera,0).unwrap().len(),2);
            }
            assert!(target.with_reference(scene.state(),mode,(2,Default::default(),None),camera).unwrap().is_some());
            let settings=crate::viewport_reference::Settings::decode("0,0,1,0,50,50,0,10,50,50,0,10,50,50,0").unwrap();
            assert!(target.with_reference(scene.state(),mode,(4,settings,None),camera).unwrap().is_some());
        }
        // A selected descendant is not an independent root, even if its
        // local orientation differs. Its ancestor's frame is sufficient.
        select(&mut scene,&[p,b]);
        let target=Target::for_mode(scene.state(),GizmoMode::Move).unwrap().unwrap();
        assert!(target.with_reference(scene.state(),GizmoMode::Move,(3,Default::default(),None),camera).unwrap().is_some());
    }

    #[test]
    fn multi_move_common_reference_guards() {
        let mut scene=SceneAdapter::initial();
        let a=create(&mut scene,"A",Transform::IDENTITY);
        let b=create(&mut scene,"B",Transform::IDENTITY);
        select(&mut scene,&[a,b]);
        let target=Target::for_mode(scene.state(),GizmoMode::Move).unwrap().unwrap();
        let settings=crate::viewport_reference::Settings::default();
        let camera=(crate::viewport_controls::ViewKind::Top,view());
        for index in 0..=7 {
            assert!(target.with_reference(scene.state(),GizmoMode::Move,(index,settings,None),camera).unwrap().is_some());
        }
        assert!(target.with_reference(scene.state(),GizmoMode::Move,(crate::real_reference::PICK,settings,None),camera).unwrap().is_none());
        assert!(target.with_reference(scene.state(),GizmoMode::Move,(crate::real_reference::PICK,settings,Some(a)),camera).unwrap().is_some());
        assert!(target.with_edit(Some(PivotEdit::PivotOnly)).project(view(),GizmoMode::Move,40.).unwrap().is_none());
        assert!(target.project_scale_for_scene(scene.state(),view(),40.,false,[1.0;3]).unwrap().is_some());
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
