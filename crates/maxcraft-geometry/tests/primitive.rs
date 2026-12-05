use maxcraft_core::Vec3;
use maxcraft_geometry::*;

fn check(p: PrimitiveParams) {
    let est = p.estimate().unwrap();
    let evaluated = p.evaluate().unwrap();
    let mesh = evaluated.mesh();
    assert_eq!(evaluated.params(), p);
    assert_eq!(evaluated.kind(), p.kind());
    assert_eq!(evaluated.estimate(), est);
    assert_eq!(mesh.vertex_count(), est.vertices);
    assert_eq!(mesh.face_count(), est.faces);
    let topology = mesh.topology();
    assert_eq!(topology.edge_count(), est.edges);
    assert_eq!(topology.boundary_edge_count(), est.boundary_edges);
    assert_eq!(topology.non_manifold_edge_count(), 0);
    assert_eq!(topology.winding_conflict_count(), 0);
    assert_eq!(*evaluated.bounds(), mesh.bounds().unwrap());
    assert_eq!(evaluated.surface_area(), mesh.surface_area().unwrap());
    let mut triangles = 0;
    for i in 0..mesh.face_count() {
        triangles += mesh.evaluate_face(FaceIndex(i)).unwrap().triangles().len();
    }
    assert_eq!(triangles, est.triangulated_faces);
}

#[test]
fn stable_kind_keys() {
    let expected = ["primitive.box", "primitive.plane", "primitive.cylinder", "primitive.cone",
        "primitive.sphere", "primitive.geosphere", "primitive.tube", "primitive.torus",
        "primitive.pyramid", "primitive.teapot"];
    for (kind, key) in PrimitiveKind::ALL.into_iter().zip(expected) {
        assert_eq!(kind.key(), key);
        assert_eq!(PrimitiveKind::from_key(key), Some(kind));
    }
}

#[test]
fn unknown_keys_rejected() {
    for key in ["", "Box", "primitive.Box", "primitive.caja", "primitive.unknown", "primitive.box "] {
        assert_eq!(PrimitiveKind::from_key(key), None);
    }
}

#[test]
fn defaults_are_original_values() {
    let defaults: [PrimitiveParams; 10] = [
        BoxParams::default().into(), PlaneParams::default().into(), CylinderParams::default().into(),
        ConeParams::default().into(), SphereParams::default().into(), GeoSphereParams::default().into(),
        TubeParams::default().into(), TorusParams::default().into(), PyramidParams::default().into(),
        TeapotParams::default().into(),
    ];
    for (kind, p) in PrimitiveKind::ALL.into_iter().zip(defaults) {
        assert_eq!(kind.default_params(), p);
        assert_eq!(p.kind(), kind);
    }
}

#[test]
fn all_default_estimates() {
    let expected = [(8,12,6),(4,4,1),(38,90,54),(20,54,36),(482,992,512),
        (42,120,80),(72,144,72),(288,576,288),(5,8,5),(1366,4080,2720)];
    for (kind, (v,e,f)) in PrimitiveKind::ALL.into_iter().zip(expected) {
        let p = kind.default_params();
        let estimate = p.estimate().unwrap();
        assert_eq!((estimate.vertices,estimate.edges,estimate.faces),(v,e,f));
        check(p);
    }
}

#[test]
fn box_subdivisions() {
    check(BoxParams { x_segments:3,y_segments:5,z_segments:2,..BoxParams::default() }.into());
}

#[test]
fn plane_subdivisions_and_boundary() {
    let p: PrimitiveParams = PlaneParams { x_segments:5,y_segments:3,..PlaneParams::default() }.into();
    assert_eq!(p.estimate().unwrap().boundary_edges,16);
    check(p);
}

#[test]
fn cylinder_subdivisions() {
    check(CylinderParams { sides:7,height_segments:4,cap_segments:3,..CylinderParams::default() }.into());
}

#[test]
fn cone_variants() {
    for (bottom_radius,top_radius) in [(2.0,0.0),(0.0,2.0),(2.0,1.0),(1.0,1.0)] {
        check(ConeParams { bottom_radius,top_radius,sides:7,height_segments:3,cap_segments:2,
            ..ConeParams::default() }.into());
    }
}

#[test]
fn sphere_subdivisions() {
    for (longitude_segments,latitude_segments) in [(3,2),(7,5),(16,9)] {
        check(SphereParams { longitude_segments,latitude_segments,..SphereParams::default() }.into());
    }
}

