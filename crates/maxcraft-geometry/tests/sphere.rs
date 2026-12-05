use maxcraft_core::Vec3;
use maxcraft_geometry::{
    FaceIndex, GeoSphereBase, GeoSphereParams, GeometryError, Mesh, SphereParams,
    MAX_PRIMITIVE_FACES,
};
use std::f64::consts::PI;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} != {b}");
}

fn sphere() -> SphereParams {
    SphereParams { radius: 2.0, longitude_segments: 8, latitude_segments: 4 }
}

fn geo(base: GeoSphereBase, subdivisions: usize) -> GeoSphereParams {
    GeoSphereParams { radius: 2.0, base, subdivisions }
}

fn closed(mesh: &Mesh) {
    let t = mesh.topology();
    assert_eq!(t.boundary_edge_count(), 0);
    assert_eq!(t.non_manifold_edge_count(), 0);
    assert_eq!(t.winding_conflict_count(), 0);
    assert_eq!(t.isolated_vertices().count(), 0);
    assert!(t.edges().values().all(|e| e.is_two_sided()));
    assert_eq!(mesh.vertex_count() + mesh.face_count(), t.edge_count() + 2);
}

fn radial(mesh: &Mesh, radius: f64) {
    for &p in mesh.vertices() {
        near(p.length().unwrap() / radius, 1.0);
    }
}

fn outward(mesh: &Mesh) {
    for (i, face) in mesh.faces().iter().enumerate() {
        let eval = mesh.evaluate_face(FaceIndex(i)).unwrap();
        let point = mesh.vertex(face[0]).unwrap();
        assert!(eval.normal().dot(point).unwrap() > 0.0);
        near(eval.normal().length().unwrap(), 1.0);
        assert!(eval.area() > 0.0);
        assert_eq!(eval.triangles().len(), face.len() - 2);
    }
}

fn unique(mesh: &Mesh) {
    for (i, p) in mesh.vertices().iter().enumerate() {
        assert!(!mesh.vertices()[i + 1..].contains(p));
    }
}

fn bases() -> [GeoSphereBase; 3] {
    [GeoSphereBase::Tetrahedron, GeoSphereBase::Octahedron, GeoSphereBase::Icosahedron]
}

#[test]
fn default_sphere_counts() {
    let mesh = SphereParams::default().generate().unwrap();
    assert_eq!(mesh.vertex_count(), 482);
    assert_eq!(mesh.face_count(), 512);
    assert_eq!(mesh.topology().edge_count(), 992);
    closed(&mesh);
}

#[test]
fn segmented_sphere_counts() {
    let mesh = sphere().generate().unwrap();
    assert_eq!(mesh.vertex_count(), 26);
    assert_eq!(mesh.face_count(), 32);
    assert_eq!(mesh.topology().edge_count(), 56);
    assert_eq!(mesh.faces().iter().filter(|f| f.len() == 3).count(), 16);
    assert_eq!(mesh.faces().iter().filter(|f| f.len() == 4).count(), 16);
}

#[test]
fn sphere_minimum_segments() {
    let mesh = SphereParams { longitude_segments: 3, latitude_segments: 2, ..sphere() }.generate().unwrap();
    assert_eq!(mesh.vertex_count(), 5);
    assert_eq!(mesh.face_count(), 6);
    assert!(mesh.faces().iter().all(|f| f.len() == 3));
    closed(&mesh);
    outward(&mesh);
}

#[test]
fn sphere_odd_segments() {
    let mesh = SphereParams { longitude_segments: 7, latitude_segments: 5, ..sphere() }.generate().unwrap();
    assert_eq!(mesh.vertex_count(), 30);
    assert_eq!(mesh.face_count(), 35);
    closed(&mesh);
    outward(&mesh);
}

#[test]
fn sphere_has_unique_poles() {
    let mesh = sphere().generate().unwrap();
    for z in [-2.0, 2.0] {
        assert_eq!(mesh.vertices().iter().filter(|p| p.z() == z).count(), 1);
        assert!(mesh.vertices().contains(&Vec3::new(0.0, 0.0, z).unwrap()));
    }
}

