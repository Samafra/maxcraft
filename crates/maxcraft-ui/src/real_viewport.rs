//! Read-only scene-to-viewport adapter. The engine clips real polygon edges;
//! this module maps persisted UI pose, display preferences and scene metadata
//! to egui paint commands. It never mutates document or sample state.
use crate::viewport_controls::{ViewKind, ViewState};
use crate::viewport_precision::GridSettings;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use maxcraft_core::{Bounds, NodeId, Vec3};
use maxcraft_i18n::Locale;
use maxcraft_scene::SceneState;
use maxcraft_theme as theme;
use maxcraft_viewport::{
    project_wireframe, Camera, Framing, Projection, ScreenSegment, ViewProjection, ViewportError,
    ViewportResult, ViewportSize, WireEdge, MAX_WIREFRAME_CORNERS, MAX_WIREFRAME_VERTICES,
};

// Provisional camera framing in scene units. The shorter screen dimension
// spans ten units at default zoom. A full navigation/fit contract follows.
const DEFAULT_SPAN: f64 = 10.0;
const NEAR: f64 = 0.01;
const FAR: f64 = 10_000.0;
const GRID_MAX_HALF_LINES: i32 = 128;

fn camera_for(view: ViewState, size: ViewportSize) -> ViewportResult<ViewProjection> {
    let pose = view.pose;
    let framing = if view.screen_mode { pose.with_screen(view.screen_pose) } else { pose };
    let [zoom, offset_x, offset_y, _, _, _] = framing.camera_components();
    let [_, _, _, yaw, tilt, depth] = pose.camera_components();
    let extent = size.width().min(size.height());
    let base_span = pose.framing().map_or(DEFAULT_SPAN, Framing::span);
    let center = pose.framing().map_or(Vec3::ZERO, Framing::center);
    let span = base_span / zoom;
    let vertical = span * size.height() / extent;
    // Canonical axes match the tested look-at conventions. Oblique views
    // reuse the existing yaw/tilt controls, not a second mutable camera.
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
            (Vec3::new(radial * cos, radial * sin, z)?.normalized()?, Vec3::Z)
        }
    };
    let forward = direction.try_scale(-1.0)?;
    let right = forward.cross(up)?.normalized()?;
    let up = right.cross(forward)?.normalized()?;
    let target = center.try_add(right.try_scale(-offset_x * span)?)?
        .try_add(up.try_scale(offset_y * span)?)?;
    let (projection, distance) = if view.kind == ViewKind::Perspective {
        let fov_y = (50.0 * depth).clamp(15.0, 100.0).to_radians();
        (Projection::Perspective { fov_y }, vertical / (2.0 * (fov_y * 0.5).tan()))
    } else {
        (Projection::Orthographic { height: vertical }, if pose.framing().is_some() { (base_span * 2.0).max(100.0) } else { 100.0 })
    };
    let eye = target.try_add(direction.try_scale(distance)?)?;
    // Fitted scenes may be much larger or smaller than the original preview.
    // Keep both clipping planes finite and the near/far ratio representable.
    let (near, far) = if pose.framing().is_some() {
        let far = FAR.max(distance * 4.0 + base_span * 2.0);
        let near = (distance * 1e-4).max(far * 1e-12).min(distance * 0.1);
        (near, far)
    } else { (NEAR, FAR) };
    Camera::look_at(eye, target, up, projection, near, far)?.prepare(size)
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

