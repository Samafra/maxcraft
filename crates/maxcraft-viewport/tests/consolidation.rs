//! Cross-mode regressions and opt-in native performance measurement.
use maxcraft_core::{Matrix4, NodeId, Vec3};
use maxcraft_geometry::{EvaluatedPrimitive, PrimitiveKind, SphereParams};
use maxcraft_viewport::{
    compose_edges, project_bounds, project_colored_surface, project_depth_edges,
    project_lit_surface, project_wireframe, render_color, Camera, ColorFrame, EdgeInput,
    EdgeOverlay, FlatLight, Projection, RasterSize, ViewProjection, ViewportSize,
};
use std::collections::BTreeSet;

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z).unwrap() }

struct Object {
    node: NodeId,
    geometry: EvaluatedPrimitive,
    model: Matrix4,
    color: [u8; 3],
}

fn scene() -> Vec<Object> {
    PrimitiveKind::ALL.into_iter().enumerate().map(|(i, kind)| Object {
        node: NodeId::from_raw(i as u64 + 1).unwrap(),
        geometry: kind.default_params().evaluate().unwrap(),
        model: Matrix4::translation(v((i % 5) as f64 * 2.5 - 5.0, (i / 5) as f64 * 3.0 - 1.5, 0.0)),
        color: [60 + i as u8 * 12, 120, 180],
    }).collect()
}

fn camera(side: u32, perspective: bool) -> ViewProjection {
    let lens = if perspective {
        Projection::Perspective { fov_y: 1.0 }
    } else { Projection::Orthographic { height: 24.0 } };
    Camera::look_at(v(12.0, -18.0, 16.0), Vec3::ZERO, Vec3::Z, lens, 0.1, 200.0)
        .unwrap().prepare(ViewportSize::new(f64::from(side), f64::from(side)).unwrap()).unwrap()
}

fn surface(objects: &[Object], view: ViewProjection, size: RasterSize, unlit: bool, clay: bool) -> ColorFrame {
    let light = FlatLight::new(0.32, 0.68, v(-0.4, 0.5, 1.0)).unwrap();
    let mut inputs = Vec::new();
    for object in objects {
        let color = if clay { [178, 165, 153] } else { object.color };
        let mesh = object.geometry.mesh();
        let triangles = if unlit {
            project_colored_surface(mesh, object.model, view, object.node, color)
        } else {
            project_lit_surface(mesh, object.model, view, object.node, color, light)
        }.unwrap();
        inputs.extend(triangles);
    }
    render_color(view.size(), size, &inputs).unwrap()
}

fn edges(objects: &[Object], view: ViewProjection) -> Vec<EdgeInput> {
    let mut inputs = Vec::new();
    for object in objects {
        inputs.extend(project_depth_edges(object.geometry.mesh(), object.model, view).unwrap().into_iter()
            .map(|edge| EdgeInput { node: object.node, edge, color: [28; 3] }));
    }
    inputs
}

#[test]
fn mixed_scene_surface_modes_share_visibility_in_both_projections() {
    let objects = scene();
    let size = RasterSize::new(128, 128).unwrap();
    for perspective in [false, true] {
        let view = camera(128, perspective);
        let shaded = surface(&objects, view, size, false, false);
        assert!(shaded.visibility().samples().flatten().count() > 0);
        let clay = surface(&objects, view, size, false, true);
        let consistent = surface(&objects, view, size, true, false);
        assert!(shaded.visibility().samples().eq(clay.visibility().samples()));
        assert!(shaded.visibility().samples().eq(consistent.visibility().samples()));
        let inputs = edges(&objects, view);
        let selected = BTreeSet::from([objects[0].node]);
        for fill in [None, Some([42; 3])] {
            let frame = compose_edges(surface(&objects, view, size, false, false), view.size(), &inputs,
                &selected, EdgeOverlay { surface_fill: fill, selection_color: [255; 3] }).unwrap();
            assert!(shaded.visibility().samples().eq(frame.visibility().samples()));
            assert!(frame.pixels().iter().any(|pixel| pixel[3] == 255));
        }
        for object in &objects {
            assert!(!project_wireframe(object.geometry.mesh(), object.model, view).unwrap().is_empty());
            assert!(!project_bounds(*object.geometry.bounds(), object.model, view).unwrap().is_empty());
        }
    }
}

