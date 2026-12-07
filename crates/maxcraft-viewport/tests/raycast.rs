use maxcraft_core::{Bounds, CoreError, Matrix4, NodeId, Quaternion, Vec2, Vec3};
use maxcraft_geometry::{FaceIndex, Mesh, PrimitiveKind, VertexIndex};
use maxcraft_viewport::{
    raycast, Camera, Projection, RayInterval, RayMesh, RayQuery, ScreenPoint, ViewProjection,
    ViewportError, ViewportSize, MAX_RAY_OBJECTS, MAX_SURFACE_VERTICES,
};

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn node(raw: u64) -> NodeId { NodeId::from_raw(raw).unwrap() }
fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-10, "{a} != {b}"); }
fn near_vec(a: Vec3, b: Vec3) {
    for (a, b) in a.to_array().into_iter().zip(b.to_array()) { near(a, b); }
}
fn ray() -> RayQuery { RayQuery::new(Vec3::ZERO, v(0.0, 0.0, -1.0), 10.0).unwrap() }
fn triangle(z: f64) -> [Vec3; 3] { [v(-1.0, -1.0, z), v(1.0, -1.0, z), v(0.0, 1.0, z)] }
fn mesh(z: f64) -> Mesh { Mesh::new(triangle(z).to_vec(), vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)]]).unwrap() }
fn object(mesh: &Mesh, raw: u64, model: Matrix4) -> RayMesh<'_> { RayMesh { node: node(raw), mesh, model } }
fn camera(lens: Projection) -> ViewProjection {
    Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y, lens, 1.0, 11.0).unwrap()
        .prepare(ViewportSize::new(200.0, 100.0).unwrap()).unwrap()
}

#[test]
fn ray_normalizes_direction_and_checks_range() {
    let ray = RayQuery::new(v(1.0, 2.0, 3.0), v(0.0, 0.0, -8.0), 4.0).unwrap();
    assert_eq!(ray.origin(), v(1.0, 2.0, 3.0));
    assert_eq!(ray.direction(), v(0.0, 0.0, -1.0));
    assert_eq!(ray.max_distance(), 4.0);
    assert_eq!(ray.point_at(4.0).unwrap(), v(1.0, 2.0, -1.0));
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(RayQuery::new(Vec3::ZERO, Vec3::Z, bad), Err(ViewportError::InvalidRayRange));
    }
    assert_eq!(RayQuery::new(Vec3::ZERO, Vec3::ZERO, 1.0), Err(ViewportError::Math(CoreError::ZeroLength)));
    assert_eq!(ray.point_at(4.1), Err(ViewportError::InvalidRayRange));
    assert_eq!(ray.point_at(f64::NAN), Err(ViewportError::InvalidRayRange));
    assert!(RayQuery::new(v(f64::MAX, 0.0, 0.0), Vec3::X, f64::MAX).is_err());
}

#[test]
fn orthographic_screen_queries_match_near_far_and_parallel_directions() {
    let view = camera(Projection::Orthographic { height: 4.0 });
    let a = view.ray_query(Vec2::new(100.0, 50.0).unwrap()).unwrap();
    let b = view.ray_query(Vec2::new(150.0, 25.0).unwrap()).unwrap();
    near_vec(a.origin(), v(0.0, 0.0, -1.0));
    near_vec(b.origin(), v(2.0, 1.0, -1.0));
    near_vec(a.direction(), b.direction());
    near(a.max_distance(), 10.0);
    near_vec(b.point_at(b.max_distance()).unwrap(), v(2.0, 1.0, -11.0));
}

