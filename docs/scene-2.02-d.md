# Phase 2.02.D — selection and scene queries

Baseline: 20/20 checks for 2.02.C accepted by the user; 1,758 cumulative checklist confirmations. No Core, UI, theme, i18n, manifests, Cargo.lock, dependencies or GitHub Actions changes.

## Selection contract

SceneState stores an ordered set of selected NodeIds, category filter (All or one NodeKind), lock flag, and named sets (ordered by exact stored name, members by ID). New documents have empty selection, All filter, unlocked; new nodes are not auto-selected. No primary node, selection order, sub-object selection or viewport picking yet.

Eligibility: node exists, effective hidden/frozen are both false, and category filter allows the kind. The lock is a guard on explicit selection mutations, not an eligibility flag or general scene edit lock. SelectionMode supports Replace/Add/Remove/Toggle. Explicit batches deduplicate and validate every ID before editing: missing IDs fail all modes, ineligible IDs fail Replace/Add/Toggle, Remove only requires existence. Empty Replace clears. Bulk query selection skips ineligible matches; bad query references fail without mutation. Select All replaces selection, Invert toggles all eligible nodes. Changing filter prunes ineligible active members; relaxing it does not restore them.

Read-only queries return IDs ascending, independent of lock, visibility and filter: all, name, kind, layer, parent, children, ancestors, descendants. Name supports exact, case-sensitive substring, and Unicode lowercase substring (not full Unicode case folding or normalization). Empty substring matches all; empty exact matches none. Duplicate node names return all matches. Existing hierarchy traversal ordering is unchanged.

Lock blocks selection edits (including empty/no-op edits), filter changes and saved-set recall. Hiding/freezing nodes/layers, changing kind or membership can prune active selection even while locked. Deleting leaf/subtree or clearing nodes removes deleted IDs from active and named sets even while locked. No automatic reselection on unhide/unfreeze. Other scene edits remain permitted.

Named sets capture current eligible selection by ID. Create/update/rename/remove are allowed while locked because they do not change active selection. Names use existing trimmed Unicode name validation, unique case-sensitive names; read-only lookup exact. Empty sets permitted and retained after member deletion or scene clear. Temporarily hidden/frozen/filtered members remain saved, recall only eligible members with chosen SelectionMode. Node renaming does not change set membership. No persistence or history integration yet. Four new structured errors.

## Validation

24 new integration tests in tests/selection.rs; previous 59 Scene and 58 Core tests retained. Expected Scene total 83, engine total 141. Covers all modes, atomic rejection, all eight categories, effective eligibility, lock/pruning, name/layer/hierarchy queries, named set CRUD/recall, deletion, snapshots and error codes.

```sh
cargo check -p maxcraft-scene --locked
cargo test -p maxcraft-scene --locked
cargo clippy -p maxcraft-scene --locked --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt -p maxcraft-scene -- --check
```

Cargo/rustc unavailable in authoring environment; compilation, tests and Clippy remain local validation. Formatting is a separate read-only diagnostic. UI integration, persistence, platform certifications, sub-object selection and actual picking remain pending. Next 2.02.E: scene commands and transactional Undo/Redo.

## Acceptance

The user confirmed 21/21 checks for 2.02.D, including 83 Scene and 58 Core tests, workspace checks, Clippy, locked dependencies and UI regressions. Cumulative checklist confirmations: 1,779. See [2.02.E](scene-2.02-e.md).
