# MaxCraft

Independent cross-platform 3D creation application written in Rust, targeting workflow parity with Autodesk 3ds Max. Not affiliated with Autodesk.

## Status: 0.1.0 — approved UI prototype; phase 2.05.F.6 real reference coordinate systems (local acceptance pending)

Dark workspace with a menu subset, toolbar, panel docking and layout persistence, drawn viewport previews, timeline counter, session settings and editor drafts, and relative interface scaling. The initial independent core library provides typed IDs, checked vector math, rotations, matrices, transforms, bounds and transactional command history; the initial scene library provides an independent in-memory document, node registry, parent-child hierarchy, world transforms, layers, resolved object properties, selection, named sets and transactional scene commands. The workspace now owns a functional scene session through a typed adapter; Scene Explorer can inspect, create metadata nodes and change their parent in the real document; Layer Explorer manages real layers, and the node inspector edits membership and display metadata. Real node selection, filters, lock, name queries and named selection sets are now connected. Real numeric XYZ transforms, hierarchical link/unlink and document Undo/Redo now operate through the same engine history. Legacy samples remain explicitly separate, with explicit sample-mode command availability, independent explorer presentation and no hidden sample mutations during real-scene rendering. An independent geometry library now defines validated polygon meshes, bounds and edge incidence diagnostics. It also evaluates simple planar polygons, computes oriented normals and areas, and triangulates them without mutating the mesh. Independent parametric Box and Plane generators create validated quad meshes with shared vertices and bounded face counts. Cylinder and Cone also generate closed polygonal meshes with shared seams, segmented caps and unique poles, including inverted cones and frusta. Sphere and GeoSphere generate closed spherical polygon meshes, including three geodesic base solids and shared midpoint subdivision. Tube and Torus generate closed all-quad annular meshes with two periodic index directions and shared surface boundaries. Pyramid generates a closed rectangular shell with independently subdivided axes, a shared base perimeter and a unique apex. Teapot generates an original procedural model with four selectable triangle shells, including a hollow spout; component attachments are not Boolean unions. A unified typed descriptor now provides stable primitive keys, allocation-free count preflight, evaluated snapshots and atomic same-kind regeneration. Scene nodes now optionally own immutable evaluated primitive geometry, with explicit creation, attachment, editing, detachment, local/world bounds and transactional history. Real scene Create/Modify now provide typed keyboard creation and explicit parameter edits for ten primitives, with scene history and separate sample forms. An independent CPU viewport engine provides checked camera matrices, orthographic/perspective projection, unprojection, six-plane homogeneous segment clipping and unique polygon wireframe projection. The real scene now draws projected polygon edges in the existing viewports, using world transforms, resolved visibility, display colors and selection. Its grid uses the same camera. Real Zoom Extents/All/Selected now frame eligible world geometry with persistent per-view targets, adaptive clipping and camera history. Real Pan, Orbit, optical FOV, target-plane Zoom Region and exact ViewCube diagonal directions now use checked world-space camera operations. Real scene and 2D samples now maintain separate per-view navigation banks, saved/home poses and session histories. Real 2D Pan Zoom transforms homogeneous clip XY without changing the optical camera or depth, and clips after the screen transform. Both banks persist in workspace preferences with legacy migration. The viewport engine now evaluates real polygon faces, projects triangles and clips surfaces before perspective division, retaining source face identity, depth and reciprocal w. A bounded independent CPU rasterizer now samples clipped triangles using integer subpixel top-left coverage, interpolates normalized depth, resolves occlusion and retains visible surface provenance per pixel. Real Default Shading and Shaded now display CPU-rasterized opaque surfaces with original camera-relative two-sided flat lighting, effective colors, depth visibility, bounded preview resolution and per-view texture caching. Real Edged Faces and Hidden Line now depth-test original polygon edges, and surface modes outline visible selected-node boundaries. Real Bounding Box uses constant-size affine local-bound proxies; Clay uses uniform lit color and Consistent Colors uses unlit effective object colors, both with depth visibility and outlines. Viewport consolidation reuses face evaluation, streams clipped triangles, steps integer edge equations, avoids a duplicate raster input buffer, caches line projections and releases absent viewport resources. An opt-in native CPU timing test reports local measurements. Wireframe remains independent. An independent bounded raycast engine now provides finite Near/Far screen queries, slab bounds intersections, two-sided triangle intersections and closest original surface identity with world position and barycentrics. Plain primary clicks in real viewports now pick the nearest visible eligible surface, clear on background, respect selection lock and filters, and commit through transactional scene selection. Real viewport Ctrl/Command-click adds and Alt/Option-click removes eligible objects; modified misses and redundant operations preserve history. Rectangular Window/Crossing selection uses original projected vertices, clipped surfaces and edges, with an atomic scene-selection batch on drag release. Circular Window/Crossing uses an exact isotropic disk, with the same atomic batch and existing region controls. Fence Window/Crossing supports simple convex and concave polygons with atomic selection on close. Lasso Window/Crossing captures a bounded freehand trace, simplifies it and uses the same validated polygon query on release. Paint uses a bounded continuous disk sweep with a fixed brush radius, common-position containment in Window and geometric intersection in Crossing. Block 2.05.E accepted with 857 manual checks. Configurable brush size remains pending. The independent transform-gizmo engine provides validated reference frames, camera-scaled projected axes/planes/rings, deterministic hit tests and constrained drag math. Real Move Gizmo uses world-space axes/planes, isolated scene preview and one transactional release for a single eligible object, including parent-space conversion. Real Rotate Gizmo uses world-space rings, accumulated signed angles, a shallow-view tangent fallback, quaternion rotation and the same detached preview and atomic history policy. Proper similarity parents supported; nonuniform/sheared or reflected parent bases are rejected. Real Scale Gizmo uses uniform center, compatible world axes/planes, volume-preserving Squash, positive bounded factors, projected stretch feedback and detached transactional preview. Real axis/plane constraints share existing per-viewport persisted settings, active-viewport toolbar controls, default F5–F8 shortcuts and constrained direct selected-surface dragging. Real reference bases support View, Screen, World, Parent, Local, Gimbal, Grid, Working and session Pick. Geometry and TRS compatibility are validated with a frozen press frame. Transform centers, multi-selection and snaps remain pending. No smooth shading, physically based renderer, viewport drag creation or scene file operations yet. See [phase 1 final audit](docs/phase-1-final-audit.md) and [parity inventory](docs/parity.md).

