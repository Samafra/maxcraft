use maxcraft_core::{Matrix4, NodeId, Vec2, Vec3};
use maxcraft_geometry::{BoxParams, FaceIndex, PrimitiveKind};
use maxcraft_viewport::{
    project_surface, rasterize, Camera, ClipPoint, Projection, RasterFrame, RasterSize,
    RasterTriangle, SurfaceId, SurfaceTriangle, ViewProjection, ViewportError, ViewportSize,
    MAX_RASTER_DIMENSION, MAX_RASTER_PIXELS, MAX_RASTER_PIXEL_TESTS, MAX_RASTER_TRIANGLES,
};

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn size() -> RasterSize { RasterSize::new(8, 8).unwrap() }
fn logical() -> ViewportSize { ViewportSize::new(8.0, 8.0).unwrap() }
fn camera(lens: Projection, viewport: ViewportSize) -> ViewProjection {
    Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y, lens, 1.0, 11.0).unwrap().prepare(viewport).unwrap()
}
fn ortho() -> ViewProjection { camera(Projection::Orthographic { height: 8.0 }, logical()) }
fn id(node: u64, face: usize, triangle: usize) -> SurfaceId {
    SurfaceId { node: NodeId::from_raw(node).unwrap(), face: FaceIndex(face), source_triangle: triangle }
}
fn input(points: [[f64; 3]; 3], key: SurfaceId) -> RasterTriangle {
    let clip = points.map(|[x, y, depth]| ClipPoint::from_array([x / 4.0 - 1.0, 1.0 - y / 4.0, depth * 2.0 - 1.0, 1.0]).unwrap());
    let triangle = ortho().project_clip_triangle(clip).unwrap();
    assert_eq!(triangle.len(), 1);
    RasterTriangle { node: key.node, surface: SurfaceTriangle { face: key.face, source_triangle: key.source_triangle, triangle: triangle[0] } }
}
fn tri(depth: f64, key: SurfaceId) -> RasterTriangle {
    input([[0.0, 0.0, depth], [8.0, 0.0, depth], [0.0, 8.0, depth]], key)
}
fn render(inputs: &[RasterTriangle]) -> RasterFrame { rasterize(logical(), size(), inputs).unwrap() }
fn count(frame: &RasterFrame) -> usize { frame.samples().flatten().count() }
fn near(a: f64, b: f64) { assert!((a - b).abs() < 1e-10, "{a} != {b}"); }

#[test]
fn raster_size_checks_axes_and_total_before_allocation() {
    for (w, h) in [(0, 1), (1, 0), (MAX_RASTER_DIMENSION + 1, 1), (1, u32::MAX)] {
        assert_eq!(RasterSize::new(w, h), Err(ViewportError::InvalidRasterSize));
    }
    assert_eq!(RasterSize::new(4096, 2048), Err(ViewportError::WorkLimitExceeded));
    let full = RasterSize::new(2048, 2048).unwrap();
    assert_eq!(full.pixel_count(), MAX_RASTER_PIXELS);
    assert_eq!((full.width(), full.height()), (2048, 2048));
}

#[test]
fn empty_frame_is_background_and_bounds_are_checked() {
    let frame = render(&[]);
    assert_eq!(frame.size(), size());
    assert_eq!(frame.pixel_tests(), 0);
    assert_eq!(frame.samples().len(), 64);
    assert!(frame.samples().all(|sample| sample.is_none()));
    for (x, y) in [(0, 0), (7, 7), (8, 0), (0, 8), (u32::MAX, u32::MAX)] {
        assert_eq!(frame.sample(x, y), None);
    }
}

#[test]
fn right_triangle_matches_exact_pixel_center_coverage() {
    let key = id(7, 2, 3);
    let frame = render(&[tri(0.25, key)]);
    assert_eq!(count(&frame), 28);
    assert_eq!(frame.pixel_tests(), 64);
    for y in 0..8 {
        for x in 0..8 {
            let sample = frame.sample(x, y);
            assert_eq!(sample.is_some(), x + y < 7);
            if let Some(sample) = sample {
                assert_eq!(sample.surface, key);
                assert_eq!(sample.depth, 0.25);
            }
        }
    }
}

#[test]
fn reversed_and_cyclic_winding_have_identical_samples() {
    let key = id(1, 0, 0);
    let a = [0.0, 0.0, 0.125];
    let b = [8.0, 0.0, 0.75];
    let c = [0.0, 8.0, 0.5];
    let expected = render(&[input([a, b, c], key)]);
    for points in [[b, c, a], [c, a, b], [a, c, b], [b, a, c], [c, b, a]] {
        let actual = render(&[input(points, key)]);
        assert!(expected.samples().eq(actual.samples()));
    }
}

