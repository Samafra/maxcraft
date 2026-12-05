# Phase 2.02.F.1 — workspace scene adapter

Baseline: user confirmed 22/22 checks for 2.02.E, including all 104 Scene and 58 Core tests; 1,801 cumulative checklist confirmations (1,647 phase 1 and 154 phase 2).

## Boundary and ownership

maxcraft-ui now depends directly on the existing local maxcraft-core and maxcraft-scene libraries. Cargo.lock adds only these two dependency edges for maxcraft-ui. No external package or version change. No engine depends on UI. Workspace owns one SceneAdapter, which owns one SceneHistory. The initial document is empty (name Untitled, SceneId 1 within this Workspace scope), default layer 0, history capacity 64 snapshots. SceneAdapter::new accepts an existing Scene and capacity, transferring allocator ownership. The workspace exposes read/mutable adapter access; the adapter exposes read-only SceneState and validated typed commands, group transactions, Undo/Redo, capacity and clear_history. No mutable snapshot or raw ID insertion. No new history implementation or duplicated model.

Legacy Sample objects remain isolated and per-viewport. They are NOT imported or mirrored as real scene nodes. No geometry conversion, scene render, selection picking or legacy control migration in this increment. Layout profile switches, view changes and layout persistence do not own or reset the functional scene. The scene is session-only; reopening the app starts an empty scene. No scene file operations. New/Reset and file information dialogs remain disabled/drafts. Updated three existing status/dialog message keys so they do not falsely claim the engine is absent; visual styling and layout are unchanged.

## Read projections

SceneNodeRow is a borrowed record with typed ID, name, category, parent, layer ID/name, local Transform, local and effective properties, active selection and eligibility. node_rows uses the engine's read-only SelectionQuery, retains hidden/frozen matches, returns ascending IDs, propagates structured errors. No persistent projection cache or sample slot mapping. SceneLayerRow exposes layer metadata, member count, default/current flags, including empty layers; counts computed in one pass over nodes. SceneSummary provides identity, object/layer/selection counts, lock and nearest Undo/Redo keys. All are derived on request from the same authoritative state; after commands/Undo/Redo query again. Names are user/document data, not translated dispatch keys.

Category text uses existing i18n labels (Lights rather than Light, which means light theme). Exhaustive scene/Core error label mapping uses typed variants and locale catalog. History failure text includes a one-based operation number and translated reason, retains typed failure separately. 31 new Spanish catalog keys. Full command-history label mapping and graphical error presentation remain for subsequent increments.

## Validation

12 new public adapter integration tests in crates/maxcraft-ui/tests/scene_adapter.rs and 3 Workspace unit tests. Total 15 new UI-side tests; unchanged 162 engine tests (104 Scene, 58 Core). Coverage includes empty scene, ownership transfer, typed row projections, layer counts, queries, Undo/Redo, error rollback, selection and named sets, capacity, localized errors, profile independence and layout persistence separation.

```sh
cargo check -p maxcraft-ui --locked
cargo test -p maxcraft-ui --locked --test scene_adapter
cargo test -p maxcraft-ui --locked
cargo clippy -p maxcraft-ui --locked --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Cargo/rustc unavailable in authoring environment. No compiler, tests, Clippy, rustfmt or target builds executed here. Lockfile edges edited and reviewed statically. No Actions. No style changes. Platform and exact visual certifications remain deferred.

## Integration roadmap

F.1 adapter (this increment); F.2 Scene Explorer and hierarchy; F.3 Layer Explorer and properties; F.4 selection, filters, lock and named sets; F.5 transforms, Link/Unlink and Undo/Redo; F.6 cross-component synchronization, localization and integration audit. Subsequent control migration must explicitly distinguish functional scene from preview UI, not fabricate 3D geometry or claim parity.

## Acceptance

The user confirmed 32/32 checks for 2.02.F.1, including 15 adapter/workspace tests, 162 engine tests, workspace checks, Clippy, locked dependencies and UI regressions. Cumulative checklist confirmations: 1,833. See [2.02.F.2](scene-2.02-f2.md).