#[test]
fn perspective_screen_queries_match_unprojected_endpoints() {
    let view = camera(Projection::Perspective { fov_y: std::f64::consts::FRAC_PI_2 });
    let center = view.ray_query(Vec2::new(100.0, 50.0).unwrap()).unwrap();
    let pos = Vec2::new(150.0, 25.0).unwrap();
    let ray = view.ray_query(pos).unwrap();
    near_vec(ray.origin(), view.unproject(ScreenPoint::new(pos, 0.0).unwrap()).unwrap());
    near_vec(ray.point_at(ray.max_distance()).unwrap(), view.unproject(ScreenPoint::new(pos, 1.0).unwrap()).unwrap());
    assert!(ray.max_distance() > center.max_distance());
    assert_ne!(ray.direction(), center.direction());
}

#[test]
fn transformed_screen_query_matches_original_pixel_and_depth_range() {
    let view = camera(Projection::Perspective { fov_y: 1.0 });
    let moved = view.with_screen_transform(0.5, Vec2::new(10.0, -5.0).unwrap()).unwrap();
    let a = view.ray_query(Vec2::new(140.0, 30.0).unwrap()).unwrap();
    let b = moved.ray_query(Vec2::new(130.0, 35.0).unwrap()).unwrap();
    near_vec(a.origin(), b.origin());
    near_vec(a.direction(), b.direction());
    near(a.max_distance(), b.max_distance());
    assert_eq!(view.ray_query(Vec2::new(-1.0, 0.0).unwrap()), Err(ViewportError::InvalidScreenPoint));
}

#[test]
fn bounds_slabs_handle_positive_negative_and_inside_rays() {
    let b = Bounds::new(v(-1.0, -1.0, -6.0), v(1.0, 1.0, -4.0)).unwrap();
    assert_eq!(ray().intersect_bounds(b).unwrap(), Some(RayInterval { enter: 4.0, exit: 6.0 }));
    let reverse = RayQuery::new(v(0.0, 0.0, -10.0), Vec3::Z, 10.0).unwrap();
    assert_eq!(reverse.intersect_bounds(b).unwrap(), Some(RayInterval { enter: 4.0, exit: 6.0 }));
    let inside = RayQuery::new(v(0.0, 0.0, -5.0), Vec3::Z, 10.0).unwrap();
    assert_eq!(inside.intersect_bounds(b).unwrap(), Some(RayInterval { enter: 0.0, exit: 1.0 }));
}

#[test]
fn bounds_parallel_misses_and_inclusive_degenerate_contacts() {
    let outside = Bounds::new(v(1.0, -1.0, -6.0), v(2.0, 1.0, -4.0)).unwrap();
    assert!(ray().intersect_bounds(outside).unwrap().is_none());
    for b in [
        Bounds::new(v(0.0, -1.0, -4.0), v(1.0, 1.0, -4.0)).unwrap(),
        Bounds::new(v(0.0, -1.0, -4.0), v(0.0, 1.0, -4.0)).unwrap(),
        Bounds::from_point(v(0.0, 0.0, -4.0)),
    ] {
        assert_eq!(ray().intersect_bounds(b).unwrap(), Some(RayInterval { enter: 4.0, exit: 4.0 }));
    }
}

#[test]
fn bounds_clip_to_finite_ray_and_reject_behind() {
    let b = Bounds::new(v(-1.0, -1.0, -12.0), v(1.0, 1.0, -8.0)).unwrap();
    assert_eq!(ray().intersect_bounds(b).unwrap(), Some(RayInterval { enter: 8.0, exit: 10.0 }));
    for z in [1.0, -11.0] { assert!(ray().intersect_bounds(Bounds::from_point(v(0.0, 0.0, z))).unwrap().is_none()); }
    assert_eq!(ray().intersect_bounds(Bounds::from_point(v(0.0, 0.0, -10.0))).unwrap(), Some(RayInterval { enter: 10.0, exit: 10.0 }));
}

