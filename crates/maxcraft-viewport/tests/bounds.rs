use maxcraft_core::{Bounds, Matrix4, Quaternion, Vec2, Vec3};
use maxcraft_geometry::{PrimitiveKind, VertexIndex};
use maxcraft_viewport::{project_bounds, Camera, Projection, ViewProjection, ViewportError, ViewportSize, BOUNDS_EDGE_COUNT, BOUNDS_VERTEX_COUNT};

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn bounds() -> Bounds { Bounds::new(v(-1.0, -2.0, -6.0), v(1.0, 2.0, -4.0)).unwrap() }
fn view() -> ViewProjection {
    Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y,
        Projection::Orthographic { height: 8.0 }, 1.0, 11.0).unwrap()
        .prepare(ViewportSize::new(32.0, 32.0).unwrap()).unwrap()
}
fn corner(bounds: Bounds, index: VertexIndex) -> Vec3 {
    let min = bounds.min().to_array();
    let max = bounds.max().to_array();
    Vec3::from_array(std::array::from_fn(|axis| if index.0 & (1 << axis) == 0 { min[axis] } else { max[axis] })).unwrap()
}

#[test]
fn full_box_has_twelve_unique_edges_and_eight_corners() {
    let edges = project_bounds(bounds(), Matrix4::IDENTITY, view()).unwrap();
    assert_eq!(edges.len(), BOUNDS_EDGE_COUNT);
    let mut vertices = std::collections::BTreeSet::new();
    let mut keys = std::collections::BTreeSet::new();
    for edge in edges {
        let [a, b] = edge.edge.endpoints();
        assert_eq!((a.0 ^ b.0).count_ones(), 1);
        vertices.extend([a, b]);
        assert!(keys.insert(edge.edge));
        assert_eq!(edge.segment, view().project_segment(corner(bounds(), a), corner(bounds(), b)).unwrap().unwrap());
    }
    assert_eq!(vertices.len(), BOUNDS_VERTEX_COUNT);
}

#[test]
fn affine_box_keeps_local_orientation_and_hierarchy() {
    let rotate = Matrix4::rotation(Quaternion::from_axis_angle(Vec3::Z, 0.4).unwrap());
    let parent = Matrix4::translation(v(0.3, -0.5, 0.0)).try_mul(Matrix4::scaling(v(-1.2, 0.75, 1.0))).unwrap();
    let model = parent.try_mul(rotate).unwrap();
    let edges = project_bounds(bounds(), model, view()).unwrap();
    assert_eq!(edges.len(), 12);
    for edge in edges {
        let [a, b] = edge.edge.endpoints();
        assert_eq!(edge.segment, view().project_segment(model.transform_point(corner(bounds(), a)).unwrap(), model.transform_point(corner(bounds(), b)).unwrap()).unwrap().unwrap());
    }
    assert_ne!(project_bounds(bounds(), model, view()).unwrap(), project_bounds(bounds().transformed(model).unwrap(), Matrix4::IDENTITY, view()).unwrap());
}

#[test]
fn planar_linear_and_point_bounds_have_no_duplicate_world_edges() {
    for (min, max, expected) in [
        (v(-1.0, -1.0, -5.0), v(1.0, 1.0, -5.0), 4),
        (v(-1.0, 0.0, -5.0), v(1.0, 0.0, -5.0), 1),
        (v(0.0, 0.0, -5.0), v(0.0, 0.0, -5.0), 1),
    ] {
        let edges = project_bounds(Bounds::new(min, max).unwrap(), Matrix4::IDENTITY, view()).unwrap();
        assert_eq!(edges.len(), expected);
        if min == max { assert_eq!(edges[0].segment.start, edges[0].segment.end); }
    }
}

#[test]
fn singular_model_collapses_box_to_plane_line_or_point() {
    let translation = Matrix4::translation(v(0.0, 0.0, -5.0));
    for (scale, expected) in [(v(1.0, 1.0, 0.0), 4), (v(1.0, 0.0, 0.0), 1), (Vec3::ZERO, 1)] {
        let model = translation.try_mul(Matrix4::scaling(scale)).unwrap();
        assert_eq!(project_bounds(bounds(), model, view()).unwrap().len(), expected);
    }
}

