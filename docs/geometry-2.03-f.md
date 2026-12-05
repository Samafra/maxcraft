# Phase 2.03.F — Tube and Torus

## Scope and contracts

2.03.E accepted 58/58. TubeParams and TorusParams produce fresh closed local-space Mesh values. Both revolve a closed positive-radius profile about +Z, reusing indices in both periodic directions. No duplicate angular seam, profile seam, internal faces or center vertices. All faces quads, oriented outward (including tube inner wall). Opposite angular chords are parallel; faces are planar within the existing evaluation tolerance.

Tube: centered in XY, base at Z=0, finite outer_radius > inner_radius > 0 and positive finite height. Minimum 3 sides, positive height and cap segment counts. Defaults outer=1, inner=0.5, height=1, sides=18, height/cap segments=1. The profile runs outer bottom to top, top inward, inner wall downwards, bottom outward. Each of four runs excludes its endpoint, so junctions share one ring. Strict monotonicity checked across all subdivisions and corner junctions. For s sides, h height segments, c cap segments, profile count q=2(h+c). F=V=s*q and E=2F. Faceted surface area is 2s*sin(pi/s)*(outer+inner)*height + s*sin(2pi/s)*(outer^2-inner^2).

Torus: centered at origin, finite major_radius > minor_radius > 0. Major radius is distance to centerline, minor is cross-section radius; no horn or spindle tori. At least 3 major and minor intervals, defaults 2 and 0.5 radii, 24 and 12 intervals. Profile samples (major+minor*cos(v),minor*sin(v)); revolve by u. F=V=major_segments*minor_segments, E=2F. Faceted area is sum of planar trapezoid areas, not analytic 4*pi^2*major*minor. Bounds reflect sampled vertices rather than analytic extrema. Both mesh classes have Euler characteristic zero. A face budget of 65,536 applies before allocation; checked arithmetic, vector reserves, finite and strictly positive radial coordinates, existing geometry and area evaluation. Reject overflow, collapsed thickness or ill-conditioned faces rather than repairing. This cap is not a guarantee of available RAM. No partial angular slices, zero thickness, negative dimensions, twist, UVs, smoothing, material or scene attachment. Defaults and parameter meanings are provisional, not verified 3ds Max parity.

## Validation

43 new tests plus 169 retained geometry tests. Source review only: Rust compilation, tests, Clippy, rustfmt and platform builds not executed by author. No dependency, Cargo.lock, UI or locale changes. No Actions.

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Check startup, four stable viewports, scene/layer explorer, real transforms/history, day/night, locale and explicit sample separation. Exact reference and unavailable-platform checks remain deferred.

## Next gate

Add the remaining basic primitive generators (Pyramid and Teapot as separate increments; Teapot requires an original, explicitly documented patch model and evaluation contract), then audit primitive parameter semantics and begin scene attachment. Do not claim reference equivalence for unverified defaults or proprietary geometry.

## Acceptance update

User confirmed 63/63 checks. Cumulative accepted checklist: 2,641 (1,647 phase 1; 994 phase 2). Proceed to 2.03.G.
