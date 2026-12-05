# Phase 2.02.F.5 — real transforms, hierarchy actions and history

Baseline: F.4 accepted 99/99; 2,090 cumulative checklist confirmations. No changes to core, scene engine, theme, manifests or Cargo.lock.

## Local XYZ transforms

Real scene mode routes Transform Type-In (Tools menu, right-click Move/Rotate/Scale, bottom button) to the real dialog. Move/Rotate/Scale select its mode. In real mode the bottom status shows the selected node's committed XYZ for the current mode when exactly one selected, and next Undo/Redo entries; numeric editing is explicitly committed in the dialog, not on each spinner change. All three axes enabled. Inspect a node and expand Local transform to read its translation, Euler orientation and scale regardless of selection. Sample dialog and sample bottom controls are unchanged in 2D samples mode.

The real transform operates in the node's local parent coordinate system, independent of the legacy viewport reference selector, pivot, snap and gizmo settings. Translation uses scene units. Rotation uses degrees, X then Y then Z (quaternion qz*qy*qx). Offset rotation pre-multiplies the existing orientation in parent coordinates. Euler readout is canonical with X=0 at gimbal lock; equivalent angles may be displayed. Scale uses factors (1 = 100%): absolute sets factors, offset multiplies existing factors (neutral 1, not 0). Zero and negative scales follow core contracts. Absolute sets all selected local components for the mode to the same values; offset applies the same local delta or multiplier per selected node. Multi-selection defaults to offset. Selecting a parent and child deliberately edits both local transforms; the child's world transform composes both. No group/world pivot transform, scene units conversion or real 3D picking yet. Lock prevents selection edits, not edits to the selected nodes.

The dialog captures a full scene snapshot; stale operations are rejected and must be reopened. Apply precomputes checked transforms and submits only changed nodes in one group. Invalid math rejects before any commit; unchanged values create no history entry. Cancel, Escape, close and profile changes discard the draft. No changes to sample numeric entry.

## Link and history

Link opens a parent chooser excluding selected IDs, then applies SetParent to all selected nodes in one transaction. Engine rejects cycles atomically. Unlink removes parent links on selected nodes in one transaction. Both preserve local TRS, not world matrix. Existing inspector parent selector remains immediate and undoable. Selection itself is unchanged by transform or link. Undo/Redo route to the same real SceneHistory in Real scene mode; in 2D samples mode they retain sample behavior. Menu, toolbar, registered keyboard/search/quad routes use real availability. The next command labels are localized in the bottom controls, including group keys and prior scene/selection/layer commands. View navigation Undo/Redo remain separate. Undo/Redo restore exact engine snapshots, including selection/lock/sets, and forward edits invalidate redo. No new history implementation or external dependencies.

## Validation

8 new unit tests: 7 scene_edit tests (translation, scale, quaternion roundtrip, grouped transform and hierarchy, invalid and stale input, link cycles, lock, cancel and history) and 1 workspace dispatch test. Previous 162 engine tests and 48 integration/correction tests retained. 20 new catalog keys; 1550 total. Local compile/tests/Clippy not executed in authoring environment. No Actions.

```sh
cargo test -p maxcraft-ui --locked scene_edit
cargo test -p maxcraft-ui --locked real_edit_dispatch_routes_history_and_dialogs_without_samples
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Next F.6: synchronization and integration audit.

## Acceptance

User confirmed 101/101 checks for F.5. Cumulative checklist confirmations: 2,191. See [F.6](scene-2.02-f6.md).