#[test]
fn two_triangles_cover_square_without_cracks_or_double_coverage() {
    let a = tri(0.5, id(1, 0, 0));
    let b = input([[8.0, 8.0, 0.5], [0.0, 8.0, 0.5], [8.0, 0.0, 0.5]], id(2, 0, 0));
    let fa = render(&[a]);
    let fb = render(&[b]);
    let both = render(&[a, b]);
    assert_eq!(count(&fa) + count(&fb), 64);
    assert_eq!(count(&both), 64);
    for (left, right) in fa.samples().zip(fb.samples()) {
        assert_ne!(left.is_some(), right.is_some());
    }
}

#[test]
fn horizontal_shared_edge_has_single_owner_at_centers() {
    let a = input([[0.0, 3.5, 0.5], [8.0, 3.5, 0.5], [4.0, 0.0, 0.5]], id(1, 0, 0));
    let b = input([[8.0, 3.5, 0.5], [0.0, 3.5, 0.5], [4.0, 8.0, 0.5]], id(2, 0, 0));
    let fa = render(&[a]);
    let fb = render(&[b]);
    for x in 0..8 {
        assert!(fa.sample(x, 3).is_none());
        assert!(fb.sample(x, 3).is_some());
    }
}

#[test]
fn vertical_shared_edge_has_single_owner_at_centers() {
    let a = input([[3.5, 0.0, 0.5], [3.5, 8.0, 0.5], [0.0, 4.0, 0.5]], id(1, 0, 0));
    let b = input([[3.5, 8.0, 0.5], [3.5, 0.0, 0.5], [8.0, 4.0, 0.5]], id(2, 0, 0));
    let fa = render(&[a]);
    let fb = render(&[b]);
    for y in 0..8 {
        assert!(fa.sample(3, y).is_none());
        assert!(fb.sample(3, y).is_some());
    }
}

#[test]
fn subpixel_shared_edges_use_identical_snapping() {
    let a = [0.1, 0.2, 0.5];
    let b = [7.6, 0.2, 0.5];
    let c = [7.6, 7.7, 0.5];
    let d = [0.1, 7.7, 0.5];
    let first = input([a, b, c], id(1, 0, 0));
    let second = input([c, d, a], id(2, 0, 0));
    let fa = render(&[first]);
    let fb = render(&[second]);
    assert_eq!(count(&fa) + count(&fb), 64);
    assert!(fa.samples().zip(fb.samples()).all(|(a, b)| a.is_some() != b.is_some()));
}

#[test]
fn collapsed_after_subpixel_quantization_is_omitted() {
    let input = input([[1.0, 1.0, 0.5], [1.0001, 1.0, 0.5], [1.0, 1.0001, 0.5]], id(1, 0, 0));
    let frame = render(&[input]);
    assert_eq!(count(&frame), 0);
    assert_eq!(frame.pixel_tests(), 0);
}

#[test]
fn triangle_between_pixel_centers_does_not_cover_any() {
    let input = input([[1.1, 1.1, 0.5], [1.2, 1.1, 0.5], [1.1, 1.2, 0.5]], id(1, 0, 0));
    assert_eq!(count(&render(&[input])), 0);
}

#[test]
fn nearest_depth_wins_regardless_of_submission_order() {
    let far = tri(0.8, id(1, 0, 0));
    let near = tri(0.2, id(2, 0, 0));
    let first = render(&[far, near]);
    let second = render(&[near, far]);
    assert!(first.samples().eq(second.samples()));
    assert_eq!(first.sample(0, 0).unwrap().surface, near.id());
}

#[test]
fn exact_near_and_far_depth_are_valid_fragments() {
    let key = id(1, 0, 0);
    for depth in [0.0, 1.0] {
        let frame = render(&[tri(depth, key)]);
        assert_eq!(frame.sample(0, 0).unwrap().depth, depth);
        assert!(frame.sample(7, 7).is_none());
    }
    let frame = render(&[tri(1.0, key), tri(0.0, id(2, 0, 0))]);
    assert_eq!(frame.sample(0, 0).unwrap().depth, 0.0);
}

#[test]
fn exact_ties_choose_node_face_then_source_triangle() {
    let keys = [id(2, 0, 0), id(1, 3, 0), id(1, 2, 8), id(1, 2, 4)];
    let inputs = keys.map(|key| tri(0.5, key));
    let mut reversed = inputs;
    reversed.reverse();
    let first = render(&inputs);
    let second = render(&reversed);
    assert!(first.samples().eq(second.samples()));
    assert_eq!(first.sample(0, 0).unwrap().surface, keys[3]);
}

#[test]
fn close_but_unequal_depths_are_not_treated_as_ties() {
    let farther = tri(0.5 + 1e-12, id(1, 0, 0));
    let closer = tri(0.5, id(2, 0, 0));
    assert_eq!(render(&[farther, closer]).sample(0, 0).unwrap().surface, closer.id());
}