#[test]
fn sphere_no_duplicate_seam() {
    unique(&sphere().generate().unwrap());
}

#[test]
fn sphere_radius_is_respected() {
    radial(&sphere().generate().unwrap(), 2.0);
}

#[test]
fn sphere_closed_topology() {
    closed(&sphere().generate().unwrap());
}

#[test]
fn sphere_outward_normals_and_triangulation() {
    outward(&sphere().generate().unwrap());
}

#[test]
fn sphere_bounds_for_even_grid() {
    let b = sphere().generate().unwrap().bounds().unwrap();
    for (min, max) in b.min().to_array().iter().zip(b.max().to_array()) {
        near(*min, -2.0);
        near(max, 2.0);
    }
}

#[test]
fn sphere_area_converges_with_resolution() {
    let coarse = sphere().generate().unwrap().surface_area().unwrap();
    let fine = SphereParams { longitude_segments: 32, latitude_segments: 16, ..sphere() }.generate().unwrap().surface_area().unwrap();
    assert!(coarse < fine && fine < 16.0 * PI);
}

#[test]
fn sphere_area_scales_quadratically() {
    let p = sphere();
    let a = p.generate().unwrap().surface_area().unwrap();
    let b = SphereParams { radius: 6.0, ..p }.generate().unwrap().surface_area().unwrap();
    near(b / a, 9.0);
}

#[test]
fn sphere_generation_deterministic() {
    assert_eq!(sphere().generate(), sphere().generate());
}

#[test]
fn default_geosphere_counts() {
    let mesh = GeoSphereParams::default().generate().unwrap();
    assert_eq!(mesh.vertex_count(), 42);
    assert_eq!(mesh.face_count(), 80);
    assert_eq!(mesh.topology().edge_count(), 120);
    closed(&mesh);
}

#[test]
fn tetrahedron_seed() {
    let mesh = geo(GeoSphereBase::Tetrahedron, 0).generate().unwrap();
    assert_eq!(mesh.vertex_count(), 4);
    assert_eq!(mesh.face_count(), 4);
    closed(&mesh);
    outward(&mesh);
}

#[test]
fn octahedron_seed() {
    let mesh = geo(GeoSphereBase::Octahedron, 0).generate().unwrap();
    assert_eq!(mesh.vertex_count(), 6);
    assert_eq!(mesh.face_count(), 8);
    closed(&mesh);
    outward(&mesh);
}

#[test]
fn icosahedron_seed() {
    let mesh = geo(GeoSphereBase::Icosahedron, 0).generate().unwrap();
    assert_eq!(mesh.vertex_count(), 12);
    assert_eq!(mesh.face_count(), 20);
    closed(&mesh);
    outward(&mesh);
}

#[test]
fn all_seed_edges_have_equal_length() {
    for base in bases() {
        let mesh = geo(base, 0).generate().unwrap();
        let topology = mesh.topology();
        let mut lengths = topology.edges().keys().map(|key| {
            let [a, b] = key.endpoints();
            mesh.vertex(a).unwrap().distance(mesh.vertex(b).unwrap()).unwrap()
        });
        let first = lengths.next().unwrap();
        for length in lengths {
            near(length, first);
        }
    }
}

#[test]
fn subdivision_counts_for_every_base() {
    for base in bases() {
        for level in 0..=3 {
            let mesh = geo(base, level).generate().unwrap();
            let f = base.face_count() * 4_usize.pow(level as u32);
            assert_eq!(mesh.face_count(), f);
            assert_eq!(mesh.vertex_count(), f / 2 + 2);
            assert_eq!(mesh.topology().edge_count(), 3 * f / 2);
            closed(&mesh);
        }
    }
}

#[test]
fn geosphere_only_triangles() {
    let mesh = geo(GeoSphereBase::Icosahedron, 2).generate().unwrap();
    assert!(mesh.faces().iter().all(|f| f.len() == 3));
}

#[test]
fn geosphere_subdivision_shares_midpoints() {
    for base in bases() {
        unique(&geo(base, 2).generate().unwrap());
    }
}

