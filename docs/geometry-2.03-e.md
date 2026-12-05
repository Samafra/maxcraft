# Phase 2.03.E — Sphere and GeoSphere

## Scope and contracts

2.03.D accepted 60/60. SphereParams and GeoSphereParams produce fresh closed local-space Mesh values centered on the origin. Radius finite and strictly positive. Sphere defaults to radius 1, 32 longitude intervals and 16 latitude intervals; minimum 3 and 2 respectively. Longitude seam is +X and wraps by index. Two exact poles at +/-Z, interior rings sampled on the sphere and normalized. Between rings are planar within evaluation tolerance quads; poles use triangle fans. With s longitude and l latitude intervals, V=s(l-1)+2, F=sl, triangular faces T=2s, E=2F-s. Bounds reflect sampled vertices, not analytic extrema. 

GeoSphere defaults to radius 1, icosahedron and one recursive subdivision level. Tetrahedron, octahedron and icosahedron base options (4,8,20 faces). Level zero is the inscribed regular solid. Each step splits a triangle into four, sharing each normalized edge midpoint via an unordered index cache. No duplicate seam or pole creation. Seed normals are oriented outward and child winding is inherited. F=F0*4^level, V=F/2+2, E=3F/2. All faces triangles. These levels are recursive subdivision levels, not the reference application's segment-frequency semantics. 

Same 65,536-face limit before allocation, checked integer arithmetic, finite coordinate and area evaluation. Huge levels fail early. Vector reserves are checked; other allocator failures remain possible. Surface area is faceted, not analytic 4*pi*r^2. No analytic normals, smoothing groups, UV coordinates, hemispheres, slices, base pivot option, scene attachment, parameter persistence or rendering. Defaults and conventions are provisional, not verified 3ds Max parity. No new dependencies, Cargo.lock, UI or locale changes. No Actions.

## Validation

38 new tests plus 131 retained geometry tests. Source review only: Rust compilation, tests, Clippy, rustfmt and platform builds not executed by author. Run locally:

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Check startup, four stable viewports, scene/layer explorer, real transforms/history, day/night, locale and explicit sample separation. Exact reference and unavailable-platform checks remain deferred.

## Next gate

Extend primitives with Tube and Torus (annular surfaces and periodic topology), before the scene attachment and rendering gates.

## Acceptance update

User confirmed 58/58 checks. Cumulative accepted checklist: 2,578 (1,647 phase 1; 931 phase 2). Proceed to 2.03.F.