fn collect(state: &SceneState, view: ViewProjection, geometry_visible: bool) -> Frame {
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
        let estimate = geometry.estimate();
        let corners = 3 * estimate.triangle_faces + 4 * estimate.quad_faces;
        if !budget.admit(corners, estimate.vertices) {
            frame.over_budget += 1;
            continue;
        }
        let Ok(model) = state.world_matrix(id) else {
            frame.failed += 1;
            continue;
        };
        match project_wireframe(geometry.mesh(), model, view) {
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
fn grid_segments(view: ViewProjection, kind: ViewKind, grid: GridSettings) -> ViewportResult<Vec<(ScreenSegment, i32, bool)>> {
    if !grid.spacing.is_finite() || grid.spacing <= 0.0 {
        return Err(ViewportError::CoordinateRange);
    }
    let n = grid.extent.clamp(1, 1000);
    let stride = ((n as u32).div_ceil(GRID_MAX_HALF_LINES as u32) as i32).max(1);
    let edge = f64::from(n) * grid.spacing;
    let point = |a, b| match kind {
        ViewKind::Front | ViewKind::Back => Vec3::new(a, 0.0, b),
        ViewKind::Left | ViewKind::Right => Vec3::new(0.0, a, b),
        _ => Vec3::new(a, b, 0.0),
    };
    let mut lines = Vec::new();
    for i in -n / stride..=n / stride {
        let index = i * stride;
        let x = f64::from(index) * grid.spacing;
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

fn paint_grid(painter: &egui::Painter, rect: Rect, view: ViewProjection, state: ViewState, grid: GridSettings) -> ViewportResult<()> {
    for (segment, index, horizontal) in grid_segments(view, state.kind, grid)? {
        let side = matches!(state.kind, ViewKind::Left | ViewKind::Right);
        let vertical_z = matches!(state.kind, ViewKind::Front | ViewKind::Back | ViewKind::Left | ViewKind::Right);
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

pub(crate) fn paint(painter: &egui::Painter, rect: Rect, locale: Locale, state: ViewState, scene: &SceneState, grid: GridSettings) {
    if !state.display.enabled || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let view = ViewportSize::new(f64::from(rect.width()), f64::from(rect.height()))
        .and_then(|size| camera_for(state, size));
    let Ok(view) = view else {
        notice(painter, rect, locale.text("Real viewport camera error"));
        return;
    };
    let grid_failed = state.grid && paint_grid(painter, rect, view, state, grid).is_err();
    let frame = collect(scene, view, state.visual.visible(0));
    let (background, _) = state.display.menu_backdrop(state.kind == ViewKind::Perspective);
    for object in &frame.objects {
        let stroke = wire_stroke(object, background);
        for edge in &object.edges {
            painter.line_segment(segment_points(rect, edge.segment), stroke);
        }
    }
    if frame.failed != 0 || frame.over_budget != 0 || grid_failed {
        let mut message = format!("{}: {} · {}: {}", locale.text("Viewport projection failures"), frame.failed,
            locale.text("Viewport budget omissions"), frame.over_budget);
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
    use crate::{SceneAdapter, viewport_navigation::Mode};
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
    fn grid_uses_same_world_projection() {
        let view = view(ViewKind::Top);
        let grid = GridSettings { spacing: 1.0, extent: 4, ..Default::default() };
        let lines = grid_segments(view, ViewKind::Top, grid).unwrap();
        let (axis, _, _) = lines.iter().find(|(_, i, horizontal)| *i == 0 && *horizontal).unwrap();
        assert_eq!(axis.start.position(), center(view, v(-4.0, 0.0, 0.0)));
        assert_eq!(axis.end.position(), center(view, v(4.0, 0.0, 0.0)));
    }

    #[test]
    fn grid_work_is_bounded_and_invalid_spacing_rejected() {
        let view = view(ViewKind::Perspective);
        let grid = GridSettings { spacing: 0.1, extent: 1000, ..Default::default() };
        assert!(grid_segments(view, ViewKind::Perspective, grid).unwrap().len() <= 4 * GRID_MAX_HALF_LINES as usize + 2);
        let invalid = GridSettings { spacing: 0.0, ..grid };
        assert!(grid_segments(view, ViewKind::Top, invalid).is_err());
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
                    paint(&ui.painter_at(rect), rect, locale, ViewState::new(ViewKind::Perspective), scene.state(), GridSettings::default());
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

    #[test]
    fn viewport_messages_have_spanish_translations() {
        for key in ["Real scene supports wireframe only", "Real geometry; wireframe in viewports", "Real viewport camera error",
            "Viewport projection failures", "Viewport budget omissions", "Grid projection failed"] {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
