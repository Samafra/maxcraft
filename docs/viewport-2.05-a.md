# Phase 2.05.A — viewport camera and projection foundation

2.04.B accepted 93/93. New maxcraft-viewport crate depends only on maxcraft-core and maxcraft-geometry. No platform, UI, GPU, scene or external dependencies. No changes to existing geometry/scene/UI source.

## Coordinate conventions

Right-handed world (existing Z-up scene convention) and view basis; camera forward is negative view Z. Look-at eye/target/up hint; right = forward cross normalized up, corrected up = right cross forward. Reject coincident eye/target, zero up and near-collinear up (cross norm <= 1e-12). Matrix4 row-major with column vectors; combined = projection * view; affine model applied first. Orthographic vertical span and perspective vertical FOV in radians (0 < fov < pi); horizontal span follows aspect. Positive finite near < far for both lenses. Checked matrices and inverse; reject nonrepresentable coefficients and indistinguishable finite perspective far plane. No exact condition-number guarantee.

Clip coordinates (x,y,z,w) before division; six half spaces -w <= x,y,z <= w, w>0 for projection. NDC [-1,1] in all axes; screen depth [0,1], near 0 far 1 (nonlinear perspective depth). Viewport size finite positive logical dimensions, local origin upper-left, Y down. No window offset, DPI or integer pixel convention. Screen point stores depth and finite Vec2, unproject rejects positions outside inclusive rectangle. Ray origin on near plane, normalized near-to-far direction, not eye origin. Point projection strictly tests clip half spaces; floating-point boundary roundoff can affect points exactly on a plane.

## Clipping and wireframe

clip_segment uses parametric entering/exiting intervals from signed homogeneous plane distances; same-side outside rejection, tangent contact allowed; overflow reported; scaled crossing fraction avoids overflow of distance differences. Clip endpoint interpolation before division. Screen mapping accepts only 1e-10 normalized roundoff at clipped boundaries, clamps tiny residuals; larger residuals or nonprojectable homogeneous apex rejected. No triangle/polygon clipping yet.

project_wireframe takes validated Mesh, affine model matrix (can be world transform), prepared view/projection. Transform vertices once, traverse deterministic unique EdgeKey order, clip each polygon edge, return edge identity and screen endpoints/depth. Does not add triangulation diagonals; Teapot/geosphere triangle edges are real polygon boundaries. Back edges remain visible; no depth buffer, hidden-line removal, rasterization, culling or shading. Zero-length projected segments may remain, including zero scale. No scene selection/visibility filtering, camera controls, picking intersections, caching or actual drawing. Errors reject the whole output; callers must handle them. Work cap per mesh 262,144 vertices and polygon corners, sufficient for current primitives; not a scene-wide budget. Output vectors use fallible reservation; existing topology allocates internally and can still fail due to RAM exhaustion.

## Validation

42 new Rust tests. Existing 304 geometry tests and scene/UI tests retained. Author cannot run Cargo/Rust/rustfmt in this environment. No GitHub Actions, registry dependency changes or visual parity claims. Local commands:

```sh
cargo test -p maxcraft-viewport --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Check previous real Create/Modify, Undo/Redo, sample isolation, stable quad view and theme/locale regression. Exact visual and unavailable platform checks remain deferred.

## Next gate

2.05.B: scene traversal and projection of real visible nodes into Quad View with per-view camera state, layer visibility and selected/frozen appearance; retain explicit 2D sample mode. Follow with camera navigation and picking. GPU rendering and reference parity are separate gates.

## Acceptance update

User confirmed 64/64 checks at correction commit 4653f3a7f49a. Cumulative accepted checklist: 3,002 (1,647 phase 1; 1,355 phase 2). All 42 viewport tests accepted. Proceed to 2.05.B.
