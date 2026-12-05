# Phase 2.02.F.4 — real selection, filtering, lock and named sets

Baseline: F.3 accepted 84/84; 1,991 cumulative checklist confirmations. No changes to core, scene engine, theme, manifests or Cargo.lock.

## Selection and inspection

In Real scene mode, clicking an eligible node name in Scene Explorer replaces selection; Shift adds; Command/Ctrl toggles (Command/Ctrl takes precedence over Shift). The row highlight reflects the engine selection, not inspector focus. Clicking an ineligible or locked row only focuses its inspector; context menu Inspect node explicitly focuses without selection. Node creation and reparenting are still metadata operations, no automatic selection on creation. Layer Explorer members use the same modifiers, remain in layer view when selected, and show real selection highlighting. Context menu Inspect in Scene Explorer opens the node inspector without modifying selection. Select Layer Objects replaces selection with eligible members. Row actions are submitted after immutable row borrows end. Search/category display filters, sorting and collapse do not alter selection. Hidden or frozen nodes remain inspectable. Selection eligibility comes from the engine, including effective layer properties.

## Toolbar, menu and status

Edit > Select All/None/Invert, Select By Name and Edit Named Selection Sets and matching toolbar, registered shortcuts/search/quad commands route to real actions in Real scene. Bulk actions disabled while locked; name/set windows may still open. Toolbar selection filter reflects document filter (All and eight NodeKinds including Empty); separate from the persisted legacy toolbar filter. No change to layout serialization; profiles do not overwrite real filter. Bottom Lock/Unlock Selection and dialog lock checkbox use SetSelectionLocked. Status Line shows real count and locked suffix in real mode, sample count in 2D samples mode. Selection error messages use structured engine errors localized at display time.

Select By Name lists live matches and eligible counts; default case-insensitive substring, optional case-sensitive exact, empty substring matches all. Replace/Add/Remove are explicit commands; cancel/close without a command does not change selection. Named sets capture current eligible selected IDs, allow creation, update, rename, delete with confirmation and recall (replace/add/remove). Empty sets allowed, duplicate names rejected, saved members retained while temporarily hidden/frozen/filtered; recall only eligible members. Metadata CRUD allowed when locked, recall blocked. The toolbar text Enter opens the set manager with the typed name as a draft (or focuses a matching set), not an implicit create/overwrite. Selection and saved sets are session-only. Actual 3D picking, range selection, transform commands and global Undo/Redo remain pending; existing sample operations still use their independent data, and visual samples are not real nodes.

## Validation

8 new unit tests: 7 selection controller tests and 1 workspace dispatch/profile independence test. Existing 162 engine tests and 40 F.1/F.2/F.3/scroll tests retained. 19 new Spanish keys; 1 total. No external dependencies or Actions. Local compiler, tests and Clippy not executed in authoring environment.

```sh
cargo test -p maxcraft-ui --locked scene_selection
cargo test -p maxcraft-ui --locked real_selection_dispatch_and_filter_are_independent_of_sample_preferences
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Next F.5: transform commands, Link/Unlink and real history controls.

## Acceptance

User confirmed 99/99 checks for F.4. Cumulative checklist confirmations: 2,090. See [F.5](scene-2.02-f5.md).