#[test]
fn tiny_nonzero_slab_direction_is_not_parallel() {
    let ray = RayQuery::new(Vec3::ZERO, v(1e-310, 0.0, -1.0), 10.0).unwrap();
    let b = Bounds::new(v(-1.0, -1.0, -6.0), v(1.0, 1.0, -4.0)).unwrap();
    assert_eq!(ray.intersect_bounds(b).unwrap(), Some(RayInterval { enter: 4.0, exit: 6.0 }));
    let far = Bounds::new(v(1.0, -1.0, -6.0), v(2.0, 1.0, -4.0)).unwrap();
    assert!(ray.intersect_bounds(far).unwrap().is_none());
}

#[test]
fn triangle_hit_preserves_world_distance_point_and_weights() {
    let hit = ray().intersect_triangle(triangle(-4.0)).unwrap().unwrap();
    near(hit.distance, 4.0);
    near_vec(hit.point, v(0.0, 0.0, -4.0));
    assert_eq!(hit.barycentric, [0.25, 0.25, 0.5]);
    assert!(hit.front_facing);
}

#[test]
fn winding_is_two_sided_and_weights_follow_vertex_order() {
    let [a, b, c] = triangle(-4.0);
    let front = ray().intersect_triangle([a, b, c]).unwrap().unwrap();
    let back = ray().intersect_triangle([c, b, a]).unwrap().unwrap();
    assert_eq!(front.distance, back.distance);
    assert_eq!(front.point, back.point);
    assert_ne!(front.front_facing, back.front_facing);
    assert_eq!(back.barycentric, [front.barycentric[2], front.barycentric[1], front.barycentric[0]]);
}

#[test]
fn triangle_edge_and_vertex_contacts_are_inclusive() {
    let vertices = triangle(-4.0);
    let edge_ray = RayQuery::new(v(0.0, -1.0, 0.0), v(0.0, 0.0, -1.0), 10.0).unwrap();
    assert_eq!(edge_ray.intersect_triangle(vertices).unwrap().unwrap().barycentric, [0.5, 0.5, 0.0]);
    let vertex_ray = RayQuery::new(v(-1.0, -1.0, 0.0), v(0.0, 0.0, -1.0), 10.0).unwrap();
    assert_eq!(vertex_ray.intersect_triangle(vertices).unwrap().unwrap().barycentric, [1.0, 0.0, 0.0]);
    let outside = RayQuery::new(v(0.0, -1.01, 0.0), v(0.0, 0.0, -1.0), 10.0).unwrap();
    assert!(outside.intersect_triangle(vertices).unwrap().is_none());
}

#[test]
fn parallel_coplanar_degenerate_and_out_of_range_triangles_miss() {
    let vertices = triangle(-4.0);
    let parallel = RayQuery::new(Vec3::ZERO, Vec3::X, 10.0).unwrap();
    let coplanar = RayQuery::new(v(0.0, 0.0, -4.0), Vec3::X, 10.0).unwrap();
    assert!(parallel.intersect_triangle(vertices).unwrap().is_none());
    assert!(coplanar.intersect_triangle(vertices).unwrap().is_none());
    assert!(ray().intersect_triangle([vertices[0], vertices[0], vertices[1]]).unwrap().is_none());
    assert!(ray().intersect_triangle([v(-1.0, 0.0, -4.0), v(0.0, 0.0, -4.0), v(1.0, 0.0, -4.0)]).unwrap().is_none());
    for z in [1.0, -11.0] { assert!(ray().intersect_triangle(triangle(z)).unwrap().is_none()); }
}

#[test]
fn ray_interval_endpoints_and_zero_length_range_are_inclusive() {
    assert_eq!(ray().intersect_triangle(triangle(0.0)).unwrap().unwrap().distance, 0.0);
    assert_eq!(ray().intersect_triangle(triangle(-10.0)).unwrap().unwrap().distance, 10.0);
    let point = RayQuery::new(Vec3::ZERO, v(0.0, 0.0, -1.0), 0.0).unwrap();
    assert!(point.intersect_triangle(triangle(0.0)).unwrap().is_some());
    assert!(point.intersect_triangle(triangle(-1.0)).unwrap().is_none());
}

