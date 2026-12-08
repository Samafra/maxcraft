//! Read-only scene-to-viewport adapter. The engine clips real polygon edges;
//! this module maps persisted UI pose, display preferences and scene metadata
//! to egui paint commands. It never mutates document or sample state.
use crate::viewport_controls::{ViewKind, ViewState};
use crate::SceneAdapter;
use crate::viewport_precision::GridSettings;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use maxcraft_core::{Bounds, NodeId, Vec2 as WorldVec2, Vec3};
use crate::viewport_navigation::Mode;
use maxcraft_i18n::Locale;
use maxcraft_scene::SceneState;
use maxcraft_viewport::{raycast, RayMesh, MAX_RAY_OBJECTS};
use maxcraft_theme as theme;
use std::collections::BTreeSet;
use maxcraft_viewport::{
    orbit_direction, project_bounds, project_colored_surface, project_wireframe, target_plane_offset, Camera, Framing, Projection, ScreenSegment, ViewProjection, ViewportError,
    compose_edges, project_depth_edges, project_lit_surface, render_color, ColorFrame, EdgeInput, EdgeOverlay, FlatLight, RasterSize, MAX_OVERLAY_EDGES, MAX_RASTER_TRIANGLES, MAX_SURFACE_TRIANGULATION_WORK,
    ViewportResult, ViewportSize, WireEdge, BOUNDS_EDGE_COUNT, BOUNDS_VERTEX_COUNT, MAX_WIREFRAME_CORNERS, MAX_WIREFRAME_VERTICES,
};

// Provisional camera framing in scene units. The shorter screen dimension
// spans ten units at default zoom. A full navigation/fit contract follows.
const DEFAULT_SPAN: f64 = 10.0;
const NEAR: f64 = 0.01;
const FAR: f64 = 10_000.0;
const GRID_MAX_HALF_LINES: i32 = 128;

fn camera_setup(view: ViewState, size: ViewportSize) -> ViewportResult<(Camera, Vec3)> {
    let pose = view.pose;
    let [zoom, offset_x, offset_y, _, _, _] = pose.camera_components();
    let [_, _, _, yaw, tilt, depth] = pose.camera_components();
    let extent = size.width().min(size.height());
    let base_span = pose.framing().map_or(DEFAULT_SPAN, Framing::span);
    let center = pose.framing().map_or(Vec3::ZERO, Framing::center);
    let span = base_span / zoom;
    let vertical = span * size.height() / extent;
    // Canonical axes match the tested look-at conventions. Oblique views
    // use exact directions when present, otherwise the legacy yaw/tilt.
    let (direction, up) = match view.kind {
        ViewKind::Top => (Vec3::Z, Vec3::Y),
        ViewKind::Bottom => (Vec3::Z.try_scale(-1.0)?, Vec3::Y),
        ViewKind::Front => (Vec3::Y.try_scale(-1.0)?, Vec3::Z),
        ViewKind::Back => (Vec3::Y, Vec3::Z),
        ViewKind::Left => (Vec3::X.try_scale(-1.0)?, Vec3::Z),
        ViewKind::Right => (Vec3::X, Vec3::Z),
        ViewKind::Perspective | ViewKind::Orthographic => {
            let perspective = view.kind == ViewKind::Perspective;
            let yaw = yaw - if perspective { std::f64::consts::FRAC_PI_4 } else { 0.0 };
            let elevation = ((tilt - 0.48) * 2.2
                + if perspective { std::f64::consts::FRAC_PI_6 } else { 0.0 }).clamp(-1.4, 1.4);
            let (sin, cos) = yaw.sin_cos();
            let (z, radial) = elevation.sin_cos();
            let direction = match pose.direction() {
                Some(direction) => direction,
                None => Vec3::new(radial * cos, radial * sin, z)?.normalized()?,
            };
            (direction, Vec3::Z)
        }
    };
    let forward = direction.try_scale(-1.0)?;
    let right = forward.cross(up)?.normalized()?;
    let up = right.cross(forward)?.normalized()?;
    let (projection, distance, visible_span) = if view.kind == ViewKind::Perspective {
        let fov_y = (50.0 * depth).clamp(15.0, 100.0).to_radians();
        let reference = (50.0 * pose.reference_depth()).clamp(15.0, 100.0).to_radians();
        let distance = vertical / (2.0 * (reference * 0.5).tan());
        let visible_span = span * (fov_y * 0.5).tan() / (reference * 0.5).tan();
        (Projection::Perspective { fov_y }, distance, visible_span)
    } else {
        (Projection::Orthographic { height: vertical }, if pose.framing().is_some() { (base_span * 2.0).max(100.0) } else { 100.0 }, span)
    };
    let target = center.try_add(right.try_scale(-offset_x * visible_span)?)?
        .try_add(up.try_scale(offset_y * visible_span)?)?;
    let eye = target.try_add(direction.try_scale(distance)?)?;
    // Fitted scenes may be much larger or smaller than the original preview.
    // Keep both clipping planes finite and the near/far ratio representable.
    let (near, far) = if pose.framing().is_some() {
        let far = FAR.max(distance * 4.0 + base_span * 2.0);
        let near = (distance * 1e-4).max(far * 1e-12).min(distance * 0.1);
        (near, far)
    } else { (NEAR, FAR) };
    Ok((Camera::look_at(eye, target, up, projection, near, far)?, target))
}

pub(crate) fn camera_for(view: ViewState, size: ViewportSize) -> ViewportResult<ViewProjection> {
    let optical = camera_setup(view, size)?.0.prepare(size)?;
    if !view.screen_mode { return Ok(optical); }
    let [scale, x, y, _, _, _] = view.screen_pose.camera_components();
    if scale == 1.0 && x == 0.0 && y == 0.0 { return Ok(optical); }
    let extent = size.width().min(size.height());
    optical.with_screen_transform(scale, WorldVec2::new(x * extent, y * extent)?)
}

// Real navigation changes are validated as complete candidate poses.
// camera_setup is optical; camera_for additionally applies screen framing.
fn base_span(view: ViewState) -> f64 {
    view.pose.framing().map_or(DEFAULT_SPAN, Framing::span)
}

pub(crate) fn viewport_size(rect: Rect) -> ViewportResult<ViewportSize> {
    ViewportSize::new(f64::from(rect.width()), f64::from(rect.height()))
}

/// Distinguish an empty background from a visible but ineligible
/// surface. A blocked click must not clear the current selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PointPick {
    Blocked,
    Miss,
    Hit(NodeId),
}

/// Read-only continuous surface picking with the same camera as paint.
/// All visible real geometry occludes, including frozen/filtered nodes.
/// The display filter suppresses the entire operation, not just its hit.
/// The caller controls gesture policy and commits document selection.
pub(crate) fn pick_point(state: &SceneState, view: ViewState, rect: Rect, point: Pos2) -> ViewportResult<PointPick> {
    if state.selection_locked() { return Ok(PointPick::Blocked); }
    pick_transform_surface(state,view,rect,point)
}

/// Transform hit test is read-only and intentionally ignores selection
/// lock. The caller must match the hit to the already selected target;
/// no membership changes are permitted. Occlusion and filters remain.
pub(crate) fn pick_transform_surface(state:&SceneState,view:ViewState,rect:Rect,point:Pos2) -> ViewportResult<PointPick> {
    if !view.display.enabled || !view.visual.visible(0) {
        return Ok(PointPick::Blocked);
    }
    let Some(hit) = surface_hit(state, view, rect, point)? else { return Ok(PointPick::Miss); };
    let id = hit.surface.node;
    if state.is_selectable(id).map_err(|_| ViewportError::CoordinateRange)? {
        Ok(PointPick::Hit(id))
    } else {
        Ok(PointPick::Blocked)
    }
}

/// Shared world-space query. Hidden objects do not occlude; frozen or
/// filtered objects still occlude. Eligibility is checked after the hit.
fn surface_hit(state: &SceneState, view: ViewState, rect: Rect, point: Pos2)
    -> ViewportResult<Option<maxcraft_viewport::SurfaceHit>>
{
    let camera = camera_for(view, viewport_size(rect)?)?;
    let local = point - rect.min;
    surface_hit_at(state,camera,WorldVec2::new(f64::from(local.x), f64::from(local.y))?)
}

/// Keep the second visibility query in full precision rather than
/// round-tripping projected feature coordinates through egui's f32.
fn surface_hit_at(state:&SceneState,camera:ViewProjection,point:WorldVec2)
    -> ViewportResult<Option<maxcraft_viewport::SurfaceHit>>
{
    raycast(camera.ray_query(point)?,&visible_ray_meshes(state)?)
}

fn visible_ray_meshes(state:&SceneState)->ViewportResult<Vec<RayMesh<'_>>> {
    let mut objects = Vec::new();
    for node in state.nodes() {
        let Some(geometry) = node.geometry() else { continue; };
        let id = node.id();
        let properties = state.effective_properties(id).map_err(|_| ViewportError::CoordinateRange)?;
        if properties.hidden { continue; }
        if objects.len() >= MAX_RAY_OBJECTS { return Err(ViewportError::WorkLimitExceeded); }
        let model = state.geometry_matrix(id).map_err(|_| ViewportError::CoordinateRange)?;
        objects.try_reserve(1).map_err(|_| ViewportError::AllocationFailed)?;
        objects.push(RayMesh { node: id, mesh: geometry.mesh(), model });
    }
    Ok(objects)
}

/// Place the pivot on the nearest eligible real surface without changing
/// selection. Selection lock is irrelevant because no document is edited.
fn working_surface_hit(state: &SceneState, view: ViewState, rect: Rect, point: Pos2)
    -> ViewportResult<Option<maxcraft_viewport::SurfaceHit>>
{
    if !view.display.enabled || !view.visual.visible(0) { return Ok(None); }
    let Some(hit) = surface_hit(state, view, rect, point)? else { return Ok(None); };
    if !state.is_selectable(hit.surface.node).map_err(|_| ViewportError::CoordinateRange)? {
        return Ok(None);
    }
    Ok(Some(hit))
}

pub(crate) fn pick_working_surface(state: &SceneState, view: ViewState, rect: Rect, point: Pos2)
    -> ViewportResult<Option<Vec3>>
{
    Ok(working_surface_hit(state, view, rect, point)?.map(|hit| hit.intersection.point))
}

/// Return the position and normal of exactly the same eligible hit.
/// Never substitute a different surface or the object's rotation.
pub(crate) fn pick_working_surface_normal(state: &SceneState, view: ViewState, rect: Rect, point: Pos2)
    -> ViewportResult<Option<(Vec3, Vec3)>>
{
    let Some(hit) = working_surface_hit(state, view, rect, point)? else { return Ok(None); };
    let id = hit.surface.node;
    let geometry = state.node(id).and_then(|node| node.geometry()).ok_or(ViewportError::CoordinateRange)?;
    let model = state.geometry_matrix(id).map_err(|_| ViewportError::CoordinateRange)?;
    let normal = hit.geometric_normal(geometry.mesh(), model)?;
    Ok(Some((hit.intersection.point, normal)))
}

/// Snap to visible real topology across the viewport. Face Center retains
/// the original polygon hit contract. Both paths preserve scene state.
pub(crate) fn pick_working_feature(state:&SceneState,view:ViewState,rect:Rect,point:Pos2,
    target:maxcraft_viewport::PlacementTarget,align:bool)
    -> ViewportResult<Option<(Vec3,Option<Vec3>)>>
{
    use maxcraft_viewport::PlacementTarget;
    if matches!(target,PlacementTarget::Vertex|PlacementTarget::Edge) {
        if !view.display.enabled || !view.visual.visible(0) {return Ok(None);}
        let camera=camera_for(view,viewport_size(rect)?)?;
        let local=point-rect.min;
        let cursor=WorldVec2::new(f64::from(local.x),f64::from(local.y))?;
        let objects=visible_ray_meshes(state)?;
        let mut eligible=BTreeSet::new();
        for object in &objects {
            if state.is_selectable(object.node).map_err(|_|ViewportError::CoordinateRange)? {
                eligible.insert(object.node);
            }
        }
        let Some(hit)=maxcraft_viewport::pick_feature(&objects,camera,cursor,
            f64::from(theme::GIZMO_PREVIEW_HIT),target,|id|eligible.contains(&id))? else {return Ok(None);};
        let object=objects.iter().find(|object|object.node==hit.surface.surface.node).ok_or(ViewportError::CoordinateRange)?;
        let normal=if align {Some(hit.surface.geometric_normal(object.mesh,object.model)?)} else {None};
        return Ok(Some((hit.point,normal)));
    }
    let Some(hit)=working_surface_hit(state,view,rect,point)? else {return Ok(None);};
    let id=hit.surface.node;
    let geometry=state.node(id).and_then(|node|node.geometry()).ok_or(ViewportError::CoordinateRange)?;
    let model=state.geometry_matrix(id).map_err(|_|ViewportError::CoordinateRange)?;
    let camera=camera_for(view,viewport_size(rect)?)?;
    let local=point-rect.min;
    let cursor=WorldVec2::new(f64::from(local.x),f64::from(local.y))?;
    let Some(origin)=maxcraft_viewport::face_feature(geometry.mesh(),model,hit,camera,cursor,
        f64::from(theme::GIZMO_PREVIEW_HIT),target)? else {return Ok(None);};
    let Some(screen)=camera.project(origin)? else {return Ok(None);};
    let Some(visible)=surface_hit_at(state,camera,screen.position())? else {return Ok(None);};
    if visible.surface.node!=id
        || (target==PlacementTarget::FaceCenter && visible.surface.face!=hit.surface.face)
    {return Ok(None);}
    // Permit only a small numerical residue on the same visible surface.
    // The feature must not be hidden behind another part of this node.
    let tolerance=1e-8*visible.intersection.distance.max(1.0);
    if visible.intersection.point.distance(origin)?>tolerance {return Ok(None);}
    let normal=if align {Some(hit.geometric_normal(geometry.mesh(),model)?)} else {None};
    Ok(Some((origin,normal)))
}

