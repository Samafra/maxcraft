use maxcraft_core::Vec3;
use maxcraft_geometry::{
    Axis, ConeParams, CylinderParams, FaceIndex, GeometryError, Mesh, RadiusEnd,
    MAX_PRIMITIVE_FACES,
};
use std::f64::consts::PI;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} != {b}");
}

fn cylinder() -> CylinderParams {
    CylinderParams {
        radius: 2.0,
        height: 3.0,
        sides: 8,
        height_segments: 3,
        cap_segments: 2,
    }
}

fn cone() -> ConeParams {
    ConeParams {
        bottom_radius: 2.0,
        top_radius: 0.0,
        height: 3.0,
        sides: 8,
        height_segments: 3,
        cap_segments: 2,
    }
}

fn closed(mesh: &Mesh) {
    let topology = mesh.topology();
    assert_eq!(topology.boundary_edge_count(), 0);
    assert_eq!(topology.non_manifold_edge_count(), 0);
    assert_eq!(topology.winding_conflict_count(), 0);
    assert_eq!(topology.isolated_vertices().count(), 0);
    assert!(topology.edges().values().all(|e| e.is_two_sided()));
    assert_eq!(mesh.vertex_count() + mesh.face_count(), topology.edge_count() + 2);
}

fn counts(mesh: &Mesh, vertices: usize, faces: usize, triangles: usize) {
    assert_eq!(mesh.vertex_count(), vertices);
    assert_eq!(mesh.face_count(), faces);
    assert_eq!(mesh.faces().iter().filter(|f| f.len() == 3).count(), triangles);
    assert!(mesh.faces().iter().all(|f| f.len() == 3 || f.len() == 4));
}

fn polygon_area(radius: f64, sides: usize) -> f64 {
    let angle = 2.0 * PI / sides as f64;
    sides as f64 * radius * radius * angle.sin() / 2.0
}

fn shell_area(bottom: f64, top: f64, height: f64, sides: usize) -> f64 {
    let a = PI / sides as f64;
    let slant = height.hypot((bottom - top) * a.cos());
    sides as f64 * (bottom + top) * a.sin() * slant
        + polygon_area(bottom, sides) + polygon_area(top, sides)
}

#[test]
fn default_cylinder() {
    let mesh = CylinderParams::default().generate().unwrap();
    counts(&mesh, 38, 54, 36);
    closed(&mesh);
}

#[test]
fn segmented_cylinder_counts() {
    let mesh = cylinder().generate().unwrap();
    counts(&mesh, 50, 56, 16);
    assert_eq!(mesh.topology().edge_count(), 104);
    closed(&mesh);
}

#[test]
fn cylinder_bounds() {
    let mesh = cylinder().generate().unwrap();
    let bounds = mesh.bounds().unwrap();
    assert_eq!(bounds.min().to_array(), [-2.0, -2.0, 0.0]);
    assert_eq!(bounds.max().to_array(), [2.0, 2.0, 3.0]);
}

#[test]
fn cylinder_surface_is_polygonal() {
    let p = cylinder();
    let expected = shell_area(p.radius, p.radius, p.height, p.sides);
    near(p.generate().unwrap().surface_area().unwrap(), expected);
}

#[test]
fn cylinder_surface_is_independent_of_height_and_cap_segments() {
    for (h, c) in [(1, 1), (2, 4), (5, 3)] {
        let p = CylinderParams { height_segments: h, cap_segments: c, ..cylinder() };
        near(p.generate().unwrap().surface_area().unwrap(),
            shell_area(p.radius, p.radius, p.height, p.sides));
    }
}

#[test]
fn cylinder_caps_have_outward_normals() {
    let p = cylinder();
    let mesh = p.generate().unwrap();
    let start = p.sides * p.height_segments;
    let cap_faces = p.sides * p.cap_segments;
    for i in start..start + cap_faces {
        assert_eq!(mesh.evaluate_face(FaceIndex(i)).unwrap().normal(), Vec3::Z.try_scale(-1.0).unwrap());
    }
    for i in start + cap_faces..mesh.face_count() {
        assert_eq!(mesh.evaluate_face(FaceIndex(i)).unwrap().normal(), Vec3::Z);
    }
}

#[test]
fn cylinder_side_normals_are_radial() {
    let p = cylinder();
    let mesh = p.generate().unwrap();
    for i in 0..p.sides * p.height_segments {
        let face = FaceIndex(i);
        let normal = mesh.evaluate_face(face).unwrap().normal();
        let point = mesh.vertex(mesh.face(face).unwrap()[0]).unwrap();
        near(normal.z(), 0.0);
        assert!(normal.dot(point).unwrap() > 0.0);
    }
}

