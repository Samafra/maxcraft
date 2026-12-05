use maxcraft_core::Vec3;
use maxcraft_geometry::{EdgeKey, FaceIndex, GeometryError, Mesh, VertexIndex};

fn vertices() -> Vec<Vec3> {
    vec![Vec3::ZERO, Vec3::X, Vec3::ONE, Vec3::Y, Vec3::Z]
}

fn faces(input: &[&[usize]]) -> Vec<Vec<VertexIndex>> {
    input
        .iter()
        .map(|face| face.iter().copied().map(VertexIndex).collect())
        .collect()
}

fn mesh(input: &[&[usize]]) -> Mesh {
    Mesh::new(vertices(), faces(input)).unwrap()
}

fn edge(a: usize, b: usize) -> EdgeKey {
    EdgeKey::new(VertexIndex(a), VertexIndex(b)).unwrap()
}

#[test]
fn empty_mesh() {
    let empty = Mesh::default();
    assert_eq!(empty, Mesh::new(vec![], vec![]).unwrap());
    assert_eq!(empty.vertex_count(), 0);
    assert_eq!(empty.face_count(), 0);
    assert_eq!(empty.bounds(), None);
    assert_eq!(empty.topology().edge_count(), 0);
}

#[test]
fn loose_vertices_are_valid() {
    let points = mesh(&[]);
    let topology = points.topology();
    assert_eq!(topology.isolated_vertices().count(), 5);
    assert_eq!(topology.edge_count(), 0);
    assert_eq!(topology.incident_faces(VertexIndex(0)), Some(&[][..]));
}

#[test]
fn triangle_and_quad_preserve_order() {
    let polygons = mesh(&[&[2, 1, 0], &[0, 1, 2, 3]]);
    assert_eq!(polygons.vertex_count(), 5);
    assert_eq!(polygons.face_count(), 2);
    assert_eq!(polygons.faces(), faces(&[&[2, 1, 0], &[0, 1, 2, 3]]));
}

#[test]
fn ngon_is_valid() {
    let polygon = mesh(&[&[0, 1, 2, 3, 4]]);
    assert_eq!(polygon.face(FaceIndex(0)).unwrap().len(), 5);
    assert_eq!(polygon.topology().boundary_edge_count(), 5);
}

#[test]
fn too_few_corners_are_rejected() {
    for invalid in [&[][..], &[0][..], &[0, 1][..]] {
        assert_eq!(
            Mesh::new(vertices(), faces(&[invalid])),
            Err(GeometryError::FaceTooSmall {
                face: FaceIndex(0),
                corners: invalid.len(),
            })
        );
    }
}

#[test]
fn invalid_index_reports_face_and_vertex() {
    assert_eq!(
        Mesh::new(vertices(), faces(&[&[0, 1, 2], &[0, 2, usize::MAX]])),
        Err(GeometryError::InvalidVertex {
            face: FaceIndex(1),
            vertex: VertexIndex(usize::MAX),
        })
    );
}

#[test]
fn repeated_vertex_is_rejected_anywhere() {
    for invalid in [&[0, 0, 2][..], &[0, 1, 2, 0][..], &[0, 1, 2, 1][..]] {
        assert!(matches!(
            Mesh::new(vertices(), faces(&[invalid])),
            Err(GeometryError::RepeatedVertex { .. })
        ));
    }
}

#[test]
fn accessors_are_checked() {
    let triangle = mesh(&[&[0, 1, 2]]);
    assert_eq!(triangle.vertex(VertexIndex(1)), Some(Vec3::X));
    assert_eq!(triangle.vertex(VertexIndex(5)), None);
    assert_eq!(triangle.face(FaceIndex(1)), None);
    assert_eq!(triangle.topology().incident_faces(VertexIndex(5)), None);
}

#[test]
fn bounds_include_all_vertices() {
    let mut triangle = mesh(&[&[0, 1, 2]]);
    triangle
        .set_vertex(VertexIndex(4), Vec3::new(-8.0, 7.0, 6.0).unwrap())
        .unwrap();
    let bounds = triangle.bounds().unwrap();
    assert_eq!(bounds.min().to_array(), [-8.0, 0.0, 0.0]);
    assert_eq!(bounds.max().to_array(), [1.0, 7.0, 6.0]);
}

#[test]
fn single_vertex_bounds() {
    let point = Mesh::new(vec![Vec3::Z], vec![]).unwrap();
    let bounds = point.bounds().unwrap();
    assert_eq!(bounds.min(), Vec3::Z);
    assert_eq!(bounds.max(), Vec3::Z);
}

#[test]
fn position_edit_preserves_topology() {
    let mut triangle = mesh(&[&[0, 1, 2]]);
    let before = triangle.topology();
    triangle.set_vertex(VertexIndex(0), Vec3::Z).unwrap();
    assert_eq!(triangle.vertex(VertexIndex(0)), Some(Vec3::Z));
    assert_eq!(triangle.topology(), before);
}

