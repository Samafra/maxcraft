use maxcraft_core::{Matrix4, Vec2, Vec3};
use maxcraft_geometry::{BoxParams, FaceIndex, GeometryError, Mesh, PlaneParams, PrimitiveKind, VertexIndex};
use maxcraft_viewport::{
    clip_triangle, project_surface, Camera, ClipPoint, Projection, ScreenTriangle,
    ViewProjection, ViewportError, ViewportSize, MAX_CLIPPED_TRIANGLE_VERTICES,
    MAX_SURFACE_CORNERS, MAX_SURFACE_FACE_CORNERS, MAX_SURFACE_INPUT_TRIANGLES,
    MAX_SURFACE_TRIANGULATION_WORK, MAX_SURFACE_VERTICES,
};

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn p(x: f64, y: f64) -> Vec2 { Vec2::new(x, y).unwrap() }
fn clip(x: f64, y: f64, z: f64, w: f64) -> ClipPoint { ClipPoint::from_array([x, y, z, w]).unwrap() }
fn size() -> ViewportSize { ViewportSize::new(800.0, 400.0).unwrap() }
fn camera(lens: Projection) -> ViewProjection {
    Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y, lens, 1.0, 11.0).unwrap().prepare(size()).unwrap()
}
fn ortho() -> ViewProjection { camera(Projection::Orthographic { height: 4.0 }) }
fn perspective() -> ViewProjection { camera(Projection::Perspective { fov_y: std::f64::consts::FRAC_PI_2 }) }
fn near(a: f64, b: f64) { assert!((a - b).abs() < 1e-8, "{a} != {b}"); }
fn inside(triangle: &ScreenTriangle) {
    for vertex in triangle.vertices() {
        let point = vertex.point();
        assert!((0.0..=800.0).contains(&point.position().x()));
        assert!((0.0..=400.0).contains(&point.position().y()));
        assert!((0.0..=1.0).contains(&point.depth()));
        assert!(vertex.reciprocal_w().is_finite() && vertex.reciprocal_w() > 0.0);
    }
}
fn polygon(points: Vec<Vec3>) -> Mesh {
    let face = (0..points.len()).map(VertexIndex).collect();
    Mesh::new(points, vec![face]).unwrap()
}

#[test]
fn inside_triangle_keeps_vertices_and_winding() {
    let points = [clip(-0.5, -0.5, 0.0, 1.0), clip(0.5, -0.5, 0.0, 1.0), clip(0.0, 0.5, 0.0, 1.0)];
    let result = clip_triangle(points).unwrap().unwrap();
    assert_eq!(result.vertices(), &points);
}

#[test]
fn triangle_outside_each_plane_is_rejected() {
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let points = [0.0, 0.3, -0.3].map(|other| {
                let mut a = [0.0, 0.0, 0.0, 1.0];
                a[axis] = 2.0 * sign;
                a[(axis + 1) % 3] = other;
                ClipPoint::from_array(a).unwrap()
            });
            assert!(clip_triangle(points).unwrap().is_none());
        }
    }
}

#[test]
fn one_outside_vertex_clips_to_quad_at_each_plane() {
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let mut a = [0.0, 0.0, 0.0, 1.0];
            a[axis] = 2.0 * sign;
            let mut b = [0.0, 0.0, 0.0, 1.0];
            b[(axis + 1) % 3] = -0.5;
            let mut c = [0.0, 0.0, 0.0, 1.0];
            c[(axis + 1) % 3] = 0.5;
            let input = [a, b, c].map(|point| ClipPoint::from_array(point).unwrap());
            let result = clip_triangle(input).unwrap().unwrap();
            assert_eq!(result.vertices().len(), 4);
            assert!(result.vertices().iter().all(|point| point.is_inside()));
            assert_eq!(result.vertices().iter().filter(|point| point.to_array()[axis] == sign).count(), 2);
        }
    }
}

#[test]
fn two_outside_vertices_clip_to_triangle() {
    let result = clip_triangle([clip(-2.0, -0.5, 0.0, 1.0), clip(0.5, 0.0, 0.0, 1.0), clip(-2.0, 0.5, 0.0, 1.0)]).unwrap().unwrap();
    assert_eq!(result.vertices().len(), 3);
    assert!(result.vertices().iter().all(|point| point.is_inside()));
}

