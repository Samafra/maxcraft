use maxcraft_core::Vec3;
use maxcraft_geometry::{
    Axis, BoxParams, FaceIndex, GeometryError, Mesh, PlaneParams, MAX_PRIMITIVE_FACES,
};

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-9 * expected.abs().max(1.0),
        "{actual} != {expected}"
    );
}

fn plane() -> PlaneParams {
    PlaneParams {
        width: 6.0,
        length: 4.0,
        x_segments: 3,
        y_segments: 2,
    }
}

fn cuboid() -> BoxParams {
    BoxParams {
        width: 6.0,
        length: 4.0,
        height: 3.0,
        x_segments: 3,
        y_segments: 2,
        z_segments: 4,
    }
}

fn assert_quads(mesh: &Mesh) {
    for i in 0..mesh.face_count() {
        let face = FaceIndex(i);
        assert_eq!(mesh.face(face).unwrap().len(), 4);
        let eval = mesh.evaluate_face(face).unwrap();
        assert_eq!(eval.triangles().len(), 2);
        near(eval.normal().length().unwrap(), 1.0);
        assert!(eval.area() > 0.0);
    }
}

#[test]
fn default_plane_counts() {
    let mesh = PlaneParams::default().generate().unwrap();
    assert_eq!(mesh.vertex_count(), 4);
    assert_eq!(mesh.face_count(), 1);
    assert_eq!(mesh.topology().edge_count(), 4);
    near(mesh.surface_area().unwrap(), 1.0);
}

#[test]
fn subdivided_plane_counts() {
    let mesh = plane().generate().unwrap();
    assert_eq!(mesh.vertex_count(), 12);
    assert_eq!(mesh.face_count(), 6);
    assert_eq!(mesh.topology().edge_count(), 17);
    assert_quads(&mesh);
}

#[test]
fn plane_bounds_are_centered() {
    let bounds = plane().generate().unwrap().bounds().unwrap();
    assert_eq!(bounds.min().to_array(), [-3.0, -2.0, 0.0]);
    assert_eq!(bounds.max().to_array(), [3.0, 2.0, 0.0]);
    assert_eq!(bounds.center().unwrap(), Vec3::ZERO);
}

#[test]
fn plane_normals_are_positive_z() {
    let mesh = plane().generate().unwrap();
    for i in 0..mesh.face_count() {
        assert_eq!(mesh.evaluate_face(FaceIndex(i)).unwrap().normal(), Vec3::Z);
    }
}

#[test]
fn plane_area_is_independent_of_segments() {
    for (x, y) in [(1, 1), (3, 2), (7, 5)] {
        let mesh = PlaneParams {
            x_segments: x,
            y_segments: y,
            ..plane()
        }
        .generate()
        .unwrap();
        near(mesh.surface_area().unwrap(), 24.0);
    }
}

#[test]
fn plane_boundary_and_shared_edges() {
    let topology = plane().generate().unwrap().topology();
    assert_eq!(topology.boundary_edge_count(), 10);
    assert_eq!(topology.edges().values().filter(|e| e.is_two_sided()).count(), 7);
    assert_eq!(topology.non_manifold_edge_count(), 0);
    assert_eq!(topology.winding_conflict_count(), 0);
    assert_eq!(topology.isolated_vertices().count(), 0);
}

#[test]
fn plane_regular_cell_area() {
    let mesh = plane().generate().unwrap();
    for i in 0..mesh.face_count() {
        near(mesh.evaluate_face(FaceIndex(i)).unwrap().area(), 4.0);
    }
}

#[test]
fn plane_generation_is_deterministic() {
    let params = plane();
    assert_eq!(params.generate(), params.generate());
}

#[test]
fn default_box_counts() {
    let mesh = BoxParams::default().generate().unwrap();
    assert_eq!(mesh.vertex_count(), 8);
    assert_eq!(mesh.face_count(), 6);
    assert_eq!(mesh.topology().edge_count(), 12);
    near(mesh.surface_area().unwrap(), 6.0);
    assert_quads(&mesh);
}

