use maxcraft_core::Vec3;
use maxcraft_geometry::{FaceEvaluation, FaceIndex, GeometryError, Mesh, VertexIndex};

const FACE: FaceIndex = FaceIndex(0);

fn polygon(points: &[[f64; 3]]) -> Mesh {
    let vertices = points
        .iter()
        .map(|&p| Vec3::from_array(p).unwrap())
        .collect();
    Mesh::new(vertices, vec![(0..points.len()).map(VertexIndex).collect()]).unwrap()
}

fn square() -> Mesh {
    polygon(&[[0., 0., 0.], [2., 0., 0.], [2., 2., 0.], [0., 2., 0.]])
}

fn concave() -> Mesh {
    polygon(&[
        [0., 0., 0.],
        [4., 0., 0.],
        [4., 4., 0.],
        [2., 1., 0.],
        [0., 4., 0.],
    ])
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} != {b}");
}

fn reversed(mesh: &Mesh) -> Mesh {
    let mut faces = mesh.faces().to_vec();
    faces[0].reverse();
    Mesh::new(mesh.vertices().to_vec(), faces).unwrap()
}

// Check positive oriented triangles and independent area conservation.
fn verify_triangles(mesh: &Mesh, result: &FaceEvaluation) {
    assert_eq!(result.triangles().len(), mesh.faces()[0].len() - 2);
    let mut area = 0.0;
    for &[a, b, c] in result.triangles() {
        let origin = mesh.vertex(a).unwrap();
        let ab = mesh.vertex(b).unwrap().try_sub(origin).unwrap();
        let ac = mesh.vertex(c).unwrap().try_sub(origin).unwrap();
        let cross = ab.cross(ac).unwrap();
        assert!(cross.dot(result.normal()).unwrap() > 0.0);
        area += cross.length().unwrap() * 0.5;
    }
    near(area, result.area());
}

#[test]
fn triangle_normal_and_area() {
    let mesh = polygon(&[[0., 0., 0.], [3., 0., 0.], [0., 4., 0.]]);
    let result = mesh.evaluate_face(FACE).unwrap();
    assert_eq!(result.normal(), Vec3::Z);
    near(result.area(), 6.0);
    assert_eq!(result.triangles(), &[[VertexIndex(0), VertexIndex(1), VertexIndex(2)]]);
}

#[test]
fn square_area_and_triangulation() {
    let mesh = square();
    let result = mesh.evaluate_face(FACE).unwrap();
    near(result.area(), 4.0);
    verify_triangles(&mesh, &result);
}

#[test]
fn reverse_winding_flips_normal_not_area() {
    let mesh = reversed(&square());
    let result = mesh.evaluate_face(FACE).unwrap();
    assert_eq!(result.normal().to_array(), [0., 0., -1.]);
    near(result.area(), 4.0);
    verify_triangles(&mesh, &result);
}

#[test]
fn vertical_yz_projection() {
    let mesh = polygon(&[[1., 0., 0.], [1., 2., 0.], [1., 2., 3.], [1., 0., 3.]]);
    let result = mesh.evaluate_face(FACE).unwrap();
    assert_eq!(result.normal(), Vec3::X);
    near(result.area(), 6.0);
    verify_triangles(&mesh, &result);
}

#[test]
fn vertical_zx_projection() {
    let mesh = polygon(&[[0., 1., 0.], [0., 1., 2.], [3., 1., 2.], [3., 1., 0.]]);
    let result = mesh.evaluate_face(FACE).unwrap();
    assert_eq!(result.normal(), Vec3::Y);
    near(result.area(), 6.0);
    verify_triangles(&mesh, &result);
}

#[test]
fn inclined_plane() {
    let mesh = polygon(&[[0., 0., 0.], [2., 0., 2.], [2., 3., 2.], [0., 3., 0.]]);
    let result = mesh.evaluate_face(FACE).unwrap();
    near(result.normal().length().unwrap(), 1.0);
    near(result.normal().x(), -std::f64::consts::FRAC_1_SQRT_2);
    near(result.normal().z(), std::f64::consts::FRAC_1_SQRT_2);
    near(result.area(), 6.0 * 2.0_f64.sqrt());
    verify_triangles(&mesh, &result);
}

