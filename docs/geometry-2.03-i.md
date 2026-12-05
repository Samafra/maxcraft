# Phase 2.03.I — Standard Primitives audit and common contract

2.03.H accepted 52/52. Ten initial generators accepted individually. This source audit is not certification against 3ds Max.

## API

PrimitiveKind::ALL lists stable kind identities; key/from_key use exact ASCII identifiers primitive.box, primitive.plane, primitive.cylinder, primitive.cone, primitive.sphere, primitive.geosphere, primitive.tube, primitive.torus, primitive.pyramid, primitive.teapot. These are not translated strings, persistent file format or numeric discriminants. default_params delegates to existing defaults. PrimitiveParams wraps each typed descriptor and implements From for all ten types. generate dispatches to the existing full generator. estimate reuses generator preflight (domain checks, checked arithmetic and 65,536-face limit; torus outer radius representability). No mesh allocation in estimate. Remaining sample coordinate and face evaluation failures can occur later. Estimate counts exact for successful generation: vertices, unique edges, faces, triangle/quad faces, triangulated faces, boundary edges and expected index-connected components. Not RAM size or a general solid certificate.

evaluate obtains estimate and fresh mesh, checks actual vertex/face/edge counts, triangle/quad counts, boundary edges, absence of nonmanifold edges, conflicting edge winding and isolated vertices; computes bounds and surface area. Component count is a contract/formula, not re-counted by evaluate. EvaluatedPrimitive keeps descriptor, mesh, estimate, bounds and area private; read-only accessors and consuming into_mesh. regenerate replaces all fields only after successful same-kind evaluation. Type changes explicitly rejected. No mutable mesh reference or scene history. Clone creates independent snapshot. Repeated evaluation allocates topology and evaluates area again; future caching and memory budgets are separate optimization gates.

## Audit matrix

| Primitive | Initial parameter contract | Face count | Boundary / Euler | Outstanding reference gaps |
|---|---|---|---|---|
| Box | width,length,height >0, x/y/z >=1 | 2(xy+xz+yz) | 0 / 2 | defaults, mapping coords, negative creation directions |
| Plane | width,length >0, x/y >=1 | xy | 2(x+y) / 1 | render scale/density, mapping |
| Cylinder | radius,height >0, sides>=3, h/c>=1 | s(h+2c) | 0 / 2 | slice, smoothing, reference defaults |
| Cone | r0,r1>=0 not both zero, other cylinder rules | s(h+kc), k nonzero ends | 0 / 2 | slice, smoothing, reference defaults |
| Sphere | radius>0, longitude>=3, latitude>=2 | sl | 0 / 2 | segment mapping, hemisphere, slice, base pivot, smoothing |
| GeoSphere | radius>0, three bases, recursive level>=0 | F0*4^level | 0 / 2 | frequency semantics, hemisphere, base pivot |
| Tube | outer>inner>0, height>0, s>=3,h/c>=1 | 2s(h+c) | 0 / 0 | slice, smoothing, reference defaults |
| Torus | major>minor>0, both segments>=3 | sm | 0 / 0 | rotation/twist, slice, smoothing, radius semantics |
| Pyramid | width,length,height>0, x/y/z>=1 | xy+2(x+y)z | 0 / 2 | reference defaults and parameter semantics |
| Teapot | radius>0, s>=1, nonempty parts | sum selected shell counts | 0 / 2 per body/lid/handle, 0 spout | original model, overlapping shells, reference shape/segments, mapping |

All dimensions finite. All ten generators preserve original geometry, defaults and ordering; common preflight extracted, not reimplemented. Closed shells use 2E=3T+4Q and V=E-F+Euler; Plane has open boundary. Teapot components are independent shells and may intersect; no Boolean union, no fluid-container claim. All generators lack UV/smoothing/material integration and exact reference validation. The 65,536 face cap is provisional; triangulation may produce up to 131,072 triangles. Memory allocations beyond vector reservations may still fail. No global self-intersection/vertex manifold certification. Face indices are local, not persistent IDs across regeneration.

## Validation

29 new tests plus 275 retained geometry tests. Source review only: Rust compilation, tests, Clippy, rustfmt and platform builds not executed by author. No dependency, Cargo.lock, UI, scene or locale changes; no Actions.

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Check startup, four stable viewports, scene/layer explorer, real transforms/history, day/night, locale and explicit sample separation. Exact reference and unavailable-platform checks remain deferred.

## Next gate

2.04.A: integrate the typed geometry descriptor and evaluated mesh into maxcraft-scene with explicit node geometry ownership, typed errors, local bounds and transactional creation/editing. Preserve metadata-only nodes, existing transforms, selection, layers and history. No automatic sample conversion, renderer or file format at this gate.

## Acceptance update

User confirmed 49/49 checks. Cumulative accepted checklist: 2,793 (1,647 phase 1; 1,146 phase 2). All 304 geometry tests accepted. Proceed to 2.04.A.
