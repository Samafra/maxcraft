use maxcraft_core::Vec3;
use maxcraft_geometry::{
    Axis, FaceIndex, GeometryError, Mesh, TorusParams, TubeParams, MAX_PRIMITIVE_FACES,
};
use std::f64::consts::{PI, TAU};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} != {b}");
}

fn tube() -> TubeParams {
    TubeParams {
        outer_radius: 3.0,
        inner_radius: 1.0,
        height: 4.0,
        sides: 8,
        height_segments: 3,
        cap_segments: 2,
    }
}

fn torus() -> TorusParams {
    TorusParams {
        major_radius: 3.0,
        minor_radius: 1.0,
        major_segments: 8,
        minor_segments: 6,
    }
}

fn closed(mesh: &Mesh, count: usize) {
    let topology = mesh.topology();
    assert_eq!(mesh.vertex_count(), count);
    assert_eq!(mesh.face_count(), count);
    assert_eq!(topology.edge_count(), 2 * count);
    assert_eq!(topology.boundary_edge_count(), 0);
    assert_eq!(topology.non_manifold_edge_count(), 0);
    assert_eq!(topology.winding_conflict_count(), 0);
    assert_eq!(topology.isolated_vertices().count(), 0);
    assert!(topology.edges().values().all(|edge| edge.is_two_sided()));
    assert_eq!(mesh.vertex_count() + mesh.face_count(), topology.edge_count());
}

fn unique(mesh: &Mesh) {
    for (i, p) in mesh.vertices().iter().enumerate() {
        assert!(!mesh.vertices()[i + 1..].contains(p));
    }
}

fn quads(mesh: &Mesh) {
    for (i, face) in mesh.faces().iter().enumerate() {
        assert_eq!(face.len(), 4);
        let eval = mesh.evaluate_face(FaceIndex(i)).unwrap();
        assert_eq!(eval.triangles().len(), 2);
        near(eval.normal().length().unwrap(), 1.0);
        assert!(eval.area() > 0.0);
    }
}

fn tube_area(p: TubeParams) -> f64 {
    let s = p.sides as f64;
    let (a, b, h) = (p.outer_radius, p.inner_radius, p.height);
    2.0 * s * (PI / s).sin() * (a + b) * h
        + s * (TAU / s).sin() * (a * a - b * b)
}

fn torus_area(p: TorusParams) -> f64 {
    // Independent analytic sum of the planar trapezoid areas.
    let s = p.major_segments as f64;
    let m = p.minor_segments as f64;
    let alpha = PI / s;
    let mut area = 0.0;
    for i in 0..p.minor_segments {
        let a = TAU * i as f64 / m;
        let b = TAU * (i + 1) as f64 / m;
        let r0 = p.major_radius + p.minor_radius * a.cos();
        let r1 = p.major_radius + p.minor_radius * b.cos();
        let dz = p.minor_radius * (b.sin() - a.sin());
        let altitude = ((r1 - r0) * alpha.cos()).hypot(dz);
        area += s * (r0 + r1) * alpha.sin() * altitude;
    }
    area
}

#[test]
fn default_tube() {
    let mesh = TubeParams::default().generate().unwrap();
    closed(&mesh, 72);
    quads(&mesh);
}

#[test]
fn segmented_tube_counts() {
    closed(&tube().generate().unwrap(), 80);
}

#[test]
fn tube_bounds() {
    let b = tube().generate().unwrap().bounds().unwrap();
    for (actual, expected) in b.min().to_array().into_iter().zip([-3.0, -3.0, 0.0]) {
        near(actual, expected);
    }
    for (actual, expected) in b.max().to_array().into_iter().zip([3.0, 3.0, 4.0]) {
        near(actual, expected);
    }
}

#[test]
fn tube_hole_is_preserved() {
    for p in tube().generate().unwrap().vertices() {
        let radius = p.x().hypot(p.y());
        assert!((1.0 - 1e-12..=3.0 + 1e-12).contains(&radius));
        assert!((0.0..=4.0).contains(&p.z()));
    }
}