#[test]
fn concave_polygon() {
    let mesh = concave();
    let result = mesh.evaluate_face(FACE).unwrap();
    near(result.area(), 10.0);
    verify_triangles(&mesh, &result);
}

#[test]
fn clockwise_concave_polygon() {
    let mesh = reversed(&concave());
    let result = mesh.evaluate_face(FACE).unwrap();
    assert_eq!(result.normal().to_array(), [0., 0., -1.]);
    near(result.area(), 10.0);
    verify_triangles(&mesh, &result);
}

#[test]
fn u_shape_with_reflex_corners() {
    let mesh = polygon(&[
        [0., 0., 0.], [5., 0., 0.], [5., 5., 0.], [4., 5., 0.],
        [4., 1., 0.], [1., 1., 0.], [1., 5., 0.], [0., 5., 0.],
    ]);
    let result = mesh.evaluate_face(FACE).unwrap();
    near(result.area(), 13.0);
    verify_triangles(&mesh, &result);
}

#[test]
fn deterministic_and_read_only() {
    let mesh = concave();
    let original = mesh.clone();
    assert_eq!(mesh.evaluate_face(FACE), mesh.evaluate_face(FACE));
    assert_eq!(mesh, original);
}

#[test]
fn original_indices_are_retained() {
    let mesh = Mesh::new(
        vec![Vec3::ONE, Vec3::X, Vec3::ZERO, Vec3::Y],
        vec![vec![VertexIndex(2), VertexIndex(1), VertexIndex(3)]],
    ).unwrap();
    assert_eq!(mesh.evaluate_face(FACE).unwrap().triangles(),
        &[[VertexIndex(2), VertexIndex(1), VertexIndex(3)]]);
}

#[test]
fn missing_face_is_reported() {
    assert_eq!(square().evaluate_face(FaceIndex(1)),
        Err(GeometryError::FaceNotFound { face: FaceIndex(1) }));
}

#[test]
fn all_coincident() {
    let mesh = polygon(&[[0., 0., 0.]; 3]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::DegenerateFace { face: FACE }));
}

