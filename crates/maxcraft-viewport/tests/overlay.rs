use maxcraft_core::{Matrix4, NodeId, Vec2, Vec3};
use maxcraft_geometry::{BoxParams, Mesh, PlaneParams, VertexIndex};
use maxcraft_viewport::{
    compose_edges, project_depth_edges, project_lit_surface, project_wireframe, render_color,
    Camera, ColorFrame, EdgeInput, EdgeOverlay, FlatLight, Projection, RasterSize, ViewProjection,
    ViewportError, ViewportSize, MAX_OVERLAY_EDGES, MAX_OVERLAY_SAMPLES,
};
use std::collections::BTreeSet;

const BASE: [u8; 3] = [100, 120, 140];
const INK: [u8; 3] = [10, 20, 30];
const SELECT: [u8; 3] = [250, 250, 250];
const BACK: [u8; 3] = [40, 40, 40];
fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn node(raw: u64) -> NodeId { NodeId::from_raw(raw).unwrap() }
fn view() -> ViewProjection {
    Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y,
        Projection::Orthographic { height: 8.0 }, 1.0, 11.0).unwrap()
        .prepare(ViewportSize::new(32.0, 32.0).unwrap()).unwrap()
}
fn plane(z: f64, extent: f64) -> Mesh {
    Mesh::new(vec![v(-extent, -extent, z), v(extent, -extent, z), v(extent, extent, z), v(-extent, extent, z)],
        vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2), VertexIndex(3)]]).unwrap()
}
fn surfaces(view: ViewProjection, objects: &[(&Mesh, NodeId)]) -> ColorFrame {
    let mut inputs = Vec::new();
    for &(mesh, node) in objects {
        inputs.extend(project_lit_surface(mesh, Matrix4::IDENTITY, view, node, BASE, FlatLight::new(1.0, 0.0, Vec3::Z).unwrap()).unwrap());
    }
    render_color(view.size(), RasterSize::new(32, 32).unwrap(), &inputs).unwrap()
}
fn edges(view: ViewProjection, mesh: &Mesh, node: NodeId) -> Vec<EdgeInput> {
    project_depth_edges(mesh, Matrix4::IDENTITY, view).unwrap().into_iter()
        .map(|edge| EdgeInput { node, edge, color: INK }).collect()
}
fn style(fill: Option<[u8; 3]>) -> EdgeOverlay { EdgeOverlay { surface_fill: fill, selection_color: SELECT } }
fn rgba([r, g, b]: [u8; 3]) -> [u8; 4] { [r, g, b, 255] }
fn pixel(frame: &ColorFrame, x: usize, y: usize) -> [u8; 4] { frame.pixels()[y * 32 + x] }
fn overlay(frame: ColorFrame, view: ViewProjection, inputs: &[EdgeInput], selected: &[NodeId], fill: Option<[u8; 3]>) -> ColorFrame {
    compose_edges(frame, view.size(), inputs, &selected.iter().copied().collect(), style(fill)).unwrap()
}

#[test]
fn depth_edges_reuse_wireframe_and_preserve_incident_faces() {
    let mesh = BoxParams::default().generate().unwrap();
    let view = view();
    let model = Matrix4::translation(v(0.0, 0.0, -5.0));
    let depth = project_depth_edges(&mesh, model, view).unwrap();
    let wire = project_wireframe(&mesh, model, view).unwrap();
    assert_eq!(depth.iter().map(|edge| edge.wire).collect::<Vec<_>>(), wire);
    let topology = mesh.topology();
    for edge in depth {
        let faces: Vec<_> = topology.edge(edge.wire.edge).unwrap().uses().iter().map(|usage| usage.face).collect();
        assert_eq!(edge.incident_faces(), faces);
        assert!(edge.incident_faces().windows(2).all(|pair| pair[0] < pair[1]));
    }
}

#[test]
fn quad_has_no_triangulation_diagonal_in_overlay() {
    let mesh = plane(-5.0, 2.0);
    let view = view();
    let edges = edges(view, &mesh, node(1));
    assert_eq!(edges.len(), 4);
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &edges, &[], None);
    assert_eq!(pixel(&frame, 16, 16), rgba(BASE));
    assert_eq!(pixel(&frame, 8, 16), rgba(INK));
    assert_eq!(pixel(&frame, 16, 8), rgba(INK));
}

