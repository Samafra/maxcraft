# Phase 2.02.B — scene hierarchy and spatial evaluation

Baseline: 18/18 acceptance checks for 2.02.A; 1,719 cumulative checklist confirmations. No dependency, lockfile, Core, GUI, theme, localization, workspace storage or Actions changes.

## Hierarchy contract

Every node has an optional parent NodeId in its own document. New nodes are roots; no synthetic root. Scene::set_parent(id, Some(parent)) links/reparents; None unlinks. Both endpoints must exist in the same scene scope. NodeId itself does not encode document ownership, so callers must retain scope (as in 2.02.A). Self-parenting and indirect cycles are rejected before any mutation. Repeating the same parent is idempotent. Local TRS is preserved; world placement can change. Preserve-world reparenting is intentionally deferred: arbitrary parent matrices can require an affine local transform with shear or an inverse of a singular matrix. No lossy TRS approximation is attempted.

SceneState exposes roots (ascending ID), children (ascending ID), ancestors (nearest parent first) and descendants (depth-first preorder, siblings ascending ID, excluding start). Traversals are iterative and defensively detect repeated nodes. Descendants builds adjacency from the registry once. No child cache, recursion or world-matrix cache. Queries of missing IDs return NodeNotFound. World = root local * ... * parent local * node local. Local matrices use Core T*R*S. World is a general affine Matrix4, retaining shear, negative and zero scales. Updates propagate on the next query. Math failures are returned as SceneError::Math retaining the Core error; no state mutation. Forward hierarchy edits do not precompute or guarantee representable world matrices for all descendants.

## Deletion

remove_node removes only a leaf (root or child); NodeHasChildren protects descendants. remove_subtree is an explicit recursive deletion in deterministic preorder, returns removed node data including previous parent IDs, and leaves ancestors/siblings intact. It computes the removal list before editing. clear_nodes clears all nodes and links. No operation rewinds the allocator. Logical snapshots retain independent parent links. No public raw-ID insertion, persistence or undo integration yet.

## Validation

19 new public integration tests in tests/hierarchy.rs; existing 2 unit tests, 16 document integration tests and 1 compile-fail doctest retained. New scene total 38; Core total 58. Tests cover local/world matrix composition, shear, propagation, root/child/ancestor/descendant order, reparent/unlink, cycles, missing IDs, explicit subtree deletion, ID retention, snapshots, singular forward transforms, overflow and deep iterative traversal.

```sh
cargo check -p maxcraft-scene --locked
cargo test -p maxcraft-scene --locked
cargo clippy -p maxcraft-scene --locked --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt -p maxcraft-scene -- --check
```

Cargo/rustc unavailable in authoring environment; no compile, tests, Clippy, rustfmt or target builds executed here. Formatting remains a separate read-only diagnostic. Exact reference and unavailable physical-platform checks remain deferred. Next 2.02.C: layers and object properties.

## Acceptance

The user confirmed 19/19 checks for 2.02.B, including all 38 Scene tests and 58 Core tests, workspace checks, Clippy and UI regression checks. Cumulative checklist confirmations: 1,738. See [2.02.C](scene-2.02-c.md).
