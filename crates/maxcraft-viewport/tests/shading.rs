use maxcraft_core::{Matrix4, NodeId, Vec2, Vec3};
use maxcraft_geometry::{FaceIndex, Mesh, PrimitiveKind, VertexIndex};
use maxcraft_viewport::{
    project_lit_surface, render_color, Camera, FlatLight, LitTriangle, Projection, RasterSize,
    ViewProjection, ViewportError, ViewportSize,
};

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn node(raw: u64) -> NodeId { NodeId::from_raw(raw).unwrap() }
fn view() -> ViewProjection {
    Camera::look_at(Vec3::ZERO, v(0.0, 0.0, -1.0), Vec3::Y,
        Projection::Orthographic { height: 8.0 }, 1.0, 11.0).unwrap()
        .prepare(ViewportSize::new(32.0, 32.0).unwrap()).unwrap()
}
fn light() -> FlatLight { FlatLight::new(0.25, 0.75, Vec3::Z).unwrap() }
fn mesh(points: [Vec3; 3]) -> Mesh {
    Mesh::new(points.to_vec(), vec![vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)]]).unwrap()
}
fn flat() -> Mesh { mesh([v(-2.0, -2.0, -5.0), v(2.0, -2.0, -5.0), v(0.0, 2.0, -5.0)]) }
fn render(inputs: &[LitTriangle]) -> maxcraft_viewport::ColorFrame {
    render_color(view().size(), RasterSize::new(32, 32).unwrap(), inputs).unwrap()
}

#[test]
fn invalid_light_parameters_are_rejected() {
    for (a, d, direction) in [(-0.1, 0.5, Vec3::Z), (0.75, 0.5, Vec3::Z),
        (f64::NAN, 0.0, Vec3::Z), (0.0, f64::INFINITY, Vec3::Z), (0.25, 0.75, Vec3::ZERO)] {
        assert_eq!(FlatLight::new(a, d, direction), Err(ViewportError::InvalidLighting));
    }
}

#[test]
fn ambient_diffuse_and_back_face_lighting() {
    let color = [200, 100, 40];
    assert_eq!(light().shade(color, Vec3::Z, true).unwrap(), color);
    assert_eq!(light().shade(color, Vec3::X, true).unwrap(), [50, 25, 10]);
    let back = v(0.0, 0.0, -1.0);
    assert_eq!(light().shade(color, back, true).unwrap(), [50, 25, 10]);
    assert_eq!(light().shade(color, back, false).unwrap(), color);
    assert_eq!(light().shade(color, Vec3::ZERO, true), Err(ViewportError::Math(maxcraft_core::CoreError::ZeroLength)));
}

#[test]
fn normalized_light_and_normal_preserve_intensity() {
    let l = FlatLight::new(0.25, 0.75, v(0.0, 0.0, 12.0)).unwrap();
    assert_eq!(l.shade([120, 80, 40], v(0.0, 0.0, 6.0), true).unwrap(), [120, 80, 40]);
}

#[test]
fn nonuniform_scale_uses_transformed_geometric_normal() {
    let mesh = mesh([v(-1.0, -1.0, -5.0), v(1.0, -1.0, -5.0), v(-1.0, 1.0, -4.0)]);
    let model = Matrix4::scaling(v(2.0, 1.0, 0.5));
    let result = project_lit_surface(&mesh, model, view(), node(1), [200; 3], light()).unwrap();
    assert!(!result.is_empty());
    // Transformed edges (4,0,0), (0,2,0.5): cosine = 2/sqrt(4.25).
    let expected = (200.0 * (0.25 + 0.75 * 2.0 / 4.25_f64.sqrt())).round() as u8;
    assert!(result.iter().all(|t| t.color == [expected; 3]));
}

#[test]
fn reflection_preserves_two_sided_flat_brightness() {
    let mesh = flat();
    let a = project_lit_surface(&mesh, Matrix4::IDENTITY, view(), node(1), [160; 3], light()).unwrap();
    let b = project_lit_surface(&mesh, Matrix4::scaling(v(-1.0, 1.0, 1.0)), view(), node(1), [160; 3], light()).unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(b.len(), 1);
    assert_ne!(a[0].raster.surface.triangle.is_front_facing(), b[0].raster.surface.triangle.is_front_facing());
    assert_eq!(a[0].color, b[0].color);
}

#[test]
fn singular_rank_two_model_can_still_have_lit_surfaces() {
    let mesh = flat();
    let model = Matrix4::translation(v(0.0, 0.0, -5.0)).try_mul(Matrix4::scaling(v(1.0, 1.0, 0.0))).unwrap();
    let result = project_lit_surface(&mesh, model, view(), node(1), [180; 3], light()).unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].color, [180; 3]);
    let collapsed = Matrix4::translation(v(0.0, 0.0, -5.0)).try_mul(Matrix4::scaling(v(0.0, 1.0, 0.0))).unwrap();
    assert!(project_lit_surface(&mesh, collapsed, view(), node(1), [180; 3], light()).unwrap().is_empty());
}

