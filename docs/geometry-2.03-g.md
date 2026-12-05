# Phase 2.03.G — Pyramid

## Scope and contracts

2.03.F accepted 63/63. PyramidParams produces a fresh closed rectangular Mesh, centered in XY with bottom Z=0 and unique apex at (0,0,height). Dimensions strictly positive and finite; at least one segment along each axis. Defaults all dimensions and segments 1. The bottom is a complete rectangular quad grid, outward normal -Z. Boundary loop traces the base counterclockwise; every intermediate ring scales original XY boundary coordinates by (z-level)/z, with height proportional to level. Lateral quads connect rings; the last ring joins a single apex by triangular faces. Shared indices at every junction, no duplicated corners or internal vertices. Face order bottom grid, successive lateral bands, apex fan.

For x,y,z segment counts, P=2(x+y), F=xy+Pz, V=(x+1)(y+1)+P(z-1)+1=F-P/2+2, E=2F-P/2, T=P triangular faces, Q=F-P quads. Euler V-E+F=2. Surface area is width*length + width*hypot(height,length/2) + length*hypot(height,width/2). Mesh bounds match the rectangular base and apex. No changes to the earlier generators; existing private coordinate and allocation helpers are reused.

The 65,536-face cap includes every surface. All potentially unbounded count arithmetic is checked before allocation; subsequent index arithmetic bounded by cap. Base and height coordinates must strictly increase; face and total area evaluation rejects collapsed, ill-conditioned or nonrepresentable geometry. Vector reservations checked; other allocator failures remain possible. No negative height, truncation, UVs, smoothing, materials or scene attachment. Defaults and conventions provisional, not verified 3ds Max parity. No new dependencies, Cargo.lock, UI or locale changes. No Actions.

## Validation

31 new tests plus 212 retained geometry tests. Source review only: Rust compilation, tests, Clippy, rustfmt and platform builds not executed by author. Run locally:

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Check startup, four stable viewports, scene/layer explorer, real transforms/history, day/night, locale and explicit sample separation. Exact reference and unavailable-platform checks remain deferred.

## Next gate

Teapot: original documented parametric patch model, with explicit component topology and tessellation semantics, not a claim of exact reference geometry. Then audit the basic generators before scene attachment.

## Acceptance update

User confirmed 51/51 checks. Cumulative accepted checklist: 2,692 (1,647 phase 1; 1,045 phase 2). Proceed to 2.03.H.
