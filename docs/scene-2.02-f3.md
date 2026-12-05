# Phase 2.02.F.3 — real layer explorer and object properties

Baseline: F.2 accepted 66/66 and lateral scroll correction 8/8; 1,907 cumulative checklist confirmations. No changes to core, scene engine, theme, manifests or Cargo.lock.

## Real layer workflow

Real scene / 2D samples remain separate. The hierarchy/layer buttons and Layer Explorer menu select the matching view for the current source, with independent layer-mode flags. Manage Layers routes to the real layer inspector when Real scene is active; the previous sample dialog remains in 2D samples. The real layer list includes all layers (including empty ones), stable IDs, actual member counts, current/default labels, committed hidden/frozen flags and RGB8 swatches. Search matches layer or member name (trimmed lowercase substring); displayed member list remains complete. Clicking a member opens its node inspector, not actual scene selection. Category filters and hierarchy columns remain in the node tree, not the real layer view.

Create Layer adds a real layer without activating it. Set Current Layer is explicit. Rename, hidden, frozen and color changes are staged locally and applied as a single transaction using only changed fields. Cancel discards the draft. Invalid or duplicate names are rejected by the engine without partial edits. Default layer name is read-only. Deletion requires an explicit confirmation and is only enabled for empty, non-current, non-default layers; engine checks are still authoritative. Flat layers only: no parent-layer hierarchy in this engine. Current hidden/frozen layer is permitted; new metadata nodes inherit its membership and effective properties.

## Node properties

Scene Explorer's focused node (not active scene selection) exposes Object Properties after Parent inspector. The Object Properties action in real mode opens that inspector when a valid focus exists. The layer selector, individual hidden/frozen flags and optional RGB8 override are draft fields. Apply groups membership and properties in one history entry, Cancel discards. Inherit layer color uses None; disabling inheritance initializes the override from the chosen layer color. Effective committed flags and color are displayed separately. Hierarchy table still displays read-only effective flags; no renderer or viewport visibility change is implied. On forward edits, engine eligibility pruning can remove selected IDs, including during grouped edits. The actual selection controls and global undo/redo migration remain F.4/F.5.

Drafts refresh when their underlying entity changes, so stale edits cannot overwrite newer engine state. Changing focus discards pending edits; switching sources or views does not commit them. An unchanged draft does not add a history entry; the engine's existing normalized-name/no-op semantics apply to changed drafts. Structured command errors are localized at presentation time. Property edits are session-only. All visual sizes use existing theme tokens. Lateral scroll correction retained.

## Validation

14 new unit tests (7 layer, 5 node property, 1 explorer mode/focus, 1 workspace dispatch), previous tests retained (162 engine, 15 F.1, 10 F.2, 1 scroll correction). Tests exercise create/activate, grouped rename/properties, cancel, rollback, protected layers, membership and search, effective flags, color inheritance, undo/redo and stale drafts. Existing mode test updated for real/sample independence. 19 new catalog keys; 1,511 total. No external dependencies or Actions. Local compilation/tests/Clippy not executed in authoring environment.

```sh
cargo test -p maxcraft-ui --locked scene_explorer
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Next F.4: real selection, filters, lock and named selection sets.

## Acceptance

User confirmed 84/84 checks for F.3. Cumulative checklist confirmations: 1,991. See [F.4](scene-2.02-f4.md).
