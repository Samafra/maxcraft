# Phase 2.02.E — scene commands and transactional history

Baseline: user confirmed 21/21 checks for 2.02.D; 1,779 cumulative checklist confirmations (1,647 phase 1, 132 phase 2). The previous 83 Scene and 58 Core tests are retained. No Core, UI, theme, i18n, manifests, Cargo.lock, external dependencies or GitHub Actions changes.

## Ownership and commands

Scene::into_history(capacity) (or SceneHistory::new(scene, capacity)) consumes the document, moves both identity allocators and installs the current SceneState as the initial baseline of Core History<SceneState>. No historical entries are synthesized for earlier direct edits. SceneHistory exposes read-only state, not the underlying mutable history or allocators. into_scene consumes the session, discards history, preserves live state and high-water marks. Scene remains usable directly outside a session with existing signatures and validation; both paths use the same private SceneState mutators. SceneHistory cannot be cloned.

SceneCommand has 28 typed requests with stable maxcraft.scene.* keys: rename document, create/rename/transform/change kind/link/remove leaf/remove subtree/clear nodes, create/rename/activate/edit/remove layers, change node membership/properties, selection lock/filter, explicit/query selection, select all/invert/clear, and named set create/update/rename/remove/recall. Inputs are borrowed only during synchronous execution; no command is retained. SceneCommandOutcome is Applied, NodeCreated or LayerCreated. Deleted data is restored through snapshots. PreparedCommand is private, implements Core Command<SceneState> and cannot allocate.

## Transaction contract

execute returns a single outcome; execute_group returns ordered outcomes only on success and records a single caller-supplied group key. Later requests see earlier candidate changes; query selection can find newly created nodes. Explicit references use previously returned IDs, with no symbolic intra-group creation reference API yet. Do not rely on predicted IDs. Core handles candidate cloning, commit, rollback and history. Empty groups rejected, successful no-ops recorded, successful new commands clear redo, errors preserve both stacks. HistoryError preserves failing command key, zero-based index and SceneError, including preparation exhaustion.

Each creation request reserves an identity before Core executes the transaction. IDs never rewind; failed transactions can consume reserved IDs (even creation requests after the failing operation, if prepared). This is intentional and is the only expected state outside rollback: the logical scene and history remain unchanged. Redo restores snapshots and the same stored IDs without allocating. No public raw-ID creation or user-supplied arbitrary state mutation.

Undo/redo includes selection, filter, lock, layers, membership, named sets and hierarchy. Restoring a snapshot may change the selection even when currently locked. Existing eligibility and deletion rules apply within forward commands; frozen does not block programmatic edits. History capacity counts both undo and redo entries, not bytes. Zero capacity permits commands without retention; shrink and clear use Core behavior. Snapshot memory scaling, persistence, preserve-world reparenting, sub-object selection and graphical integration remain pending.

## Validation

19 new integration tests in tests/commands.rs and 2 additional internal tests for allocator exhaustion during preparation. Expected Scene total 104; Core 58; engine total 162. All 28 command variants and keys covered. Tests exercise baseline ownership, creation outcomes, group ordering, rollback with redo preservation, non-reuse, hierarchy/layers/properties/selection restoration, named sets, capacity, no-ops, empty groups and conversion back to direct Scene.

```sh
cargo check -p maxcraft-scene --locked
cargo test -p maxcraft-scene --locked
cargo clippy -p maxcraft-scene --locked --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt -p maxcraft-scene -- --check
```

Cargo/rustc unavailable in authoring environment; compilation, tests and Clippy must be run locally. Formatting is a separate read-only diagnostic. Platform and exact visual certifications remain deferred. Next 2.02.F: progressive GUI integration; no real viewport geometry yet.

## Acceptance

The user confirmed 22/22 checks for 2.02.E, including 104 Scene and 58 Core tests, workspace checks, Clippy, locked dependencies and UI regressions. Cumulative checklist confirmations: 1,801. See [2.02.F.1](scene-2.02-f1.md).