#[test]
fn covering_triangle_clips_to_viewport_rectangle() {
    let triangles = ortho().project_clip_triangle([clip(-4.0, -3.0, 0.0, 1.0), clip(4.0, -3.0, 0.0, 1.0), clip(0.0, 5.0, 0.0, 1.0)]).unwrap();
    assert_eq!(triangles.len(), 2);
    near(triangles.iter().map(|t| t.signed_double_area().abs() * 0.5).sum(), 1.0);
    for triangle in &triangles { inside(triangle); assert!(triangle.is_front_facing()); }
}

#[test]
fn exact_boundary_vertex_is_not_duplicated() {
    let boundary = clip(1.0, 0.0, 0.0, 1.0);
    // Non-collinear vertices: the crossing of B-C is distinct from A.
    let result = clip_triangle([
        boundary,
        clip(2.0, 0.5, 0.0, 1.0),
        clip(0.0, -0.25, 0.0, 1.0),
    ]).unwrap().unwrap();
    assert!(result.vertices().contains(&clip(1.0, 0.125, 0.0, 1.0)));
    assert_eq!(result.vertices().len(), 3);
    assert_eq!(result.vertices().iter().filter(|&&point| point == boundary).count(), 1);
    assert_ne!(result.vertices().first(), result.vertices().last());
}

#[test]
fn point_and_edge_contacts_do_not_make_surface() {
    for points in [
        [clip(1.0, 0.0, 0.0, 1.0), clip(2.0, 0.5, 0.0, 1.0), clip(2.0, -0.5, 0.0, 1.0)],
        [clip(1.0, -0.5, 0.0, 1.0), clip(1.0, 0.5, 0.0, 1.0), clip(2.0, 0.0, 0.0, 1.0)],
    ] {
        assert!(clip_triangle(points).unwrap().is_none());
    }
}

#[test]
fn shared_edge_crossing_is_identical_in_reverse_order() {
    let a = clip(0.2, -0.25, 0.3, 1.0);
    let b = clip(2.3, 0.4, 0.1, 1.5);
    let c = clip(0.1, 0.8, 0.0, 1.0);
    let d = clip(0.1, -0.8, 0.0, 1.0);
    let first = clip_triangle([a, b, c]).unwrap().unwrap();
    let second = clip_triangle([b, a, d]).unwrap().unwrap();
    let shared = first.vertices().iter().filter(|point| point.to_array()[0] == point.to_array()[3] && second.vertices().contains(point)).count();
    assert_eq!(shared, 1);
}

#[test]
fn clipping_preserves_reversed_winding() {
    let a = clip(-2.0, -0.5, 0.0, 1.0);
    let b = clip(0.5, -0.5, 0.0, 1.0);
    let c = clip(0.0, 0.5, 0.0, 1.0);
    let front = ortho().project_clip_triangle([a, b, c]).unwrap();
    let back = ortho().project_clip_triangle([a, c, b]).unwrap();
    assert!(!front.is_empty());
    assert!(front.iter().all(|t| t.is_front_facing()));
    assert!(back.iter().all(|t| !t.is_front_facing()));
    near(front.iter().map(|t| t.signed_double_area()).sum(), -back.iter().map(|t| t.signed_double_area()).sum::<f64>());
}

#[test]
fn clipping_overflow_is_error() {
    let a = clip(f64::MAX, 0.0, 0.0, f64::MAX);
    assert!(matches!(clip_triangle([a, clip(0.0, 0.0, 0.0, 1.0), clip(0.0, 0.5, 0.0, 1.0)]), Err(ViewportError::CoordinateRange)));
}

#[test]
fn homogeneous_apex_is_not_projectable() {
    let result = clip_triangle([clip(0.0, 0.0, 0.0, 0.0), clip(0.0, 0.5, 0.0, 1.0), clip(0.5, 0.0, 0.0, 1.0)]);
    assert!(matches!(result, Err(ViewportError::CoordinateRange)));
}

#[test]
fn triangle_behind_eye_is_not_visible() {
    assert!(perspective().project_triangle([v(-0.5, -0.5, 2.0), v(0.5, -0.5, 2.0), v(0.0, 0.5, 2.0)]).unwrap().is_empty());
}

#[test]
fn perspective_triangle_crossing_eye_and_near_is_clipped() {
    let triangles = perspective().project_triangle([v(-0.5, -0.5, -2.0), v(0.5, -0.5, -2.0), v(0.0, 0.5, 1.0)]).unwrap();
    assert_eq!(triangles.len(), 2);
    for triangle in &triangles { inside(triangle); }
    assert!(triangles.iter().flat_map(|t| t.vertices()).any(|vertex| vertex.point().depth() < 1e-10));
}