#[test]
fn tube_no_duplicate_seams() {
    unique(&tube().generate().unwrap());
}

#[test]
fn tube_all_quads_triangulate() {
    quads(&tube().generate().unwrap());
}

#[test]
fn tube_outer_normals() {
    let p = tube();
    let mesh = p.generate().unwrap();
    for i in 0..p.sides * p.height_segments {
        let face = FaceIndex(i);
        let n = mesh.evaluate_face(face).unwrap().normal();
        near(n.z(), 0.0);
        assert!(n.dot(mesh.vertex(mesh.face(face).unwrap()[0]).unwrap()).unwrap() > 0.0);
    }
}

#[test]
fn tube_inner_normals() {
    let p = tube();
    let mesh = p.generate().unwrap();
    let start = p.sides * (p.height_segments + p.cap_segments);
    for i in start..start + p.sides * p.height_segments {
        let face = FaceIndex(i);
        let n = mesh.evaluate_face(face).unwrap().normal();
        near(n.z(), 0.0);
        assert!(n.dot(mesh.vertex(mesh.face(face).unwrap()[0]).unwrap()).unwrap() < 0.0);
    }
}

#[test]
fn tube_cap_normals() {
    let p = tube();
    let mesh = p.generate().unwrap();
    let start = p.sides * p.height_segments;
    for i in start..start + p.sides * p.cap_segments {
        assert_eq!(mesh.evaluate_face(FaceIndex(i)).unwrap().normal(), Vec3::Z);
    }
    let bottom = p.sides * (2 * p.height_segments + p.cap_segments);
    for i in bottom..mesh.face_count() {
        assert_eq!(
            mesh.evaluate_face(FaceIndex(i)).unwrap().normal(),
            Vec3::Z.try_scale(-1.0).unwrap()
        );
    }
}

#[test]
fn tube_polygonal_surface() {
    let p = tube();
    near(p.generate().unwrap().surface_area().unwrap(), tube_area(p));
}

#[test]
fn tube_area_independent_of_subdivision() {
    for (height_segments, cap_segments) in [(1, 1), (2, 5), (7, 3)] {
        let p = TubeParams { height_segments, cap_segments, ..tube() };
        near(p.generate().unwrap().surface_area().unwrap(), tube_area(p));
    }
}

#[test]
fn tube_minimum_and_odd_sides() {
    for sides in [3, 5, 7] {
        let p = TubeParams { sides, ..tube() };
        closed(&p.generate().unwrap(), sides * 10);
    }
}

#[test]
fn tube_deterministic() {
    assert_eq!(tube().generate(), tube().generate());
}

#[test]
fn default_torus() {
    let mesh = TorusParams::default().generate().unwrap();
    closed(&mesh, 288);
    quads(&mesh);
}

#[test]
fn segmented_torus_counts() {
    closed(&torus().generate().unwrap(), 48);
}

#[test]
fn torus_bounds_even_grid() {
    let p = TorusParams { minor_segments: 8, ..torus() };
    let b = p.generate().unwrap().bounds().unwrap();
    for (actual, expected) in b.min().to_array().into_iter().zip([-4.0, -4.0, -1.0]) {
        near(actual, expected);
    }
    for (actual, expected) in b.max().to_array().into_iter().zip([4.0, 4.0, 1.0]) {
        near(actual, expected);
    }
}

#[test]
fn torus_vertices_on_section_circle() {
    let p = torus();
    for v in p.generate().unwrap().vertices() {
        let radial = v.x().hypot(v.y());
        near((radial - p.major_radius).hypot(v.z()), p.minor_radius);
        assert!(radial >= p.major_radius - p.minor_radius - 1e-12);
    }
}

#[test]
fn torus_no_duplicate_double_seam() {
    unique(&torus().generate().unwrap());
}