#[test]
fn small_and_large_triangles_use_dimensionless_edge_scaling() {
    for scale in [1e-100, 1e100] {
        let vertices = triangle(-4.0).map(|p| p.try_scale(scale).unwrap());
        let query = RayQuery::new(Vec3::ZERO, v(0.0, 0.0, -1.0), 10.0 * scale).unwrap();
        let hit = query.intersect_triangle(vertices).unwrap().unwrap();
        near(hit.distance / scale, 4.0);
        assert_eq!(hit.barycentric, [0.25, 0.25, 0.5]);
    }
}

#[test]
fn nearest_object_wins_regardless_of_batch_order() {
    let near_mesh = mesh(-3.0);
    let far_mesh = mesh(-7.0);
    let a = object(&far_mesh, 1, Matrix4::IDENTITY);
    let b = object(&near_mesh, 2, Matrix4::IDENTITY);
    let hit = raycast(ray(), &[a, b]).unwrap().unwrap();
    assert_eq!(hit, raycast(ray(), &[b, a]).unwrap().unwrap());
    assert_eq!(hit.surface.node, node(2));
    assert_eq!(hit.surface.face, FaceIndex(0));
    assert_eq!(hit.surface.source_triangle, 0);
    assert_eq!(hit.vertices, [VertexIndex(0), VertexIndex(1), VertexIndex(2)]);
    near(hit.intersection.distance, 3.0);
}

#[test]
fn exact_ties_choose_lowest_node_face_and_triangle() {
    let vertices = vec![v(-1.0, -1.0, -4.0), v(1.0, -1.0, -4.0), v(1.0, 1.0, -4.0), v(-1.0, 1.0, -4.0)];
    let face = vec![VertexIndex(0), VertexIndex(1), VertexIndex(2), VertexIndex(3)];
    let mesh = Mesh::new(vertices, vec![face.clone(), face]).unwrap();
    let a = object(&mesh, 2, Matrix4::IDENTITY);
    let b = object(&mesh, 1, Matrix4::IDENTITY);
    let hit = raycast(ray(), &[a, b]).unwrap().unwrap();
    assert_eq!(hit, raycast(ray(), &[b, a]).unwrap().unwrap());
    assert_eq!(hit.surface.node, node(1));
    assert_eq!(hit.surface.face, FaceIndex(0));
    assert_eq!(hit.surface.source_triangle, 0);
}

#[test]
fn close_distances_are_not_treated_as_equal() {
    let a = mesh(-4.0 - 1e-10);
    let b = mesh(-4.0);
    let hit = raycast(ray(), &[object(&a, 1, Matrix4::IDENTITY), object(&b, 2, Matrix4::IDENTITY)]).unwrap().unwrap();
    assert_eq!(hit.surface.node, node(2));
}

#[test]
fn concave_face_notch_is_not_filled_by_raycast() {
    let mesh = Mesh::new(vec![v(-2.0,-2.0,-4.0),v(2.0,-2.0,-4.0),v(2.0,2.0,-4.0),v(0.0,2.0,-4.0),v(0.0,0.0,-4.0),v(-2.0,0.0,-4.0)],
        vec![(0..6).map(VertexIndex).collect()]).unwrap();
    let objects = [object(&mesh, 1, Matrix4::IDENTITY)];
    let query = |x,y| RayQuery::new(v(x,y,0.0),v(0.0,0.0,-1.0),10.0).unwrap();
    assert!(raycast(query(-1.0,1.0), &objects).unwrap().is_none());
    for (x,y) in [(1.0,1.0),(-1.0,-1.0)] {
        let hit = raycast(query(x,y), &objects).unwrap().unwrap();
        assert_eq!(hit.surface.face, FaceIndex(0));
        let evaluated = mesh.evaluate_face(FaceIndex(0)).unwrap();
        assert_eq!(hit.vertices, evaluated.triangles()[hit.surface.source_triangle]);
    }
}