#[test]
fn distinct_indices_same_position() {
    let mesh = polygon(&[[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 0., 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::DegenerateFace { face: FACE }));
}

#[test]
fn collinear_triangle() {
    let mesh = polygon(&[[0., 0., 0.], [1., 0., 0.], [2., 0., 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::DegenerateFace { face: FACE }));
}

#[test]
fn collinear_boundary_corner() {
    let mesh = polygon(&[[0., 0., 0.], [1., 0., 0.], [2., 0., 0.], [2., 2., 0.], [0., 2., 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::DegenerateFace { face: FACE }));
}

#[test]
fn near_coincident_corner() {
    let mesh = polygon(&[[0., 0., 0.], [1e-12, 0., 0.], [2., 2., 0.], [0., 2., 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::DegenerateFace { face: FACE }));
}

#[test]
fn nonplanar_quad() {
    let mesh = polygon(&[[0., 0., 0.], [2., 0., 0.], [2., 2., 0.1], [0., 2., 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::NonPlanarFace { face: FACE }));
}

#[test]
fn small_planarity_residual_is_accepted() {
    let mesh = polygon(&[[0., 0., 0.], [2., 0., 0.], [2., 2., 1e-12], [0., 2., 0.]]);
    near(mesh.evaluate_face(FACE).unwrap().area(), 4.0);
}

#[test]
fn bow_tie_with_zero_signed_area() {
    let mesh = polygon(&[[0., 0., 0.], [2., 2., 0.], [0., 2., 0.], [2., 0., 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::SelfIntersectingFace { face: FACE }));
}

#[test]
fn nonadjacent_touch_is_rejected() {
    let mesh = polygon(&[[0., 0., 0.], [4., 0., 0.], [4., 4., 0.], [2., 0., 0.], [0., 4., 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::SelfIntersectingFace { face: FACE }));
}

#[test]
fn overlapping_nonadjacent_edges_are_rejected() {
    let mesh = polygon(&[
        [0., 0., 0.], [4., 0., 0.], [4., 2., 0.], [3., 0., 0.],
        [1., 0., 0.], [0., 2., 0.],
    ]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::SelfIntersectingFace { face: FACE }));
}

#[test]
fn translation_and_scale() {
    let source = concave();
    let moved = Mesh::new(
        source.vertices().iter().map(|p| p.try_scale(100.).unwrap()
            .try_add(Vec3::new(1e9, -1e9, 1e9).unwrap()).unwrap()).collect(),
        source.faces().to_vec(),
    ).unwrap();
    near(moved.evaluate_face(FACE).unwrap().area(), 100000.0);
}

#[test]
fn tiny_representable_area() {
    let mesh = polygon(&[[0., 0., 0.], [1e-100, 0., 0.], [0., 1e-100, 0.]]);
    let result = mesh.evaluate_face(FACE).unwrap();
    near(result.area() / 1e-200, 0.5);
    assert_eq!(result.normal(), Vec3::Z);
}

#[test]
fn large_representable_area() {
    let mesh = polygon(&[[0., 0., 0.], [1e150, 0., 0.], [0., 1e150, 0.]]);
    near(mesh.evaluate_face(FACE).unwrap().area() / 1e300, 0.5);
}

#[test]
fn overflowing_area_is_rejected() {
    let mesh = polygon(&[[0., 0., 0.], [1e200, 0., 0.], [0., 1e200, 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::NumericRange { face: FACE }));
}

#[test]
fn underflowing_area_is_rejected() {
    let mesh = polygon(&[[0., 0., 0.], [1e-200, 0., 0.], [0., 1e-200, 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::NumericRange { face: FACE }));
}

#[test]
fn overflowing_coordinate_difference_is_rejected() {
    let mesh = polygon(&[[-f64::MAX, 0., 0.], [f64::MAX, 0., 0.], [0., 1., 0.]]);
    assert_eq!(mesh.evaluate_face(FACE), Err(GeometryError::NumericRange { face: FACE }));
}

#[test]
fn empty_surface_area() {
    assert_eq!(Mesh::default().surface_area().unwrap(), 0.0);
}

#[test]
fn surface_area_sums_faces() {
    let mesh = square();
    let doubled = Mesh::new(mesh.vertices().to_vec(), vec![
        mesh.faces()[0].clone(), mesh.faces()[0].clone(),
    ]).unwrap();
    near(doubled.surface_area().unwrap(), 8.0);
}

#[test]
fn surface_area_reports_invalid_face() {
    let mesh = Mesh::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ZERO],
        vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)],
            vec![VertexIndex(0), VertexIndex(1), VertexIndex(3)]]).unwrap();
    assert_eq!(mesh.surface_area(), Err(GeometryError::DegenerateFace { face: FaceIndex(1) }));
}

#[test]
fn surface_area_overflow_is_rejected() {
    let mesh = polygon(&[[0., 0., 0.], [1.5e154, 0., 0.], [0., 1.5e154, 0.]]);
    assert!(mesh.evaluate_face(FACE).unwrap().area().is_finite());
    let doubled = Mesh::new(mesh.vertices().to_vec(), vec![
        mesh.faces()[0].clone(), mesh.faces()[0].clone(),
    ]).unwrap();
    assert_eq!(doubled.surface_area(), Err(GeometryError::SurfaceAreaOverflow));
}

#[test]
fn position_edit_requires_fresh_evaluation() {
    let mut mesh = square();
    let before = mesh.evaluate_face(FACE).unwrap();
    mesh.set_vertex(VertexIndex(2), Vec3::new(3., 2., 0.).unwrap()).unwrap();
    near(before.area(), 4.0);
    near(mesh.evaluate_face(FACE).unwrap().area(), 5.0);
}

#[test]
fn error_codes_are_stable() {
    let cases = [
        (GeometryError::FaceNotFound { face: FACE }, "geometry.face_not_found"),
        (GeometryError::DegenerateFace { face: FACE }, "geometry.degenerate_face"),
        (GeometryError::NonPlanarFace { face: FACE }, "geometry.non_planar_face"),
        (GeometryError::SelfIntersectingFace { face: FACE }, "geometry.self_intersecting_face"),
        (GeometryError::TriangulationFailed { face: FACE }, "geometry.triangulation_failed"),
        (GeometryError::NumericRange { face: FACE }, "geometry.numeric_range"),
        (GeometryError::SurfaceAreaOverflow, "geometry.surface_area_overflow"),
    ];
    for (error, code) in cases {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}
