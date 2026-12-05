use maxcraft_geometry::{FaceIndex, GeometryError, Mesh, TeapotParams, TeapotPart, TeapotParts, VertexIndex, MAX_PRIMITIVE_FACES};

const PARTS: [TeapotPart; 4] = [TeapotPart::Body, TeapotPart::Lid, TeapotPart::Handle, TeapotPart::Spout];

fn params(part: TeapotPart) -> TeapotParams {
    TeapotParams { parts: TeapotParts::only(part), ..TeapotParams::default() }
}

fn near(a: f64, b: f64) {
    assert!((a-b).abs() <= 1e-9*b.abs().max(1.0), "{a} != {b}");
}

fn closed(mesh: &Mesh, euler: usize) {
    let t = mesh.topology();
    assert_eq!(t.boundary_edge_count(), 0);
    assert_eq!(t.non_manifold_edge_count(), 0);
    assert_eq!(t.winding_conflict_count(), 0);
    assert_eq!(t.isolated_vertices().count(), 0);
    assert!(t.edges().values().all(|e| e.is_two_sided()));
    assert_eq!(mesh.vertex_count()+mesh.face_count(), t.edge_count()+euler);
}

fn signed_volume(mesh: &Mesh) -> f64 {
    // Triangle winding: positive signed volume for an outward closed shell.
    // Only used at ordinary unit scale in tests, not as a solid certificate.
    mesh.faces().iter().map(|f| {
        let a = mesh.vertex(f[0]).unwrap();
        let b = mesh.vertex(f[1]).unwrap();
        let c = mesh.vertex(f[2]).unwrap();
        a.dot(b.cross(c).unwrap()).unwrap()/6.0
    }).sum()
}