#[test]
fn subdivided_box_counts() {
    let mesh = cuboid().generate().unwrap();
    assert_eq!(mesh.face_count(), 52);
    assert_eq!(mesh.vertex_count(), 54);
    assert_eq!(mesh.topology().edge_count(), 104);
    assert_quads(&mesh);
}

#[test]
fn box_bounds_and_base() {
    let bounds = cuboid().generate().unwrap().bounds().unwrap();
    assert_eq!(bounds.min().to_array(), [-3.0, -2.0, 0.0]);
    assert_eq!(bounds.max().to_array(), [3.0, 2.0, 3.0]);
    assert_eq!(bounds.dimensions().unwrap().to_array(), [6.0, 4.0, 3.0]);
}

#[test]
fn box_normals_point_outward() {
    let mesh = cuboid().generate().unwrap();
    let center = mesh.bounds().unwrap().center().unwrap();
    for i in 0..mesh.face_count() {
        let face = FaceIndex(i);
        let first = mesh.vertex(mesh.face(face).unwrap()[0]).unwrap();
        let normal = mesh.evaluate_face(face).unwrap().normal();
        assert!(normal.dot(first.try_sub(center).unwrap()).unwrap() > 0.0);
        assert!(normal.to_array().iter().filter(|v| v.abs() == 1.0).count() == 1);
    }
}

#[test]
fn box_has_six_direction_groups() {
    let mesh = cuboid().generate().unwrap();
    let directions = [
        Vec3::Z.try_scale(-1.0).unwrap(),
        Vec3::Z,
        Vec3::Y.try_scale(-1.0).unwrap(),
        Vec3::Y,
        Vec3::X.try_scale(-1.0).unwrap(),
        Vec3::X,
    ];
    let mut counts = [0; 6];
    for i in 0..mesh.face_count() {
        let normal = mesh.evaluate_face(FaceIndex(i)).unwrap().normal();
        let index = directions.iter().position(|&n| n == normal).unwrap();
        counts[index] += 1;
    }
    assert_eq!(counts, [6, 6, 12, 12, 8, 8]);
}

#[test]
fn box_is_closed_and_edge_consistent() {
    let topology = cuboid().generate().unwrap().topology();
    assert_eq!(topology.boundary_edge_count(), 0);
    assert_eq!(topology.non_manifold_edge_count(), 0);
    assert_eq!(topology.winding_conflict_count(), 0);
    assert!(topology.edges().values().all(|edge| edge.is_two_sided()));
    assert_eq!(topology.isolated_vertices().count(), 0);
}

#[test]
fn box_vertices_are_unique_and_on_boundary() {
    let mesh = cuboid().generate().unwrap();
    for (i, p) in mesh.vertices().iter().enumerate() {
        assert!(!mesh.vertices()[i + 1..].contains(p));
        assert!(
            p.x().abs() == 3.0 || p.y().abs() == 2.0 || p.z() == 0.0 || p.z() == 3.0
        );
    }
}

#[test]
fn box_euler_characteristic() {
    let mesh = cuboid().generate().unwrap();
    assert_eq!(mesh.vertex_count() + mesh.face_count(), mesh.topology().edge_count() + 2);
}

#[test]
fn box_area_is_independent_of_segments() {
    for (x, y, z) in [(1, 1, 1), (3, 2, 4), (5, 6, 7)] {
        let mesh = BoxParams {
            x_segments: x,
            y_segments: y,
            z_segments: z,
            ..cuboid()
        }
        .generate()
        .unwrap();
        near(mesh.surface_area().unwrap(), 108.0);
    }
}

#[test]
fn box_generation_is_deterministic() {
    let params = cuboid();
    assert_eq!(params.generate(), params.generate());
}

#[test]
fn separate_meshes_are_independent() {
    let params = cuboid();
    let mut a = params.generate().unwrap();
    let b = params.generate().unwrap();
    a.set_vertex(maxcraft_geometry::VertexIndex(0), Vec3::ZERO).unwrap();
    assert_ne!(a, b);
    assert_eq!(b, params.generate().unwrap());
}