#[test]
fn far_plane_clipping_retains_visible_part() {
    let triangles = perspective().project_triangle([v(-1.0, -1.0, -5.0), v(1.0, -1.0, -5.0), v(0.0, 1.0, -15.0)]).unwrap();
    assert_eq!(triangles.len(), 2);
    for triangle in &triangles { inside(triangle); }
    assert!(triangles.iter().flat_map(|t| t.vertices()).any(|vertex| vertex.point().depth() > 1.0 - 1e-10));
}

#[test]
fn screen_points_match_point_projection_and_reciprocal_w() {
    let points = [v(-0.5, -0.5, -2.0), v(0.5, -0.5, -3.0), v(0.0, 0.5, -4.0)];
    for view in [ortho(), perspective()] {
        let triangles = view.project_triangle(points).unwrap();
        assert_eq!(triangles.len(), 1);
        assert!(triangles[0].is_front_facing());
        for (vertex, point) in triangles[0].vertices().iter().zip(points) {
            assert_eq!(vertex.point(), view.project(point).unwrap().unwrap());
            near(vertex.reciprocal_w(), 1.0 / view.world_to_clip(point).unwrap().to_array()[3]);
        }
    }
}

#[test]
fn edge_on_and_collapsed_triangles_are_omitted() {
    let view = ortho();
    assert!(view.project_triangle([v(0.0, 0.0, -2.0), v(0.0, 1.0, -3.0), v(0.0, -1.0, -4.0)]).unwrap().is_empty());
    assert!(view.project_triangle([v(0.0, 0.0, -2.0); 3]).unwrap().is_empty());
}

#[test]
fn clipped_vertices_can_be_unprojected_to_original_plane() {
    let view = perspective();
    let triangles = view.project_triangle([v(-10.0, -1.0, -5.0), v(2.0, -1.0, -5.0), v(0.0, 10.0, -5.0)]).unwrap();
    assert!(!triangles.is_empty());
    for vertex in triangles.iter().flat_map(|t| t.vertices()) {
        near(view.unproject(vertex.point()).unwrap().z(), -5.0);
    }
}

#[test]
fn screen_transform_reveals_outside_surfaces_and_keeps_depth() {
    let view = ortho();
    let triangle = [v(5.0, -0.5, -5.0), v(6.0, -0.5, -5.0), v(5.5, 0.5, -5.0)];
    assert!(view.project_triangle(triangle).unwrap().is_empty());
    let mapped = view.with_screen_transform(0.5, Vec2::ZERO).unwrap();
    let result = mapped.project_triangle(triangle).unwrap();
    assert_eq!(result.len(), 1);
    for vertex in result[0].vertices() { near(vertex.point().depth(), 0.4); }
    let shifted = mapped.with_screen_transform(0.5, p(-1000.0, 0.0)).unwrap();
    assert!(shifted.project_triangle(triangle).unwrap().is_empty());
}

#[test]
fn plane_triangulation_has_original_face_identity() {
    let mesh = PlaneParams::default().generate().unwrap();
    let model = Matrix4::translation(v(0.0, 0.0, -5.0));
    let triangles = project_surface(&mesh, model, ortho()).unwrap();
    assert_eq!(triangles.len(), 2);
    assert_eq!(triangles[0].face, FaceIndex(0));
    assert_eq!(triangles[1].face, FaceIndex(0));
    assert_eq!([triangles[0].source_triangle, triangles[1].source_triangle], [0, 1]);
    assert!(triangles.iter().all(|t| t.triangle.is_front_facing()));
}

#[test]
fn concave_face_preserves_area_without_filling_notch() {
    let mesh = polygon(vec![v(0.0, 0.0, -5.0), v(2.0, 0.0, -5.0), v(2.0, 1.0, -5.0),
        v(1.0, 1.0, -5.0), v(1.0, 2.0, -5.0), v(0.0, 2.0, -5.0)]);
    let result = project_surface(&mesh, Matrix4::IDENTITY, ortho()).unwrap();
    assert_eq!(result.len(), 4);
    let pixel_area = result.iter().map(|t| t.triangle.signed_double_area().abs() * 0.5 * 800.0 * 400.0).sum();
    near(pixel_area, 30_000.0);
    for triangle in result {
        let center_x = triangle.triangle.vertices().iter().map(|vertex| vertex.point().position().x()).sum::<f64>() / 3.0;
        let center_y = triangle.triangle.vertices().iter().map(|vertex| vertex.point().position().y()).sum::<f64>() / 3.0;
        assert!(center_x <= 500.0 || center_y >= 100.0);
    }
}