## Architecture and languages

Cargo workspace with separate UI, theme, internationalization, core, scene, geometry and viewport libraries. See [architecture](docs/architecture.md). English is the default; use Customize > Language to select the initial Spanish catalog. English and Spanish are persisted globally with the workspace preferences (v4). Further languages remain pending. The palette and typography are provisional and require visual measurement.

## Local development

Install a supported Rust toolchain and platform graphics dependencies. The initial GUI uses eframe 0.31.1 with Glow (OpenGL/WebGL); this is not a validated minimum OS guarantee. On Linux install X11/Wayland and OpenGL development packages as required.

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run
```

Cargo.lock is tracked. Use --locked for reproducible validation; do not regenerate it without a deliberate reviewed dependency change. GitHub Actions are prohibited; use local validation only.

## Web

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo check --target wasm32-unknown-unknown
trunk serve
```

## macOS Universal (on macOS)

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
mkdir -p target/universal
lipo -create target/x86_64-apple-darwin/release/maxcraft target/aarch64-apple-darwin/release/maxcraft -output target/universal/maxcraft
lipo -info target/universal/maxcraft
```

This produces a universal executable, not a signed application bundle. Build/test Windows and Linux on their respective hosts. Monterey, GPU support, and all targets remain unverified.

Development branch: develop.
