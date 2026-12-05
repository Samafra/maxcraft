# Phase 2.04.B — Real primitive Create and Modify

2.04.A accepted 52/52. New real_primitives UI module uses typed geometry descriptors directly, no sample conversion. The existing Create catalog is preserved (including unsupported TextPlus); only ten implemented Standard Primitives are actionable in Real scene. Explicit Keyboard Entry XYZ and Create; no drag creation or AutoGrid for real geometry. Parameters use original engine defaults, including independent longitude/latitude and recursive GeoSphere subdivisions. Only implemented parameters appear; sample-only flags (smooth, slice, mapping etc.) are not presented as functional real options. Auto name uses first free ASCII case-insensitive suffix, independent of locale; color inherited from current layer. Create uses one grouped transaction with exact-name selection query when unlocked, filter permits Geometry and current layer visible/unfrozen; otherwise creates without changing prior selection. Undo/Redo restores selection with creation. Cancel resets uncommitted draft without scene operation. Creation form retains params after success for repeat creation.

Modify requires exactly one selected real primitive; only same-kind fields are editable. Apply validates and commits through SceneAdapter; no-op and stale drafts do not execute. Cancel restores original params. Selected node or source parameter changes synchronize drafts; leaving Modify or switching source modes clears edit drafts. Switching source modes resets real UI state. Existing modifier-stack controls remain disabled; no real modifiers, UVs, shading, global memory budget, reference certification, viewport rendering or persistence. Estimate shows combinatorial counts before execution; actual generation may reject numerical failures. History errors localized, stable geometry code shown on preflight errors. No external dependencies; Cargo.lock records local UI-to-geometry dependency only.

## Validation

15 new UI tests, all existing scene and geometry tests retained. Author has not executed Rust compilation, tests, Clippy, rustfmt or platform builds. Run cargo test -p maxcraft-ui --locked real_primitives, cargo test -p maxcraft-scene --locked, cargo test -p maxcraft-geometry --locked, cargo check --workspace --locked, cargo test --workspace --locked, cargo clippy --workspace --locked --all-targets -- -D warnings, cargo run --locked. Validate all ten Create and Modify forms, XYZ, auto names, layer selection rules, Cancel, Undo/Redo, unsupported types, 2D isolation, locale, contrast and stable viewport layout. No GitHub Actions.

## Next gate

2.05.A initial maxcraft-viewport: camera/projection and real mesh display, followed by picking and interaction. Exact reference visual and unavailable platform checks remain deferred.

## Acceptance update

User confirmed 93/93 checks. Cumulative accepted checklist: 2,938 (1,647 phase 1; 1,291 phase 2). Proceed to 2.05.A.