#[test]
fn geosphere_bases_and_levels() {
    for base in [GeoSphereBase::Tetrahedron,GeoSphereBase::Octahedron,GeoSphereBase::Icosahedron] {
        for subdivisions in 0..=2 {
            check(GeoSphereParams { base,subdivisions,..GeoSphereParams::default() }.into());
        }
    }
}

#[test]
fn tube_subdivisions() {
    check(TubeParams { sides:7,height_segments:2,cap_segments:3,..TubeParams::default() }.into());
}

#[test]
fn torus_subdivisions() {
    for (major_segments,minor_segments) in [(3,3),(7,5),(18,9)] {
        check(TorusParams { major_segments,minor_segments,..TorusParams::default() }.into());
    }
}

#[test]
fn pyramid_subdivisions() {
    check(PyramidParams { x_segments:3,y_segments:2,z_segments:4,..PyramidParams::default() }.into());
}

#[test]
fn teapot_all_masks() {
    for bits in 1_u32..16 {
        let parts = TeapotParts { body:bits&1!=0,lid:bits&2!=0,handle:bits&4!=0,spout:bits&8!=0 };
        let p: PrimitiveParams = TeapotParams { segments:2,parts,..TeapotParams::default() }.into();
        assert_eq!(p.estimate().unwrap().components,bits.count_ones() as usize);
        check(p);
    }
}

#[test]
fn dispatch_equals_direct_generators() {
    for kind in PrimitiveKind::ALL {
        let p = kind.default_params();
        let direct = match p {
            PrimitiveParams::Box(x) => x.generate(),
            PrimitiveParams::Plane(x) => x.generate(),
            PrimitiveParams::Cylinder(x) => x.generate(),
            PrimitiveParams::Cone(x) => x.generate(),
            PrimitiveParams::Sphere(x) => x.generate(),
            PrimitiveParams::GeoSphere(x) => x.generate(),
            PrimitiveParams::Tube(x) => x.generate(),
            PrimitiveParams::Torus(x) => x.generate(),
            PrimitiveParams::Pyramid(x) => x.generate(),
            PrimitiveParams::Teapot(x) => x.generate(),
        };
        assert_eq!(p.generate(),direct);
    }
}

#[test]
fn invalid_domains_match_generation() {
    let values: [PrimitiveParams;10] = [
        BoxParams { width:0.0,..BoxParams::default() }.into(),
        PlaneParams { x_segments:0,..PlaneParams::default() }.into(),
        CylinderParams { radius:0.0,..CylinderParams::default() }.into(),
        ConeParams { bottom_radius:0.0,top_radius:0.0,..ConeParams::default() }.into(),
        SphereParams { latitude_segments:1,..SphereParams::default() }.into(),
        GeoSphereParams { radius:f64::NAN,..GeoSphereParams::default() }.into(),
        TubeParams { inner_radius:2.0,..TubeParams::default() }.into(),
        TorusParams { minor_segments:2,..TorusParams::default() }.into(),
        PyramidParams { height:-1.0,..PyramidParams::default() }.into(),
        TeapotParams { parts:TeapotParts::NONE,..TeapotParams::default() }.into(),
    ];
    for p in values {
        let error = p.estimate().unwrap_err();
        assert_eq!(p.generate(),Err(error));
        assert_eq!(p.evaluate(),Err(error));
    }
}

#[test]
fn extreme_segment_counts_match_generation() {
    let values: [PrimitiveParams;10] = [
        BoxParams { x_segments:usize::MAX,..BoxParams::default() }.into(),
        PlaneParams { x_segments:usize::MAX,..PlaneParams::default() }.into(),
        CylinderParams { sides:usize::MAX,..CylinderParams::default() }.into(),
        ConeParams { cap_segments:usize::MAX,..ConeParams::default() }.into(),
        SphereParams { longitude_segments:usize::MAX,..SphereParams::default() }.into(),
        GeoSphereParams { subdivisions:usize::MAX,..GeoSphereParams::default() }.into(),
        TubeParams { height_segments:usize::MAX,..TubeParams::default() }.into(),
        TorusParams { minor_segments:usize::MAX,..TorusParams::default() }.into(),
        PyramidParams { z_segments:usize::MAX,..PyramidParams::default() }.into(),
        TeapotParams { segments:usize::MAX,..TeapotParams::default() }.into(),
    ];
    for p in values {
        assert_eq!(p.estimate(),Err(GeometryError::PrimitiveLimitExceeded));
        assert_eq!(p.generate(),Err(GeometryError::PrimitiveLimitExceeded));
    }
}

