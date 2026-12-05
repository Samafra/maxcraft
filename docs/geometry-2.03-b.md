# Phase 2.03.B — geometric polygon evaluation

## Scope and contracts

2.03.A accepted 42/42. Mesh structural validation and topology remain unchanged. Mesh::evaluate_face returns an owned FaceEvaluation (unit oriented normal, area, original-index triangles), without modifying the mesh. Reevaluate after position changes. Mesh::surface_area sums all face areas (including duplicate faces, not a union or volume), returns zero for no faces and reports the first invalid face or sum overflow.

The algorithm translates by the first vertex, normalizes by the largest absolute relative coordinate, finds a reference plane using the longest origin vector and the strongest cross product, checks distances to that plane, projects cyclically along the dominant normal axis, checks nonadjacent segment crossings/touches/overlaps, then uses a compensated signed shoelace sum and deterministic ear clipping. Area is restored to square coordinate units. The normal is the reference-plane normal oriented by loop winding. For polygons within planarity tolerance the reported area is the dominant-axis projected area corrected by the reference normal, not the sum of nonplanar triangle areas. Triangle winding matches the input. No new vertices.

Normalized length tolerance 1e-10; oriented determinant tolerance 1e-12. These fixed relative thresholds are conservative approximate modeling policy, not exact predicates. Coincident or nearly coincident corners, nearly collinear consecutive corners and zero/near-zero area are rejected rather than welded or removed. Nonplanarity outside tolerance, nonadjacent intersections and numerical range failures are explicit errors. A face with several defects is diagnosed in validation order. Ear clipping rejects near-degenerate ears, includes points on candidate boundaries and returns an error if no eligible ear remains; it does not claim completeness for ill-conditioned inputs. Nonzero subnormal areas can be rounded, zero underflow and overflow rejected. No holes, mesh-wide intersections, smoothing normals, volume, solid certification or automatic repair. Worst-case O(n^3) time, O(n) auxiliary storage; no performance benchmark.

## Validation

34 new integration tests in polygon.rs plus 22 retained mesh tests. Tests cover orientations, convex/concave and inclined polygons, original indices, deterministic read-only behavior, malformed geometry, tolerance, intersections, scale, translation, numeric range, surface sum and evaluation after edits. No compiler, tests, Clippy, rustfmt or platform builds run in authoring environment. No new dependencies, Cargo.lock, UI or locale changes. No Actions.

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Regression: startup, four stable viewports, scene/layer explorer, real transforms/history, day/night, locale and explicit sample separation. Exact reference and unavailable-platform checks remain deferred.

## Next gate

After acceptance, introduce independent validated primitive mesh generators (start with box and plane), using the structural and geometric contracts. Scene attachment and rendering remain separate gates.

## Acceptance update

User confirmed 54/54 checks. Cumulative accepted checklist: 2,405 (1,647 phase 1; 758 phase 2). Proceed to 2.03.C.
