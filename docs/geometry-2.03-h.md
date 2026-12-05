# Phase 2.03.H — original procedural Teapot

## Scope and contracts

2.03.G accepted 51/51. TeapotParams generates fresh Mesh values. Four independent selectable parts (Body, Lid including knob, Handle, Spout). All enabled by default, radius 1, segments 4. Radius is a finite positive uniform scale relative to the nominal body radius; segments positive integer. No parts is an explicit error. Face order and vertex ranges follow Body/Lid/Handle/Spout, skipping disabled components. TeapotParts::only and contains use typed identities. This is original geometry, not the reference teapot control-point dataset.

Body and lid use 4 and 5 cubic Bezier meridian patches respectively (control points in source); revolve in XY about Z. Sample s intervals per patch; shared patch endpoints, 4s angular intervals, unique poles. Body base at Z=0, nominal outer radius 1 and top 1.24; lid underside at 1.235 and knob top 1.68. Handle and spout use original cubic Bezier centerlines in XZ with a frame formed from constant Y and the perpendicular to the normalized tangent. Handle is a capped solid tube, radius 0.105. Spout is a tapered hollow tube, outer radius 0.2 to 0.115, inner radius 65% of outer, annular end rims. Both use 4s sweep intervals and 4s angular intervals. Every cell is split into two triangles explicitly; curved cells need not be planar. Index seams and patch boundaries share vertices. No distance welding.

Each part is a separate edge-closed orientable shell. Euler characteristic 2 for body, lid, handle and 0 for hollow spout. Whole model has four index-connected components and Euler 6. Components overlap at attachments; no Boolean union, no cutout in body for spout, no global intersection check or watertight fluid-container certification. Surface area is sum of shell areas, including overlapping internal surfaces, not exterior union area. Body itself is closed, not a hollow vessel. Bounds refer to sampled mesh. No smooth shading, UVs, materials, scene attachment, interactive creation or rendering. Exact shape, segment semantics and defaults relative to 3ds Max remain unverified.

For n=4s, triangle counts: body 2n(4s-1), lid 2n(5s-1), handle 2n(4s+1), spout 4n(4s+1). All selected: 168s^2+8s. Face budget 65,536, checked arithmetic before allocation. Reserve vectors with fallible reservation, check finite coordinates and evaluate all faces/total area. Very large or small scales may fail under numeric policy. No guarantee of available RAM. No new dependencies, Cargo.lock, UI or locale changes; no Actions.

## Validation

32 new tests plus 243 retained geometry tests. Source review and independent mathematical simulation do not substitute for Rust validation. Cargo/Rust/rustfmt unavailable to author; compiler, tests, Clippy, rustfmt and platform builds not executed. Run locally:

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Check startup, four stable viewports, scene/layer explorer, real transforms/history, day/night, locale and explicit sample separation. Exact reference and unavailable-platform checks remain deferred.

## Next gate

Audit all ten generators and introduce a unified typed primitive descriptor and evaluation contract (2.03.I), including documented gaps in reference parameter parity. Then integrate geometry into scene with transactional commands, without converting legacy preview samples implicitly.

## Acceptance update

User confirmed 52/52 checks. Cumulative accepted checklist: 2,744 (1,647 phase 1; 1,097 phase 2). Proceed to 2.03.I.