#[test]
fn clipping_fans_share_color_and_provenance() {
    let mesh = mesh([v(-6.0, -1.0, -5.0), v(2.0, -1.0, -5.0), v(0.0, 2.0, -5.0)]);
    let result = project_lit_surface(&mesh, Matrix4::IDENTITY, view(), node(1), [100, 50, 25], light()).unwrap();
    assert_eq!(result.len(), 2);
    assert!(result.iter().all(|t| t.color == [100, 50, 25] && t.raster.id() == result[0].raster.id()));
    assert!(render(&result).pixels().contains(&[100, 50, 25, 255]));
}

#[test]
fn screen_transform_changes_coverage_not_lighting() {
    let mesh = flat();
    let a = project_lit_surface(&mesh, Matrix4::IDENTITY, view(), node(1), [100; 3], light()).unwrap();
    let moved = view().with_screen_transform(0.75, Vec2::new(3.0, 2.0).unwrap()).unwrap();
    let b = project_lit_surface(&mesh, Matrix4::IDENTITY, moved, node(1), [100; 3], light()).unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(b.len(), 1);
    assert_eq!(a[0].color, b[0].color);
    assert_ne!(a[0].raster.surface.triangle, b[0].raster.surface.triangle);
}

#[test]
fn color_resolve_preserves_transparent_background_and_nearest_object() {
    let mesh = flat();
    let far = project_lit_surface(&mesh, Matrix4::translation(v(0.0, 0.0, -2.0)), view(), node(1), [255, 0, 0], light()).unwrap()[0];
    let near = project_lit_surface(&mesh, Matrix4::IDENTITY, view(), node(2), [0, 255, 0], light()).unwrap()[0];
    let frame = render(&[far, near]);
    assert_eq!(frame.pixels()[0], [0, 0, 0, 0]);
    assert_eq!(frame.pixels()[16 * 32 + 16], [0, 255, 0, 255]);
    assert_eq!(frame.visibility().sample(16, 16).unwrap().surface.node, node(2));
    assert_eq!(frame.pixels(), render(&[near, far]).pixels());
}

#[test]
fn color_resolve_ties_and_conflicting_source_colors() {
    let mesh = flat();
    let first = project_lit_surface(&mesh, Matrix4::IDENTITY, view(), node(1), [100, 0, 0], light()).unwrap()[0];
    let other = project_lit_surface(&mesh, Matrix4::IDENTITY, view(), node(2), [0, 100, 0], light()).unwrap()[0];
    assert_eq!(render(&[other, first]).pixels(), render(&[first, other]).pixels());
    assert_eq!(render(&[other, first]).pixels()[16 * 32 + 16], [100, 0, 0, 255]);
    let conflicting = LitTriangle { color: [0; 3], ..first };
    assert_eq!(render_color(view().size(), RasterSize::new(32, 32).unwrap(), &[first, conflicting]).unwrap_err(), ViewportError::ConflictingSurfaceColor);
}

#[test]
fn empty_color_frame_is_transparent() {
    let frame = render(&[]);
    assert_eq!(frame.pixels().len(), 1024);
    assert!(frame.pixels().iter().all(|pixel| *pixel == [0; 4]));
    assert!(frame.visibility().samples().all(|sample| sample.is_none()));
}

#[test]
fn all_primitives_shade_with_original_face_identity() {
    let view = Camera::look_at(v(7.0, -9.0, 8.0), Vec3::ZERO, Vec3::Z,
        Projection::Orthographic { height: 20.0 }, 0.1, 100.0).unwrap()
        .prepare(ViewportSize::new(128.0, 128.0).unwrap()).unwrap();
    let light = FlatLight::new(0.3, 0.7, v(-0.4, 0.5, 1.0)).unwrap();
    for kind in PrimitiveKind::ALL {
        let evaluated = kind.default_params().evaluate().unwrap();
        let mesh = evaluated.mesh();
        let before = mesh.clone();
        let inputs = project_lit_surface(mesh, Matrix4::IDENTITY, view, node(1), [180, 90, 40], light).unwrap();
        assert!(!inputs.is_empty(), "{kind:?}");
        assert!(inputs.iter().all(|t| t.raster.id().face < FaceIndex(mesh.face_count())));
        let frame = render_color(view.size(), RasterSize::new(128, 128).unwrap(), &inputs).unwrap();
        assert!(frame.pixels().iter().any(|pixel| pixel[3] == 255), "{kind:?}");
        assert_eq!(mesh, &before);
    }
}

#[test]
fn stable_shading_error_codes() {
    assert_eq!(ViewportError::InvalidLighting.code(), "viewport.invalid_lighting");
    assert_eq!(ViewportError::ConflictingSurfaceColor.code(), "viewport.conflicting_surface_color");
}