#[test]
fn clipped_fan_keeps_source_triangle_identity() {
    let mesh = polygon(vec![v(-6.0, -0.5, -5.0), v(1.0, -0.5, -5.0), v(0.0, 1.0, -5.0)]);
    let triangles = project_surface(&mesh, Matrix4::IDENTITY, ortho()).unwrap();
    assert_eq!(triangles.len(), 2);
    assert!(triangles.iter().all(|t| t.face == FaceIndex(0) && t.source_triangle == 0));
}

#[test]
fn affine_reflection_reverses_facing_and_zero_scale_collapses() {
    let mesh = PlaneParams::default().generate().unwrap();
    let translate = Matrix4::translation(v(0.0, 0.0, -5.0));
    let reflected = translate.try_mul(Matrix4::scaling(v(-1.0, 2.0, 1.0))).unwrap();
    let triangles = project_surface(&mesh, reflected, ortho()).unwrap();
    assert_eq!(triangles.len(), 2);
    assert!(triangles.iter().all(|t| !t.triangle.is_front_facing()));
    let collapsed = translate.try_mul(Matrix4::scaling(v(0.0, 1.0, 1.0))).unwrap();
    assert!(project_surface(&mesh, collapsed, ortho()).unwrap().is_empty());
}

#[test]
fn box_keeps_front_and_back_triangles_without_sorting() {
    let mesh = BoxParams::default().generate().unwrap();
    let view = Camera::look_at(v(7.0, -9.0, 8.0), Vec3::ZERO, Vec3::Z, Projection::Orthographic { height: 10.0 }, 0.1, 100.0).unwrap().prepare(size()).unwrap();
    let result = project_surface(&mesh, Matrix4::IDENTITY, view).unwrap();
    assert_eq!(result.len(), 12);
    assert!(result.iter().any(|t| t.triangle.is_front_facing()));
    assert!(result.iter().any(|t| !t.triangle.is_front_facing()));
    assert!(result.windows(2).all(|pair| (pair[0].face, pair[0].source_triangle) <= (pair[1].face, pair[1].source_triangle)));
}

#[test]
fn all_ten_primitives_project_without_mutating_mesh() {
    let view = Camera::look_at(v(7.0, -9.0, 8.0), Vec3::ZERO, Vec3::Z, Projection::Orthographic { height: 20.0 }, 0.1, 100.0).unwrap().prepare(size()).unwrap();
    for kind in PrimitiveKind::ALL {
        let evaluated = kind.default_params().evaluate().unwrap();
        let mesh = evaluated.mesh();
        let before = mesh.clone();
        let result = project_surface(mesh, Matrix4::IDENTITY, view).unwrap();
        assert!(!result.is_empty(), "{kind:?}");
        assert!(result.len() <= evaluated.estimate().triangulated_faces);
        for triangle in &result {
            inside(&triangle.triangle);
            assert!(triangle.face.0 < mesh.face_count());
            assert!(triangle.source_triangle < mesh.face(triangle.face).unwrap().len() - 2);
        }
        assert_eq!(project_surface(mesh, Matrix4::IDENTITY, view).unwrap(), result);
        assert_eq!(mesh, &before);
    }
}

#[test]
fn empty_loose_and_outside_meshes_have_no_surfaces() {
    let empty = Mesh::default();
    let loose = Mesh::new(vec![v(0.0, 0.0, -5.0)], vec![]).unwrap();
    let outside = BoxParams::default().generate().unwrap();
    for mesh in [&empty, &loose, &outside] {
        assert!(project_surface(mesh, Matrix4::translation(v(100.0, 0.0, -5.0)), ortho()).unwrap().is_empty());
    }
}