#[test]
fn geosphere_vertices_project_to_radius() {
    for base in bases() {
        radial(&geo(base, 2).generate().unwrap(), 2.0);
    }
}

#[test]
fn geosphere_normals_point_outward() {
    for base in bases() {
        outward(&geo(base, 2).generate().unwrap());
    }
}

#[test]
fn geosphere_area_converges() {
    for base in bases() {
        let a = geo(base, 0).generate().unwrap().surface_area().unwrap();
        let b = geo(base, 1).generate().unwrap().surface_area().unwrap();
        let c = geo(base, 2).generate().unwrap().surface_area().unwrap();
        assert!(a < b && b < c && c < 16.0 * PI);
    }
}

#[test]
fn geosphere_area_scales_quadratically() {
    let p = geo(GeoSphereBase::Icosahedron, 2);
    let a = p.generate().unwrap().surface_area().unwrap();
    let b = GeoSphereParams { radius: 4.0, ..p }.generate().unwrap().surface_area().unwrap();
    near(b / a, 4.0);
}

#[test]
fn geosphere_deterministic() {
    for base in bases() {
        let p = geo(base, 2);
        assert_eq!(p.generate(), p.generate());
    }
}

#[test]
fn invalid_radius_both_generators() {
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(SphereParams { radius, ..sphere() }.generate(), Err(GeometryError::InvalidSphereRadius));
        assert_eq!(GeoSphereParams { radius, ..GeoSphereParams::default() }.generate(), Err(GeometryError::InvalidSphereRadius));
    }
}

#[test]
fn sphere_invalid_longitudes() {
    for longitude_segments in 0..3 {
        assert_eq!(SphereParams { longitude_segments, ..sphere() }.generate(), Err(GeometryError::InvalidSides));
    }
}

#[test]
fn sphere_invalid_latitudes() {
    for latitude_segments in 0..2 {
        assert_eq!(SphereParams { latitude_segments, ..sphere() }.generate(), Err(GeometryError::InvalidLatitudeSegments));
    }
}

#[test]
fn sphere_face_limit() {
    assert_eq!(SphereParams { longitude_segments: MAX_PRIMITIVE_FACES, ..sphere() }.generate(), Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn sphere_count_overflow() {
    assert_eq!(SphereParams { longitude_segments: usize::MAX, ..sphere() }.generate(), Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn geosphere_face_limit() {
    for base in bases() {
        assert_eq!(geo(base, 8).generate(), Err(GeometryError::PrimitiveLimitExceeded));
    }
}

#[test]
fn geosphere_extreme_subdivision_rejected() {
    assert_eq!(geo(GeoSphereBase::Icosahedron, usize::MAX).generate(), Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn tiny_representable_sphere() {
    let p = SphereParams { radius: 1e-100, ..sphere() };
    let a = p.generate().unwrap().surface_area().unwrap();
    let expected = SphereParams { radius: 1.0, ..p }.generate().unwrap().surface_area().unwrap();
    near(a / 1e-200, expected);
}

#[test]
fn large_representable_geosphere() {
    let p = GeoSphereParams { radius: 1e100, ..GeoSphereParams::default() };
    let a = p.generate().unwrap().surface_area().unwrap();
    let expected = GeoSphereParams { radius: 1.0, ..p }.generate().unwrap().surface_area().unwrap();
    near(a / 1e200, expected);
}

#[test]
fn unrepresentable_area_rejected() {
    assert!(SphereParams { radius: 1e200, ..sphere() }.generate().is_err());
    assert!(GeoSphereParams { radius: 1e200, ..GeoSphereParams::default() }.generate().is_err());
}

#[test]
fn collapsed_or_underflowing_geometry_rejected() {
    let radius = f64::from_bits(1);
    assert!(SphereParams { radius, ..sphere() }.generate().is_err());
    assert!(GeoSphereParams { radius, ..GeoSphereParams::default() }.generate().is_err());
}

#[test]
fn new_error_codes_are_stable() {
    for (error, code) in [
        (GeometryError::InvalidSphereRadius, "geometry.invalid_sphere_radius"),
        (GeometryError::InvalidLatitudeSegments, "geometry.invalid_latitude_segments"),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}
