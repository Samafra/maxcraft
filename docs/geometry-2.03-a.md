# Phase 2.03.A — independent polygon mesh foundation

## Baseline

F.6 accepted 118/118. The geometry crate depends only on maxcraft-core; no UI, scene, GPU or platform integration. No registry dependency changes. Cargo.lock adds only the local crate entry; locked validation required.

## Contracts

- Mesh owns finite local-space Vec3 positions and ordered polygon loops. VertexIndex and FaceIndex are typed zero-based positions scoped to a mesh, not permanent IDs. Face loops close implicitly. At least three distinct valid indices are required; repeating the first index at the end is rejected. Winding and order are retained.
- Empty meshes, loose vertices, open surfaces, n-gons and non-manifold connectivity are permitted. Separate vertices may have identical positions. Collinearity, planarity, duplicate faces, geometric intersections, vertex manifoldness and solid validity are not checked. No welding or triangulation.
- Read-only slices and checked lookups preserve structural invariants. Position replacement retains connectivity; invalid index is atomic. Bounds include all vertices and return None for an empty mesh.
- Topology is an owned, derived snapshot, not mutable mesh state. Canonical undirected edges are lexicographically sorted; directed uses record the face, starting corner and direction relative to canonical endpoints. Incident faces follow input order. One use is boundary, two uses are two-sided, more than two are non-manifold at the edge. Equal directions on exactly two uses are a winding conflict; larger incidences are reported separately. These checks do not certify a closed solid or vertex manifoldness.
- Stable structured error codes are independent of localization. No user-visible strings or new locale keys.
- BTreeSet/BTreeMap make traversal deterministic; storage is proportional to vertices and corners, construction O(C log C + V) as an upper bound (C corners, V vertices). No timed benchmark claim.

## Validation

22 integration tests for empty and loose vertices, triangle/quad/n-gon, invalid and repeated indices, checked access, bounds, edits, canonical edges, closing edge and direction, shared incidence, winding conflict, non-manifold edges, tetrahedral connectivity, deterministic adjacency, structural-vs-geometric distinction, 4096-corner input and error codes. Source authored without Rust toolchain: no compiler, tests, Clippy, rustfmt or target builds executed. Run locally:

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

UI regression: startup, four stable preview viewports, scene explorer, layer explorer, numeric transforms, Undo/Redo, theme, locale and explicit sample separation. No geometry UI changes expected. Exact visual and unavailable-platform certification remain deferred.

## Next gate

After acceptance, define geometric polygon evaluation (normals, area and robust triangulation with explicit degeneracy/planarity policy) before primitive generators and scene attachment. No claim of actual rendering or editable polygon operations.

## Acceptance update

User confirmed 42/42 checks. Cumulative accepted checklist: 2,351 (1,647 phase 1; 704 phase 2). Proceed to 2.03.B.