#[test]
fn front_surface_hides_edges_of_object_behind_it() {
    let near = plane(-3.0, 3.0);
    let far = plane(-7.0, 2.0);
    let view = view();
    let edges = edges(view, &far, node(2));
    let frame = overlay(surfaces(view, &[(&near, node(1)), (&far, node(2))]), view, &edges, &[], None);
    assert!(!frame.pixels().contains(&rgba(INK)));
    assert_eq!(pixel(&frame, 8, 16), rgba(BASE));
}

#[test]
fn nonincident_faces_of_same_node_hide_edges() {
    let near = plane(-3.0, 3.0);
    let far = plane(-7.0, 2.0);
    let mut vertices = near.vertices().to_vec();
    vertices.extend_from_slice(far.vertices());
    let mesh = Mesh::new(vertices, vec![
        vec![VertexIndex(0), VertexIndex(1), VertexIndex(2), VertexIndex(3)],
        vec![VertexIndex(4), VertexIndex(5), VertexIndex(6), VertexIndex(7)],
    ]).unwrap();
    let view = view();
    let mut edges = edges(view, &mesh, node(1));
    edges.retain(|edge| edge.edge.incident_faces()[0].0 == 1);
    assert_eq!(edges.len(), 4);
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &edges, &[], None);
    assert!(!frame.pixels().contains(&rgba(INK)));
}

#[test]
fn partial_occlusion_preserves_uncovered_edge_portions() {
    let far = plane(-7.0, 2.0);
    let near = Mesh::new(vec![v(-3.0, -1.0, -3.0), v(3.0, -1.0, -3.0), v(3.0, 1.0, -3.0), v(-3.0, 1.0, -3.0)],
        vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2), VertexIndex(3)]]).unwrap();
    let view = view();
    let frame = overlay(surfaces(view, &[(&near, node(1)), (&far, node(2))]), view, &edges(view, &far, node(2)), &[], None);
    assert_eq!(pixel(&frame, 8, 9), rgba(INK));
    assert_eq!(pixel(&frame, 8, 16), rgba(BASE));
    assert_eq!(pixel(&frame, 8, 23), rgba(INK));
}

#[test]
fn incident_sloped_face_keeps_visible_edge_without_global_bias() {
    let mesh = Mesh::new(vec![v(-2.0, -2.0, -3.0), v(2.0, -2.0, -7.0), v(2.0, 2.0, -7.0), v(-2.0, 2.0, -3.0)],
        vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2), VertexIndex(3)]]).unwrap();
    let view = view();
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &edges(view, &mesh, node(1)), &[], None);
    for x in 8..24 { assert_eq!(pixel(&frame, x, 8), rgba(INK)); }
}

#[test]
fn hidden_line_replaces_surface_fill_without_filling_background() {
    let mesh = plane(-5.0, 2.0);
    let view = view();
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &edges(view, &mesh, node(1)), &[], Some(BACK));
    assert_eq!(pixel(&frame, 16, 16), rgba(BACK));
    assert_eq!(pixel(&frame, 8, 16), rgba(INK));
    assert_eq!(pixel(&frame, 0, 0), [0; 4]);
    assert_eq!(frame.visibility().sample(16, 16).unwrap().surface.node, node(1));
}

#[test]
fn outlines_only_visible_selected_surface_boundaries() {
    let mesh = plane(-5.0, 2.0);
    let view = view();
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &[], &[node(1)], None);
    assert_eq!(pixel(&frame, 8, 16), rgba(SELECT));
    assert_eq!(pixel(&frame, 23, 16), rgba(SELECT));
    assert_eq!(pixel(&frame, 16, 16), rgba(BASE));
    assert_eq!(pixel(&frame, 7, 16), [0; 4]);
    assert_eq!(frame.pixels().iter().filter(|&&p| p == rgba(SELECT)).count(), 60);
}

