use maxcraft_core::Vec3;
use maxcraft_geometry::{Axis, FaceIndex, GeometryError, Mesh, PyramidParams, MAX_PRIMITIVE_FACES};

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-9 * expected.abs().max(1.0),
        "{actual} != {expected}"
    );
}

fn pyramid() -> PyramidParams {
    PyramidParams {
        width: 6.0,
        length: 4.0,
        height: 3.0,
        x_segments: 3,
        y_segments: 2,
        z_segments: 4,
    }
}

fn expected_area(p: PyramidParams) -> f64 {
    p.width * p.length
        + p.width * p.height.hypot(p.length / 2.0)
        + p.length * p.height.hypot(p.width / 2.0)
}

fn check_closed(mesh: &Mesh) {
    let topology = mesh.topology();
    assert_eq!(topology.boundary_edge_count(), 0);
    assert_eq!(topology.non_manifold_edge_count(), 0);
    assert_eq!(topology.winding_conflict_count(), 0);
    assert_eq!(topology.isolated_vertices().count(), 0);
    assert!(topology.edges().values().all(|edge| edge.is_two_sided()));
    assert_eq!(mesh.vertex_count() + mesh.face_count(), topology.edge_count() + 2);
}

#[test]
fn default_pyramid() {
    let p = PyramidParams::default();
    let mesh = p.generate().unwrap();
    assert_eq!(mesh.vertex_count(), 5);
    assert_eq!(mesh.face_count(), 5);
    assert_eq!(mesh.topology().edge_count(), 8);
    near(mesh.surface_area().unwrap(), expected_area(p));
    check_closed(&mesh);
}

#[test]
fn subdivided_counts() {
    let mesh = pyramid().generate().unwrap();
    assert_eq!(mesh.vertex_count(), 43);
    assert_eq!(mesh.face_count(), 46);
    assert_eq!(mesh.topology().edge_count(), 87);
    assert_eq!(mesh.faces().iter().filter(|f| f.len() == 3).count(), 10);
    assert_eq!(mesh.faces().iter().filter(|f| f.len() == 4).count(), 36);
}

#[test]
fn independent_segment_counts() {
    for (x, y, z) in [(1, 5, 1), (7, 1, 3), (2, 4, 5), (1, 1, 8)] {
        let p = PyramidParams { x_segments: x, y_segments: y, z_segments: z, ..pyramid() };
        let mesh = p.generate().unwrap();
        let perimeter = 2 * (x + y);
        let faces = x * y + perimeter * z;
        assert_eq!(mesh.face_count(), faces);
        assert_eq!(mesh.vertex_count(), (x + 1) * (y + 1) + perimeter * (z - 1) + 1);
        assert_eq!(mesh.topology().edge_count(), 2 * faces - perimeter / 2);
        check_closed(&mesh);
    }
}

#[test]
fn bounds_and_pivot() {
    let b = pyramid().generate().unwrap().bounds().unwrap();
    assert_eq!(b.min().to_array(), [-3.0, -2.0, 0.0]);
    assert_eq!(b.max().to_array(), [3.0, 2.0, 3.0]);
    assert_eq!(b.dimensions().unwrap().to_array(), [6.0, 4.0, 3.0]);
}

#[test]
fn base_grid_contains_interior_points() {
    let mesh = pyramid().generate().unwrap();
    let base_count = mesh.vertices().iter().filter(|p| p.z() == 0.0).count();
    assert_eq!(base_count, 12);
    assert_eq!(mesh.vertices().iter().filter(|p| p.z() == 0.0 && p.x().abs() < 3.0 && p.y().abs() < 2.0).count(), 2);
}

#[test]
fn base_faces_have_downward_normals() {
    let p = pyramid();
    let mesh = p.generate().unwrap();
    for i in 0..p.x_segments * p.y_segments {
        let eval = mesh.evaluate_face(FaceIndex(i)).unwrap();
        assert_eq!(eval.normal(), Vec3::Z.try_scale(-1.0).unwrap());
        near(eval.area(), 4.0);
    }
}