#[test]
fn clipping_preserves_visible_parts_without_synthetic_cap_edges() {
    let bounds = Bounds::new(v(-6.0, -1.0, -6.0), v(2.0, 1.0, -4.0)).unwrap();
    let edges = project_bounds(bounds, Matrix4::IDENTITY, view()).unwrap();
    assert_eq!(edges.len(), 8);
    for edge in edges {
        let [a, b] = edge.edge.endpoints();
        assert_eq!(edge.segment, view().project_segment(corner(bounds, a), corner(bounds, b)).unwrap().unwrap());
        for point in [edge.segment.start, edge.segment.end] {
            assert!((0.0..=32.0).contains(&point.position().x()));
            assert!((0.0..=32.0).contains(&point.position().y()));
        }
    }
}

#[test]
fn fully_outside_box_and_point_are_omitted() {
    assert!(project_bounds(bounds(), Matrix4::translation(v(100.0, 0.0, 0.0)), view()).unwrap().is_empty());
    assert!(project_bounds(Bounds::from_point(v(100.0, 0.0, -5.0)), Matrix4::IDENTITY, view()).unwrap().is_empty());
}

#[test]
fn perspective_near_plane_clips_edges() {
    let view = Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y,
        Projection::Perspective { fov_y: std::f64::consts::FRAC_PI_2 }, 1.0, 11.0).unwrap()
        .prepare(ViewportSize::new(32.0, 32.0).unwrap()).unwrap();
    let bounds = Bounds::new(v(-0.25, -0.25, -4.0), v(0.25, 0.25, 0.5)).unwrap();
    let edges = project_bounds(bounds, Matrix4::IDENTITY, view).unwrap();
    assert_eq!(edges.len(), 8);
    assert!(edges.iter().flat_map(|edge| [edge.segment.start, edge.segment.end]).any(|point| point.depth() < 1e-10));
}

#[test]
fn screen_transform_applies_to_bound_edges() {
    let original = view();
    let mapped = original.with_screen_transform(0.5, Vec2::new(2.0, 1.0).unwrap()).unwrap();
    let a = project_bounds(bounds(), Matrix4::IDENTITY, original).unwrap();
    let b = project_bounds(bounds(), Matrix4::IDENTITY, mapped).unwrap();
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert_eq!(a.edge, b.edge);
        for (a, b) in [(a.segment.start, b.segment.start), (a.segment.end, b.segment.end)] {
            assert!((b.position().x() - (16.0 + 0.5 * (a.position().x() - 16.0) + 2.0)).abs() < 1e-10);
            assert!((b.position().y() - (16.0 + 0.5 * (a.position().y() - 16.0) + 1.0)).abs() < 1e-10);
            assert_eq!(a.depth(), b.depth());
        }
    }
}

#[test]
fn all_primitive_bounds_project_without_mesh_changes() {
    let view = Camera::look_at(v(7.0, -9.0, 8.0), Vec3::ZERO, Vec3::Z,
        Projection::Orthographic { height: 30.0 }, 0.1, 100.0).unwrap()
        .prepare(ViewportSize::new(128.0, 128.0).unwrap()).unwrap();
    for kind in PrimitiveKind::ALL {
        let primitive = kind.default_params().evaluate().unwrap();
        let before = primitive.mesh().clone();
        let bounds = *primitive.bounds();
        assert!(primitive.mesh().vertices().iter().all(|&point| bounds.contains(point)));
        assert_eq!(project_bounds(bounds, Matrix4::IDENTITY, view).unwrap().len(), if kind == PrimitiveKind::Plane { 4 } else { 12 });
        assert_eq!(primitive.mesh(), &before);
    }
}

#[test]
fn invalid_model_and_numeric_overflow_are_errors() {
    let view = view();
    let projective = Matrix4::from_rows([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 1.0, 1.0]]).unwrap();
    assert_eq!(project_bounds(bounds(), projective, view), Err(ViewportError::NonAffineModel));
    assert!(matches!(project_bounds(bounds(), Matrix4::scaling(v(1.0, f64::MAX, 1.0)), view), Err(ViewportError::Math(_))));
}