#[test]
fn hierarchical_affine_transform_retains_original_barycentrics() {
    let mesh = mesh(0.0);
    let rotation = Matrix4::rotation(Quaternion::from_axis_angle(Vec3::Y, 0.3).unwrap());
    let parent = Matrix4::translation(v(2.0, 1.0, -5.0)).try_mul(Matrix4::scaling(v(-2.0, 0.5, 1.5))).unwrap();
    let model = parent.try_mul(rotation).unwrap();
    let target = model.transform_point(Vec3::ZERO).unwrap();
    let query = RayQuery::new(v(target.x(), target.y(), 0.0), v(0.0,0.0,-1.0), 10.0).unwrap();
    let hit = raycast(query, &[object(&mesh, 1, model)]).unwrap().unwrap();
    near_vec(hit.intersection.point, target);
    for (actual, expected) in hit.intersection.barycentric.into_iter().zip([0.25,0.25,0.5]) { near(actual, expected); }
    assert!(!hit.intersection.front_facing);
}

#[test]
fn f9d2b2_geometric_normal_uses_transformed_winding_not_camera() {
    let mesh = mesh(0.0);
    let angle = 0.3_f64;
    let rotation = Matrix4::rotation(Quaternion::from_axis_angle(Vec3::Y, angle).unwrap());
    let parent = Matrix4::translation(v(2.0, 1.0, -5.0))
        .try_mul(Matrix4::scaling(v(-2.0, 0.5, 1.5))).unwrap();
    let model = parent.try_mul(rotation).unwrap();
    let target = model.transform_point(Vec3::ZERO).unwrap();
    let expected = v(0.75 * angle.sin(), 0.0, -angle.cos()).normalized().unwrap();
    for query in [
        RayQuery::new(v(target.x(), target.y(), 0.0), v(0.0, 0.0, -1.0), 10.0).unwrap(),
        RayQuery::new(v(target.x(), target.y(), -10.0), Vec3::Z, 10.0).unwrap(),
    ] {
        let hit = raycast(query, &[object(&mesh, 1, model)]).unwrap().unwrap();
        near_vec(hit.geometric_normal(&mesh, model).unwrap(), expected);
    }
}

#[test]
fn f9d2b2_geometric_normal_handles_flat_and_rejects_collapsed_geometry() {
    let mesh = mesh(0.0);
    let model = Matrix4::translation(v(0.0, 0.0, -4.0))
        .try_mul(Matrix4::scaling(v(1.0, 1.0, 0.0))).unwrap();
    let hit = raycast(ray(), &[object(&mesh, 1, model)]).unwrap().unwrap();
    near_vec(hit.geometric_normal(&mesh, model).unwrap(), Vec3::Z);
    assert!(hit.geometric_normal(&mesh, Matrix4::scaling(Vec3::ZERO)).is_err());
    assert!(hit.geometric_normal(&Mesh::default(), model).is_err());
}

#[test]
fn singular_models_keep_surfaces_but_not_collapsed_triangles() {
    let mesh = mesh(0.0);
    let translated = Matrix4::translation(v(0.0,0.0,-4.0));
    for (scale, expected) in [(v(1.0,1.0,0.0), true), (v(0.0,1.0,0.0), false), (Vec3::ZERO,false)] {
        let model = translated.try_mul(Matrix4::scaling(scale)).unwrap();
        assert_eq!(raycast(ray(), &[object(&mesh, 1, model)]).unwrap().is_some(), expected);
    }
}