#[test]
fn barycentric_depth_matches_analytic_plane() {
    let key = id(1, 0, 0);
    let frame = render(&[input([[0.0, 0.0, 0.125], [8.0, 0.0, 0.625], [0.0, 8.0, 0.875]], key)]);
    for y in 0..8 {
        for x in 0..8 {
            if let Some(sample) = frame.sample(x, y) {
                let expected = 0.125 + 0.5 * (f64::from(x) + 0.5) / 8.0 + 0.75 * (f64::from(y) + 0.5) / 8.0;
                near(sample.depth, expected);
            }
        }
    }
}

#[test]
fn intersecting_depth_planes_change_visible_owner_per_pixel() {
    let a = input([[0.0, 0.0, 0.125], [8.0, 0.0, 0.875], [0.0, 8.0, 0.125]], id(1, 0, 0));
    let b = tri(0.5, id(2, 0, 0));
    let frame = render(&[a, b]);
    assert_eq!(frame.sample(0, 0).unwrap().surface, a.id());
    assert_eq!(frame.sample(5, 0).unwrap().surface, b.id());
    assert!(frame.samples().eq(render(&[b, a]).samples()));
}

#[test]
fn perspective_depth_is_linear_in_screen_not_corrected_twice() {
    let view = camera(Projection::Perspective { fov_y: std::f64::consts::FRAC_PI_2 }, logical());
    // Distinct W values; integer screen vertices (2,2), (6,2), (2,6).
    let points = [v(-1.0, 1.0, -2.0), v(2.0, 2.0, -4.0), v(-4.0, -4.0, -8.0)];
    let triangle = view.project_triangle(points).unwrap()[0];
    let input = RasterTriangle { node: id(1, 0, 0).node, surface: SurfaceTriangle { face: FaceIndex(0), source_triangle: 0, triangle } };
    let frame = render(&[input]);
    let depths = triangle.vertices().map(|v| v.point().depth());
    let expected = 0.75 * depths[0] + 0.125 * depths[1] + 0.125 * depths[2];
    let sample = frame.sample(2, 2).unwrap();
    near(sample.depth, expected);
    let p = maxcraft_viewport::ScreenPoint::new(Vec2::new(2.5, 2.5).unwrap(), sample.depth).unwrap();
    let world = view.unproject(p).unwrap();
    let normal = points[1].try_sub(points[0]).unwrap().cross(points[2].try_sub(points[0]).unwrap()).unwrap();
    near(world.try_sub(points[0]).unwrap().dot(normal).unwrap(), 0.0);
}

#[test]
fn output_resolution_is_independent_of_logical_dimensions() {
    let input = tri(0.25, id(1, 0, 0));
    let frame = rasterize(logical(), RasterSize::new(16, 8).unwrap(), &[input]).unwrap();
    assert_eq!(frame.samples().len(), 128);
    assert!(frame.sample(0, 0).is_some());
    assert!(frame.sample(10, 0).is_some());
    assert!(frame.sample(15, 7).is_none());
    assert_eq!(count(&frame), 64);
}

#[test]
fn row_major_samples_match_coordinate_queries() {
    let frame = render(&[tri(0.25, id(1, 0, 0))]);
    for (index, sample) in frame.samples().enumerate() {
        assert_eq!(sample, frame.sample((index % 8) as u32, (index / 8) as u32));
    }
}

#[test]
fn mismatched_viewport_outside_coordinates_are_rejected() {
    let input = tri(0.5, id(1, 0, 0));
    let result = rasterize(ViewportSize::new(4.0, 4.0).unwrap(), size(), &[input]);
    assert_eq!(result.unwrap_err(), ViewportError::InvalidScreenPoint);
}

#[test]
fn input_triangle_budget_is_checked_before_preparation() {
    let inputs = vec![tri(0.5, id(1, 0, 0)); MAX_RASTER_TRIANGLES + 1];
    assert_eq!(rasterize(logical(), size(), &inputs).unwrap_err(), ViewportError::WorkLimitExceeded);
}

#[test]
fn clipped_fan_fills_viewport_and_keeps_provenance() {
    let view = ortho();
    let source = [v(-16.0, -12.0, -5.0), v(16.0, -12.0, -5.0), v(0.0, 20.0, -5.0)];
    let triangles = view.project_triangle(source).unwrap();
    assert_eq!(triangles.len(), 2);
    let key = id(5, 6, 7);
    let inputs: Vec<_> = triangles.into_iter().map(|triangle| RasterTriangle { node: key.node, surface: SurfaceTriangle { face: key.face, source_triangle: key.source_triangle, triangle } }).collect();
    let frame = render(&inputs);
    assert_eq!(count(&frame), 64);
    assert!(frame.samples().flatten().all(|sample| sample.surface == key));
    assert_eq!(inputs.iter().map(|input| count(&render(&[*input]))).sum::<usize>(), 64);
}