#[test]
fn fully_occluded_selection_has_no_outline() {
    let near = plane(-3.0, 3.0);
    let far = plane(-7.0, 2.0);
    let view = view();
    let frame = overlay(surfaces(view, &[(&near, node(1)), (&far, node(2))]), view, &[], &[node(2)], None);
    assert!(!frame.pixels().contains(&rgba(SELECT)));
}

#[test]
fn partially_occluded_selection_stays_on_its_visible_pixels() {
    let far = plane(-7.0, 3.0);
    let near = plane(-3.0, 1.0);
    let view = view();
    let frame = overlay(surfaces(view, &[(&near, node(1)), (&far, node(2))]), view, &[], &[node(2)], None);
    assert_eq!(pixel(&frame, 16, 16), rgba(BASE));
    assert_eq!(pixel(&frame, 11, 16), rgba(SELECT));
    for (color, sample) in frame.pixels().iter().zip(frame.visibility().samples()) {
        if *color == rgba(SELECT) { assert_eq!(sample.unwrap().surface.node, node(2)); }
    }
}

#[test]
fn clipping_at_viewport_border_does_not_create_selection_rectangle() {
    let mesh = plane(-5.0, 20.0);
    let view = view();
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &[], &[node(1)], None);
    assert!(frame.pixels().iter().all(|pixel| *pixel == rgba(BASE)));
}

#[test]
fn edge_depth_and_ties_are_independent_of_submission_order() {
    let mesh = plane(-5.0, 2.0);
    let view = view();
    let mut a = edges(view, &mesh, node(2));
    let mut b = edges(view, &mesh, node(1));
    for edge in &mut b { edge.color = SELECT; }
    a.append(&mut b);
    let expected = overlay(surfaces(view, &[]), view, &a, &[], None);
    a.reverse();
    let actual = overlay(surfaces(view, &[]), view, &a, &[], None);
    assert_eq!(expected.pixels(), actual.pixels());
    assert_eq!(pixel(&actual, 8, 16), rgba(SELECT));
    let far = plane(-7.0, 2.0);
    let mut combined = edges(view, &far, node(1));
    for edge in &mut combined { edge.color = SELECT; }
    combined.extend(edges(view, &mesh, node(2)));
    let frame = overlay(surfaces(view, &[]), view, &combined, &[], None);
    assert_eq!(pixel(&frame, 8, 16), rgba(INK));
}

#[test]
fn overlay_preserves_surface_depth_and_provenance() {
    let mesh = plane(-5.0, 2.0);
    let view = view();
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &edges(view, &mesh, node(1)), &[node(1)], Some(BACK));
    assert!(frame.visibility().samples().eq(surfaces(view, &[(&mesh, node(1))]).visibility().samples()));
}

#[test]
fn screen_transform_moves_edges_and_surfaces_together() {
    let mesh = plane(-5.0, 2.0);
    let view = view().with_screen_transform(0.5, Vec2::new(4.0, 0.0).unwrap()).unwrap();
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &edges(view, &mesh, node(1)), &[], None);
    assert_eq!(pixel(&frame, 16, 16), rgba(INK));
    assert_eq!(pixel(&frame, 20, 16), rgba(BASE));
    assert_eq!(pixel(&frame, 8, 16), [0; 4]);
}

#[test]
fn mismatched_logical_viewport_rejects_edges() {
    let mesh = plane(-5.0, 2.0);
    let view = view();
    let result = compose_edges(surfaces(view, &[]), ViewportSize::new(4.0, 4.0).unwrap(),
        &edges(view, &mesh, node(1)), &BTreeSet::new(), style(None));
    assert_eq!(result.unwrap_err(), ViewportError::InvalidScreenPoint);
}

#[test]
fn edge_count_limit_rejects_before_preparation() {
    let mesh = PlaneParams::default().generate().unwrap();
    let model = Matrix4::translation(v(0.0, 0.0, -5.0));
    let view = view();
    let edge = project_depth_edges(&mesh, model, view).unwrap().remove(0);
    let inputs = vec![EdgeInput { node: node(1), edge, color: INK }; MAX_OVERLAY_EDGES + 1];
    assert_eq!(compose_edges(surfaces(view, &[]), view.size(), &inputs, &BTreeSet::new(), style(None)).unwrap_err(), ViewportError::WorkLimitExceeded);
}

