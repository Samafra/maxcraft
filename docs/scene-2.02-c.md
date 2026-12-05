# Phase 2.02.C — layers and object properties

Baseline: 19/19 checks accepted for 2.02.B; 1,738 cumulative checklist confirmations. No Core, UI, theme, i18n, manifests, Cargo.lock, external dependencies or GitHub Actions changes.

## Layer model

Scene owns a separate monotonic LayerTag allocator outside its cloneable SceneState. Each scene starts with layer name "0" and nonzero LayerId 1, which is both default and current. The default name and identity are protected; its display properties are editable. New layers are not automatically current. Every new node belongs to current layer; each node belongs to exactly one existing layer. Layer names are trimmed using the existing Unicode name rules, unique and case-sensitive, without normalization; lookup uses exact stored name. Layers and membership queries iterate by ascending ID. IDs are local to the document and never reused within its lifetime. No raw ID insertion or persistence.

LayerProperties stores hidden, frozen and opaque RGB8 ObjectColor. Default color [192,192,192] is a provisional object wire/display color, not a UI theme token or material. NodeProperties stores individual hidden/frozen flags and optional color override. EffectiveProperties resolves hidden = node.hidden OR layer.hidden; frozen = node.frozen OR layer.frozen; color = node override if Some, otherwise layer color. No implicit inheritance from transform parent. This model is display/selection metadata only; frozen does not block programmatic edits, and hidden/frozen layers may be current. Render and selection enforcement is deferred. Property updates replace the relevant property struct; callers can copy existing values first.

Membership changes affect only the requested node, not its children, hierarchy, transform or individual flags. No implicit deletion or moving of nodes on layer removal. Only empty, non-default, non-current layers may be removed; move members and change current explicitly first. Deleting nodes/subtrees leaves layers intact. clear_nodes retains layers, current layer, display properties and both allocators. Snapshots contain the layer registry and membership, but not allocators. Six new structured layer error variants.

## Validation

19 new public integration tests in tests/layers.rs and 2 additional internal unit tests for allocator exhaustion and collision. Previous 38 Scene tests and 58 Core tests retained; expected Scene total 59, engines total 117. Includes name validation, default/current protection, non-reuse, independent documents, membership, effective property truth table, color override, hierarchy independence, deletion, snapshots and errors.

Run locally:
```sh
cargo check -p maxcraft-scene --locked
cargo test -p maxcraft-scene --locked
cargo clippy -p maxcraft-scene --locked --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt -p maxcraft-scene -- --check
```
Cargo/rustc unavailable in authoring environment; no compilation, tests or Clippy claimed. Formatting is a separate read-only diagnostic. UI integration, nested layers, selection, materials and persistence remain pending. Next 2.02.D: selection and scene queries.

## Acceptance

The user confirmed 20/20 checks for 2.02.C, including 59 Scene and 58 Core tests, workspace checks, Clippy, locked dependencies and UI regressions. Cumulative checklist confirmations: 1,758. See [2.02.D](scene-2.02-d.md).