#[test]
fn torus_all_quads_triangulate() {
    quads(&torus().generate().unwrap());
}

#[test]
fn torus_normals_follow_section() {
    let p = torus();
    let mesh = p.generate().unwrap();
    // At every cell the normal must point away from the polygonal
    // centerline at the midpoint of the corresponding major chord.
    for (i, face) in mesh.faces().iter().enumerate() {
        let mut center = Vec3::ZERO;
        for &v in face {
            center = center.try_add(mesh.vertex(v).unwrap()).unwrap();
        }
        center = center.try_div(4.0).unwrap();
        let angle = TAU * ((i % p.major_segments) as f64 + 0.5) / p.major_segments as f64;
        let r = p.major_radius * (PI / p.major_segments as f64).cos();
        let axis = Vec3::new(r * angle.cos(), r * angle.sin(), 0.0).unwrap();
        let normal = mesh.evaluate_face(FaceIndex(i)).unwrap().normal();
        assert!(normal.dot(center.try_sub(axis).unwrap()).unwrap() > 0.0);
    }
}

#[test]
fn torus_polygonal_surface() {
    let p = torus();
    near(p.generate().unwrap().surface_area().unwrap(), torus_area(p));
}

#[test]
fn torus_surface_converges() {
    let p = torus();
    let coarse = p.generate().unwrap().surface_area().unwrap();
    let fine = TorusParams { major_segments: 48, minor_segments: 48, ..p }
        .generate().unwrap().surface_area().unwrap();
    let ideal = 4.0 * PI * PI * p.major_radius * p.minor_radius;
    assert!(coarse < fine && fine < ideal);
}

#[test]
fn torus_minimum_and_odd_segments() {
    for (major_segments, minor_segments) in [(3, 3), (5, 7), (8, 3)] {
        let p = TorusParams { major_segments, minor_segments, ..torus() };
        closed(&p.generate().unwrap(), major_segments * minor_segments);
        quads(&p.generate().unwrap());
    }
}

#[test]
fn torus_deterministic() {
    assert_eq!(torus().generate(), torus().generate());
}

#[test]
fn tube_invalid_radii() {
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(TubeParams { outer_radius: radius, ..tube() }.generate(),
            Err(GeometryError::InvalidAnnularRadii));
        assert_eq!(TubeParams { inner_radius: radius, ..tube() }.generate(),
            Err(GeometryError::InvalidAnnularRadii));
    }
    for inner_radius in [3.0, 4.0] {
        assert_eq!(TubeParams { inner_radius, ..tube() }.generate(),
            Err(GeometryError::InvalidAnnularRadii));
    }
}

#[test]
fn torus_invalid_radii() {
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(TorusParams { major_radius: radius, ..torus() }.generate(),
            Err(GeometryError::InvalidAnnularRadii));
        assert_eq!(TorusParams { minor_radius: radius, ..torus() }.generate(),
            Err(GeometryError::InvalidAnnularRadii));
    }
    for minor_radius in [3.0, 4.0] {
        assert_eq!(TorusParams { minor_radius, ..torus() }.generate(),
            Err(GeometryError::InvalidAnnularRadii));
    }
}

#[test]
fn tube_invalid_height() {
    for height in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(TubeParams { height, ..tube() }.generate(),
            Err(GeometryError::InvalidDimension { axis: Axis::Z }));
    }
}

#[test]
fn invalid_angular_segments() {
    for sides in 0..3 {
        assert_eq!(TubeParams { sides, ..tube() }.generate(), Err(GeometryError::InvalidSides));
        assert_eq!(TorusParams { major_segments: sides, ..torus() }.generate(),
            Err(GeometryError::InvalidSides));
        assert_eq!(TorusParams { minor_segments: sides, ..torus() }.generate(),
            Err(GeometryError::InvalidSectionSegments));
    }
}