#[test]
fn exact_face_budget_without_allocation() {
    let p: PrimitiveParams = PlaneParams { x_segments:256,y_segments:256,..PlaneParams::default() }.into();
    assert_eq!(p.estimate().unwrap().faces,MAX_PRIMITIVE_FACES);
    let p: PrimitiveParams = PlaneParams { x_segments:257,y_segments:256,..PlaneParams::default() }.into();
    assert_eq!(p.estimate(),Err(GeometryError::PrimitiveLimitExceeded));
}

#[test]
fn numerical_failure_after_valid_preflight() {
    let p: PrimitiveParams = BoxParams { width:1e-20,..BoxParams::default() }.into();
    assert!(p.estimate().is_ok());
    assert!(p.evaluate().is_err());
    let p: PrimitiveParams = PlaneParams { width:1e200,length:1e200,..PlaneParams::default() }.into();
    assert!(p.estimate().is_ok());
    assert!(p.evaluate().is_err());
}

#[test]
fn torus_coordinate_preflight_matches_generator() {
    let p: PrimitiveParams = TorusParams { major_radius:f64::MAX,minor_radius:f64::MAX/2.0,..TorusParams::default() }.into();
    assert_eq!(p.estimate(),Err(GeometryError::AnnularCoordinateRange));
    assert_eq!(p.generate(),Err(GeometryError::AnnularCoordinateRange));
}

#[test]
fn regenerate_changes_parameters_and_mesh() {
    let mut object = PrimitiveKind::Box.default_params().evaluate().unwrap();
    let p: PrimitiveParams = BoxParams { width:6.0,x_segments:3,..BoxParams::default() }.into();
    object.regenerate(p).unwrap();
    assert_eq!(object,p.evaluate().unwrap());
}

#[test]
fn regenerate_rejects_kind_change_atomically() {
    let mut object = PrimitiveKind::Box.default_params().evaluate().unwrap();
    let old = object.clone();
    assert_eq!(object.regenerate(PrimitiveKind::Plane.default_params()),Err(GeometryError::PrimitiveKindMismatch));
    assert_eq!(object,old);
}

#[test]
fn regenerate_invalid_parameters_atomic() {
    let mut object = PrimitiveKind::Box.default_params().evaluate().unwrap();
    let old = object.clone();
    let p = BoxParams { height:0.0,..BoxParams::default() }.into();
    assert_eq!(object.regenerate(p),Err(GeometryError::InvalidDimension { axis:Axis::Z }));
    assert_eq!(object,old);
}

#[test]
fn regenerate_numeric_failure_atomic() {
    let mut object = PrimitiveKind::Box.default_params().evaluate().unwrap();
    let old = object.clone();
    let p = BoxParams { width:1e-20,..BoxParams::default() }.into();
    assert!(object.regenerate(p).is_err());
    assert_eq!(object,old);
}

#[test]
fn regenerate_budget_failure_atomic() {
    let mut object = PrimitiveKind::Sphere.default_params().evaluate().unwrap();
    let old = object.clone();
    let p = SphereParams { longitude_segments:usize::MAX,..SphereParams::default() }.into();
    assert_eq!(object.regenerate(p),Err(GeometryError::PrimitiveLimitExceeded));
    assert_eq!(object,old);
}

#[test]
fn regenerate_every_kind_same_descriptor() {
    for kind in PrimitiveKind::ALL {
        let p = kind.default_params();
        let mut object = p.evaluate().unwrap();
        let old = object.clone();
        object.regenerate(p).unwrap();
        assert_eq!(object,old);
    }
}

#[test]
fn evaluated_snapshots_independent() {
    let mut a = PrimitiveKind::Teapot.default_params().evaluate().unwrap();
    let b = a.clone();
    a.regenerate(TeapotParams { radius:2.0,..TeapotParams::default() }.into()).unwrap();
    assert_ne!(a,b);
    assert_eq!(b,PrimitiveKind::Teapot.default_params().evaluate().unwrap());
}

#[test]
fn consuming_snapshot_allows_detached_edit() {
    let evaluated = PrimitiveKind::Box.default_params().evaluate().unwrap();
    let mut mesh = evaluated.clone().into_mesh();
    mesh.set_vertex(VertexIndex(0),Vec3::ZERO).unwrap();
    assert_ne!(&mesh,evaluated.mesh());
}

#[test]
fn new_error_codes() {
    for (error,key) in [
        (GeometryError::PrimitiveKindMismatch,"geometry.primitive_kind_mismatch"),
        (GeometryError::PrimitiveEstimateMismatch,"geometry.primitive_estimate_mismatch"),
    ] {
        assert_eq!(error.code(),key);
        assert_eq!(error.to_string(),key);
    }
}