#[test]
fn failed_edit_is_atomic() {
    let mut triangle = mesh(&[&[0, 1, 2]]);
    let before = triangle.clone();
    assert_eq!(
        triangle.set_vertex(VertexIndex(5), Vec3::Z),
        Err(GeometryError::VertexNotFound {
            vertex: VertexIndex(5),
        })
    );
    assert_eq!(triangle, before);
}

#[test]
fn edge_keys_are_canonical() {
    assert_eq!(edge(1, 0), edge(0, 1));
    assert_eq!(edge(1, 0).endpoints(), [VertexIndex(0), VertexIndex(1)]);
    assert_eq!(EdgeKey::new(VertexIndex(0), VertexIndex(0)), None);
}

#[test]
fn closing_edge_and_direction_are_preserved() {
    let topology = mesh(&[&[0, 1, 2]]).topology();
    assert_eq!(topology.edge_count(), 3);
    assert_eq!(topology.boundary_edge_count(), 3);
    let closing = topology.edge(edge(0, 2)).unwrap().uses()[0];
    assert_eq!(closing.face, FaceIndex(0));
    assert_eq!(closing.corner, 2);
    assert!(!closing.forward);
    assert!(topology.edge(edge(0, 4)).is_none());
}

#[test]
fn shared_edge_has_opposite_uses() {
    let topology = mesh(&[&[0, 1, 2], &[1, 0, 3]]).topology();
    let shared = topology.edge(edge(0, 1)).unwrap();
    assert!(shared.is_two_sided());
    assert!(!shared.has_winding_conflict());
    assert!(!shared.is_boundary());
    assert_eq!(shared.uses()[0].face, FaceIndex(0));
    assert_eq!(shared.uses()[1].face, FaceIndex(1));
    assert_eq!(topology.edge_count(), 5);
    assert_eq!(topology.boundary_edge_count(), 4);
}

#[test]
fn winding_conflict_is_reported() {
    let topology = mesh(&[&[0, 1, 2], &[0, 1, 3]]).topology();
    assert!(topology.edge(edge(0, 1)).unwrap().has_winding_conflict());
    assert_eq!(topology.winding_conflict_count(), 1);
}

#[test]
fn non_manifold_edge_is_reported_without_losing_uses() {
    let topology = mesh(&[&[0, 1, 2], &[1, 0, 3], &[0, 1, 4]]).topology();
    let shared = topology.edge(edge(0, 1)).unwrap();
    assert!(shared.is_non_manifold());
    assert_eq!(shared.uses().len(), 3);
    assert_eq!(topology.non_manifold_edge_count(), 1);
    assert_eq!(topology.winding_conflict_count(), 0);
    assert_eq!(topology.boundary_edge_count(), 6);
}

#[test]
fn tetrahedral_connectivity_has_no_edge_defects() {
    let topology = mesh(&[&[0, 2, 1], &[0, 1, 3], &[1, 2, 3], &[2, 0, 3]]).topology();
    assert_eq!(topology.edge_count(), 6);
    assert_eq!(topology.boundary_edge_count(), 0);
    assert_eq!(topology.non_manifold_edge_count(), 0);
    assert_eq!(topology.winding_conflict_count(), 0);
    assert_eq!(topology.isolated_vertices().collect::<Vec<_>>(), vec![VertexIndex(4)]);
}

#[test]
fn adjacency_and_edges_are_deterministic() {
    let polygons = mesh(&[&[2, 0, 1], &[3, 0, 2]]);
    let topology = polygons.topology();
    assert_eq!(topology, polygons.topology());
    assert_eq!(
        topology.incident_faces(VertexIndex(0)),
        Some(&[FaceIndex(0), FaceIndex(1)][..])
    );
    assert_eq!(
        topology.edges().keys().copied().collect::<Vec<_>>(),
        vec![edge(0, 1), edge(0, 2), edge(0, 3), edge(1, 2), edge(2, 3)]
    );
}

#[test]
fn geometric_degeneracy_is_not_structural_validation() {
    let degenerate = Mesh::new(vec![Vec3::ZERO; 3], faces(&[&[0, 1, 2]])).unwrap();
    assert_eq!(degenerate.topology().boundary_edge_count(), 3);
}

#[test]
fn large_polygon_connectivity_is_preserved() {
    let indices: Vec<_> = (0..4096).map(VertexIndex).collect();
    let polygon = Mesh::new(vec![Vec3::ZERO; 4096], vec![indices]).unwrap();
    assert_eq!(polygon.topology().edge_count(), 4096);
    assert_eq!(polygon.topology().boundary_edge_count(), 4096);
}

#[test]
fn errors_have_stable_codes() {
    let errors = [
        (GeometryError::FaceTooSmall { face: FaceIndex(0), corners: 2 }, "geometry.face_too_small"),
        (GeometryError::InvalidVertex { face: FaceIndex(0), vertex: VertexIndex(8) }, "geometry.invalid_vertex"),
        (GeometryError::RepeatedVertex { face: FaceIndex(0), vertex: VertexIndex(1) }, "geometry.repeated_vertex"),
        (GeometryError::VertexNotFound { vertex: VertexIndex(8) }, "geometry.vertex_not_found"),
    ];
    for (error, code) in errors {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}
