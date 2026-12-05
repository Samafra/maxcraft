# Phase 2.04.A — Scene primitive ownership

2.03.I accepted 49/49. Scene now depends on the local maxcraft-geometry crate (Cargo.lock records this local dependency, no registry changes). Node optionally owns Arc<EvaluatedPrimitive>, immutable and shared across history snapshots; editing replaces the Arc only after successful full evaluation. Snapshot equality remains value based. No mutable aliases, no automatic geometry for metadata nodes. Explicit create_primitive, attach_primitive (existing Geometry category with no payload), set_primitive_params (same kind only), detach_geometry (keeps category). Category changes cannot silently discard a mesh. Direct creation validates name/geometry before allocating identity; history creation reserves identity before candidate execution, even on failure, consistent with existing allocator contract. Root in current layer, no auto-selection. Other metadata unchanged; frozen/hidden flags govern existing selection policy, not explicit engine edits.

SceneState local_bounds returns exact sampled local AABB, world_bounds transforms every mesh vertex using full hierarchy matrix (negative/zero scales permitted; errors propagated), no descendants, visibility filtering or analytic extrema. Missing IDs are errors, metadata-only nodes return None. No cache. Four typed commands CreatePrimitive, AttachPrimitive, SetPrimitiveParams, DetachGeometry use existing history; groups rollback state but not reserved IDs; Undo/Redo restores the original immutable geometry and metadata. Stable error codes retain geometry source. UI adapter maps new errors into existing localized presentation, with generic evaluation error message and structured cause retained. History labels for the four new commands are localized as well. No actual UI controls or view changes.

No mesh mutation/modifiers, object instancing API, persistence, real 3D renderer, automatic sample conversion, full reference parity or global scene memory budget. History shares unchanged payloads but retains changed meshes until eviction. Prior 65,536-face cap remains per primitive. Exact visual and unavailable platform checks deferred.

## Validation

29 new scene integration tests and 2 UI localization tests, 304 existing geometry tests retained. Source review only: Rust compilation/tests/Clippy/rustfmt and platform builds not executed by author. Run cargo test -p maxcraft-scene --locked, cargo test -p maxcraft-geometry --locked, cargo check --workspace --locked, cargo test --workspace --locked, cargo clippy --workspace --locked --all-targets -- -D warnings, cargo run --locked. Verify existing real scene metadata, selection/layers, transform/history, sample separation, stable viewports, contrast and locale.

## Next gate

2.04.B: connect real primitive creation and parameter editing through the existing scene adapter and Create/Modify controls, with explicit confirmations, i18n and no sample conversion. Rendering follows separate viewport gate.

## Acceptance update

User confirmed 52/52 checks. Cumulative accepted checklist: 2,845 (1,647 phase 1; 1,198 phase 2). Proceed to 2.04.B.