#[test]
fn screen_query_excludes_geometry_before_near_and_beyond_far() {
    let view = camera(Projection::Orthographic { height: 4.0 });
    let ray = view.ray_query(Vec2::new(100.0,50.0).unwrap()).unwrap();
    let before = mesh(-0.5);
    let beyond = mesh(-12.0);
    let inside = mesh(-5.0);
    let hit = raycast(ray, &[object(&before, 1, Matrix4::IDENTITY), object(&beyond, 2, Matrix4::IDENTITY), object(&inside, 3, Matrix4::IDENTITY)]).unwrap().unwrap();
    assert_eq!(hit.surface.node, node(3));
    near(hit.intersection.distance, 4.0);
    near(view.project(hit.intersection.point).unwrap().unwrap().depth(), 0.4);
}

#[test]
fn empty_loose_and_off_ray_meshes_do_not_hit() {
    let empty = Mesh::default();
    let loose = Mesh::new(vec![v(0.0,0.0,-4.0)], vec![]).unwrap();
    let mesh = mesh(-4.0);
    assert!(raycast(ray(), &[]).unwrap().is_none());
    assert!(raycast(ray(), &[object(&empty, 1, Matrix4::IDENTITY), object(&loose, 2, Matrix4::IDENTITY), object(&mesh, 3, Matrix4::translation(v(100.0,0.0,0.0)))]).unwrap().is_none());
}

#[test]
fn candidate_geometry_errors_reject_whole_query_but_broad_phase_misses_skip_evaluation() {
    let good = mesh(-4.0);
    let bad = Mesh::new(vec![v(-1.0,0.0,-5.0),v(0.0,0.0,-5.0),v(1.0,0.0,-5.0)], vec![vec![VertexIndex(0),VertexIndex(1),VertexIndex(2)]]).unwrap();
    let a = object(&good, 1, Matrix4::IDENTITY);
    assert!(matches!(raycast(ray(), &[a, object(&bad,2,Matrix4::IDENTITY)]), Err(ViewportError::Geometry(_))));
    assert_eq!(raycast(ray(), &[a, object(&bad,2,Matrix4::translation(v(100.0,0.0,0.0)))]).unwrap().unwrap().surface.node,node(1));
}

#[test]
fn all_primitive_defaults_can_be_hit_without_mutation() {
    let view = Camera::look_at(v(7.0,-9.0,8.0),Vec3::ZERO,Vec3::Z,Projection::Orthographic { height: 20.0 },0.1,100.0).unwrap()
        .prepare(ViewportSize::new(128.0,128.0).unwrap()).unwrap();
    for kind in PrimitiveKind::ALL {
        let primitive = kind.default_params().evaluate().unwrap();
        let mesh = primitive.mesh();
        let before = mesh.clone();
        let evaluated = mesh.evaluate_face(FaceIndex(0)).unwrap();
        let [a,b,c] = evaluated.triangles()[0].map(|i| mesh.vertices()[i.0]);
        let centroid = a.try_add(b).unwrap().try_add(c).unwrap().try_div(3.0).unwrap();
        let point = view.project(centroid).unwrap().unwrap();
        let hit = raycast(view.ray_query(point.position()).unwrap(), &[object(mesh, 1, Matrix4::IDENTITY)]).unwrap().unwrap();
        assert_eq!(hit.surface.node, node(1));
        assert!(hit.surface.face.0 < mesh.face_count());
        assert_eq!(mesh,&before);
    }
}

#[test]
fn duplicate_ids_nonaffine_models_and_coordinate_overflow_are_rejected() {
    let mesh = mesh(-4.0);
    let a = object(&mesh,1,Matrix4::IDENTITY);
    assert_eq!(raycast(ray(), &[a,a]),Err(ViewportError::DuplicateRayNode));
    let bad = Matrix4::from_rows([[1.0,0.0,0.0,0.0],[0.0,1.0,0.0,0.0],[0.0,0.0,1.0,0.0],[0.0,0.0,1.0,1.0]]).unwrap();
    assert_eq!(raycast(ray(), &[a,object(&mesh,2,bad)]),Err(ViewportError::NonAffineModel));
    assert!(raycast(ray(), &[a,object(&mesh,2,Matrix4::scaling(v(1.0,1.0,f64::MAX)))]).is_err());
    let extreme = Bounds::from_point(v(-f64::MAX,0.0,0.0));
    let ray = RayQuery::new(v(f64::MAX,0.0,0.0),v(-1.0,0.0,0.0),1.0).unwrap();
    assert_eq!(ray.intersect_bounds(extreme),Err(ViewportError::CoordinateRange));
}

