# Phase 2.05.B — Real scene wireframe in Quad View

2.05.A accepted 64/64. UI adds internal dependency on maxcraft-viewport; no engine changes, registry dependency changes, or Actions. Read-only adapter traverses scene nodes in stable ID order, excludes metadata-only nodes, effective node/layer hidden flags and Geometry display filter. World matrix includes parent transforms. Unique mesh edges projected by engine, no diagonals beyond actual polygon edges. Layer color inherited unless object override; frozen gray, selected high-contrast ink and wider stroke, selected drawn last. No depth or occlusion; overlapping edges all visible. No implicit hide/freeze inheritance through hierarchy beyond existing effective_properties contract. Disabled viewport skips drawing.

All eight view kinds have camera mapping: canonical axes from 2.05.A, oblique Perspective/Orthographic use existing quantized yaw/tilt and FOV controls. Initial target world origin, short screen span ten units, near 0.01 far 10,000, orthographic eye distance 100, perspective distance derived from vertical span and field of view. Basic zoom/pan use existing independent view pose and screen framing composition. FOV adjusts distance to preserve target-plane size; not exact 3ds Max dolly/lens semantics. ViewCube/pose history continue to drive orientation; full navigation, precise cube corner angles, fit extents, independent optical/screen transforms and exact reference settings are later gates. Existing Zoom Extents resets pose, not scene fit. Objects far from origin may be off-screen; use modest XYZ for first visual checks. No viewport picking, dragging or gizmos on real meshes yet.

World grid projects bounded XY/XZ/YZ planes through origin with actual spacing, extent and major settings, custom color and coarsened stride; default spacing 10 can show only axes at default camera span. Real reference-frame and adaptive grid options pending. Existing overlay axes, pivot, menus, background, safe frames and layout preserved. Scene mode never paints sample geometry or sample style illustrations. Wireframe label reflects actual mode; other shading settings preserved for samples, not advertised as real. Background images and legacy preview controls retain their original scope.

Per-view attempted mesh budget: 262,144 vertices and polygon corners, deterministic whole-object omission when remaining budget insufficient. Failures count separately; non-failing objects still display. No global scene memory budget, topology cache, parallel rendering or GPU; performance on large scenes requires measurement and optimization. Projection output is clipped to painter rect, not panel layout. Status overlays localized.

## Validation

25 new UI tests, all prior engine/UI tests retained. Source review only: author has not executed Rust compilation/tests/Clippy/rustfmt or platform builds. Run cargo test -p maxcraft-ui --locked real_viewport, cargo test -p maxcraft-viewport --locked, cargo check --workspace --locked, cargo test --workspace --locked, cargo clippy --workspace --locked --all-targets -- -D warnings, cargo run --locked. Manual check create default primitives near origin, four projections, transformation/parameter updates, history, layer and selection colors, filters, sample separation, viewport enable/disable, layout, trackpad and locale. Exact reference and unavailable-platform checks deferred.

## Next gate

2.05.C: full real camera navigation, world bounds fit/Zoom Extents, trackpad, ViewCube and per-view framing; follow with depth-aware surface representation and spatial picking.

## Acceptance update

User confirmed 106/106 checks at precision correction d511f8faf35c. Cumulative accepted checklist: 3,108 (1,647 phase 1; 1,461 phase 2). Proceed to 2.05.C.1 world-space framing, then C.2 navigation refinement.