#[test]
fn real_boxes_occlude_each_other_with_original_face_identity() {
    let viewport = ViewportSize::new(64.0, 64.0).unwrap();
    let size = RasterSize::new(64, 64).unwrap();
    let view = camera(Projection::Orthographic { height: 8.0 }, viewport);
    let mesh = BoxParams::default().generate().unwrap();
    let mut inputs = Vec::new();
    for (node, z) in [(1, -7.0), (2, -3.0)] {
        inputs.extend(project_surface(&mesh, Matrix4::translation(v(0.0, 0.0, z)), view).unwrap().into_iter()
            .map(|surface| RasterTriangle { node: NodeId::from_raw(node).unwrap(), surface }));
    }
    let frame = rasterize(viewport, size, &inputs).unwrap();
    let sample = frame.sample(32, 32).unwrap();
    assert_eq!(sample.surface.node, NodeId::from_raw(2).unwrap());
    assert!(sample.surface.face.0 < mesh.face_count());
    inputs.reverse();
    assert!(frame.samples().eq(rasterize(viewport, size, &inputs).unwrap().samples()));
}

#[test]
fn all_primitive_defaults_produce_visible_samples() {
    let viewport = ViewportSize::new(128.0, 128.0).unwrap();
    let size = RasterSize::new(128, 128).unwrap();
    let view = Camera::look_at(v(7.0, -9.0, 8.0), Vec3::ZERO, Vec3::Z,
        Projection::Orthographic { height: 20.0 }, 0.1, 100.0).unwrap().prepare(viewport).unwrap();
    for kind in PrimitiveKind::ALL {
        let evaluated = kind.default_params().evaluate().unwrap();
        let mesh = evaluated.mesh();
        let node = NodeId::from_raw(1).unwrap();
        let inputs: Vec<_> = project_surface(mesh, Matrix4::IDENTITY, view).unwrap().into_iter()
            .map(|surface| RasterTriangle { node, surface }).collect();
        let frame = rasterize(viewport, size, &inputs).unwrap();
        assert!(count(&frame) > 0, "{kind:?}");
        assert!(frame.samples().flatten().all(|sample| sample.surface.node == node && sample.surface.face.0 < mesh.face_count() && (0.0..=1.0).contains(&sample.depth)));
    }
}

#[test]
fn screen_transform_changes_coverage_not_flat_depth() {
    let view = ortho();
    let points = [v(4.5, -0.5, -5.0), v(6.5, -0.5, -5.0), v(5.5, 1.5, -5.0)];
    assert!(view.project_triangle(points).unwrap().is_empty());
    let mapped = view.with_screen_transform(1.0, Vec2::new(-4.0, 0.0).unwrap()).unwrap();
    let inputs: Vec<_> = mapped.project_triangle(points).unwrap().into_iter()
        .map(|triangle| RasterTriangle { node: id(1, 0, 0).node, surface: SurfaceTriangle { face: FaceIndex(0), source_triangle: 0, triangle } }).collect();
    let frame = render(&inputs);
    assert!(count(&frame) > 0);
    for sample in frame.samples().flatten() { near(sample.depth, 0.4); }
}

#[test]
fn stable_error_code_for_invalid_raster_size() {
    assert_eq!(ViewportError::InvalidRasterSize.code(), "viewport.invalid_raster_size");
    assert_eq!(ViewportError::InvalidRasterSize.to_string(), "viewport.invalid_raster_size");
}

#[test]
fn public_work_limit_rejects_overdraw_before_pixel_buffer_allocation() {
    // All triangles cover the full raster bounding box. The limit counts
    // candidates, even when the visible half or previous depth would reject.
    let large = RasterSize::new(2048, 2048).unwrap();
    let count = MAX_RASTER_PIXEL_TESTS / large.pixel_count() + 1;
    let inputs = vec![tri(0.5, id(1, 0, 0)); count];
    assert_eq!(rasterize(logical(), large, &inputs).unwrap_err(), ViewportError::WorkLimitExceeded);
}

#[test]
fn partial_occlusion_preserves_uncovered_far_surface() {
    let far = tri(0.75, id(1, 0, 0));
    let near = input([[0.0, 0.0, 0.25], [4.0, 0.0, 0.25], [0.0, 4.0, 0.25]], id(2, 0, 0));
    let frame = render(&[far, near]);
    assert_eq!(count(&frame), count(&render(&[far])));
    assert_eq!(frame.sample(0, 0).unwrap().surface, near.id());
    assert_eq!(frame.sample(4, 0).unwrap().surface, far.id());
    assert!(frame.sample(7, 7).is_none());
    assert!(frame.samples().eq(render(&[near, far]).samples()));
}