#[test]
fn plane_invalid_dimensions() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            PlaneParams { width: bad, ..plane() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::X })
        );
        assert_eq!(
            PlaneParams { length: bad, ..plane() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::Y })
        );
    }
}

#[test]
fn box_invalid_dimensions() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            BoxParams { width: bad, ..cuboid() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::X })
        );
        assert_eq!(
            BoxParams { length: bad, ..cuboid() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::Y })
        );
        assert_eq!(
            BoxParams { height: bad, ..cuboid() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::Z })
        );
    }
}

#[test]
fn plane_zero_segments() {
    assert_eq!(
        PlaneParams { x_segments: 0, ..plane() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::X })
    );
    assert_eq!(
        PlaneParams { y_segments: 0, ..plane() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::Y })
    );
}

#[test]
fn box_zero_segments() {
    assert_eq!(
        BoxParams { x_segments: 0, ..cuboid() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::X })
    );
    assert_eq!(
        BoxParams { y_segments: 0, ..cuboid() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::Y })
    );
    assert_eq!(
        BoxParams { z_segments: 0, ..cuboid() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::Z })
    );
}

#[test]
fn plane_face_cap() {
    assert_eq!(
        PlaneParams { x_segments: MAX_PRIMITIVE_FACES + 1, ..PlaneParams::default() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded)
    );
}

#[test]
fn box_face_cap() {
    assert_eq!(
        BoxParams { x_segments: MAX_PRIMITIVE_FACES, ..BoxParams::default() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded)
    );
}

#[test]
fn plane_count_overflow() {
    assert_eq!(
        PlaneParams { x_segments: usize::MAX, y_segments: 2, ..plane() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded)
    );
}

#[test]
fn box_product_overflow() {
    assert_eq!(
        BoxParams { x_segments: usize::MAX, ..cuboid() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded)
    );
}

#[test]
fn box_sum_overflow() {
    assert_eq!(
        BoxParams { x_segments: usize::MAX, ..BoxParams::default() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded)
    );
}

#[test]
fn plane_unrepresentable_grid() {
    assert_eq!(
        PlaneParams { width: f64::from_bits(1), ..plane() }.generate(),
        Err(GeometryError::PrimitiveCoordinateRange { axis: Axis::X })
    );
}

#[test]
fn box_unrepresentable_grid() {
    assert_eq!(
        BoxParams { height: f64::from_bits(1), ..cuboid() }.generate(),
        Err(GeometryError::PrimitiveCoordinateRange { axis: Axis::Z })
    );
}

#[test]
fn primitive_rejects_unrepresentable_area() {
    assert!(matches!(
        PlaneParams { width: 1e200, length: 1e200, ..PlaneParams::default() }.generate(),
        Err(GeometryError::NumericRange { .. })
    ));
}

#[test]
fn primitive_rejects_ill_conditioned_cell() {
    assert!(matches!(
        PlaneParams { width: 1e-20, ..PlaneParams::default() }.generate(),
        Err(GeometryError::DegenerateFace { .. })
    ));
}

#[test]
fn tiny_representable_plane() {
    let mesh = PlaneParams { width: 1e-100, length: 2e-100, ..PlaneParams::default() }
        .generate()
        .unwrap();
    near(mesh.surface_area().unwrap() / 1e-200, 2.0);
}

#[test]
fn large_representable_box() {
    let mesh = BoxParams { width: 1e100, length: 2e100, height: 3e100, ..BoxParams::default() }
        .generate()
        .unwrap();
    near(mesh.surface_area().unwrap() / 1e200, 22.0);
}

#[test]
fn primitive_error_codes() {
    for (error, code) in [
        (GeometryError::InvalidDimension { axis: Axis::X }, "geometry.invalid_dimension"),
        (GeometryError::InvalidSegments { axis: Axis::Y }, "geometry.invalid_segments"),
        (GeometryError::PrimitiveLimitExceeded, "geometry.primitive_limit_exceeded"),
        (GeometryError::PrimitiveCoordinateRange { axis: Axis::Z }, "geometry.primitive_coordinate_range"),
        (GeometryError::PrimitiveAllocationFailed, "geometry.primitive_allocation_failed"),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}