#[test]
fn sample_budget_rejects_before_allocating_edge_winners() {
    let mesh = plane(-5.0, 4.0);
    let view = view();
    // A long vertical/horizontal edge across an 8192x1 raster. Use a
    // horizontal original edge, so each submission costs 8192 samples.
    let edge = edges(view, &mesh, node(1)).into_iter().find(|edge| {
        let s = edge.edge.wire.segment;
        s.start.position().y() == s.end.position().y()
    }).unwrap();
    let count = MAX_OVERLAY_SAMPLES / 8192 + 1;
    let inputs = vec![edge; count];
    let frame = render_color(view.size(), RasterSize::new(8192, 1).unwrap(), &[]).unwrap();
    assert_eq!(compose_edges(frame, view.size(), &inputs, &BTreeSet::new(), style(None)).unwrap_err(), ViewportError::WorkLimitExceeded);
}

#[test]
fn perspective_line_depth_crosses_front_plane_at_expected_pixels() {
    let view = Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y,
        Projection::Perspective { fov_y: std::f64::consts::FRAC_PI_2 }, 1.0, 11.0).unwrap()
        .prepare(ViewportSize::new(32.0, 32.0).unwrap()).unwrap();
    let sloping = Mesh::new(vec![v(-1.5, 0.0, -2.0), v(6.0, 0.0, -8.0), v(0.0, 1.0, -4.0)],
        vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)]]).unwrap();
    let occluder = plane(-4.0, 5.0);
    let mut lines = edges(view, &sloping, node(2));
    lines.retain(|input| input.edge.wire.edge.endpoints() == [VertexIndex(0), VertexIndex(1)]);
    assert_eq!(lines.len(), 1);
    let frame = overlay(surfaces(view, &[(&occluder, node(1))]), view, &lines, &[], None);
    assert_eq!(pixel(&frame, 8, 16), rgba(INK));
    assert_eq!(pixel(&frame, 24, 16), rgba(BASE));
    let segment = &mut lines[0].edge.wire.segment;
    std::mem::swap(&mut segment.start, &mut segment.end);
    let reversed = overlay(surfaces(view, &[(&occluder, node(1))]), view, &lines, &[], None);
    assert_eq!(frame.pixels(), reversed.pixels());
}

#[test]
fn point_projected_edge_uses_nearer_endpoint_in_both_directions() {
    let view = view();
    let mesh = Mesh::new(vec![v(0.0, 0.0, -2.0), v(0.0, 0.0, -8.0), v(1.0, 0.0, -3.0)],
        vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)]]).unwrap();
    let occluder = plane(-4.0, 2.0);
    let mut lines = edges(view, &mesh, node(2));
    lines.retain(|input| input.edge.wire.edge.endpoints() == [VertexIndex(0), VertexIndex(1)]);
    assert_eq!(lines.len(), 1);
    let frame = overlay(surfaces(view, &[(&occluder, node(1))]), view, &lines, &[], None);
    assert_eq!(pixel(&frame, 16, 16), rgba(INK));
    let segment = &mut lines[0].edge.wire.segment;
    std::mem::swap(&mut segment.start, &mut segment.end);
    let reversed = overlay(surfaces(view, &[(&occluder, node(1))]), view, &lines, &[], None);
    assert_eq!(frame.pixels(), reversed.pixels());
}

#[test]
fn exact_viewport_boundary_edges_stay_in_last_pixel() {
    let mesh = plane(-5.0, 4.0);
    let view = view();
    let frame = overlay(surfaces(view, &[(&mesh, node(1))]), view, &edges(view, &mesh, node(1)), &[], None);
    for step in 0..32 {
        assert_eq!(pixel(&frame, step, 0), rgba(INK));
        assert_eq!(pixel(&frame, step, 31), rgba(INK));
        assert_eq!(pixel(&frame, 0, step), rgba(INK));
        assert_eq!(pixel(&frame, 31, step), rgba(INK));
    }
    assert_eq!(pixel(&frame, 16, 16), rgba(BASE));
}