#[test]
fn tube_zero_height_segments() {
    assert_eq!(TubeParams { height_segments: 0, ..tube() }.generate(),
        Err(GeometryError::InvalidSegments { axis: Axis::Z }));
}

#[test]
fn tube_zero_cap_segments() {
    assert_eq!(TubeParams { cap_segments: 0, ..tube() }.generate(),
        Err(GeometryError::InvalidCapSegments));
}

#[test]
fn tube_face_budget_counts_all_surfaces() {
    assert_eq!(TubeParams { sides: MAX_PRIMITIVE_FACES / 4 + 1, ..TubeParams::default() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn torus_face_budget() {
    assert_eq!(TorusParams { major_segments: MAX_PRIMITIVE_FACES, ..torus() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn tube_count_overflow() {
    for p in [
        TubeParams { height_segments: usize::MAX, ..tube() },
        TubeParams { height_segments: usize::MAX / 2, ..tube() },
        TubeParams { sides: usize::MAX, ..tube() },
    ] {
        assert_eq!(p.generate(), Err(GeometryError::PrimitiveLimitExceeded));
    }
}

#[test]
fn torus_count_overflow() {
    assert_eq!(TorusParams { minor_segments: usize::MAX, ..torus() }.generate(),
        Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn tube_collapsed_height_grid() {
    assert_eq!(TubeParams { height: f64::from_bits(1), ..tube() }.generate(),
        Err(GeometryError::AnnularCoordinateRange));
}

#[test]
fn tube_collapsed_cap_grid() {
    assert_eq!(TubeParams { outer_radius: f64::from_bits(1.0_f64.to_bits() + 1),
        inner_radius: 1.0, ..tube() }.generate(), Err(GeometryError::AnnularCoordinateRange));
}

#[test]
fn torus_overflowing_outer_radius() {
    assert_eq!(TorusParams { major_radius: f64::MAX, minor_radius: f64::MAX / 2.0,
        ..torus() }.generate(), Err(GeometryError::AnnularCoordinateRange));
}

#[test]
fn torus_collapsed_radial_thickness() {
    assert_eq!(TorusParams { minor_radius: 1e-30, ..torus() }.generate(),
        Err(GeometryError::AnnularCoordinateRange));
}

#[test]
fn tiny_representable_tube() {
    let p = TubeParams { outer_radius: 3e-100, inner_radius: 1e-100, height: 4e-100, ..tube() };
    near(p.generate().unwrap().surface_area().unwrap() / 1e-200, tube_area(tube()));
}

#[test]
fn large_representable_torus() {
    let p = TorusParams { major_radius: 3e100, minor_radius: 1e100, ..torus() };
    near(p.generate().unwrap().surface_area().unwrap() / 1e200, torus_area(torus()));
}

#[test]
fn unrepresentable_area_rejected() {
    let p = TubeParams { outer_radius: 3e200, inner_radius: 1e200, height: 4e200, ..tube() };
    assert!(matches!(p.generate(), Err(GeometryError::NumericRange { .. })));
    let p = TorusParams { major_radius: 3e200, minor_radius: 1e200, ..torus() };
    assert!(matches!(p.generate(), Err(GeometryError::NumericRange { .. })));
}

#[test]
fn underflowing_area_rejected() {
    let p = TubeParams { outer_radius: 3e-200, inner_radius: 1e-200, height: 4e-200, ..tube() };
    assert!(p.generate().is_err());
    let p = TorusParams { major_radius: 3e-200, minor_radius: 1e-200, ..torus() };
    assert!(p.generate().is_err());
}

#[test]
fn error_codes_are_stable() {
    for (error, code) in [
        (GeometryError::InvalidAnnularRadii, "geometry.invalid_annular_radii"),
        (GeometryError::InvalidSectionSegments, "geometry.invalid_section_segments"),
        (GeometryError::AnnularCoordinateRange, "geometry.annular_coordinate_range"),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}