#[test]
fn unique_apex_and_incident_faces() {
    let p = pyramid();
    let mesh = p.generate().unwrap();
    let apex = mesh.vertices().iter().position(|v| v.z() == p.height).unwrap();
    assert_eq!(mesh.vertices()[apex].to_array(), [0.0, 0.0, p.height]);
    assert_eq!(mesh.vertices().iter().filter(|v| v.z() == p.height).count(), 1);
    assert_eq!(mesh.topology().incident_faces(maxcraft_geometry::VertexIndex(apex)).unwrap().len(), 10);
}

#[test]
fn apex_faces_are_triangles() {
    let p = pyramid();
    let mesh = p.generate().unwrap();
    let perimeter = 2 * (p.x_segments + p.y_segments);
    for face in &mesh.faces()[mesh.face_count() - perimeter..] {
        assert_eq!(face.len(), 3);
        assert!(face.iter().any(|&v| mesh.vertex(v).unwrap().z() == p.height));
    }
}

#[test]
fn intermediate_rings_have_expected_dimensions() {
    let p = pyramid();
    let mesh = p.generate().unwrap();
    for level in 1..p.z_segments {
        let z = p.height * level as f64 / p.z_segments as f64;
        let scale = 1.0 - level as f64 / p.z_segments as f64;
        let ring: Vec<_> = mesh.vertices().iter().filter(|v| v.z() == z).collect();
        assert_eq!(ring.len(), 10);
        let max_x = ring.iter().map(|v| v.x().abs()).fold(0.0_f64, f64::max);
        let max_y = ring.iter().map(|v| v.y().abs()).fold(0.0_f64, f64::max);
        near(max_x, p.width * scale / 2.0);
        near(max_y, p.length * scale / 2.0);
    }
}

#[test]
fn no_duplicate_positions_or_internal_vertices() {
    let mesh = pyramid().generate().unwrap();
    for (i, p) in mesh.vertices().iter().enumerate() {
        assert!(!mesh.vertices()[i + 1..].contains(p));
        if p.z() > 0.0 {
            let scale = 1.0 - p.z() / 3.0;
            assert!((p.x().abs() - 3.0 * scale).abs() < 1e-12
                || (p.y().abs() - 2.0 * scale).abs() < 1e-12);
        }
    }
}

#[test]
fn closed_topology() {
    check_closed(&pyramid().generate().unwrap());
}

#[test]
fn normals_point_outward() {
    let p = pyramid();
    let mesh = p.generate().unwrap();
    let inside = Vec3::new(0.0, 0.0, p.height / 4.0).unwrap();
    for (i, face) in mesh.faces().iter().enumerate() {
        let eval = mesh.evaluate_face(FaceIndex(i)).unwrap();
        let point = mesh.vertex(face[0]).unwrap();
        assert!(eval.normal().dot(point.try_sub(inside).unwrap()).unwrap() > 0.0);
        near(eval.normal().length().unwrap(), 1.0);
    }
}

#[test]
fn lateral_normals_have_positive_z() {
    let p = pyramid();
    let mesh = p.generate().unwrap();
    for i in p.x_segments * p.y_segments..mesh.face_count() {
        let n = mesh.evaluate_face(FaceIndex(i)).unwrap().normal();
        assert!(n.z() > 0.0 && n.z() < 1.0);
    }
}

#[test]
fn all_faces_triangulate() {
    let mesh = pyramid().generate().unwrap();
    let mut triangles = 0;
    for (i, face) in mesh.faces().iter().enumerate() {
        let eval = mesh.evaluate_face(FaceIndex(i)).unwrap();
        assert_eq!(eval.triangles().len(), face.len() - 2);
        assert!(eval.area() > 0.0);
        triangles += eval.triangles().len();
    }
    assert_eq!(triangles, 82);
}

#[test]
fn surface_matches_independent_formula() {
    let p = pyramid();
    near(p.generate().unwrap().surface_area().unwrap(), expected_area(p));
}

