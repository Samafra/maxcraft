# Phase 2.02.F.2 — real Scene Explorer

Baseline: 32/32 acceptance checks for F.1; 1,833 cumulative checklist confirmations. All 162 engine tests and 15 F.1 adapter/workspace tests remain unchanged.

## Functional boundary

Scene Explorer defaults to Real scene. Explicit 2D samples mode preserves the legacy active viewport sample workflow. The layer icon and existing Layer Explorer / Manage Layers dispatch open sample layer mode until F.3; its tooltip identifies sample layers. No automatic sample import, no synthetic scene objects. The functional scene stays independent of viewports and workspace layout profiles.

The real view reads all rows from SceneAdapter on demand. It uses the existing five columns, theme metrics, icons, resize/hide menu, search and category controls. All eight categories, including Empty, are filterable. Names use trimmed lowercase substring search. Search properties adds localized type, layer name, and effective hidden/frozen labels. Filtering includes ancestors of matching nodes as dimmed context, temporarily expands matching paths without modifying the collapsed ID set. Global and per-row collapse are disabled while filtering. Clearing filters restores the prior collapse state. Sibling sorting (not flat sorting) uses the selected column, stable ascending ID tie-break, case-insensitive text comparisons, and effective flags. Tree traversal is iterative, not limited by the legacy 64-bit sample mask. Visual indentation is capped at four levels as in the sample UI; deeper logical links are retained.

Real branch state and focus are typed NodeIds. Deleted IDs are pruned on display; no selection change on click, only inspector focus. Real hidden/frozen columns are read-only, including inherited properties; editing belongs to F.3. Scene selection count is real but selection actions are not migrated until F.4. Samples retain their own selection and history. Shared column preferences and search/filter UI are session-only. Source mode is not persisted.

To make this first real view manually testable, a small node creation form sends CreateNode with the entered name, chosen category and identity transform. Categories are metadata only; no evaluated geometry, camera or light. New node belongs to current layer and becomes inspector focus, not selected. Parent inspector lists other nodes with IDs, supports root/unlink, immediately submits SetParent on a changed choice; engine rejects cycles and preserves state. Local transform preserved, world transform may change. Errors are typed and translated dynamically, focus/input retained on rejected creation. Main toolbar Link/Unlink and Undo/Redo still operate on samples; actual commands are in engine history and tested, but graphical history migration is F.5. No delete, rename, mesh creation or file persistence UI in this increment.

## Validation

9 new tests in real.rs and one new test in scene_explorer.rs (total 10). Checks empty scene, sibling ordering, ID-based collapse, ancestor context, all category filters, property search/sort, actual create/reparent/cycle errors, no selection changes, and 71-node deep chain; prior tests retained. 16 new Spanish keys, total 1,492. No dependency, lockfile, engine, theme or Actions changes. No Cargo/rustc validation executed in authoring environment.

```sh
cargo test -p maxcraft-ui --locked scene_explorer
cargo test -p maxcraft-ui --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Local test: in Real scene create Parent (Empty), Child (Geometry), Camera (Camera), inspect Child and choose Parent, inspect Parent and attempt Child as parent (rejected). Test search, category filters, expand/collapse, sort, read-only properties, switch source, switch layout and language. No rendered object should appear in viewport merely because a metadata node was created. Platform and exact visual certification remain deferred. Next F.3: real Layer Explorer and property editing.

## Acceptance

User confirmed 66/66 initial checks and 8/8 corrective checks for bounded lateral scrolling (commit 236a349726b2655adda873adc62941a08a400b97). Cumulative checklist confirmations: 1,907. See [F.3](scene-2.02-f3.md).
