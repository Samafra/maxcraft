# Phase 2.05.D.1 — Surface triangle projection and clipping

2.05.C.2.B accepted 76/76. Engine-only change: maxcraft-viewport remains independent of UI, scene, platform, renderer and localization. No external dependencies, lockfile changes or Actions.

## Contracts

clip_triangle uses allocation-free Sutherland-Hodgman against six inclusive homogeneous half spaces. Preserve winding; at most 9 vertices (7 fan triangles), exact repeated consecutive/closing vertices removed, point/line contacts with fewer than 3 vertices omitted. Crossings computed in deterministic inside/outside endpoint order with scaled signed distances, interpolating from the nearer endpoint and snapping to the active plane. Numeric overflow or a surviving w<=0 is an error. Tiny previous-plane residues may remain until checked to_screen tolerance; collinear polygons filtered at projection. No exact-arithmetic or crack-free raster guarantee.

ViewProjection::project_triangle and project_clip_triangle return ordered ScreenTriangle values. Clip before division using effective projection (including 2D screen transform). Fan only after convex triangle clipping, preserve both orientations. ScreenVertex retains ScreenPoint (logical top-left XY, post-division depth [0,1]) and positive finite reciprocal w for later interpolation. ScreenTriangle signed_double_area is twice signed pixel area divided by viewport width*height; negative is front-facing for CCW source winding in NDC (screen Y down). Omit projected normalized double-area <=1e-14, including collapsed singular-model projections. No culling or depth sort. Retain source face and face-local triangle index in SurfaceTriangle, allowing several output triangles per source. No barycentric source attribute interpolation, normals, UVs or materials in this gate.

project_surface checks affine model and work limits, transforms source vertices once, uses existing Mesh::evaluate_face for deterministic local polygon triangulation (including simple concave faces), then clips each triangle. Local invalid faces reject the result even if outside the view; typed GeometryError preserved through ViewportError::Geometry, code/source delegate. Finite affine hierarchy, reflection and singular scale allowed; no inverse-normal computation. Deterministic face/local triangle/fan order. Read-only mesh. No returned partial output on numeric, geometry, work-limit or allocation errors. Existing geometry evaluation allocates internally, no process-wide OOM guarantee.

Limits: 262144 vertices and source corners, 128 corners per face, 131072 input triangles, 262144 output triangles, sum n^3 <=32000000 for triangulation preflight. Covers currently supported primitive defaults and permitted ordinary primitive complexity; clipping expansion may exceed output budget and reject the mesh. No scene-wide budget, cache or performance certification. All limits provisional safety policy, not Autodesk limits. No rasterization, depth buffer, occlusion, surface rendering, picking or GPU integration. UI and existing wireframe behavior unchanged.

## Validation

34 new integration tests in tests/surface.rs plus one internal output-budget test (35 total). Prior 64 viewport tests retained. Independent JavaScript comparison of 12,000 triangles (6,000 perspective, 6,000 orthographic, with varied screen transforms) against pairwise half-plane intersections in barycentric coordinates: 6,321 visible, 5,679 rejected, no discrepancies in visibility, maximum absolute signed NDC area difference 9.64e-14. This is a mathematical cross-check, not execution of Rust. A deterministic nine-vertex test reaches the theoretical seven-triangle cap. Author has not executed Cargo/Clippy/rustfmt or platform builds. Run cargo test -p maxcraft-viewport --locked --test surface; cargo test -p maxcraft-viewport --locked; cargo check --workspace --locked; cargo test --workspace --locked; cargo clippy --workspace --locked --all-targets -- -D warnings; cargo run --locked. Manual regressions only: real wireframe, navigation, independent source banks, screen mode, layout and themes. No new UI mode to validate. Exact visual and unavailable platform certification deferred.

Next 2.05.D.2: bounded CPU rasterization and depth buffer with deterministic coverage, depth comparisons and occlusion tests, separate from UI.

## Acceptance update

User confirmed 58/58 at c3c94fae80c9 after correcting the collinear boundary test fixture. Cumulative accepted checklist: 3,391 (1,647 phase 1; 1,744 phase 2). Proceed to 2.05.D.2 CPU rasterization and depth visibility.