#[test]
fn area_independent_of_subdivision() {
    for (x, y, z) in [(1, 1, 1), (3, 5, 2), (7, 2, 8)] {
        let p = PyramidParams { x_segments: x, y_segments: y, z_segments: z, ..pyramid() };
        near(p.generate().unwrap().surface_area().unwrap(), expected_area(p));
    }
}

#[test]
fn area_scales_quadratically() {
    let p = pyramid();
    let a = p.generate().unwrap().surface_area().unwrap();
    let b = PyramidParams { width: p.width * 3.0, length: p.length * 3.0, height: p.height * 3.0, ..p };
    near(b.generate().unwrap().surface_area().unwrap() / a, 9.0);
}

#[test]
fn generation_is_deterministic() {
    assert_eq!(pyramid().generate(), pyramid().generate());
}

#[test]
fn generated_meshes_are_independent() {
    let p = pyramid();
    let mut a = p.generate().unwrap();
    let b = p.generate().unwrap();
    a.set_vertex(maxcraft_geometry::VertexIndex(0), Vec3::ZERO).unwrap();
    assert_ne!(a, b);
    assert_eq!(b, p.generate().unwrap());
}

#[test]
fn invalid_dimensions() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(PyramidParams { width: bad, ..pyramid() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::X }));
        assert_eq!(PyramidParams { length: bad, ..pyramid() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::Y }));
        assert_eq!(PyramidParams { height: bad, ..pyramid() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::Z }));
    }
}

#[test]
fn zero_segments() {
    assert_eq!(PyramidParams { x_segments: 0, ..pyramid() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::X }));
    assert_eq!(PyramidParams { y_segments: 0, ..pyramid() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::Y }));
    assert_eq!(PyramidParams { z_segments: 0, ..pyramid() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::Z }));
}

#[test]
fn face_budget_includes_base_and_sides() {
    assert_eq!(PyramidParams { z_segments: MAX_PRIMITIVE_FACES / 4, ..PyramidParams::default() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn product_overflow() {
    assert_eq!(PyramidParams { x_segments: usize::MAX, ..pyramid() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
    assert_eq!(PyramidParams { z_segments: usize::MAX, ..pyramid() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn perimeter_overflow() {
    assert_eq!(PyramidParams { x_segments: usize::MAX, ..PyramidParams::default() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn total_face_count_overflow() {
    assert_eq!(PyramidParams { z_segments: usize::MAX / 12, x_segments: 3, y_segments: 3,
        ..pyramid() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn collapsed_base_grid() {
    assert_eq!(PyramidParams { width: f64::from_bits(1), ..pyramid() }.generate(),
        Err(GeometryError::PrimitiveCoordinateRange { axis: Axis::X }));
}

#[test]
fn collapsed_height_grid() {
    assert_eq!(PyramidParams { height: f64::from_bits(1), ..pyramid() }.generate(),
        Err(GeometryError::PrimitiveCoordinateRange { axis: Axis::Z }));
}

#[test]
fn tiny_representable_pyramid() {
    let p = PyramidParams { width: 6e-100, length: 4e-100, height: 3e-100, ..pyramid() };
    near(p.generate().unwrap().surface_area().unwrap() / 1e-200, expected_area(pyramid()));
}

#[test]
fn large_representable_pyramid() {
    let p = PyramidParams { width: 6e100, length: 4e100, height: 3e100, ..pyramid() };
    near(p.generate().unwrap().surface_area().unwrap() / 1e200, expected_area(pyramid()));
}

#[test]
fn ill_conditioned_faces_rejected() {
    let p = PyramidParams { width: 1e-20, ..pyramid() };
    assert!(matches!(p.generate(), Err(GeometryError::DegenerateFace { .. })));
}

#[test]
fn unrepresentable_areas_rejected() {
    let p = PyramidParams { width: 6e200, length: 4e200, height: 3e200, ..pyramid() };
    assert!(matches!(p.generate(), Err(GeometryError::NumericRange { .. })));
    let p = PyramidParams { width: 6e-200, length: 4e-200, height: 3e-200, ..pyramid() };
    assert!(matches!(p.generate(), Err(GeometryError::NumericRange { .. })));
}