fn connected_count(mesh: &Mesh) -> usize {
    let mut adjacent = vec![Vec::new(); mesh.vertex_count()];
    for edge in mesh.topology().edges().keys() {
        let [a,b] = edge.endpoints();
        adjacent[a.0].push(b.0);
        adjacent[b.0].push(a.0);
    }
    let mut visited = vec![false; mesh.vertex_count()];
    let mut count = 0;
    for start in 0..visited.len() {
        if visited[start] { continue; }
        count += 1;
        visited[start] = true;
        let mut stack = vec![start];
        while let Some(i) = stack.pop() {
            for &j in &adjacent[i] {
                if !visited[j] {
                    visited[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    count
}

#[test]
fn default_teapot_has_all_parts() {
    let p = TeapotParams::default();
    assert_eq!(p.parts, TeapotParts::ALL);
    let mesh = p.generate().unwrap();
    assert_eq!(mesh.face_count(), 2720);
    assert_eq!(mesh.vertex_count(), 1366);
    closed(&mesh, 6);
    assert_eq!(connected_count(&mesh), 4);
}

#[test]
fn part_flags() {
    for part in PARTS {
        let mask = TeapotParts::only(part);
        for other in PARTS {
            assert_eq!(mask.contains(other), other == part);
            assert!(TeapotParts::ALL.contains(other));
            assert!(!TeapotParts::NONE.contains(other));
        }
    }
}

#[test]
fn body_counts_and_topology() {
    let mesh = params(TeapotPart::Body).generate().unwrap();
    assert_eq!((mesh.vertex_count(),mesh.face_count()), (242,480));
    closed(&mesh, 2);
    assert_eq!(connected_count(&mesh), 1);
}

#[test]
fn lid_counts_and_topology() {
    let mesh = params(TeapotPart::Lid).generate().unwrap();
    assert_eq!((mesh.vertex_count(),mesh.face_count()), (306,608));
    closed(&mesh, 2);
    assert_eq!(connected_count(&mesh), 1);
}

#[test]
fn handle_counts_and_topology() {
    let mesh = params(TeapotPart::Handle).generate().unwrap();
    assert_eq!((mesh.vertex_count(),mesh.face_count()), (274,544));
    closed(&mesh, 2);
    assert_eq!(connected_count(&mesh), 1);
}

#[test]
fn spout_counts_and_topology() {
    let mesh = params(TeapotPart::Spout).generate().unwrap();
    assert_eq!((mesh.vertex_count(),mesh.face_count()), (544,1088));
    closed(&mesh, 0);
    assert_eq!(connected_count(&mesh), 1);
}

#[test]
fn all_fifteen_nonempty_masks() {
    for bits in 1..16 {
        let parts = TeapotParts { body: bits&1!=0, lid: bits&2!=0, handle: bits&4!=0, spout: bits&8!=0 };
        let p = TeapotParams { parts, ..TeapotParams::default() };
        let mesh = p.generate().unwrap();
        let mut faces = 0;
        let mut euler = 0;
        let mut count = 0;
        for part in PARTS {
            if parts.contains(part) {
                faces += params(part).face_count().unwrap();
                count += 1;
                if part != TeapotPart::Spout { euler += 2; }
            }
        }
        assert_eq!(mesh.face_count(), faces);
        assert_eq!(p.face_count().unwrap(), faces);
        assert_eq!(connected_count(&mesh), count);
        closed(&mesh, euler);
    }
}

#[test]
fn all_faces_are_valid_triangles() {
    let mesh = TeapotParams::default().generate().unwrap();
    for (i,f) in mesh.faces().iter().enumerate() {
        assert_eq!(f.len(),3);
        let eval = mesh.evaluate_face(FaceIndex(i)).unwrap();
        assert_eq!(eval.triangles().len(),1);
        assert!(eval.area()>0.0);
        near(eval.normal().length().unwrap(),1.0);
    }
}

#[test]
fn each_shell_has_positive_signed_volume() {
    for part in PARTS {
        assert!(signed_volume(&params(part).generate().unwrap())>0.0);
    }
}

#[test]
fn each_shell_has_no_duplicate_positions() {
    for part in PARTS {
        let mesh = params(part).generate().unwrap();
        for (i,p) in mesh.vertices().iter().enumerate() {
            assert!(!mesh.vertices()[i+1..].contains(p));
        }
    }
}

#[test]
fn body_bounds() {
    let b = params(TeapotPart::Body).generate().unwrap().bounds().unwrap();
    for (a,e) in b.min().to_array().into_iter().zip([-1.0,-1.0,0.0]) { near(a,e); }
    for (a,e) in b.max().to_array().into_iter().zip([1.0,1.0,1.24]) { near(a,e); }
}

#[test]
fn lid_includes_knob() {
    let b = params(TeapotPart::Lid).generate().unwrap().bounds().unwrap();
    near(b.min().z(),1.235);
    near(b.max().z(),1.68);
}

#[test]
fn handle_extends_left() {
    let b = params(TeapotPart::Handle).generate().unwrap().bounds().unwrap();
    assert!(b.min().x() < -1.5 && b.max().x() < 0.0);
}

#[test]
fn spout_extends_right_and_up() {
    let b = params(TeapotPart::Spout).generate().unwrap().bounds().unwrap();
    assert!(b.min().x() > 0.0 && b.max().x() > 1.9 && b.max().z() > 1.45);
}

#[test]
fn spout_bore_has_annular_end() {
    let p = params(TeapotPart::Spout);
    let mesh = p.generate().unwrap();
    let n = 4*p.segments;
    // At the root the tangent is +X; the ring has no center vertex.
    for i in 0..2*n {
        let point = mesh.vertex(VertexIndex(i)).unwrap();
        near(point.x(),0.8);
        let radius = point.y().hypot(point.z()-0.58);
        near(radius,if i<n {0.2} else {0.13});
    }
    for i in 0..2*n {
        let normal = mesh.evaluate_face(FaceIndex(i)).unwrap().normal();
        near(normal.x(),-1.0);
    }
}

#[test]
fn all_parts_preserve_independent_face_order() {
    let mesh = TeapotParams::default().generate().unwrap();
    let mut v = 0;
    let mut f = 0;
    for part in PARTS {
        let component = params(part).generate().unwrap();
        assert_eq!(&mesh.vertices()[v..v+component.vertex_count()], component.vertices());
        for (i, face) in component.faces().iter().enumerate() {
            let shifted: Vec<_> = face.iter().map(|index| VertexIndex(index.0+v)).collect();
            assert_eq!(mesh.faces()[f+i],shifted);
        }
        v += component.vertex_count();
        f += component.face_count();
    }
}

#[test]
fn combined_area_is_sum_of_shells() {
    let sum: f64 = PARTS.into_iter().map(|part| params(part).generate().unwrap().surface_area().unwrap()).sum();
    near(TeapotParams::default().generate().unwrap().surface_area().unwrap(),sum);
}

#[test]
fn radius_scales_vertices() {
    let p = TeapotParams::default();
    let a = p.generate().unwrap();
    let b = TeapotParams { radius: 3.0, ..p }.generate().unwrap();
    assert_eq!(a.faces(),b.faces());
    for (&x,&y) in a.vertices().iter().zip(b.vertices()) {
        assert_eq!(x.try_scale(3.0).unwrap(),y);
    }
}

#[test]
fn radius_scales_area_quadratically() {
    let p = TeapotParams::default();
    let a = p.generate().unwrap().surface_area().unwrap();
    let b = TeapotParams { radius: 3.0, ..p }.generate().unwrap().surface_area().unwrap();
    near(b/a,9.0);
}

#[test]
fn counts_for_multiple_segment_values() {
    for s in [1,2,3,5,8] {
        let p = TeapotParams { segments:s, ..TeapotParams::default() };
        let mesh = p.generate().unwrap();
        assert_eq!(mesh.face_count(),168*s*s+8*s);
        assert_eq!(mesh.face_count(),p.face_count().unwrap());
        closed(&mesh,6);
    }
}

#[test]
fn generation_is_deterministic() {
    let p = TeapotParams::default();
    assert_eq!(p.generate(),p.generate());
}

#[test]
fn generated_meshes_are_independent() {
    let p = TeapotParams::default();
    let mut a = p.generate().unwrap();
    let b = p.generate().unwrap();
    a.set_vertex(VertexIndex(0),maxcraft_core::Vec3::Z).unwrap();
    assert_ne!(a,b);
    assert_eq!(b,p.generate().unwrap());
}

#[test]
fn invalid_radius() {
    for radius in [0.0,-1.0,f64::NAN,f64::INFINITY,f64::NEG_INFINITY] {
        assert_eq!(TeapotParams { radius,..TeapotParams::default() }.generate(),Err(GeometryError::InvalidTeapotRadius));
    }
}

#[test]
fn zero_segments() {
    assert_eq!(TeapotParams { segments:0,..TeapotParams::default() }.generate(),Err(GeometryError::InvalidTeapotSegments));
}

#[test]
fn no_parts() {
    assert_eq!(TeapotParams { parts:TeapotParts::NONE,..TeapotParams::default() }.generate(),Err(GeometryError::NoTeapotParts));
}

#[test]
fn combined_face_budget() {
    let p = TeapotParams { segments:20,..TeapotParams::default() };
    assert_eq!(p.generate(),Err(GeometryError::PrimitiveLimitExceeded));
    let p = TeapotParams { segments:19,..p };
    assert!(p.face_count().unwrap()<=MAX_PRIMITIVE_FACES);
}

#[test]
fn single_part_budget_depends_on_selection() {
    let p = TeapotParams { segments:20,..params(TeapotPart::Body) };
    assert_eq!(p.face_count().unwrap(),12640);
    assert!(p.face_count().unwrap()<MAX_PRIMITIVE_FACES);
}

#[test]
fn extreme_segment_counts() {
    for segments in [usize::MAX,usize::MAX/4,usize::MAX/16] {
        assert_eq!(TeapotParams { segments,..TeapotParams::default() }.generate(),Err(GeometryError::PrimitiveLimitExceeded));
    }
}

#[test]
fn small_representable_teapot() {
    let p = TeapotParams { segments:2,..TeapotParams::default() };
    let a = p.generate().unwrap().surface_area().unwrap();
    let b = TeapotParams { radius:1e-100,..p }.generate().unwrap().surface_area().unwrap();
    near(b/1e-200,a);
}

#[test]
fn large_representable_teapot() {
    let p = TeapotParams { segments:2,..TeapotParams::default() };
    let a = p.generate().unwrap().surface_area().unwrap();
    let b = TeapotParams { radius:1e100,..p }.generate().unwrap().surface_area().unwrap();
    near(b/1e200,a);
}

#[test]
fn unrepresentable_area_rejected() {
    for radius in [1e200,1e-200,f64::MAX,f64::from_bits(1)] {
        assert!(TeapotParams { radius,..TeapotParams::default() }.generate().is_err());
    }
}

#[test]
fn new_error_codes_are_stable() {
    for (error,code) in [
        (GeometryError::InvalidTeapotRadius,"geometry.invalid_teapot_radius"),
        (GeometryError::NoTeapotParts,"geometry.no_teapot_parts"),
        (GeometryError::InvalidTeapotSegments,"geometry.invalid_teapot_segments"),
        (GeometryError::TeapotCoordinateRange,"geometry.teapot_coordinate_range"),
    ] {
        assert_eq!(error.code(),code);
        assert_eq!(error.to_string(),code);
    }
}