#[test]
fn dense_sphere_and_overlapping_objects_are_deterministic() {
    let params = SphereParams { radius: 3.0, longitude_segments: 96, latitude_segments: 48 };
    let mut objects = vec![Object { node: NodeId::from_raw(20).unwrap(), geometry: maxcraft_geometry::PrimitiveParams::from(params).evaluate().unwrap(),
        model: Matrix4::IDENTITY, color: [220, 100, 40] }];
    objects.extend(scene());
    let size = RasterSize::new(192, 192).unwrap();
    let view = camera(192, true);
    let frame = surface(&objects, view, size, false, false);
    assert!(frame.visibility().samples().flatten().any(|sample| sample.surface.node == objects[0].node));
    assert!(frame.visibility().pixel_tests() > 0);
    objects.reverse();
    let reversed = surface(&objects, view, size, false, false);
    assert_eq!(frame.pixels(), reversed.pixels());
    assert!(frame.visibility().samples().eq(reversed.visibility().samples()));
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "opt-in native timing; no fixed performance threshold"]
fn measure_viewport_cpu() {
    use std::time::Instant;
    let mut objects = scene();
    for (longitude_segments, latitude_segments) in [(32, 16), (96, 48)] {
        let params = SphereParams { radius: 3.0, longitude_segments, latitude_segments };
        objects.push(Object {
            node: NodeId::from_raw(99).unwrap(),
            geometry: maxcraft_geometry::PrimitiveParams::from(params).evaluate().unwrap(),
            model: Matrix4::IDENTITY, color: [220, 100, 40],
        });
        let faces: usize = objects.iter().map(|object| object.geometry.mesh().face_count()).sum();
        println!("scene: {} objects, {} faces, sphere {}x{}", objects.len(), faces, longitude_segments, latitude_segments);
        for side in [320, 512, 768] {
            let view = camera(side, true);
            let size = RasterSize::new(side, side).unwrap();
            // Warm up outside the measured repetitions. Print actual elapsed
            // times; no assumptions about hardware or debug/release speed.
            drop(surface(&objects, view, size, false, false));
            for (name, unlit, clay, overlay) in [
                ("Shaded", false, false, false),
                ("Clay", false, true, false),
                ("Consistent Colors", true, false, false),
                ("Edged Faces", false, false, true),
                ("Hidden Line", false, false, true),
            ] {
                let mut times = Vec::new();
                let mut work = 0;
                for _ in 0..3 {
                    let start = Instant::now();
                    let frame = surface(&objects, view, size, unlit, clay);
                    let frame = if overlay {
                        compose_edges(frame, view.size(), &edges(&objects, view), &BTreeSet::new(),
                            EdgeOverlay { surface_fill: (name == "Hidden Line").then_some([42; 3]), selection_color: [255; 3] }).unwrap()
                    } else { frame };
                    work = frame.visibility().pixel_tests();
                    std::hint::black_box(&frame);
                    times.push(start.elapsed().as_secs_f64() * 1000.0);
                }
                times.sort_by(f64::total_cmp);
                println!("{side}x{side} | {name:17} | median_ms={:.3} | candidate_pixels={work}", times[1]);
            }
            for bounds_only in [false, true] {
                let mut times = Vec::new();
                let mut count = 0;
                for _ in 0..3 {
                    let start = Instant::now();
                    count = 0;
                    for object in &objects {
                        let projected = if bounds_only {
                            project_bounds(*object.geometry.bounds(), object.model, view)
                        } else { project_wireframe(object.geometry.mesh(), object.model, view) }.unwrap();
                        count += projected.len();
                        std::hint::black_box(&projected);
                    }
                    times.push(start.elapsed().as_secs_f64() * 1000.0);
                }
                times.sort_by(f64::total_cmp);
                let name = if bounds_only { "Bounding Box" } else { "Wireframe" };
                println!("{side}x{side} | {name:17} | median_ms={:.3} | projected_edges={count}", times[1]);
            }
        }
        objects.pop();
    }
}