#[test]
fn default_cone() {
    let mesh = ConeParams::default().generate().unwrap();
    counts(&mesh, 20, 36, 36);
    closed(&mesh);
}

#[test]
fn segmented_cone_counts() {
    let mesh = cone().generate().unwrap();
    counts(&mesh, 34, 40, 16);
    assert_eq!(mesh.topology().edge_count(), 72);
    closed(&mesh);
}

#[test]
fn cone_has_single_apex() {
    let mesh = cone().generate().unwrap();
    assert_eq!(mesh.vertices().iter().filter(|p| p.z() == 3.0).count(), 1);
    let apex = mesh.vertices().iter().position(|p| p.z() == 3.0).unwrap();
    assert_eq!(mesh.topology().incident_faces(maxcraft_geometry::VertexIndex(apex)).unwrap().len(), 8);
}

#[test]
fn inverted_cone_has_single_bottom_pole() {
    let p = ConeParams { bottom_radius: 0.0, top_radius: 2.0, ..cone() };
    let mesh = p.generate().unwrap();
    counts(&mesh, 34, 40, 16);
    assert_eq!(mesh.vertices().iter().filter(|p| p.z() == 0.0).count(), 1);
    closed(&mesh);
}

#[test]
fn frustum_counts() {
    let mesh = ConeParams { top_radius: 1.0, ..cone() }.generate().unwrap();
    counts(&mesh, 50, 56, 16);
    closed(&mesh);
}

#[test]
fn cone_side_normals_tilt_upward() {
    let p = cone();
    let mesh = p.generate().unwrap();
    for i in 0..p.sides * p.height_segments {
        let normal = mesh.evaluate_face(FaceIndex(i)).unwrap().normal();
        assert!(normal.z() > 0.0 && normal.z() < 1.0);
    }
}

#[test]
fn inverted_cone_side_normals_tilt_downward() {
    let p = ConeParams { bottom_radius: 0.0, top_radius: 2.0, ..cone() };
    let mesh = p.generate().unwrap();
    for i in 0..p.sides * p.height_segments {
        let normal = mesh.evaluate_face(FaceIndex(i)).unwrap().normal();
        assert!(normal.z() < 0.0 && normal.z() > -1.0);
    }
}

#[test]
fn cone_surface_matches_polygonal_formula() {
    let p = cone();
    near(p.generate().unwrap().surface_area().unwrap(),
        shell_area(p.bottom_radius, p.top_radius, p.height, p.sides));
}

#[test]
fn frustum_surface_matches_polygonal_formula() {
    let p = ConeParams { top_radius: 1.0, ..cone() };
    near(p.generate().unwrap().surface_area().unwrap(),
        shell_area(p.bottom_radius, p.top_radius, p.height, p.sides));
}

#[test]
fn inverse_cone_surface_is_equal() {
    let p = cone();
    let inverse = ConeParams { bottom_radius: p.top_radius, top_radius: p.bottom_radius, ..p };
    near(p.generate().unwrap().surface_area().unwrap(),
        inverse.generate().unwrap().surface_area().unwrap());
}

#[test]
fn equal_radii_use_identical_generator() {
    let p = cylinder();
    let equivalent = ConeParams {
        bottom_radius: p.radius, top_radius: p.radius, height: p.height,
        sides: p.sides, height_segments: p.height_segments, cap_segments: p.cap_segments,
    };
    assert_eq!(p.generate(), equivalent.generate());
}

#[test]
fn three_sides_are_supported() {
    let p = CylinderParams { sides: 3, ..CylinderParams::default() };
    let mesh = p.generate().unwrap();
    counts(&mesh, 8, 9, 6);
    closed(&mesh);
}

#[test]
fn odd_side_count_is_supported() {
    let mesh = ConeParams { sides: 7, top_radius: 1.0, ..cone() }.generate().unwrap();
    closed(&mesh);
}

#[test]
fn all_faces_can_be_triangulated() {
    let mesh = ConeParams { top_radius: 0.5, ..cone() }.generate().unwrap();
    for (i, face) in mesh.faces().iter().enumerate() {
        let result = mesh.evaluate_face(FaceIndex(i)).unwrap();
        assert_eq!(result.triangles().len(), face.len() - 2);
        near(result.normal().length().unwrap(), 1.0);
        assert!(result.area() > 0.0);
    }
}