/// Absolute UI coordinates, converted once into viewport-local logical
/// pixels before invoking the independent region engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RegionArea<'a> {
    Rectangle(Rect),
    Circle { center: Pos2, radius: f32 },
    Polygon(&'a [Pos2]),
    Brush { points: &'a [Pos2], radius: f32 },
}

/// A blocked region is distinct from an empty eligible result. Query only
/// selectable real geometry; unlike point picking, occlusion is irrelevant.
/// The aggregate budget is shared by all eligible objects in this query.
pub(crate) fn pick_region(state: &SceneState, view: ViewState, rect: Rect, region: RegionArea<'_>, crossing: bool) -> ViewportResult<Option<Vec<NodeId>>> {
    if state.selection_locked() || !view.display.enabled || !view.visual.visible(0) {
        return Ok(None);
    }
    let camera = camera_for(view, viewport_size(rect)?)?;
    use maxcraft_viewport::{SelectionBrush, SelectionCircle, SelectionPolygon, SelectionRect, SelectionRegion, MAX_BRUSH_POINTS, MAX_BRUSH_WORK, MAX_POLYGON_REGION_POINTS, MAX_POLYGON_REGION_WORK};
    let local = |point: Pos2| {
        let point = point - rect.min;
        WorldVec2::new(f64::from(point.x), f64::from(point.y))
    };
    let polygon;
    let bounds = match region {
        RegionArea::Rectangle(region) => {
            let clipped = region.intersect(rect);
            Some(SelectionRegion::Rectangle(SelectionRect::new(local(clipped.min)?, local(clipped.max)?)?))
        }
        RegionArea::Circle { center, radius } => {
            if !rect.contains(center) { return Err(ViewportError::CoordinateRange); }
            Some(SelectionRegion::Circle(SelectionCircle::new(local(center)?, f64::from(radius))?))
        }
        RegionArea::Polygon(points) => {
            if points.len() > MAX_POLYGON_REGION_POINTS { return Err(ViewportError::WorkLimitExceeded); }
            let mut local_points = Vec::new();
            local_points.try_reserve_exact(points.len()).map_err(|_| ViewportError::AllocationFailed)?;
            for &point in points { local_points.push(local(point)?); }
            polygon = SelectionPolygon::new(&local_points, viewport_size(rect)?)?;
            Some(SelectionRegion::Polygon(&polygon))
        }
        RegionArea::Brush { .. } => None,
    };
    let brush = if let RegionArea::Brush { points, radius } = region {
        if points.len() > MAX_BRUSH_POINTS { return Err(ViewportError::WorkLimitExceeded); }
        let mut local_points = Vec::new();
        local_points.try_reserve_exact(points.len()).map_err(|_| ViewportError::AllocationFailed)?;
        for &point in points { local_points.push(local(point)?); }
        Some(SelectionBrush::new(&local_points, f64::from(radius), viewport_size(rect)?)?)
    } else { None };
    let mut ids = Vec::new();
    let (mut objects, mut vertices, mut corners, mut work) = (0_usize, 0_usize, 0_usize, 0_usize);
    for node in state.nodes() {
        let Some(geometry) = node.geometry() else { continue; };
        let id = node.id();
        if !state.is_selectable(id).map_err(|_| ViewportError::CoordinateRange)? { continue; }
        let mesh = geometry.mesh();
        objects += 1;
        vertices = vertices.checked_add(mesh.vertex_count()).ok_or(ViewportError::WorkLimitExceeded)?;
        if objects > MAX_RAY_OBJECTS || vertices > maxcraft_viewport::MAX_SURFACE_VERTICES {
            return Err(ViewportError::WorkLimitExceeded);
        }
        for face in mesh.faces() {
            let n = face.len();
            if n > maxcraft_viewport::MAX_SURFACE_FACE_CORNERS { return Err(ViewportError::WorkLimitExceeded); }
            corners = corners.checked_add(n).ok_or(ViewportError::WorkLimitExceeded)?;
            work = work.checked_add(n * n * n).ok_or(ViewportError::WorkLimitExceeded)?;
            if let Some(SelectionRegion::Polygon(polygon)) = bounds {
                let n = polygon.point_count();
                if corners.checked_mul(n * n * 24).ok_or(ViewportError::WorkLimitExceeded)? > MAX_POLYGON_REGION_WORK {
                    return Err(ViewportError::WorkLimitExceeded);
                }
            }
            if corners > maxcraft_viewport::MAX_SURFACE_CORNERS || work > MAX_SURFACE_TRIANGULATION_WORK {
                return Err(ViewportError::WorkLimitExceeded);
            }
        }
        if let Some(brush) = &brush {
            let brush_work = corners.checked_mul(32).and_then(|n| n.checked_add(vertices))
                .and_then(|n| n.checked_mul(brush.segment_count())).ok_or(ViewportError::WorkLimitExceeded)?;
            if brush_work > MAX_BRUSH_WORK { return Err(ViewportError::WorkLimitExceeded); }
        }
        let model = state.geometry_matrix(id).map_err(|_| ViewportError::CoordinateRange)?;
        let matched = if let Some(brush) = &brush {
            maxcraft_viewport::brush_matches(mesh, model, camera, brush, crossing)?
        } else if let Some(bounds) = bounds {
            maxcraft_viewport::selection_region_matches(mesh, model, camera, bounds, crossing)?
        } else { return Err(ViewportError::CoordinateRange); };
        if matched {
            ids.try_reserve(1).map_err(|_| ViewportError::AllocationFailed)?;
            ids.push(id);
        }
    }
    Ok(Some(ids))
}

fn checked_candidate(view: ViewState, size: ViewportSize) -> ViewportResult<ViewState> {
    camera_for(view, size)?;
    Ok(view)
}

/// Pan in world units, orbit about the optical target, and change lens FOV
/// without moving the eye. Legacy screen-mode Pan/Zoom remain available.
pub(crate) fn navigate(view: ViewState, mode: Mode, delta: Vec2, rect: Rect) -> ViewportResult<ViewState> {
    if !delta.x.is_finite() || !delta.y.is_finite() || delta == Vec2::ZERO || !view.display.enabled {
        return Ok(view);
    }
    let size = viewport_size(rect)?;
    let extent = rect.width().min(rect.height());
    let mut candidate = view;
    if view.screen_mode && matches!(mode, Mode::Pan | Mode::Zoom | Mode::ZoomAll) {
        if mode == Mode::Pan {
            candidate.screen_pose.adjust(mode, delta, extent);
        } else {
            candidate.screen_pose.zoom_screen(delta, extent);
        }
        return checked_candidate(candidate, size);
    }
    match mode {
        Mode::Zoom | Mode::ZoomAll => {
            candidate.pose.adjust(mode, delta, extent);
            if candidate.pose == view.pose { return Ok(view); }
            let (_, target) = camera_setup(view, size)?;
            candidate.pose.set_target(Framing::new(target, base_span(view))?);
        }
        Mode::Pan => {
            let (camera, target) = camera_setup(view, size)?;
            let shift = target_plane_offset(camera, size, target, WorldVec2::new(f64::from(delta.x), f64::from(delta.y))?)?;
            candidate.pose.set_target(Framing::new(target.try_sub(shift)?, base_span(view))?);
        }
        Mode::Orbit | Mode::OrbitHorizontal | Mode::OrbitVertical => {
            let (camera, target) = camera_setup(view, size)?;
            let azimuth = if mode == Mode::OrbitVertical { 0.0 } else { f64::from(delta.x) * f64::from(theme::VIEW_ORBIT_SENSITIVITY) };
            let elevation = if mode == Mode::OrbitHorizontal { 0.0 } else { f64::from(delta.y) * theme::REAL_ORBIT_ELEVATION_SENSITIVITY };
            if azimuth == 0.0 && elevation == 0.0 { return Ok(view); }
            let direction = orbit_direction(camera.forward().try_scale(-1.0)?, azimuth, elevation)?;
            candidate.pose.set_target(Framing::new(target, base_span(view))?);
            if !matches!(view.kind, ViewKind::Perspective | ViewKind::Orthographic) {
                candidate.kind = ViewKind::Orthographic;
                candidate.shading = "Wireframe";
            }
            candidate.pose.set_direction(direction);
        }
        Mode::FieldOfView if view.kind == ViewKind::Perspective => {
            let (_, target) = camera_setup(view, size)?;
            candidate.pose.set_target(Framing::new(target, base_span(view))?);
            candidate.pose.lock_lens_distance();
            candidate.pose.adjust(mode, delta, extent);
        }
        _ => return Ok(view),
    }
    checked_candidate(candidate, size)
}

/// Fit a selected rectangle on the current optical target plane. Perspective
/// objects at other depths may move differently; this is not object picking.
pub(crate) fn zoom_region(view: ViewState, rect: Rect, region: Rect) -> ViewportResult<ViewState> {
    let size = viewport_size(rect)?;
    let region = region.intersect(rect);
    if !view.display.enabled || region.width() <= 0.0 || region.height() <= 0.0 { return Ok(view); }
    let mut candidate = view;
    if view.screen_mode {
        candidate.screen_pose.zoom_region(rect, region);
        return checked_candidate(candidate, size);
    }
    let (camera, target) = camera_setup(view, size)?;
    let delta = region.center() - rect.center();
    let shift = target_plane_offset(camera, size, target, WorldVec2::new(f64::from(delta.x), f64::from(delta.y))?)?;
    let factor = (rect.width() / region.width()).min(rect.height() / region.height());
    candidate.pose.set_target(Framing::new(target.try_add(shift)?, base_span(view))?);
    candidate.pose.zoom_by(f64::from(factor));
    checked_candidate(candidate, size)
}

/// Canonical and cube diagonal orientations keep the current optical target
/// and target-plane scale, not a screen-relative offset that rotates with it.
pub(crate) fn orient(view: ViewState, kind: ViewKind, direction: Option<[i32; 3]>) -> ViewportResult<ViewState> {
    if kind == view.kind && direction.is_none() { return Ok(view); }
    let size = ViewportSize::new(400.0, 400.0)?;
    let (camera, target) = camera_setup(view, size)?;
    let span = target_plane_offset(camera, size, target, WorldVec2::new(400.0, 0.0)?)?.length()?;
    let mut candidate = view;
    candidate.set_kind(kind);
    candidate.pose.set_framing(Framing::new(target, span.max(maxcraft_viewport::MIN_FRAME_SPAN))?);
    if let Some([x, y, z]) = direction {
        candidate.pose.set_direction(Vec3::new(f64::from(x), f64::from(y), f64::from(z))?.normalized()?);
    }
    checked_candidate(candidate, size)
}

#[derive(Debug)]
struct DrawObject {
    id: NodeId,
    color: Color32,
    selected: bool,
    frozen: bool,
    edges: Vec<WireEdge>,
}

#[derive(Debug, Default)]
struct Frame {
    objects: Vec<DrawObject>,
    failed: usize,
    over_budget: usize,
}

// Reserve a total per-view work budget in addition to the per-mesh cap.
// Charge attempted work even if clipping removes all edges or math fails.
#[derive(Default)]
struct Budget {
    corners: usize,
    vertices: usize,
}

impl Budget {
    fn admit(&mut self, corners: usize, vertices: usize) -> bool {
        let Some(corners) = self.corners.checked_add(corners) else { return false; };
        let Some(vertices) = self.vertices.checked_add(vertices) else { return false; };
        if corners > MAX_WIREFRAME_CORNERS || vertices > MAX_WIREFRAME_VERTICES {
            return false;
        }
        self.corners = corners;
        self.vertices = vertices;
        true
    }
}

/// Read exact world-space bounds of eligible real meshes. Do not frame
/// hidden objects, metadata nodes or objects excluded by the Geometry filter.
/// Failure or an exceeded work budget rejects the fit, not a partial subset.
fn fit_bounds(state: &SceneState, selected_only: bool) -> ViewportResult<Option<Bounds>> {
    let mut bounds: Option<Bounds> = None;
    let mut budget = Budget::default();
    for node in state.nodes() {
        let Some(geometry) = node.geometry() else { continue; };
        if selected_only && !state.is_selected(node.id()) { continue; }
        let props = state.effective_properties(node.id()).map_err(|_| ViewportError::CoordinateRange)?;
        if props.hidden { continue; }
        let estimate = geometry.estimate();
        if !budget.admit(3 * estimate.triangle_faces + 4 * estimate.quad_faces, estimate.vertices) {
            return Err(ViewportError::WorkLimitExceeded);
        }
        let b = state.world_bounds(node.id()).map_err(|_| ViewportError::CoordinateRange)?
            .ok_or(ViewportError::CoordinateRange)?;
        bounds = Some(bounds.map_or(b, |current| current.union(b)));
    }
    Ok(bounds)
}

/// Candidate only; callers record and commit the view after successful fit.
/// Using a conservative sphere means the same frame can survive resize and
/// orientation changes. Check corners in a square view to reject gross
/// numerical failures before changing the current camera.
pub(crate) fn fit_view(view: ViewState, scene: &SceneState, selected_only: bool) -> ViewportResult<Option<ViewState>> {
    if !view.display.enabled || !view.visual.visible(0) { return Ok(None); }
    let Some(bounds) = fit_bounds(scene, selected_only)? else { return Ok(None); };
    let frame = Framing::from_bounds(bounds)?;
    let mut candidate = view;
    candidate.pose.set_framing(frame);
    candidate.screen_pose = Default::default();
    let prepared = camera_for(candidate, ViewportSize::new(400.0, 400.0)?)?;
    let min = bounds.min();
    let max = bounds.max();
    for x in [min.x(), max.x()] {
        for y in [min.y(), max.y()] {
            for z in [min.z(), max.z()] {
                if prepared.project(Vec3::new(x, y, z)?)?.is_none() {
                    return Err(ViewportError::CoordinateRange);
                }
            }
        }
    }
    Ok(Some(candidate))
}

#[cfg(test)]
fn collect(state: &SceneState, view: ViewProjection, geometry_visible: bool) -> Frame {
    collect_lines(state, view, geometry_visible, false)
}

fn collect_lines(state: &SceneState, view: ViewProjection, geometry_visible: bool, bounds_only: bool) -> Frame {
    let mut frame = Frame::default();
    if !geometry_visible {
        return frame;
    }
    let mut budget = Budget::default();
    for node in state.nodes() {
        let Some(geometry) = node.geometry() else { continue; };
        let id = node.id();
        let Ok(props) = state.effective_properties(id) else {
            frame.failed += 1;
            continue;
        };
        if props.hidden {
            continue;
        }
        // Cached local bounds use constant proxy work, not mesh complexity.
        let (corners, vertices) = if bounds_only {
            (2 * BOUNDS_EDGE_COUNT, BOUNDS_VERTEX_COUNT)
        } else {
            let estimate = geometry.estimate();
            (3 * estimate.triangle_faces + 4 * estimate.quad_faces, estimate.vertices)
        };
        if !budget.admit(corners, vertices) {
            frame.over_budget += 1;
            continue;
        }
        let Ok(model) = state.geometry_matrix(id) else {
            frame.failed += 1;
            continue;
        };
        let projected = if bounds_only {
            project_bounds(*geometry.bounds(), model, view)
        } else {
            project_wireframe(geometry.mesh(), model, view)
        };
        match projected {
            Ok(edges) if !edges.is_empty() => {
                let [r, g, b] = props.color.to_array();
                frame.objects.push(DrawObject {
                    id, color: Color32::from_rgb(r, g, b),
                    selected: state.is_selected(id), frozen: props.frozen, edges,
                });
            }
            Ok(_) => {}
            Err(_) => frame.failed += 1,
        }
    }
    // Draw selected geometry last, deterministic by stable node identity.
    frame.objects.sort_by_key(|object| (object.selected, object.id));
    frame
}

fn segment_points(rect: Rect, segment: ScreenSegment) -> [Pos2; 2] {
    [segment.start, segment.end].map(|point| {
        let p = point.position();
        rect.min + Vec2::new(p.x() as f32, p.y() as f32)
    })
}

fn wire_stroke(object: &DrawObject, background: Color32) -> Stroke {
    if object.selected {
        Stroke::new(theme::REAL_SELECTED_WIRE_STROKE, theme::viewport_contrast_ink(background))
    } else if object.frozen {
        Stroke::new(theme::REAL_WIRE_STROKE, theme::REAL_FROZEN_WIRE)
    } else {
        Stroke::new(theme::REAL_WIRE_STROKE, object.color)
    }
}

/// World grid uses exactly the same projection as the meshes. For canonical
/// side views show the corresponding plane through world origin; oblique
/// views use XY. Reference-frame editing remains in the sample mode.
fn grid_segments(view: ViewProjection, kind: ViewKind, grid: GridSettings, reference:crate::viewport_reference::Settings) -> ViewportResult<Vec<(ScreenSegment, i32, bool)>> {
    let active=reference.active_grid_frame();
    let spacing=active.map_or(grid.spacing,|(_,spacing)|spacing);
    if !spacing.is_finite() || spacing <= 0.0 {
        return Err(ViewportError::CoordinateRange);
    }
    let n = grid.extent.clamp(1, 1000);
    let stride = ((n as u32).div_ceil(GRID_MAX_HALF_LINES as u32) as i32).max(1);
    let edge = f64::from(n) * spacing;
    // User grids always project their own XY plane, regardless of
    // camera. Home Grid retains its existing view-dependent planes.
    let pose=if let Some((frame,_))=active {Some((frame.origin()?,frame.orientation()?))} else {None};
    let point = |a,b| {
        if let Some((origin,rotation))=pose {return origin.try_add(rotation.rotate(Vec3::new(a,b,0.0)?)?);}
        match kind {
            ViewKind::Front | ViewKind::Back => Vec3::new(a, 0.0, b),
            ViewKind::Left | ViewKind::Right => Vec3::new(0.0, a, b),
            _ => Vec3::new(a, b, 0.0),
        }
    };
    let mut lines = Vec::new();
    for i in -n / stride..=n / stride {
        let index = i * stride;
        let x = f64::from(index) * spacing;
        for (start, end, horizontal) in [
            (point(-edge, x)?, point(edge, x)?, true),
            (point(x, -edge)?, point(x, edge)?, false),
        ] {
            if let Some(segment) = view.project_segment(start, end)? {
                lines.push((segment, index, horizontal));
            }
        }
    }
    Ok(lines)
}

fn paint_grid(painter: &egui::Painter, rect: Rect, view: ViewProjection, state: ViewState, settings:(GridSettings,crate::viewport_reference::Settings)) -> ViewportResult<()> {
    let (grid,reference)=settings;
    let home=reference.active_grid_frame().is_none();
    for (segment, index, horizontal) in grid_segments(view, state.kind, grid,reference)? {
        let side = home && matches!(state.kind, ViewKind::Left | ViewKind::Right);
        let vertical_z = home && matches!(state.kind, ViewKind::Front | ViewKind::Back | ViewKind::Left | ViewKind::Right);
        let stroke = if index == 0 {
            let color = if horizontal {
                if side { theme::AXIS_YZ } else { theme::AXIS_X }
            } else if vertical_z { theme::AXIS_Z } else { theme::AXIS_YZ };
            Stroke::new(theme::GRID_AXIS_STROKE, color)
        } else if index % grid.major.max(1) == 0 {
            Stroke::new(theme::GRID_MAJOR_STROKE, state.display.grid_color().unwrap_or(theme::GRID_MAJOR))
        } else {
            Stroke::new(theme::GRID_STROKE, state.display.grid_color().unwrap_or(theme::GRID))
        };
        painter.line_segment(segment_points(rect, segment), stroke);
    }
    Ok(())
}

fn notice(painter: &egui::Painter, rect: Rect, text: &str) {
    // Detached paint-only overlay; must not participate in panel sizing.
    let pos = rect.left_top() + Vec2::new(theme::VIEW_MENU_INSET, theme::VIEW_MENU_HEIGHT + theme::VIEW_MENU_INSET);
    let galley = painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(theme::VIEW_LABEL_SIZE),
        theme::viewport_contrast_ink(theme::VIEW_OVERLAY_BACKING));
    painter.rect_filled(Rect::from_min_size(pos, galley.size()), 0.0, theme::VIEW_OVERLAY_BACKING);
    painter.galley(pos, galley, theme::SAFE_FRAME_COLOR);
}