#[test]
fn object_and_aggregate_vertex_budgets_are_preflighted() {
    let empty = Mesh::default();
    let objects = vec![object(&empty,1,Matrix4::IDENTITY); MAX_RAY_OBJECTS + 1];
    assert_eq!(raycast(ray(),&objects),Err(ViewportError::WorkLimitExceeded));
    let large = Mesh::new(vec![Vec3::ZERO; MAX_SURFACE_VERTICES / 2 + 1],vec![]).unwrap();
    assert_eq!(raycast(ray(), &[object(&large,1,Matrix4::IDENTITY),object(&large,2,Matrix4::IDENTITY)]),Err(ViewportError::WorkLimitExceeded));
}

#[test]
fn stable_ray_error_codes() {
    assert_eq!(ViewportError::InvalidRayRange.code(),"viewport.invalid_ray_range");
    assert_eq!(ViewportError::DuplicateRayNode.code(),"viewport.duplicate_ray_node");
}

#[test]
fn single_face_corner_limit_is_checked_before_polygon_evaluation() {
    let count = maxcraft_viewport::MAX_SURFACE_FACE_CORNERS + 1;
    let mesh = Mesh::new(vec![Vec3::ZERO; count], vec![(0..count).map(VertexIndex).collect()]).unwrap();
    assert_eq!(raycast(ray(), &[object(&mesh, 1, Matrix4::IDENTITY)]), Err(ViewportError::WorkLimitExceeded));
}

#[test]
fn geometric_hit_agrees_with_raster_on_interior_pixel_centers() {
    use maxcraft_viewport::{project_colored_surface, render_color, RasterSize};
    let view = camera(Projection::Perspective { fov_y: 1.0 });
    let far_mesh = mesh(-7.0);
    let near_mesh = mesh(-4.0);
    let objects = [object(&far_mesh, 1, Matrix4::IDENTITY), object(&near_mesh, 2, Matrix4::IDENTITY)];
    let mut inputs = Vec::new();
    for object in objects {
        inputs.extend(project_colored_surface(object.mesh, object.model, view, object.node, [200; 3]).unwrap());
    }
    let frame = render_color(view.size(), RasterSize::new(200, 100).unwrap(), &inputs).unwrap();
    // Interior pixels only: continuous geometry and snapped raster edges
    // are intentionally not required to agree at subpixel boundaries.
    for y in 47..53 {
        for x in 97..103 {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5).unwrap();
            let hit = raycast(view.ray_query(p).unwrap(), &objects).unwrap().unwrap();
            let sample = frame.visibility().sample(x, y).unwrap();
            assert_eq!(hit.surface, sample.surface);
            near(view.project(hit.intersection.point).unwrap().unwrap().depth(), sample.depth);
        }
    }
}

#[test]
fn shared_edge_hit_uses_deterministic_source_identity() {
    let mesh = Mesh::new(vec![v(-1.0,-1.0,-4.0),v(1.0,-1.0,-4.0),v(1.0,1.0,-4.0),v(-1.0,1.0,-4.0)],
        vec![vec![VertexIndex(0),VertexIndex(1),VertexIndex(2)],vec![VertexIndex(0),VertexIndex(2),VertexIndex(3)]]).unwrap();
    let hit = raycast(ray(), &[object(&mesh,1,Matrix4::IDENTITY)]).unwrap().unwrap();
    assert_eq!(hit.surface.face, FaceIndex(0));
    assert!(hit.intersection.barycentric.contains(&0.0));
}