#[test]
fn no_duplicate_positions_at_seams_or_centers() {
    let mesh = cone().generate().unwrap();
    for (i, p) in mesh.vertices().iter().enumerate() {
        assert!(!mesh.vertices()[i + 1..].contains(p));
    }
}

#[test]
fn deterministic_generation() {
    assert_eq!(cone().generate(), cone().generate());
    assert_eq!(cylinder().generate(), cylinder().generate());
}

#[test]
fn cylinder_rejects_bad_radius() {
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(CylinderParams { radius, ..cylinder() }.generate(),
            Err(GeometryError::InvalidRadius { end: RadiusEnd::Bottom }));
    }
}

#[test]
fn cone_rejects_bad_radii() {
    for radius in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(ConeParams { bottom_radius: radius, ..cone() }.generate(),
            Err(GeometryError::InvalidRadius { end: RadiusEnd::Bottom }));
        assert_eq!(ConeParams { top_radius: radius, ..cone() }.generate(),
            Err(GeometryError::InvalidRadius { end: RadiusEnd::Top }));
    }
}

#[test]
fn cone_rejects_two_zero_radii() {
    assert_eq!(ConeParams { bottom_radius: 0.0, top_radius: 0.0, ..cone() }.generate(),
        Err(GeometryError::ZeroRadii));
}

#[test]
fn invalid_height() {
    for height in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(ConeParams { height, ..cone() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::Z }));
        assert_eq!(CylinderParams { height, ..cylinder() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::Z }));
    }
}

#[test]
fn invalid_side_counts() {
    for sides in 0..3 {
        assert_eq!(ConeParams { sides, ..cone() }.generate(), Err(GeometryError::InvalidSides));
        assert_eq!(CylinderParams { sides, ..cylinder() }.generate(), Err(GeometryError::InvalidSides));
    }
}

#[test]
fn zero_height_segments() {
    assert_eq!(ConeParams { height_segments: 0, ..cone() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::Z }));
}

#[test]
fn zero_cap_segments() {
    assert_eq!(CylinderParams { cap_segments: 0, ..cylinder() }.generate(),
        Err(GeometryError::InvalidCapSegments));
}

#[test]
fn face_budget_includes_caps() {
    let sides = MAX_PRIMITIVE_FACES / 3 + 1;
    assert_eq!(CylinderParams { sides, ..CylinderParams::default() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn side_product_overflow() {
    assert_eq!(ConeParams { sides: usize::MAX, ..cone() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn cap_product_overflow() {
    assert_eq!(CylinderParams { cap_segments: usize::MAX, ..cylinder() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn height_sum_overflow() {
    assert_eq!(ConeParams { height_segments: usize::MAX, ..cone() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn collapsed_height_grid_is_rejected() {
    assert_eq!(ConeParams { height: f64::from_bits(1), ..cone() }.generate(),
        Err(GeometryError::PrimitiveCoordinateRange { axis: Axis::Z }));
}

#[test]
fn collapsed_cap_ring_is_rejected() {
    // A very small radius is invalid under the existing area/degeneracy policy.
    let p = CylinderParams { radius: f64::from_bits(1), ..cylinder() };
    assert!(p.generate().is_err());
}

#[test]
fn large_representable_cylinder() {
    let p = CylinderParams { radius: 1e100, height: 2e100, sides: 8,
        ..CylinderParams::default() };
    near(p.generate().unwrap().surface_area().unwrap() / 1e200,
        shell_area(1.0, 1.0, 2.0, 8));
}

#[test]
fn tiny_representable_cone() {
    let p = ConeParams { bottom_radius: 1e-100, height: 2e-100, sides: 8,
        ..ConeParams::default() };
    near(p.generate().unwrap().surface_area().unwrap() / 1e-200,
        shell_area(1.0, 0.0, 2.0, 8));
}

#[test]
fn unrepresentable_area_is_rejected() {
    let p = CylinderParams { radius: 1e200, height: 1e200, ..cylinder() };
    assert!(matches!(p.generate(), Err(GeometryError::NumericRange { .. })));
}

#[test]
fn error_codes_are_stable() {
    for (error, code) in [
        (GeometryError::InvalidRadius { end: RadiusEnd::Bottom }, "geometry.invalid_radius"),
        (GeometryError::ZeroRadii, "geometry.zero_radii"),
        (GeometryError::InvalidSides, "geometry.invalid_sides"),
        (GeometryError::InvalidCapSegments, "geometry.invalid_cap_segments"),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}