/// Real modes are deliberately explicit. Unsupported saved sample styles
/// fall back to Wireframe, without rewriting the stored preferences.
pub(crate) const REAL_STYLES: &[&str] = &["Default Shading", "Shaded", "Clay", "Consistent Colors", "Edged Faces", "Hidden Line", "Wireframe", "Bounding Box"];

pub(crate) fn real_style(style: &'static str) -> &'static str {
    if REAL_STYLES.contains(&style) { style } else { "Wireframe" }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SurfaceMode {
    Shaded,
    Clay,
    Consistent,
    Edged,
    HiddenLine,
}

fn surface_mode(style: &'static str) -> Option<SurfaceMode> {
    match real_style(style) {
        "Default Shading" | "Shaded" => Some(SurfaceMode::Shaded),
        "Clay" => Some(SurfaceMode::Clay),
        "Consistent Colors" => Some(SurfaceMode::Consistent),
        "Edged Faces" => Some(SurfaceMode::Edged),
        "Hidden Line" => Some(SurfaceMode::HiddenLine),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SurfaceStyle {
    mode: SurfaceMode,
    backdrop: [u8; 3],
}

impl SurfaceStyle {
    fn from_view(state: ViewState) -> Option<Self> {
        let mode = surface_mode(state.shading)?;
        let (background, _) = state.display.menu_backdrop(state.kind == ViewKind::Perspective);
        let [r, g, b, _] = background.to_array();
        Some(Self { mode, backdrop: [r, g, b] })
    }

    fn selection_color(self) -> [u8; 3] {
        if self.mode != SurfaceMode::HiddenLine {
            return theme::REAL_SURFACE_OUTLINE;
        }
        let [r, g, b] = self.backdrop;
        if theme::viewport_contrast_ink(Color32::from_rgb(r, g, b)) == Color32::WHITE {
            theme::REAL_HIDDEN_SELECTED_DARK_BG
        } else {
            theme::REAL_HIDDEN_SELECTED_LIGHT_BG
        }
    }

    fn overlay(self) -> EdgeOverlay {
        EdgeOverlay {
            surface_fill: (self.mode == SurfaceMode::HiddenLine).then_some(self.backdrop),
            selection_color: self.selection_color(),
        }
    }
}

fn shade_size(view: ViewProjection, preset: &str) -> ViewportResult<RasterSize> {
    let side = match preset {
        "Performance" => theme::REAL_SHADED_PERFORMANCE_SIDE,
        "High Quality" => theme::REAL_SHADED_HIGH_SIDE,
        _ => theme::REAL_SHADED_STANDARD_SIDE,
    };
    let size = view.size();
    let scale = (f64::from(side) / size.width().max(size.height())).min(1.0);
    RasterSize::new((size.width() * scale).round().max(1.0) as u32,
        (size.height() * scale).round().max(1.0) as u32)
}

fn surface_color(color: [u8; 3], selected: bool, frozen: bool) -> [u8; 3] {
    let color = if frozen { theme::REAL_FROZEN_SURFACE } else { color };
    if selected {
        color.map(|channel| (f64::from(channel) + (255.0 - f64::from(channel)) * theme::REAL_SHADED_SELECTION_MIX).round() as u8)
    } else { color }
}

/// All eligible objects share one depth buffer. Fail the complete shaded
/// image on a budget or projection failure; do not silently make holes.
/// The caller may explicitly fall back to the existing wireframe adapter.
fn shaded_frame(scene: &SceneState, view: ViewProjection, size: RasterSize, visible: bool, style: SurfaceStyle) -> ViewportResult<Option<ColorFrame>> {
    if !visible { return Ok(None); }
    let light = FlatLight::new(theme::REAL_SHADED_AMBIENT, theme::REAL_SHADED_DIFFUSE,
        Vec3::from_array(theme::REAL_SHADED_LIGHT)?)?;
    let mut budget = Budget::default();
    let mut work = 0_usize;
    let mut inputs = Vec::new();
    let mut lines = Vec::new();
    let mut selected = BTreeSet::new();
    for node in scene.nodes() {
        let Some(geometry) = node.geometry() else { continue; };
        let id = node.id();
        let props = scene.effective_properties(id).map_err(|_| ViewportError::CoordinateRange)?;
        if props.hidden { continue; }
        let estimate = geometry.estimate();
        if !budget.admit(3 * estimate.triangle_faces + 4 * estimate.quad_faces, estimate.vertices) {
            return Err(ViewportError::WorkLimitExceeded);
        }
        // All surface modes now evaluate each source face only once.
        work = work.checked_add(27 * estimate.triangle_faces + 64 * estimate.quad_faces)
            .ok_or(ViewportError::WorkLimitExceeded)?;
        if work > MAX_SURFACE_TRIANGULATION_WORK {
            return Err(ViewportError::WorkLimitExceeded);
        }
        let model = scene.geometry_matrix(id).map_err(|_| ViewportError::CoordinateRange)?;
        let base_color = if style.mode == SurfaceMode::Clay {
            let [r, g, b, _] = theme::STYLE_CLAY.to_array();
            [r, g, b]
        } else {
            props.color.to_array()
        };
        let color = surface_color(base_color, scene.is_selected(id), props.frozen);
        let triangles = if style.mode == SurfaceMode::Consistent {
            project_colored_surface(geometry.mesh(), model, view, id, color)?
        } else {
            project_lit_surface(geometry.mesh(), model, view, id, color, light)?
        };
        if inputs.len() + triangles.len() > MAX_RASTER_TRIANGLES {
            return Err(ViewportError::WorkLimitExceeded);
        }
        inputs.try_reserve(triangles.len()).map_err(|_| ViewportError::AllocationFailed)?;
        inputs.extend(triangles);
        if scene.is_selected(id) { selected.insert(id); }
        if matches!(style.mode, SurfaceMode::Edged | SurfaceMode::HiddenLine) {
            let edges = project_depth_edges(geometry.mesh(), model, view)?;
            if lines.len() + edges.len() > MAX_OVERLAY_EDGES {
                return Err(ViewportError::WorkLimitExceeded);
            }
            lines.try_reserve(edges.len()).map_err(|_| ViewportError::AllocationFailed)?;
            let ink = if scene.is_selected(id) {
                style.selection_color()
            } else if style.mode == SurfaceMode::HiddenLine {
                let [r, g, b] = style.backdrop;
                let [r, g, b, _] = theme::viewport_contrast_ink(Color32::from_rgb(r, g, b)).to_array();
                [r, g, b]
            } else {
                theme::REAL_EDGED_INK
            };
            lines.extend(edges.into_iter().map(|edge| EdgeInput { node: id, edge, color: ink }));
        }
    }
    if inputs.is_empty() && lines.is_empty() { return Ok(None); }
    let frame = render_color(view.size(), size, &inputs)?;
    if lines.is_empty() && selected.is_empty() && style.mode != SurfaceMode::HiddenLine {
        return Ok(Some(frame));
    }
    compose_edges(frame, view.size(), &lines, &selected, style.overlay()).map(Some)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ShadeKey {
    revision: u64,
    view: ViewProjection,
    size: RasterSize,
    visible: bool,
    style: SurfaceStyle,
}

/// One texture per viewport, invalidated by document mutations, camera,
/// dimensions, filter or quality. Failed frames are cached too, preventing
/// repeated expensive failure on idle pointer motion. No scene snapshots.
struct ShadeEntry {
    key: ShadeKey,
    result: ViewportResult<Option<egui::TextureHandle>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LineKey {
    revision: u64,
    view: ViewProjection,
    visible: bool,
    bounds_only: bool,
}

struct LineEntry {
    key: LineKey,
    frame: Frame,
}

// Keep at most one representation per view: a texture, a cached
// projection failure, or a bounded vector of projected original edges.
// No CPU depth/color buffer or scene snapshot survives a successful upload.
#[derive(Default)]
pub(crate) struct ShadeCache {
    entry: Option<ShadeEntry>,
    lines: Option<LineEntry>,
    preview: Option<(NodeId, maxcraft_core::Transform)>,
}

impl ShadeCache {
    pub(crate) fn clear(&mut self) {
        self.entry = None;
        self.lines = None;
        self.preview = None;
    }

    fn line_frame(&mut self, key: LineKey, scene: &SceneState) -> &Frame {
        // Retain a cached surface error while its wireframe fallback is
        // active. Successful surface frames and line frames never coexist.
        if self.lines.as_ref().is_none_or(|entry| entry.key != key) {
            self.lines = None;
            self.lines = Some(LineEntry { key, frame: collect_lines(scene, key.view, key.visible, key.bounds_only) });
        }
        &self.lines.as_ref().expect("line cache initialized").frame
    }

    #[cfg(test)]
    pub(crate) fn has_resources(&self) -> bool {
        self.entry.is_some() || self.lines.is_some()
    }

    fn image(&mut self, painter: &egui::Painter, key: ShadeKey, scene: &SceneState) -> ViewportResult<Option<egui::TextureId>> {
        if self.entry.as_ref().is_none_or(|entry| entry.key != key) {
            self.entry = None;
            self.lines = None;
            let result = shaded_frame(scene, key.view, key.size, key.visible, key.style).and_then(|frame| {
                let Some(frame) = frame else { return Ok(None); };
                // Directly convert opaque/transparent RGBA into egui pixels,
                // removing the intermediate byte vector. Drop CPU buffers
                // before creating the texture.
                let mut pixels = Vec::new();
                pixels.try_reserve_exact(key.size.pixel_count()).map_err(|_| ViewportError::AllocationFailed)?;
                pixels.extend(frame.pixels().iter().map(|&[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a)));
                drop(frame);
                let image = egui::ColorImage { size: [key.size.width() as usize, key.size.height() as usize], pixels };
                Ok(Some(painter.ctx().load_texture("real_shaded_view", image, egui::TextureOptions::NEAREST)))
            });
            self.entry = Some(ShadeEntry { key, result });
        }
        match &self.entry.as_ref().expect("cache initialized").result {
            Ok(texture) => {
                self.lines = None;
                Ok(texture.as_ref().map(egui::TextureHandle::id))
            }
            Err(error) => Err(*error),
        }
    }
}

pub(crate) fn paint(painter: &egui::Painter, rect: Rect, locale: Locale, state: ViewState, scene: &SceneAdapter, settings:(GridSettings,crate::viewport_reference::Settings), cache: &mut ShadeCache) {
    paint_snapshot(painter, rect, locale, state, (scene.state(), scene.revision(), None), settings, cache);
}

/// Render a detached candidate snapshot with the same renderer. Invalidate
/// cached content when its transform differs, even though the document
/// revision has not changed. Returning to the live scene also invalidates it.
pub(crate) fn paint_snapshot(painter: &egui::Painter, rect: Rect, locale: Locale, state: ViewState,
    source: (&SceneState, u64, Option<(NodeId, maxcraft_core::Transform)>), settings:(GridSettings,crate::viewport_reference::Settings), cache: &mut ShadeCache) {
    let (scene, revision, preview) = source;
    if cache.preview != preview {
        cache.clear();
        cache.preview = preview;
    }
    if !state.display.enabled || rect.width() <= 0.0 || rect.height() <= 0.0 {
        cache.clear();
        return;
    }
    let view = ViewportSize::new(f64::from(rect.width()), f64::from(rect.height()))
        .and_then(|size| camera_for(state, size));
    let Ok(view) = view else {
        cache.clear();
        notice(painter, rect, locale.text("Real viewport camera error"));
        return;
    };
    let grid_failed = state.grid && paint_grid(painter, rect, view, state, settings).is_err();
    let mut shaded_failed = false;
    if let Some(style) = SurfaceStyle::from_view(state) {
        let result = shade_size(view, state.preset).and_then(|size| cache.image(painter, ShadeKey {
            revision, view, size, visible: state.visual.visible(0), style,
        }, scene));
        match result {
            Ok(texture) => {
                if let Some(texture) = texture {
                    painter.image(texture, rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
                if grid_failed { notice(painter, rect, locale.text("Grid projection failed")); }
                return;
            }
            Err(_) => shaded_failed = true,
        }
    } else {
        cache.entry = None;
    }
    let frame = cache.line_frame(LineKey {
        revision, view, visible: state.visual.visible(0),
        bounds_only: real_style(state.shading) == "Bounding Box",
    }, scene);
    let (background, _) = state.display.menu_backdrop(state.kind == ViewKind::Perspective);
    for object in &frame.objects {
        let stroke = wire_stroke(object, background);
        for edge in &object.edges {
            painter.line_segment(segment_points(rect, edge.segment), stroke);
        }
    }
    if frame.failed != 0 || frame.over_budget != 0 || grid_failed || shaded_failed {
        let mut message = format!("{}: {} · {}: {}", locale.text("Viewport projection failures"), frame.failed,
            locale.text("Viewport budget omissions"), frame.over_budget);
        if shaded_failed {
            message.push_str(" · ");
            message.push_str(locale.text("Surface preview unavailable; showing wireframe"));
        }
        if grid_failed {
            message.push_str(" · ");
            message.push_str(locale.text("Grid projection failed"));
        }
        notice(painter, rect, &message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::{Quaternion, Transform};
    use maxcraft_geometry::{BoxParams, PrimitiveKind, PrimitiveParams};
    use maxcraft_scene::{LayerProperties, NodeKind, NodeProperties, ObjectColor, SceneCommand, SceneCommandOutcome, SelectionMode};

    fn size() -> ViewportSize {
        ViewportSize::new(600.0, 400.0).unwrap()
    }

    fn view(kind: ViewKind) -> ViewProjection {
        camera_for(ViewState::new(kind), size()).unwrap()
    }

    fn create(scene: &mut SceneAdapter, kind: PrimitiveKind, transform: Transform) -> NodeId {
        let SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreatePrimitive {
            name: kind.key(), transform, params: kind.default_params(),
        }).unwrap() else { panic!("expected node ID"); };
        id
    }

    fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
    fn translation(x: f64, y: f64, z: f64) -> Transform {
        Transform::new(v(x, y, z), Quaternion::IDENTITY, Vec3::ONE)
    }
    fn center(view: ViewProjection, point: Vec3) -> maxcraft_core::Vec2 {
        view.project(point).unwrap().unwrap().position()
    }
    fn near(a: f64, b: f64) { assert!((a-b).abs() < 1e-7, "{a} != {b}"); }

    #[test]
    fn real_pivot_geometry_projection_and_pick_follow_offset_not_pivot() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene,PrimitiveKind::Box,Transform::IDENTITY);
        let camera = view(ViewKind::Top);
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        // The third argument enables geometry rendering. A hidden
        // geometry pass intentionally returns an empty frame.
        let before = collect(scene.state(), camera, true);
        assert_eq!(before.objects.len(), 1);
        assert_eq!(before.objects[0].id, id);
        assert!(!before.objects[0].edges.is_empty());
        let original = before.objects[0].edges.clone();
        let bounds = scene.state().world_bounds(id).unwrap();
        scene.execute(SceneCommand::EditPivot {
            id,transform:translation(3.,0.,0.),edit:maxcraft_scene::PivotEdit::PivotOnly,
        }).unwrap();
        let after = collect(scene.state(), camera, true);
        assert_eq!(after.objects.len(), 1);
        assert_eq!(after.objects[0].id, id);
        assert_eq!(after.objects[0].edges, original);
        assert_eq!(scene.state().world_bounds(id).unwrap(),bounds);
        assert_eq!(pick_point(scene.state(),state,rect,rect.center()).unwrap(),PointPick::Hit(id));
        let p = center(camera,Vec3::new(3.,0.,0.).unwrap());
        let pivot = rect.min + Vec2::new(p.x() as f32,p.y() as f32);
        assert_eq!(pick_point(scene.state(),state,rect,pivot).unwrap(),PointPick::Miss);
        let region = RegionArea::Rectangle(Rect::from_center_size(rect.center(),Vec2::splat(100.)));
        assert_eq!(pick_region(scene.state(),state,rect,region,false).unwrap(),Some(vec![id]));
        scene.undo();
        assert_eq!(scene.state().node(id).unwrap().local_transform(),Transform::IDENTITY);
    }

    #[test]
    fn paint_region_pick_sweeps_between_samples_and_keeps_window_distinct() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let center = rect.center();
        let points = [center-Vec2::new(100.,0.),center+Vec2::new(100.,0.)];
        let before = scene.state().clone();
        let small = RegionArea::Brush { points: &points, radius: 2.0 };
        let large = RegionArea::Brush { points: &points, radius: 150.0 };
        assert_eq!(pick_region(scene.state(),state,rect,small,true).unwrap(),Some(vec![id]));
        assert_eq!(pick_region(scene.state(),state,rect,small,false).unwrap(),Some(vec![]));
        assert_eq!(pick_region(scene.state(),state,rect,large,false).unwrap(),Some(vec![id]));
        assert_eq!(scene.state(),&before);
    }

    #[test]
    fn fence_region_pick_distinguishes_window_crossing_and_invalid_polygon() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let c = rect.center();
        let small = [c+Vec2::new(-2.,-2.),c+Vec2::new(2.,-2.),c+Vec2::new(0.,2.)];
        let large = [c+Vec2::new(-100.,-100.),c+Vec2::new(100.,-100.),c+Vec2::new(100.,100.),c+Vec2::new(-100.,100.)];
        let before = scene.state().clone();
        assert_eq!(pick_region(scene.state(),state,rect,RegionArea::Polygon(&small),false).unwrap(),Some(vec![]));
        assert_eq!(pick_region(scene.state(),state,rect,RegionArea::Polygon(&small),true).unwrap(),Some(vec![id]));
        assert_eq!(pick_region(scene.state(),state,rect,RegionArea::Polygon(&large),false).unwrap(),Some(vec![id]));
        let invalid = [large[0],large[2],large[1],large[3]];
        assert!(pick_region(scene.state(),state,rect,RegionArea::Polygon(&invalid),true).is_err());
        assert_eq!(scene.state(),&before);
    }

    #[test]
    fn circular_region_pick_uses_true_disk_and_viewport_origin() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let small = RegionArea::Circle { center: rect.center(), radius: 2.0 };
        let large = RegionArea::Circle { center: rect.center(), radius: 150.0 };
        let outside = RegionArea::Circle { center: rect.min + Vec2::splat(30.0), radius: 2.0 };
        let before = scene.state().clone();
        assert_eq!(pick_region(scene.state(), state, rect, small, false).unwrap(), Some(vec![]));
        assert_eq!(pick_region(scene.state(), state, rect, small, true).unwrap(), Some(vec![id]));
        assert_eq!(pick_region(scene.state(), state, rect, large, false).unwrap(), Some(vec![id]));
        assert_eq!(pick_region(scene.state(), state, rect, outside, true).unwrap(), Some(vec![]));
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn circular_region_pick_respects_shared_eligibility_and_lock() {
        let mut scene = SceneAdapter::initial();
        let a = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let b = create(&mut scene, PrimitiveKind::Sphere, translation(0.0, 0.0, 3.0));
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let area = RegionArea::Circle { center: rect.center(), radius: 100.0 };
        let ids = pick_region(scene.state(), state, rect, area, true).unwrap().unwrap();
        assert!(ids.contains(&a) && ids.contains(&b));
        scene.execute(SceneCommand::SetNodeProperties { id: b, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        assert_eq!(pick_region(scene.state(), state, rect, area, true).unwrap(), Some(vec![a]));
        scene.execute(SceneCommand::SetSelectionLocked { locked: true }).unwrap();
        assert_eq!(pick_region(scene.state(), state, rect, area, true).unwrap(), None);
    }

    #[test]
    fn region_pick_distinguishes_window_crossing_and_empty_background() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let far = create(&mut scene, PrimitiveKind::Box, translation(1000.0, 0.0, 0.0));
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let small = Rect::from_center_size(rect.center(), Vec2::splat(2.0));
        let before = scene.state().clone();
        assert_eq!(pick_region(scene.state(), state, rect, RegionArea::Rectangle(small), false).unwrap(), Some(vec![]));
        assert_eq!(pick_region(scene.state(), state, rect, RegionArea::Rectangle(small), true).unwrap(), Some(vec![id]));
        assert_eq!(pick_region(scene.state(), state, rect, RegionArea::Rectangle(rect), false).unwrap(), Some(vec![id]));
        assert_eq!(pick_region(scene.state(), state, rect, RegionArea::Rectangle(rect), true).unwrap(), Some(vec![id]));
        assert!(!scene.state().is_selected(far));
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn region_pick_includes_occluded_objects_and_excludes_frozen_geometry() {
        let mut scene = SceneAdapter::initial();
        let a = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let b = create(&mut scene, PrimitiveKind::Sphere, translation(0.0, 0.0, 3.0));
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let ids = pick_region(scene.state(), state, rect, RegionArea::Rectangle(rect), true).unwrap().unwrap();
        assert!(ids.contains(&a) && ids.contains(&b));
        scene.execute(SceneCommand::SetNodeProperties { id: b, properties: maxcraft_scene::NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        assert_eq!(pick_region(scene.state(), state, rect, RegionArea::Rectangle(rect), true).unwrap(), Some(vec![a]));
        scene.execute(SceneCommand::SetSelectionLocked { locked: true }).unwrap();
        assert_eq!(pick_region(scene.state(), state, rect, RegionArea::Rectangle(rect), true).unwrap(), None);
    }

    #[test]
    fn point_pick_uses_viewport_origin_and_all_real_styles() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let before = scene.state().clone();
        let rect = Rect::from_min_size(Pos2::new(73.0, 29.0), Vec2::new(600.0, 400.0));
        for kind in ViewKind::OPTIONS {
            let mut state = ViewState::new(kind);
            for &style in REAL_STYLES {
                state.shading = style;
                let camera = camera_for(state, viewport_size(rect).unwrap()).unwrap();
                // Use a point strictly inside the box, rather than a vertex.
                let point = center(camera, v(0.0, 0.0, 0.5));
                let point = rect.min + Vec2::new(point.x() as f32, point.y() as f32);
                assert_eq!(pick_point(scene.state(), state, rect, point).unwrap(), PointPick::Hit(id), "{kind:?} {style}");
                assert_eq!(pick_point(scene.state(), state, rect, rect.min + Vec2::splat(1.0)).unwrap(), PointPick::Miss);
            }
        }
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn f9d2b3b_working_feature_outside_box_respects_filters_and_lock() {
        use maxcraft_viewport::PlacementTarget;
        let mut scene=SceneAdapter::initial();
        let id=create(&mut scene,PrimitiveKind::Box,Transform::IDENTITY);
        let state=ViewState::new(ViewKind::Top);
        let rect=nav_rect();
        let point=rect.center()+Vec2::new(23.,-23.);
        let pick=|scene:&SceneAdapter,state|pick_working_feature(scene.state(),state,rect,point,PlacementTarget::Vertex,true).unwrap();
        assert_eq!(pick_working_surface(scene.state(),state,rect,point).unwrap(),None);
        let (origin,normal)=pick(&scene,state).unwrap();
        assert!(origin.distance(v(0.5,0.5,1.)).unwrap()<1e-7);
        assert!(normal.unwrap().distance(Vec3::Z).unwrap()<1e-7);
        scene.execute(SceneCommand::SetSelectionLocked {locked:true}).unwrap();
        assert_eq!(pick(&scene,state).unwrap().0,origin);
        scene.execute(SceneCommand::SetNodeProperties {id,properties:NodeProperties {frozen:true,..Default::default()}}).unwrap();
        assert_eq!(pick(&scene,state),None);
        scene.execute(SceneCommand::SetNodeProperties {id,properties:NodeProperties {hidden:true,..Default::default()}}).unwrap();
        assert_eq!(pick(&scene,state),None);
        scene.execute(SceneCommand::SetNodeProperties {id,properties:NodeProperties::default()}).unwrap();
        let mut state=state;
        state.visual.set_visible(0,false);
        assert_eq!(pick(&scene,state),None);
        state.visual.set_visible(0,true);
        // Selection Lock intentionally rejects changes to the selection
        // filter. Verify locked picking above, then unlock before testing
        // the independent filter policy.
        assert_eq!(pick(&scene,state).unwrap().0,origin);
        assert!(scene.state().selection_locked());
        scene.execute(SceneCommand::SetSelectionLocked {locked:false}).unwrap();
        scene.execute(SceneCommand::SetSelectionFilter {filter:maxcraft_scene::SelectionFilter::Kind(NodeKind::Camera)}).unwrap();
        assert_eq!(pick(&scene,state),None);
    }

    #[test]
    fn f9d2b3_working_features_match_visible_box_and_reject_far_edge() {
        use maxcraft_viewport::PlacementTarget;
        let mut scene=SceneAdapter::initial();
        create(&mut scene,PrimitiveKind::Box,Transform::IDENTITY);
        let state=ViewState::new(ViewKind::Top);
        let rect=nav_rect();
        let before=scene.state().clone();
        let camera=camera_for(state,viewport_size(rect).unwrap()).unwrap();
        let at=|world:Vec3| {
            let p=center(camera,world);
            rect.min+Vec2::new(p.x() as f32,p.y() as f32)
        };
        let (point,normal)=pick_working_feature(scene.state(),state,rect,at(v(0.4,0.4,1.)),
            PlacementTarget::Vertex,true).unwrap().unwrap();
        assert!(point.distance(v(0.5,0.5,1.)).unwrap()<1e-7);
        assert!(normal.unwrap().distance(Vec3::Z).unwrap()<1e-7);
        let (point,normal)=pick_working_feature(scene.state(),state,rect,at(v(0.1,0.4,1.)),
            PlacementTarget::Edge,false).unwrap().unwrap();
        assert!(point.distance(v(0.1,0.5,1.)).unwrap()<1e-7);
        assert_eq!(normal,None);
        assert_eq!(pick_working_feature(scene.state(),state,rect,rect.center(),PlacementTarget::Edge,false).unwrap(),None);
        let (point,_)=pick_working_feature(scene.state(),state,rect,at(v(0.2,0.2,1.)),
            PlacementTarget::FaceCenter,false).unwrap().unwrap();
        assert!(point.distance(v(0.,0.,1.)).unwrap()<1e-7);
        assert_eq!(scene.state(),&before);
    }

    #[test]
    fn f9d2b3_working_face_center_rejects_occlusion_at_destination() {
        use maxcraft_viewport::PlacementTarget;
        let mut scene=SceneAdapter::initial();
        create(&mut scene,PrimitiveKind::Box,Transform::IDENTITY);
        create(&mut scene,PrimitiveKind::Box,Transform::new(v(0.,0.,2.),Quaternion::IDENTITY,v(0.2,0.2,0.2)));
        let state=ViewState::new(ViewKind::Top);
        let rect=nav_rect();
        let point=rect.center()+Vec2::new(12.,0.);
        assert!(pick_working_surface(scene.state(),state,rect,point).unwrap().is_some());
        assert_eq!(pick_working_feature(scene.state(),state,rect,point,PlacementTarget::FaceCenter,true).unwrap(),None);
    }

    #[test]
    fn f9d2b1_working_surface_returns_world_point_and_respects_occlusion() {
        let mut scene = SceneAdapter::initial();
        let behind = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let front = create(&mut scene, PrimitiveKind::Box, translation(0.0, 0.0, 3.0));
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let point = |scene: &SceneAdapter| pick_working_surface(scene.state(), state, rect, rect.center()).unwrap();
        let first = point(&scene).unwrap();
        near(first.x(), 0.0);
        near(first.y(), 0.0);
        assert!(first.z() > 3.0);
        scene.execute(SceneCommand::SetNodeProperties { id: front, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        assert_eq!(point(&scene), None);
        scene.execute(SceneCommand::SetNodeProperties { id: front, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        let second = point(&scene).unwrap();
        near(first.z() - second.z(), 3.0);
        assert_eq!(pick_transform_surface(scene.state(), state, rect, rect.center()).unwrap(), PointPick::Hit(behind));
        scene.execute(SceneCommand::SetSelectionLocked { locked: true }).unwrap();
        let before = scene.state().clone();
        assert_eq!(point(&scene), Some(second));
        assert_eq!(pick_working_surface(scene.state(), state, rect, rect.min + Vec2::splat(1.0)).unwrap(), None);
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn f9d2b1_working_surface_respects_display_and_filter() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let mut state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        state.visual.set_visible(0, false);
        assert_eq!(pick_working_surface(scene.state(), state, rect, rect.center()).unwrap(), None);
        state.visual.set_visible(0, true);
        state.display.enabled = false;
        assert_eq!(pick_working_surface(scene.state(), state, rect, rect.center()).unwrap(), None);
        state.display.enabled = true;
        scene.execute(SceneCommand::SetSelectionFilter { filter: maxcraft_scene::SelectionFilter::Kind(NodeKind::Camera) }).unwrap();
        assert_eq!(pick_working_surface(scene.state(), state, rect, rect.center()).unwrap(), None);
    }

    #[test]
    fn point_pick_nearest_visible_node_and_blocked_surface_policy() {
        let mut scene = SceneAdapter::initial();
        let behind = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let front = create(&mut scene, PrimitiveKind::Sphere, translation(0.0, 0.0, 3.0));
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let pick = |scene: &SceneAdapter| pick_point(scene.state(), state, rect, rect.center()).unwrap();
        assert_eq!(pick(&scene), PointPick::Hit(front));
        scene.execute(SceneCommand::SetNodeProperties { id: front, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        assert_eq!(pick(&scene), PointPick::Blocked);
        scene.execute(SceneCommand::SetNodeProperties { id: front, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        assert_eq!(pick(&scene), PointPick::Hit(behind));
        scene.execute(SceneCommand::SetSelectionFilter { filter: maxcraft_scene::SelectionFilter::Kind(NodeKind::Camera) }).unwrap();
        assert_eq!(pick(&scene), PointPick::Blocked);
    }

    #[test]
    fn point_pick_honors_lock_display_and_layer_properties() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let mut state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let layer = scene.state().current_layer();
        scene.execute(SceneCommand::SetLayerProperties { id: layer, properties: LayerProperties { hidden: true, ..Default::default() } }).unwrap();
        assert_eq!(pick_point(scene.state(), state, rect, rect.center()).unwrap(), PointPick::Miss);
        scene.execute(SceneCommand::SetLayerProperties { id: layer, properties: LayerProperties { frozen: true, ..Default::default() } }).unwrap();
        assert_eq!(pick_point(scene.state(), state, rect, rect.center()).unwrap(), PointPick::Blocked);
        scene.execute(SceneCommand::SetLayerProperties { id: layer, properties: LayerProperties::default() }).unwrap();
        scene.execute(SceneCommand::SetSelectionLocked { locked: true }).unwrap();
        assert_eq!(pick_point(scene.state(), state, rect, rect.min).unwrap(), PointPick::Blocked);
        scene.execute(SceneCommand::SetSelectionLocked { locked: false }).unwrap();
        state.visual.set_visible(0, false);
        assert_eq!(pick_point(scene.state(), state, rect, rect.center()).unwrap(), PointPick::Blocked);
        state.visual.set_visible(0, true);
        state.display.enabled = false;
        assert_eq!(pick_point(scene.state(), state, rect, rect.center()).unwrap(), PointPick::Blocked);
    }

    #[test]
    fn point_pick_uses_hierarchy_and_effective_screen_transform() {
        let mut scene = SceneAdapter::initial();
        let SceneCommandOutcome::NodeCreated(parent) = scene.execute(SceneCommand::CreateNode {
            name: "Pick parent", kind: NodeKind::Empty,
            transform: Transform::new(v(2.0, 1.0, 0.0), Quaternion::from_axis_angle(Vec3::Z, 0.3).unwrap(), v(-1.5, 0.5, 1.0)),
        }).unwrap() else { panic!("parent"); };
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::SetParent { id, parent: Some(parent) }).unwrap();
        let mut state = ViewState::new(ViewKind::Top);
        state.screen_mode = true;
        state.screen_pose.adjust(Mode::Pan, Vec2::new(30.0, -20.0), 400.0);
        let rect = nav_rect();
        let camera = camera_for(state, viewport_size(rect).unwrap()).unwrap();
        let target = scene.state().world_matrix(id).unwrap().transform_point(v(0.0, 0.0, 0.5)).unwrap();
        let point = center(camera, target);
        let point = rect.min + Vec2::new(point.x() as f32, point.y() as f32);
        assert_eq!(pick_point(scene.state(), state, rect, point).unwrap(), PointPick::Hit(id));
    }

    #[test]
    fn point_pick_invalid_coordinates_and_overflow_do_not_mutate_scene() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let state = ViewState::new(ViewKind::Top);
        let rect = nav_rect();
        let before = scene.state().clone();
        assert_eq!(pick_point(scene.state(), state, rect, rect.min - Vec2::splat(1.0)), Err(ViewportError::InvalidScreenPoint));
        assert!(pick_point(scene.state(), state, Rect::from_min_size(Pos2::ZERO, Vec2::ZERO), Pos2::ZERO).is_err());
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn all_view_kinds_have_valid_centered_cameras() {
        for kind in ViewKind::OPTIONS {
            let p = center(view(kind), Vec3::ZERO);
            near(p.x(), 300.0);
            near(p.y(), 200.0);
        }
    }

    #[test]
    fn canonical_axes_are_not_mirrored() {
        let cases = [
            (ViewKind::Top, Vec3::X, Vec3::Y),
            (ViewKind::Bottom, v(-1.0, 0.0, 0.0), Vec3::Y),
            (ViewKind::Front, Vec3::X, Vec3::Z),
            (ViewKind::Back, v(-1.0, 0.0, 0.0), Vec3::Z),
            (ViewKind::Left, v(0.0, -1.0, 0.0), Vec3::Z),
            (ViewKind::Right, Vec3::Y, Vec3::Z),
        ];
        for (kind, right, up) in cases {
            near(center(view(kind), right).x(), 340.0);
            near(center(view(kind), up).y(), 160.0);
        }
    }

    #[test]
    fn perspective_distinguishes_depth() {
        let view = view(ViewKind::Perspective);
        assert_ne!(center(view, Vec3::X), center(view, Vec3::Z));
        assert_ne!(view.project(Vec3::X).unwrap().unwrap().depth(), view.project(Vec3::Z).unwrap().unwrap().depth());
    }

    #[test]
    fn zoom_and_pan_reuse_existing_pose() {
        let mut state = ViewState::new(ViewKind::Top);
        state.pose.adjust(Mode::Zoom, Vec2::new(0.0, -100.0), 400.0);
        let zoomed = camera_for(state, size()).unwrap();
        assert!(center(zoomed, Vec3::X).x() > 340.0);
        state.pose.adjust(Mode::Pan, Vec2::new(40.0, 20.0), 400.0);
        let [_, x, y, _, _, _] = state.pose.camera_components();
        assert_eq!([x, y], [0.1, 0.05]);
        let moved = center(camera_for(state, size()).unwrap(), Vec3::ZERO);
        near(moved.x(), 340.0); near(moved.y(), 220.0);
        near(center(view(ViewKind::Top), Vec3::ZERO).x(), 300.0);
    }

    #[test]
    fn aspect_resize_keeps_units_equal_on_both_axes() {
        let state = ViewState::new(ViewKind::Top);
        for (w, h) in [(400.0, 600.0), (600.0, 400.0), (300.0, 300.0)] {
            let view = camera_for(state, ViewportSize::new(w, h).unwrap()).unwrap();
            let x = center(view, Vec3::X);
            let y = center(view, Vec3::Y);
            near(x.x() - w/2.0, h/2.0 - y.y());
            near(x.x() - w/2.0, w.min(h)/10.0);
        }
    }

    #[test]
    fn each_view_projects_all_ten_primitives() {
        let mut scene = SceneAdapter::initial();
        for kind in PrimitiveKind::ALL {
            create(&mut scene, kind, Transform::IDENTITY);
        }
        let before = scene.state().clone();
        for kind in ViewKind::OPTIONS {
            let frame = collect(scene.state(), view(kind), true);
            assert_eq!(frame.objects.len(), 10);
            assert_eq!((frame.failed, frame.over_budget), (0, 0));
            for object in frame.objects {
                assert_eq!(object.edges.len(), scene.state().node(object.id).unwrap().geometry().unwrap().estimate().edges);
            }
        }
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn empty_and_metadata_only_scene_draw_no_objects() {
        let mut scene = SceneAdapter::initial();
        assert!(collect(scene.state(), view(ViewKind::Top), true).objects.is_empty());
        scene.execute(SceneCommand::CreateNode { name: "Metadata", kind: NodeKind::Geometry, transform: Transform::IDENTITY }).unwrap();
        assert!(collect(scene.state(), view(ViewKind::Top), true).objects.is_empty());
    }

    #[test]
    fn geometry_filter_does_not_change_document() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let before = scene.state().clone();
        assert!(collect(scene.state(), view(ViewKind::Top), false).objects.is_empty());
        assert_eq!(collect(scene.state(), view(ViewKind::Top), true).objects.len(), 1);
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn hidden_node_is_not_drawn_and_undo_restores_it() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        assert!(collect(scene.state(), view(ViewKind::Top), true).objects.is_empty());
        scene.undo();
        assert_eq!(collect(scene.state(), view(ViewKind::Top), true).objects.len(), 1);
        scene.redo();
        assert!(collect(scene.state(), view(ViewKind::Top), true).objects.is_empty());
    }

    #[test]
    fn layer_visibility_and_frozen_color_are_resolved() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let layer = scene.state().current_layer();
        scene.execute(SceneCommand::SetLayerProperties { id: layer, properties: LayerProperties { hidden: true, ..Default::default() } }).unwrap();
        assert!(collect(scene.state(), view(ViewKind::Top), true).objects.is_empty());
        scene.execute(SceneCommand::SetLayerProperties { id: layer, properties: LayerProperties { frozen: true, ..Default::default() } }).unwrap();
        let frame = collect(scene.state(), view(ViewKind::Top), true);
        assert!(frame.objects[0].frozen);
        assert_eq!(wire_stroke(&frame.objects[0], theme::VIEW_ORTHOGRAPHIC).color, theme::REAL_FROZEN_WIRE);
    }

    #[test]
    fn layer_color_and_object_override() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let layer = scene.state().current_layer();
        scene.execute(SceneCommand::SetLayerProperties { id: layer, properties: LayerProperties { color: ObjectColor::new(1, 2, 3), ..Default::default() } }).unwrap();
        let c = collect(scene.state(), view(ViewKind::Top), true).objects[0].color;
        assert_eq!(c, Color32::from_rgb(1, 2, 3));
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { color: Some(ObjectColor::new(4, 5, 6)), ..Default::default() } }).unwrap();
        assert_eq!(collect(scene.state(), view(ViewKind::Top), true).objects[0].color, Color32::from_rgb(4, 5, 6));
    }

    #[test]
    fn selected_edges_draw_last_with_contrast() {
        let mut scene = SceneAdapter::initial();
        let a = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let b = create(&mut scene, PrimitiveKind::Sphere, Transform::IDENTITY);
        scene.execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[a] }).unwrap();
        let frame = collect(scene.state(), view(ViewKind::Top), true);
        assert_eq!(frame.objects[0].id, b);
        assert_eq!(frame.objects[1].id, a);
        assert!(frame.objects[1].selected);
        assert_eq!(wire_stroke(&frame.objects[1], Color32::BLACK).color, Color32::WHITE);
        assert_eq!(wire_stroke(&frame.objects[1], Color32::WHITE).color, Color32::BLACK);
    }

    #[test]
    fn transformation_and_hierarchy_match_engine_world_matrix() {
        let mut scene = SceneAdapter::initial();
        let SceneCommandOutcome::NodeCreated(parent) = scene.execute(SceneCommand::CreateNode {
            name: "Parent", kind: NodeKind::Empty, transform: translation(1.0, 1.0, 0.0),
        }).unwrap() else { panic!("expected node"); };
        let transform = Transform::new(v(1.0, 0.0, 0.0), Quaternion::from_axis_angle(Vec3::Z, 0.5).unwrap(), v(-1.0, 2.0, 1.0));
        let id = create(&mut scene, PrimitiveKind::Box, transform);
        scene.execute(SceneCommand::SetParent { id, parent: Some(parent) }).unwrap();
        let view = view(ViewKind::Top);
        let state = scene.state();
        let expected = project_wireframe(state.node(id).unwrap().geometry().unwrap().mesh(), state.world_matrix(id).unwrap(), view).unwrap();
        assert_eq!(collect(state, view, true).objects[0].edges, expected);
    }

    #[test]
    fn modify_and_history_change_projected_edges() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let view = view(ViewKind::Top);
        let original = collect(scene.state(), view, true).objects.remove(0).edges;
        let params: PrimitiveParams = BoxParams { width: 3.0, x_segments: 2, ..Default::default() }.into();
        scene.execute(SceneCommand::SetPrimitiveParams { id, params }).unwrap();
        let edited = collect(scene.state(), view, true).objects.remove(0).edges;
        assert_ne!(original, edited);
        scene.undo();
        assert_eq!(collect(scene.state(), view, true).objects[0].edges, original);
        scene.redo();
        assert_eq!(collect(scene.state(), view, true).objects[0].edges, edited);
    }

    #[test]
    fn create_delete_undo_redo_updates_frame() {
        let mut scene = SceneAdapter::initial();
        let view = view(ViewKind::Top);
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.undo();
        assert!(collect(scene.state(), view, true).objects.is_empty());
        scene.redo();
        assert_eq!(collect(scene.state(), view, true).objects[0].id, id);
        scene.execute(SceneCommand::RemoveNode { id }).unwrap();
        assert!(collect(scene.state(), view, true).objects.is_empty());
        scene.undo();
        assert_eq!(collect(scene.state(), view, true).objects[0].id, id);
    }

    #[test]
    fn clipped_and_outside_objects_are_not_errors() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, translation(7.4, 0.0, 0.0));
        create(&mut scene, PrimitiveKind::Box, translation(100.0, 0.0, 0.0));
        let frame = collect(scene.state(), view(ViewKind::Top), true);
        assert_eq!(frame.objects.len(), 1);
        assert_eq!(frame.objects[0].id, id);
        assert_eq!(frame.failed, 0);
        assert!(frame.objects[0].edges.len() < 12);
        for edge in &frame.objects[0].edges {
            for p in [edge.segment.start.position(), edge.segment.end.position()] {
                assert!((0.0..=600.0).contains(&p.x()));
                assert!((0.0..=400.0).contains(&p.y()));
            }
        }
    }

    #[test]
    fn budget_rejects_without_partially_charging() {
        let mut b = Budget::default();
        assert!(b.admit(MAX_WIREFRAME_CORNERS, 1));
        assert!(!b.admit(1, 2));
        assert_eq!(b.vertices, 1);
        assert!(!b.admit(0, usize::MAX));
        assert!(b.admit(0, MAX_WIREFRAME_VERTICES-1));
        assert!(!b.admit(0, 1));
    }

    #[test]
    fn f9d1_tilted_user_grid_projects_its_own_plane_and_spacing() {
        let view=view(ViewKind::Front);
        let grid=GridSettings {spacing:10.0,extent:2,..Default::default()};
        let settings=crate::viewport_reference::Settings::decode(
            "1,0,0,0,50,50,0,1,50,50,0,2,50,50,0,0,0,0,1000,0,1000,90000,0,0,0,0,0,0,0,0,0,0,0,0,0,0"
        ).unwrap();
        let lines=grid_segments(view,ViewKind::Front,grid,settings).unwrap();
        let (axis,_,_)=lines.iter().find(|(_,i,horizontal)|*i==0 && *horizontal).unwrap();
        assert!(axis.start.position().distance(center(view,v(-1.,0.,1.))).unwrap()<1e-8);
        assert!(axis.end.position().distance(center(view,v(3.,0.,1.))).unwrap()<1e-8);
        let (axis,_,_)=lines.iter().find(|(_,i,horizontal)|*i==0 && !*horizontal).unwrap();
        assert!(axis.start.position().distance(center(view,v(1.,0.,-1.))).unwrap()<1e-8);
        assert!(axis.end.position().distance(center(view,v(1.,0.,3.))).unwrap()<1e-8);
    }

    #[test]
    fn grid_uses_same_world_projection() {
        let view = view(ViewKind::Top);
        let grid = GridSettings { spacing: 1.0, extent: 4, ..Default::default() };
        let lines = grid_segments(view, ViewKind::Top, grid,Default::default()).unwrap();
        let (axis, _, _) = lines.iter().find(|(_, i, horizontal)| *i == 0 && *horizontal).unwrap();
        assert_eq!(axis.start.position(), center(view, v(-4.0, 0.0, 0.0)));
        assert_eq!(axis.end.position(), center(view, v(4.0, 0.0, 0.0)));
    }

    #[test]
    fn grid_work_is_bounded_and_invalid_spacing_rejected() {
        let view = view(ViewKind::Perspective);
        let grid = GridSettings { spacing: 0.1, extent: 1000, ..Default::default() };
        assert!(grid_segments(view, ViewKind::Perspective, grid,Default::default()).unwrap().len() <= 4 * GRID_MAX_HALF_LINES as usize + 2);
        let invalid = GridSettings { spacing: 0.0, ..grid };
        assert!(grid_segments(view, ViewKind::Top, invalid,Default::default()).is_err());
    }

    #[test]
    fn screen_coordinates_respect_panel_offset() {
        let view = view(ViewKind::Top);
        let segment = view.project_segment(Vec3::ZERO, Vec3::X).unwrap().unwrap();
        let rect = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(600.0, 400.0));
        assert_eq!(segment_points(rect, segment), [Pos2::new(400.0, 250.0), Pos2::new(440.0, 250.0)]);
    }

    #[test]
    fn paint_is_read_only_and_does_not_allocate_ui_space() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let before = scene.state().clone();
        let ctx = egui::Context::default();
        for locale in Locale::ALL {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let before_rect = ui.available_rect_before_wrap();
                    let rect = Rect::from_min_size(before_rect.min, Vec2::new(300.0, 200.0));
                    paint(&ui.painter_at(rect), rect, locale, ViewState::new(ViewKind::Perspective), &scene, (GridSettings::default(),Default::default()), &mut ShadeCache::default());
                    assert_eq!(ui.available_rect_before_wrap(), before_rect);
                });
            });
        }
        assert_eq!(scene.state(), &before);
    }


    #[test]
    fn numerical_failure_isolated_to_one_object() {
        let mut scene = SceneAdapter::initial();
        let good = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::CreatePrimitive {
            name: "Extreme",
            transform: Transform::new(Vec3::ZERO, Quaternion::IDENTITY, v(f64::MAX, 1.0, 1.0)),
            params: BoxParams { width: 4.0, ..Default::default() }.into(),
        }).unwrap();
        let before = scene.state().clone();
        let frame = collect(scene.state(), view(ViewKind::Top), true);
        assert_eq!(frame.failed, 1);
        assert_eq!(frame.over_budget, 0);
        assert_eq!(frame.objects.len(), 1);
        assert_eq!(frame.objects[0].id, good);
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn frozen_node_remains_visible() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::SetNodeProperties {
            id, properties: NodeProperties { frozen: true, ..Default::default() },
        }).unwrap();
        let frame = collect(scene.state(), view(ViewKind::Top), true);
        assert_eq!(frame.objects.len(), 1);
        assert!(frame.objects[0].frozen);
        assert!(!frame.objects[0].selected);
    }

    #[test]
    fn screen_framing_is_per_view_and_restorable() {
        let original = ViewState::new(ViewKind::Perspective);
        let mut changed = original;
        changed.screen_mode = true;
        changed.screen_pose.adjust(Mode::Pan, Vec2::new(40.0, 0.0), 400.0);
        let [_, x, y, _, _, _] = changed.screen_pose.camera_components();
        assert_eq!([x, y], [0.1, 0.0]);
        let p = center(camera_for(changed, size()).unwrap(), Vec3::ZERO);
        near(p.x(), 340.0);
        near(p.y(), 200.0);
        changed.screen_mode = false;
        assert_eq!(camera_for(changed, size()).unwrap(), camera_for(original, size()).unwrap());
        near(center(camera_for(original, size()).unwrap(), Vec3::ZERO).x(), 300.0);
    }

    #[test]
    fn fit_remote_objects_in_all_eight_views_and_aspects() {
        let mut scene = SceneAdapter::initial();
        let a = create(&mut scene, PrimitiveKind::Box, translation(1000.0, -2000.0, 300.0));
        let b = create(&mut scene, PrimitiveKind::Sphere, translation(1010.0, -1990.0, 310.0));
        let before = scene.state().clone();
        for kind in ViewKind::OPTIONS {
            let fitted = fit_view(ViewState::new(kind), scene.state(), false).unwrap().unwrap();
            for (w, h) in [(400.0, 400.0), (800.0, 200.0), (200.0, 800.0)] {
                let view = camera_for(fitted, ViewportSize::new(w, h).unwrap()).unwrap();
                for id in [a, b] {
                    let node = scene.state().node(id).unwrap();
                    let model = scene.state().world_matrix(id).unwrap();
                    for &p in node.geometry().unwrap().mesh().vertices() {
                        assert!(view.project(model.transform_point(p).unwrap()).unwrap().is_some(), "{kind:?}");
                    }
                }
            }
        }
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn fit_selected_excludes_other_nodes() {
        let mut scene = SceneAdapter::initial();
        let a = create(&mut scene, PrimitiveKind::Box, translation(1000.0, 0.0, 0.0));
        create(&mut scene, PrimitiveKind::Sphere, translation(-1000.0, 0.0, 0.0));
        scene.execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[a] }).unwrap();
        let selected = fit_view(ViewState::new(ViewKind::Top), scene.state(), true).unwrap().unwrap();
        let all = fit_view(ViewState::new(ViewKind::Top), scene.state(), false).unwrap().unwrap();
        let frame = selected.pose.framing().unwrap();
        assert_eq!(frame.center(), scene.state().world_bounds(a).unwrap().unwrap().center().unwrap());
        assert!(frame.span() < all.pose.framing().unwrap().span());
    }

    #[test]
    fn fit_ignores_hidden_and_metadata_but_includes_frozen() {
        let mut scene = SceneAdapter::initial();
        let visible = create(&mut scene, PrimitiveKind::Box, translation(100.0, 0.0, 0.0));
        let hidden = create(&mut scene, PrimitiveKind::Sphere, translation(-10000.0, 0.0, 0.0));
        scene.execute(SceneCommand::SetNodeProperties { id: hidden, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        scene.execute(SceneCommand::SetNodeProperties { id: visible, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        scene.execute(SceneCommand::CreateNode { name: "Metadata", kind: NodeKind::Geometry, transform: translation(10000.0, 0.0, 0.0) }).unwrap();
        assert_eq!(fit_bounds(scene.state(), false).unwrap(), scene.state().world_bounds(visible).unwrap());
        scene.execute(SceneCommand::SetLayerProperties { id: scene.state().current_layer(), properties: LayerProperties { hidden: true, ..Default::default() } }).unwrap();
        assert!(fit_bounds(scene.state(), false).unwrap().is_none());
    }

    #[test]
    fn fit_empty_filtered_disabled_or_no_selection_is_noop() {
        let mut scene = SceneAdapter::initial();
        let state = ViewState::new(ViewKind::Top);
        assert!(fit_view(state, scene.state(), false).unwrap().is_none());
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        assert!(fit_view(state, scene.state(), true).unwrap().is_none());
        let mut filtered = state;
        filtered.visual.set_visible(0, false);
        assert!(fit_view(filtered, scene.state(), false).unwrap().is_none());
        let mut disabled = state;
        disabled.display.enabled = false;
        assert!(fit_view(disabled, scene.state(), false).unwrap().is_none());
    }

    #[test]
    fn fit_resets_pan_and_screen_zoom_without_resetting_orientation() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Sphere, translation(900.0, 0.0, 0.0));
        let mut state = ViewState::new(ViewKind::Perspective);
        state.pose.adjust(Mode::Orbit, Vec2::new(40.0, 20.0), 400.0);
        state.pose.adjust(Mode::Pan, Vec2::new(50.0, 10.0), 400.0);
        state.screen_mode = true;
        state.screen_pose.adjust(Mode::Zoom, Vec2::new(0.0, -60.0), 400.0);
        let fitted = fit_view(state, scene.state(), false).unwrap().unwrap();
        let [zoom, x, y, yaw, tilt, depth] = fitted.pose.camera_components();
        let old = state.pose.camera_components();
        assert_eq!([zoom, x, y], [1.0, 0.0, 0.0]);
        assert_eq!([yaw, tilt, depth], [old[3], old[4], old[5]]);
        assert_eq!(fitted.screen_pose, Default::default());
        assert!(fitted.screen_mode);
    }

    #[test]
    fn orbit_and_view_switch_preserve_fitted_target() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, translation(1000.0, 20.0, -30.0));
        let mut fitted = fit_view(ViewState::new(ViewKind::Perspective), scene.state(), false).unwrap().unwrap();
        let target = fitted.pose.framing().unwrap().center();
        let previous = camera_for(fitted, size()).unwrap();
        fitted.pose.adjust(Mode::Orbit, Vec2::new(80.0, -40.0), 400.0);
        let orbited = camera_for(fitted, size()).unwrap();
        assert_ne!(previous.view_matrix(), orbited.view_matrix());
        near(center(orbited, target).x(), 300.0);
        near(center(orbited, target).y(), 200.0);
        fitted.set_kind(ViewKind::Front);
        near(center(camera_for(fitted, size()).unwrap(), target).x(), 300.0);
        near(center(camera_for(fitted, size()).unwrap(), target).y(), 200.0);
    }

    #[test]
    fn fit_adapts_clipping_for_large_objects() {
        let mut scene = SceneAdapter::initial();
        let transform = Transform::new(v(100_000.0, 0.0, 0.0), Quaternion::IDENTITY, v(100_000.0, 100_000.0, 100_000.0));
        create(&mut scene, PrimitiveKind::Box, transform);
        for kind in [ViewKind::Top, ViewKind::Perspective] {
            let fitted = fit_view(ViewState::new(kind), scene.state(), false).unwrap().unwrap();
            let frame = collect(scene.state(), camera_for(fitted, size()).unwrap(), true);
            assert_eq!(frame.objects.len(), 1);
            assert_eq!(frame.objects[0].edges.len(), 12);
            assert_eq!(frame.failed, 0);
        }
    }

    #[test]
    fn fit_rejects_bad_world_bounds_without_document_mutation() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::CreatePrimitive {
            name: "Extreme",
            transform: Transform::new(Vec3::ZERO, Quaternion::IDENTITY, v(f64::MAX, 1.0, 1.0)),
            params: BoxParams { width: 4.0, ..Default::default() }.into(),
        }).unwrap();
        let before = scene.state().clone();
        assert!(fit_view(ViewState::new(ViewKind::Top), scene.state(), false).is_err());
        assert_eq!(scene.state(), &before);
    }

    fn nav_rect() -> Rect {
        Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(600.0, 400.0))
    }

    #[test]
    fn real_pan_bakes_world_target_and_orbit_keeps_it() {
        let state = ViewState::new(ViewKind::Perspective);
        let rect = nav_rect();
        let panned = navigate(state, Mode::Pan, Vec2::new(40.0, 20.0), rect).unwrap();
        let target = panned.pose.framing().unwrap().center();
        let camera = camera_for(panned, size()).unwrap();
        near(center(camera, Vec3::ZERO).x(), 340.0);
        near(center(camera, Vec3::ZERO).y(), 220.0);
        let orbited = navigate(panned, Mode::Orbit, Vec2::new(40.0, 20.0), rect).unwrap();
        assert_eq!(orbited.pose.framing().unwrap().center(), target);
        let camera = camera_for(orbited, size()).unwrap();
        near(center(camera, target).x(), 300.0);
        near(center(camera, target).y(), 200.0);
    }

    #[test]
    fn optical_fov_changes_projection_not_eye() {
        let state = ViewState::new(ViewKind::Perspective);
        let rect = nav_rect();
        let before = camera_setup(state, size()).unwrap().0;
        let changed = navigate(state, Mode::FieldOfView, Vec2::new(0.0, 50.0), rect).unwrap();
        let after = camera_setup(changed, size()).unwrap().0;
        assert_eq!(before.eye(), after.eye());
        assert_eq!(before.forward(), after.forward());
        assert_ne!(before.projection(), after.projection());
        let zoomed = navigate(changed, Mode::Zoom, Vec2::new(0.0, -50.0), rect).unwrap();
        let zoomed = camera_setup(zoomed, size()).unwrap().0;
        assert_ne!(zoomed.eye(), after.eye());
        assert_eq!(zoomed.projection(), after.projection());
    }

    #[test]
    fn real_region_centers_target_plane() {
        for kind in [ViewKind::Top, ViewKind::Perspective] {
            let state = ViewState::new(kind);
            let rect = nav_rect();
            let region = Rect::from_center_size(rect.center() + Vec2::new(60.0, -40.0), Vec2::new(300.0, 200.0));
            let (camera, target) = camera_setup(state, size()).unwrap();
            let expected = target.try_add(target_plane_offset(camera, size(), target, WorldVec2::new(60.0, -40.0).unwrap()).unwrap()).unwrap();
            let changed = zoom_region(state, rect, region).unwrap();
            assert_eq!(changed.pose.framing().unwrap().center(), expected);
            assert_eq!(changed.pose.camera_components()[0], 2.0);
            let p = center(camera_for(changed, size()).unwrap(), expected);
            near(p.x(), 300.0); near(p.y(), 200.0);
        }
    }

    #[test]
    fn exact_cube_edges_and_corners_preserve_target() {
        let panned = navigate(ViewState::new(ViewKind::Top), Mode::Pan, Vec2::new(40.0, 20.0), nav_rect()).unwrap();
        let target = panned.pose.framing().unwrap().center();
        for x in [-1, 0, 1] {
            for y in [-1, 0, 1] {
                for z in [-1, 0, 1] {
                    if [x, y, z].iter().filter(|&&a| a != 0).count() < 2 { continue; }
                    let changed = orient(panned, ViewKind::Orthographic, Some([x, y, z])).unwrap();
                    let (camera, actual_target) = camera_setup(changed, size()).unwrap();
                    assert_eq!(actual_target, target);
                    let expected = v(f64::from(x), f64::from(y), f64::from(z)).normalized().unwrap();
                    let actual = camera.forward().try_scale(-1.0).unwrap();
                    near(actual.x(), expected.x()); near(actual.y(), expected.y()); near(actual.z(), expected.z());
                    assert_eq!(crate::viewport_navigation::Pose::decode(&changed.pose.encode()), Some(changed.pose));
                }
            }
        }
    }

    #[test]
    fn canonical_orbit_starts_from_current_direction() {
        let state = ViewState::new(ViewKind::Front);
        let changed = navigate(state, Mode::OrbitHorizontal, Vec2::new(1.0, 100.0), nav_rect()).unwrap();
        assert_eq!(changed.kind, ViewKind::Orthographic);
        let (camera, _) = camera_setup(changed, size()).unwrap();
        near(camera.forward().z(), 0.0);
        assert!(camera.forward().y() > 0.99);
        let raised = navigate(changed, Mode::OrbitVertical, Vec2::new(100.0, 10.0), nav_rect()).unwrap();
        let (camera, _) = camera_setup(raised, size()).unwrap();
        assert!(camera.forward().z() < 0.0);
    }

    #[test]
    fn real_screen_navigation_does_not_change_optical_pose() {
        let mut state = ViewState::new(ViewKind::Perspective);
        state.screen_mode = true;
        let changed = navigate(state, Mode::Pan, Vec2::new(40.0, 20.0), nav_rect()).unwrap();
        assert_eq!(changed.pose, state.pose);
        assert_ne!(changed.screen_pose, state.screen_pose);
        let changed = navigate(changed, Mode::Zoom, Vec2::new(0.0, -50.0), nav_rect()).unwrap();
        assert_eq!(changed.pose, state.pose);
    }

    #[test]
    fn zoom_preserves_loaded_legacy_pan_target() {
        let mut state = ViewState::new(ViewKind::Perspective);
        state.pose.adjust(Mode::Pan, Vec2::new(40.0, 20.0), 400.0);
        let (_, target) = camera_setup(state, size()).unwrap();
        let zoomed = navigate(state, Mode::Zoom, Vec2::new(0.0, -50.0), nav_rect()).unwrap();
        assert_eq!(zoomed.pose.framing().unwrap().center(), target);
        let p = center(camera_for(zoomed, size()).unwrap(), target);
        near(p.x(), 300.0);
        near(p.y(), 200.0);
    }

    #[test]
    fn advanced_pose_survives_saved_home_and_preferences() {
        let mut state = ViewState::new(ViewKind::Perspective);
        state = navigate(state, Mode::Pan, Vec2::new(30.0, 20.0), nav_rect()).unwrap();
        state = navigate(state, Mode::Orbit, Vec2::new(40.0, 10.0), nav_rect()).unwrap();
        state = navigate(state, Mode::FieldOfView, Vec2::new(0.0, 50.0), nav_rect()).unwrap();
        let snapshot = crate::viewport_navigation::Snapshot::from_view(state);
        state.save_home();
        state.saved = Some(snapshot);
        let preferences = crate::viewport_configuration::Preferences {
            views: [state, ViewState::new(ViewKind::Front), ViewState::new(ViewKind::Left), ViewState::new(ViewKind::Top)],
            ..Default::default()
        };
        let decoded = crate::viewport_configuration::Preferences::decode(&preferences.encode()).unwrap();
        assert_eq!(decoded, preferences);
        let mut restored = decoded.views[0];
        restored = navigate(restored, Mode::Pan, Vec2::new(5.0, 5.0), nav_rect()).unwrap();
        restored.reset_home();
        assert_eq!(crate::viewport_navigation::Snapshot::from_view(restored), snapshot);
        assert_eq!(camera_for(restored, size()).unwrap(), camera_for(state, size()).unwrap());
        assert_eq!(crate::viewport_navigation::Snapshot::decode(&snapshot.encode()), Some(snapshot));
    }

    #[test]
    fn zero_delta_and_orthographic_fov_are_noops() {
        let state = ViewState::new(ViewKind::Top);
        assert_eq!(navigate(state, Mode::Pan, Vec2::ZERO, nav_rect()).unwrap(), state);
        assert_eq!(navigate(state, Mode::FieldOfView, Vec2::new(0.0, 50.0), nav_rect()).unwrap(), state);
    }

    #[test]
    fn screen_mode_does_not_change_optical_camera_or_depth() {
        let state = ViewState::new(ViewKind::Perspective);
        let rect = nav_rect();
        let optical = camera_setup(state, size()).unwrap();
        let before = camera_for(state, size()).unwrap();
        let mut changed = state;
        changed.screen_mode = true;
        changed = navigate(changed, Mode::Pan, Vec2::new(40.0, 20.0), rect).unwrap();
        changed = navigate(changed, Mode::Zoom, Vec2::new(0.0, -50.0), rect).unwrap();
        assert_eq!(camera_setup(changed, size()).unwrap(), optical);
        let mapped = camera_for(changed, size()).unwrap();
        let [scale, x, y, _, _, _] = changed.screen_pose.camera_components();
        for point in [Vec3::ZERO, Vec3::X, Vec3::Z] {
            let a = before.project(point).unwrap().unwrap();
            let b = mapped.project(point).unwrap().unwrap();
            near(b.position().x(), 300.0 + (a.position().x() - 300.0) * scale + x * 400.0);
            near(b.position().y(), 200.0 + (a.position().y() - 200.0) * scale + y * 400.0);
            near(a.depth(), b.depth());
        }
        changed.screen_mode = false;
        assert_eq!(camera_for(changed, size()).unwrap(), before);
        changed.screen_mode = true;
        changed.screen_pose = Default::default();
        assert_eq!(camera_for(changed, size()).unwrap(), before);
    }

    #[test]
    fn screen_region_centers_image_without_changing_lens() {
        let mut state = ViewState::new(ViewKind::Perspective);
        state.screen_mode = true;
        let rect = nav_rect();
        let region = Rect::from_center_size(rect.center() + Vec2::new(60.0, -40.0), Vec2::new(300.0, 200.0));
        let optical = camera_setup(state, size()).unwrap();
        let before = camera_for(state, size()).unwrap();
        let point = before.unproject(maxcraft_viewport::ScreenPoint::new(WorldVec2::new(360.0, 160.0).unwrap(), 0.5).unwrap()).unwrap();
        let changed = zoom_region(state, rect, region).unwrap();
        assert_eq!(changed.pose, state.pose);
        assert_eq!(camera_setup(changed, size()).unwrap(), optical);
        let p = center(camera_for(changed, size()).unwrap(), point);
        near(p.x(), 300.0);
        near(p.y(), 200.0);
    }

    #[test]
    fn background_screen_mapping_matches_geometry_mapping() {
        let mut state = ViewState::new(ViewKind::Perspective);
        state.screen_mode = true;
        let rect = nav_rect();
        state.screen_pose.adjust(Mode::Pan, Vec2::new(40.0, -20.0), 400.0);
        state.screen_pose.zoom_screen(Vec2::new(0.0, -30.0), 400.0);
        let before = camera_setup(state, size()).unwrap().0.prepare(size()).unwrap();
        let after = camera_for(state, size()).unwrap();
        for point in [Vec3::ZERO, Vec3::X, Vec3::Z] {
            let projected = before.project(point).unwrap().unwrap().position();
            let position = rect.min + Vec2::new(projected.x() as f32, projected.y() as f32);
            let image = state.screen_pose.transform_rect(rect, Rect::from_center_size(position, Vec2::splat(1.0))).center();
            let geometry = after.project(point).unwrap().unwrap().position();
            assert!((f64::from(image.x - rect.min.x) - geometry.x()).abs() < 1e-4);
            assert!((f64::from(image.y - rect.min.y) - geometry.y()).abs() < 1e-4);
        }
    }

    #[test]
    fn real_shading_modes_and_resolution_caps() {
        assert_eq!(surface_mode("Default Shading"), Some(SurfaceMode::Shaded));
        assert_eq!(surface_mode("Shaded"), Some(SurfaceMode::Shaded));
        assert_eq!(surface_mode("Edged Faces"), Some(SurfaceMode::Edged));
        assert_eq!(surface_mode("Hidden Line"), Some(SurfaceMode::HiddenLine));
        assert_eq!(surface_mode("Clay"), Some(SurfaceMode::Clay));
        assert_eq!(surface_mode("Consistent Colors"), Some(SurfaceMode::Consistent));
        assert_eq!(real_style("Bounding Box"), "Bounding Box");
        assert_eq!(surface_mode("Bounding Box"), None);
        assert_eq!(surface_mode("Wireframe"), None);
        assert_eq!(real_style("Graphite"), "Wireframe");
        let view = camera_for(ViewState::new(ViewKind::Perspective), ViewportSize::new(1600.0, 800.0).unwrap()).unwrap();
        for (preset, side) in [("Performance", 320), ("Standard", 512), ("High Quality", 768)] {
            let size = shade_size(view, preset).unwrap();
            assert_eq!((size.width(), size.height()), (side, side / 2));
        }
    }

    fn test_style(mode: SurfaceMode) -> SurfaceStyle {
        SurfaceStyle { mode, backdrop: [40; 3] }
    }

    #[test]
    fn shaded_scene_resolves_hidden_geometry_and_real_colors() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let view = view(ViewKind::Top);
        let size = RasterSize::new(120, 80).unwrap();
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { color: Some(ObjectColor::new(200, 0, 0)), ..Default::default() } }).unwrap();
        let frame = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Shaded)).unwrap().unwrap();
        assert!(frame.pixels().iter().any(|p| p[0] > 0 && p[1] == 0 && p[2] == 0 && p[3] == 255));
        assert!(shaded_frame(scene.state(), view, size, false, test_style(SurfaceMode::Shaded)).unwrap().is_none());
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        assert!(shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Shaded)).unwrap().is_none());
    }

    #[test]
    fn shaded_selection_and_frozen_color_policy() {
        assert_eq!(surface_color([10, 20, 30], false, false), [10, 20, 30]);
        assert_eq!(surface_color([10, 20, 30], false, true), theme::REAL_FROZEN_SURFACE);
        assert!(surface_color([0, 0, 0], true, false).iter().all(|&value| value > 0));
        assert_eq!(surface_color([255; 3], true, false), [255; 3]);
    }

    #[test]
    fn shaded_scene_failure_rejects_complete_image() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::CreatePrimitive {
            name: "Extreme shaded",
            transform: Transform::new(Vec3::ZERO, Quaternion::IDENTITY, v(f64::MAX, 1.0, 1.0)),
            params: BoxParams { width: 4.0, ..Default::default() }.into(),
        }).unwrap();
        assert!(shaded_frame(scene.state(), view(ViewKind::Top), RasterSize::new(120, 80).unwrap(), true, test_style(SurfaceMode::Shaded)).is_err());
    }

    #[test]
    fn shaded_texture_cache_tracks_revision_camera_quality_and_filter() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let ctx = egui::Context::default();
        let mut cache = ShadeCache::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let painter = ui.painter();
                let mut key = ShadeKey { revision: scene.revision(), view: view(ViewKind::Top), size: RasterSize::new(120, 80).unwrap(), visible: true, style: test_style(SurfaceMode::Shaded) };
                let first = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_eq!(cache.image(painter, key, scene.state()).unwrap(), Some(first));
                scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { color: Some(ObjectColor::new(200, 0, 0)), ..Default::default() } }).unwrap();
                key.revision = scene.revision();
                let changed = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_ne!(changed, first);
                key.view = view(ViewKind::Perspective);
                let oriented = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_ne!(oriented, changed);
                key.size = RasterSize::new(160, 100).unwrap();
                let resized = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_ne!(resized, oriented);
                key.style.mode = SurfaceMode::Edged;
                let edged = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_ne!(edged, resized);
                key.style.mode = SurfaceMode::HiddenLine;
                let hidden = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_ne!(hidden, edged);
                key.style.backdrop = [220; 3];
                let backdrop = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_ne!(backdrop, hidden);
                key.style.mode = SurfaceMode::Clay;
                let clay = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_ne!(clay, backdrop);
                key.style.mode = SurfaceMode::Consistent;
                let consistent = cache.image(painter, key, scene.state()).unwrap().unwrap();
                assert_ne!(consistent, clay);
                key.visible = false;
                assert_eq!(cache.image(painter, key, scene.state()).unwrap(), None);
                cache.clear();
                assert!(cache.entry.is_none());
            });
        });
    }

    #[test]
    fn real_edged_and_hidden_line_use_original_surface_visibility() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let view = view(ViewKind::Top);
        let size = RasterSize::new(120, 80).unwrap();
        let shaded = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Shaded)).unwrap().unwrap();
        let edged = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Edged)).unwrap().unwrap();
        let hidden = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::HiddenLine)).unwrap().unwrap();
        assert!(shaded.visibility().samples().eq(edged.visibility().samples()));
        assert!(shaded.visibility().samples().eq(hidden.visibility().samples()));
        let [r, g, b] = theme::REAL_EDGED_INK;
        assert!(edged.pixels().contains(&[r, g, b, 255]));
        assert!(hidden.pixels().contains(&[40, 40, 40, 255]));
        assert!(hidden.pixels().contains(&[255, 255, 255, 255]));
        assert!(hidden.pixels().contains(&[0; 4]));
    }

    #[test]
    fn surface_modes_respect_geometry_filter_and_hidden_nodes() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let view = view(ViewKind::Perspective);
        let size = RasterSize::new(120, 80).unwrap();
        for mode in [SurfaceMode::Shaded, SurfaceMode::Edged, SurfaceMode::HiddenLine, SurfaceMode::Clay, SurfaceMode::Consistent] {
            assert!(shaded_frame(scene.state(), view, size, false, test_style(mode)).unwrap().is_none());
        }
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        for mode in [SurfaceMode::Shaded, SurfaceMode::Edged, SurfaceMode::HiddenLine, SurfaceMode::Clay, SurfaceMode::Consistent] {
            assert!(shaded_frame(scene.state(), view, size, true, test_style(mode)).unwrap().is_none());
        }
    }

    #[test]
    fn shaded_selected_node_gets_outline() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[id] }).unwrap();
        let frame = shaded_frame(scene.state(), view(ViewKind::Top), RasterSize::new(120, 80).unwrap(), true, test_style(SurfaceMode::Shaded)).unwrap().unwrap();
        let [r, g, b] = theme::REAL_SURFACE_OUTLINE;
        assert!(frame.pixels().contains(&[r, g, b, 255]));
        for (pixel, sample) in frame.pixels().iter().zip(frame.visibility().samples()) {
            if *pixel == [r, g, b, 255] { assert_eq!(sample.unwrap().surface.node, id); }
        }
    }

    #[test]
    fn hidden_line_selected_outline_contrasts_with_dark_and_light_backdrops() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[id] }).unwrap();
        let view = view(ViewKind::Top);
        for (backdrop, expected) in [([40; 3], theme::REAL_HIDDEN_SELECTED_DARK_BG), ([240; 3], theme::REAL_HIDDEN_SELECTED_LIGHT_BG)] {
            let style = SurfaceStyle { mode: SurfaceMode::HiddenLine, backdrop };
            assert_eq!(style.selection_color(), expected);
            let frame = shaded_frame(scene.state(), view, RasterSize::new(120, 80).unwrap(), true, style).unwrap().unwrap();
            let [r, g, b] = expected;
            assert!(frame.pixels().contains(&[r, g, b, 255]));
            let [r, g, b] = backdrop;
            assert!(frame.pixels().contains(&[r, g, b, 255]));
        }
    }

    #[test]
    fn bounds_proxy_uses_cached_geometry_and_full_world_matrix() {
        let mut scene = SceneAdapter::initial();
        let SceneCommandOutcome::NodeCreated(parent) = scene.execute(SceneCommand::CreateNode {
            name: "Parent", kind: NodeKind::Empty,
            transform: Transform::new(v(1.0, 0.0, 0.0), Quaternion::IDENTITY, v(1.5, 0.5, 1.0)),
        }).unwrap() else { panic!("parent"); };
        let id = create(&mut scene, PrimitiveKind::Sphere, Transform::new(Vec3::ZERO,
            Quaternion::from_axis_angle(Vec3::Z, 0.5).unwrap(), Vec3::ONE));
        scene.execute(SceneCommand::SetParent { id, parent: Some(parent) }).unwrap();
        let before = scene.state().clone();
        let view = view(ViewKind::Top);
        let frame = collect_lines(scene.state(), view, true, true);
        assert_eq!((frame.failed, frame.over_budget), (0, 0));
        assert_eq!(frame.objects.len(), 1);
        let object = &frame.objects[0];
        let bounds = scene.state().node(id).unwrap().local_bounds().unwrap();
        assert_eq!(object.edges, project_bounds(bounds, scene.state().world_matrix(id).unwrap(), view).unwrap());
        assert_eq!(object.edges.len(), 12);
        assert!(collect(scene.state(), view, true).objects[0].edges.len() > object.edges.len());
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn bounds_proxy_respects_filter_selection_frozen_and_hidden() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let view = view(ViewKind::Top);
        assert!(collect_lines(scene.state(), view, false, true).objects.is_empty());
        scene.execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[id] }).unwrap();
        let frame = collect_lines(scene.state(), view, true, true);
        assert!(frame.objects[0].selected);
        assert_eq!(wire_stroke(&frame.objects[0], Color32::BLACK).color, Color32::WHITE);
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        let frame = collect_lines(scene.state(), view, true, true);
        assert!(frame.objects[0].frozen);
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        assert!(collect_lines(scene.state(), view, true, true).objects.is_empty());
    }

    #[test]
    fn clay_ignores_object_color_but_preserves_depth_and_lighting() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        let view = view(ViewKind::Perspective);
        let size = RasterSize::new(120, 80).unwrap();
        let before = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Clay)).unwrap().unwrap();
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { color: Some(ObjectColor::new(255, 0, 0)), ..Default::default() } }).unwrap();
        let after = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Clay)).unwrap().unwrap();
        let shaded = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Shaded)).unwrap().unwrap();
        assert_eq!(before.pixels(), after.pixels());
        assert_ne!(after.pixels(), shaded.pixels());
        assert!(after.visibility().samples().eq(shaded.visibility().samples()));
        assert!(after.pixels().iter().filter(|pixel| pixel[3] == 255).collect::<BTreeSet<_>>().len() > 1);
    }

    #[test]
    fn consistent_colors_preserves_exact_effective_rgb_and_depth() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { color: Some(ObjectColor::new(20, 100, 220)), ..Default::default() } }).unwrap();
        let view = view(ViewKind::Perspective);
        let size = RasterSize::new(120, 80).unwrap();
        let frame = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Consistent)).unwrap().unwrap();
        assert!(frame.pixels().contains(&[20, 100, 220, 255]));
        assert!(frame.pixels().iter().all(|pixel| *pixel == [20, 100, 220, 255] || *pixel == [0; 4]));
        let lit = shaded_frame(scene.state(), view, size, true, test_style(SurfaceMode::Shaded)).unwrap().unwrap();
        assert!(frame.visibility().samples().eq(lit.visibility().samples()));
    }

    #[test]
    fn line_cache_reuses_projection_and_invalidates_on_mode_camera_and_revision() {
        let mut scene = SceneAdapter::initial();
        let id = create(&mut scene, PrimitiveKind::Sphere, Transform::IDENTITY);
        let mut cache = ShadeCache::default();
        let mut key = LineKey { revision: scene.revision(), view: view(ViewKind::Top), visible: true, bounds_only: false };
        let original = cache.line_frame(key, scene.state()).objects[0].edges.len();
        // A sentinel verifies that an identical key does not recompute.
        cache.lines.as_mut().unwrap().frame.failed = 7;
        assert_eq!(cache.line_frame(key, scene.state()).failed, 7);
        key.bounds_only = true;
        assert_eq!(cache.line_frame(key, scene.state()).objects[0].edges.len(), 12);
        assert!(original > 12);
        key.view = view(ViewKind::Front);
        cache.line_frame(key, scene.state());
        assert_eq!(cache.lines.as_ref().unwrap().key, key);
        scene.execute(SceneCommand::SetNodeProperties { id, properties: NodeProperties { hidden: true, ..Default::default() } }).unwrap();
        key.revision = scene.revision();
        assert!(cache.line_frame(key, scene.state()).objects.is_empty());
        key.visible = false;
        assert!(cache.line_frame(key, scene.state()).objects.is_empty());
        cache.clear();
        assert!(!cache.has_resources());
    }

    #[test]
    fn all_real_styles_paint_without_scene_mutation_and_clear_resources() {
        let mut scene = SceneAdapter::initial();
        create(&mut scene, PrimitiveKind::Box, Transform::IDENTITY);
        create(&mut scene, PrimitiveKind::Sphere, translation(1.0, 0.0, 0.0));
        let before = scene.state().clone();
        let ctx = egui::Context::default();
        let mut cache = ShadeCache::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(120.0, 80.0));
                for &style in REAL_STYLES {
                    let mut state = ViewState::new(ViewKind::Perspective);
                    state.shading = style;
                    paint(ui.painter(), rect, Locale::En, state, &scene, (GridSettings::default(),Default::default()), &mut cache);
                    if surface_mode(style).is_some() {
                        assert!(matches!(cache.entry.as_ref().map(|entry| &entry.result), Some(Ok(Some(_)))));
                        assert!(cache.lines.is_none());
                    } else {
                        assert!(cache.entry.is_none());
                        assert!(!cache.lines.as_ref().unwrap().frame.objects.is_empty());
                    }
                    assert_eq!(scene.state(), &before);
                }
                let mut disabled = ViewState::new(ViewKind::Perspective);
                disabled.display.enabled = false;
                paint(ui.painter(), rect, Locale::Es, disabled, &scene, (GridSettings::default(),Default::default()), &mut cache);
                assert!(!cache.has_resources());
            });
        });
    }

    #[test]
    fn viewport_messages_have_spanish_translations() {
        for key in ["Real scene supports wireframe only", "Real geometry; wireframe in viewports", "Real viewport camera error",
            "Viewport projection failures", "Viewport budget omissions", "Grid projection failed",
            "Real scene supports wireframe and shaded", "Shaded preview unavailable; showing wireframe",
            "Real geometry; wireframe and shaded in viewports",
            "Real scene supports surface and edge modes", "Surface preview unavailable; showing wireframe",
            "Real scene supports surface, edge and bounds modes"] {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
