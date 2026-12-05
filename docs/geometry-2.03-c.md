# Phase 2.03.C — parametric Box and Plane

## Scope and contracts

2.03.B accepted 54/54. BoxParams and PlaneParams are independent parameter values; generate returns a fresh validated Mesh without modifying any scene or earlier mesh. Defaults are unit dimensions and one segment per axis. Dimensions are finite, strictly positive f64 values; segment counts are positive usize intervals.

Plane: centered XY, Z=0, normal +Z; x/y segment counts m,n give V=(m+1)(n+1), F=mn, E=2mn+m+n, boundary edges=2(m+n). Box: centered XY, base Z=0, top Z=height. Six outward-oriented grids share vertices at identical integer lattice keys; no interior vertices or distance-based weld. With x/y/z counts m,n,p, F=2(mn+mp+np), V=F+2, E=2F. All faces are quads. Deterministic traversal and corner order; indices are local, not persistent IDs.

Every generator validates the face count with checked arithmetic before allocation and rejects more than 65,536 quads. This bounds workload, not exact peak memory; vector reservation failures are reported but BTreeMap allocations, mesh validation and evaluation can still fail at the allocator level under extreme memory pressure. Axis coordinates must be finite and strictly increasing. Finished meshes pass structural validation and the existing surface-area evaluation, including relative degeneracy, representability and accumulated area limits. Highly anisotropic, collapsed or numerically unrepresentable cells may be rejected even when dimensions are positive. No automatic repair. Area is width*length for Plane and 2(width*length+width*height+length*height) for Box, subject to floating-point rounding.

Coordinate/pivot conventions and limits are provisional engineering choices, not verified 3ds Max parity. No UVs, smoothing groups, materials, parameter persistence, negative heights, interactive creation or rendering. No external dependencies, Cargo.lock, UI or locale changes. No Actions.

## Validation

35 new tests plus 56 retained geometry tests. Source review only: Rust toolchain unavailable in authoring environment; compilation, tests, Clippy, rustfmt and platform builds not executed. Run locally:

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Check startup, stable viewports, scene/layer explorer, real transforms/history, day/night, locale and explicit sample separation. Exact reference and unavailable-platform checks remain deferred.

## Next gate

Extend primitive generators to circular/rotational meshes (Cylinder and Cone), then spherical meshes, with explicit pole, cap and seam topology contracts before scene attachment.

## Acceptance update

User confirmed 55/55 checks. Cumulative accepted checklist: 2,460 (1,647 phase 1; 813 phase 2). Proceed to 2.03.D.
