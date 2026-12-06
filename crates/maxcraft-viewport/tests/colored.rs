use maxcraft_core::{Matrix4, NodeId, Vec3};
use maxcraft_geometry::{BoxParams, PrimitiveKind};
use maxcraft_viewport::{project_colored_surface, project_lit_surface, project_surface, render_color, Camera, FlatLight, Projection, RasterSize, ViewProjection, ViewportSize};

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }
fn node() -> NodeId { NodeId::from_raw(1).unwrap() }
fn view() -> ViewProjection {
    Camera::look_at(v(7.0, -9.0, 8.0), Vec3::ZERO, Vec3::Z,
        Projection::Orthographic { height: 20.0 }, 0.1, 100.0).unwrap()
        .prepare(ViewportSize::new(128.0, 128.0).unwrap()).unwrap()
}

#[test]
fn unlit_projection_preserves_every_surface_and_exact_color() {
    let mesh = BoxParams::default().generate().unwrap();
    let view = view();
    let model = Matrix4::scaling(v(-2.0, 1.5, 0.5));
    let colored = project_colored_surface(&mesh, model, view, node(), [23, 100, 220]).unwrap();
    assert_eq!(colored.iter().map(|t| t.raster.surface).collect::<Vec<_>>(), project_surface(&mesh, model, view).unwrap());
    assert!(colored.iter().all(|t| t.color == [23, 100, 220] && t.raster.node == node()));
    assert!(colored.iter().any(|t| t.raster.surface.triangle.is_front_facing()));
    assert!(colored.iter().any(|t| !t.raster.surface.triangle.is_front_facing()));
}

#[test]
fn unlit_and_lit_share_depth_and_provenance_but_not_illumination() {
    let mesh = BoxParams::default().generate().unwrap();
    let view = view();
    let size = RasterSize::new(128, 128).unwrap();
    let unlit = project_colored_surface(&mesh, Matrix4::IDENTITY, view, node(), [200; 3]).unwrap();
    let lit = project_lit_surface(&mesh, Matrix4::IDENTITY, view, node(), [200; 3], FlatLight::new(0.25, 0.75, Vec3::Z).unwrap()).unwrap();
    let a = render_color(view.size(), size, &unlit).unwrap();
    let b = render_color(view.size(), size, &lit).unwrap();
    assert!(a.visibility().samples().eq(b.visibility().samples()));
    assert_ne!(a.pixels(), b.pixels());
    assert!(a.pixels().iter().all(|pixel| *pixel == [200, 200, 200, 255] || *pixel == [0; 4]));
}

#[test]
fn all_primitives_keep_uniform_color_without_mutating_mesh() {
    let view = view();
    for kind in PrimitiveKind::ALL {
        let evaluated = kind.default_params().evaluate().unwrap();
        let mesh = evaluated.mesh();
        let before = mesh.clone();
        let colored = project_colored_surface(mesh, Matrix4::IDENTITY, view, node(), [50, 80, 120]).unwrap();
        assert!(!colored.is_empty(), "{kind:?}");
        assert!(colored.iter().all(|t| t.color == [50, 80, 120]));
        assert_eq!(mesh, &before);
    }
}