#[test]
fn invalid_local_face_returns_structured_geometry_error() {
    let mesh = polygon(vec![v(0.0, 0.0, -5.0), v(1.0, 0.0, -5.0), v(2.0, 0.0, -5.0)]);
    let error = project_surface(&mesh, Matrix4::IDENTITY, ortho()).unwrap_err();
    assert_eq!(error, ViewportError::Geometry(GeometryError::DegenerateFace { face: FaceIndex(0) }));
    assert_eq!(error.code(), "geometry.degenerate_face");
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn projective_model_and_transform_overflow_are_rejected() {
    let mesh = BoxParams { width: 4.0, ..Default::default() }.generate().unwrap();
    assert_eq!(project_surface(&mesh, perspective().projection_matrix(), ortho()), Err(ViewportError::NonAffineModel));
    assert!(matches!(project_surface(&mesh, Matrix4::scaling(v(f64::MAX, 1.0, 1.0)), ortho()), Err(ViewportError::Math(_))));
}

#[test]
fn surface_vertex_budget_precedes_projection() {
    let mesh = Mesh::new(vec![Vec3::ZERO; MAX_SURFACE_VERTICES + 1], vec![]).unwrap();
    assert_eq!(project_surface(&mesh, Matrix4::IDENTITY, ortho()), Err(ViewportError::WorkLimitExceeded));
}

#[test]
fn individual_polygon_budget_precedes_evaluation() {
    let mesh = polygon(vec![Vec3::ZERO; MAX_SURFACE_FACE_CORNERS + 1]);
    assert_eq!(project_surface(&mesh, Matrix4::IDENTITY, ortho()), Err(ViewportError::WorkLimitExceeded));
}

#[test]
fn aggregate_triangulation_budget_precedes_evaluation() {
    let n = MAX_SURFACE_FACE_CORNERS;
    let face: Vec<VertexIndex> = (0..n).map(VertexIndex).collect();
    let count = MAX_SURFACE_TRIANGULATION_WORK / (n * n * n) + 1;
    let mesh = Mesh::new(vec![Vec3::ZERO; n], vec![face; count]).unwrap();
    assert_eq!(project_surface(&mesh, Matrix4::IDENTITY, ortho()), Err(ViewportError::WorkLimitExceeded));
}

#[test]
fn clipped_polygon_is_bounded_even_across_multiple_planes() {
    let inputs = [
        [clip(-4.0, -4.0, -2.0, 1.0), clip(4.0, -0.5, 0.5, 1.0), clip(0.2, 4.0, 2.0, 1.0)],
        [clip(-2.0, 0.0, 0.2, 1.0), clip(0.0, 2.0, -0.2, 1.0), clip(0.0, -2.0, 0.2, 1.0)],
    ];
    for points in inputs {
        let polygon = clip_triangle(points).unwrap().unwrap();
        assert!((3..=MAX_CLIPPED_TRIANGLE_VERTICES).contains(&polygon.vertices().len()));
        for point in polygon.vertices() {
            let [x, y, z, w] = point.to_array();
            assert!(w > 0.0);
            assert!([x, y, z].iter().all(|value| value.abs() <= w * (1.0 + 1e-10)));
        }
        let triangles = ortho().project_clip_triangle(points).unwrap();
        assert!(triangles.len() <= MAX_CLIPPED_TRIANGLE_VERTICES - 2);
        for triangle in &triangles { inside(triangle); }
    }
}

#[test]
fn nine_vertex_clip_produces_seven_fan_triangles() {
    // Triangle in x+y+z=0 intersects a cube's hexagonal plane section,
    // cutting three alternating corners. This reaches the theoretical cap.
    let points = [
        clip(-1.5, 1.5, 0.0, 1.0),
        clip(0.0, -1.5, 1.5, 1.0),
        clip(1.5, 0.0, -1.5, 1.0),
    ];
    let polygon = clip_triangle(points).unwrap().unwrap();
    assert_eq!(polygon.vertices().len(), MAX_CLIPPED_TRIANGLE_VERTICES);
    let triangles = ortho().project_clip_triangle(points).unwrap();
    assert_eq!(triangles.len(), MAX_CLIPPED_TRIANGLE_VERTICES - 2);
    for triangle in &triangles {
        inside(triangle);
        assert!(triangle.is_front_facing());
    }
    // XY section of cube has area 3; three clipped tips each area 1/8.
    near(triangles.iter().map(|t| t.signed_double_area().abs() * 0.5).sum(), 2.625 / 4.0);
}

#[test]
fn total_corner_budget_precedes_evaluation() {
    let count = MAX_SURFACE_CORNERS / 3 + 1;
    let face = vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)];
    let mesh = Mesh::new(vec![Vec3::ZERO; 3], vec![face; count]).unwrap();
    assert_eq!(project_surface(&mesh, Matrix4::IDENTITY, ortho()), Err(ViewportError::WorkLimitExceeded));
}

#[test]
fn input_triangle_budget_precedes_evaluation() {
    // Each pentagon triangulates into three triangles. Cross only the
    // input-triangle limit, staying below the corner and work budgets.
    let count = MAX_SURFACE_INPUT_TRIANGLES / 3 + 1;
    let face = (0..5).map(VertexIndex).collect::<Vec<_>>();
    let mesh = Mesh::new(vec![Vec3::ZERO; 5], vec![face; count]).unwrap();
    assert_eq!(project_surface(&mesh, Matrix4::IDENTITY, ortho()), Err(ViewportError::WorkLimitExceeded));
}
