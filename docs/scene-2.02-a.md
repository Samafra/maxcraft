# Phase 2.02.A — scene document and node registry

The user confirmed 18/18 acceptance checks for 2.01.C, including all 58 Core tests. Baseline 1,701 cumulative checklist confirmations. Exact reference certification and verification on unavailable physical platforms remain deferred by explicit user agreement.

## Implementation and ownership

maxcraft-scene is an independent workspace library depending only on maxcraft-core. Scene owns a private monotonic NodeTag allocator and a logical SceneState with SceneId, validated name and BTreeMap<NodeId, Node>. State can be cloned independently; the allocator is never cloned or included in a snapshot. Scene is deliberately not Clone. All public state access is read-only; edits go through Scene methods. No public raw-ID insertion or snapshot restoration, import, persistence or undo integration yet.

SceneId is supplied by the owning application; that application is responsible for unique document IDs. NodeId is unique and never reused within a document lifetime, including after deletion or clear. Equal raw node IDs across different documents are allowed; callers must retain scope. This is not a globally unique identifier. Future file persistence must preserve allocator high-water marks and validate imported records. Duplicate allocated IDs are defensively rejected rather than overwritten. Invalid names are rejected before allocation; an allocated ID is never rewound.

Names are trimmed, nonempty, at most 256 Unicode scalar values, and reject control characters in the original input. Display names may repeat; identity, not name, determines the entity. No case folding or Unicode normalization. Iteration is deterministic ascending ID order. Missing IDs return a typed error for mutation/removal, and None for lookup.

Node contains stable ID, name, category and validated Core Transform. Eight categories (Empty, Geometry, Shape, Light, Camera, Helper, SpaceWarp, System) are metadata, not domain payloads. Changing kind changes only metadata. Each node is implicitly a root until 2.02.B; its transform uses the Core TRS convention. No evaluated geometry, camera/light behavior, parenting, layers, selection, materials, scene commands or GUI integration. Degenerate/negative scale is accepted for forward transforms, consistent with Core.

SceneError exposes three scene-specific stable codes and preserves CoreError identity failures. User-visible localized presentation will be introduced when wired to UI.

## Validation

16 public API integration tests, 2 internal unit tests (allocator exhaustion and defensive collision) and 1 compile-fail doctest (non-cloneable Scene). Total 19 scene tests and 58 existing Core tests. Tests cover ownership, validation, Unicode, duplicate names, categories, deterministic order, transforms, mutation, errors, deletion, identity non-reuse, independent snapshots and document scopes.

```sh
cargo check -p maxcraft-scene --locked
cargo test -p maxcraft-scene --locked
cargo clippy -p maxcraft-scene --locked --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt -p maxcraft-scene -- --check
```

Cargo/rustc unavailable in authoring environment; no tests or compiler checks executed here. Lockfile change adds only the local scene package and dependency on the existing local Core package; not regenerated with Cargo. Validate --locked locally. No UI, external dependencies, theme, translations, storage or GitHub Actions changes.

Next: 2.02.B hierarchy, cycle prevention and local/world transforms, then layers, selection, commands and UI integration as separate increments.

## Acceptance

The user confirmed 18/18 checks for 2.02.A, including all 19 scene tests and 58 Core tests, workspace checks, Clippy, locked dependency validation and UI regressions. Cumulative checklist confirmations: 1,719. Specific WASM verification remains unconfirmed. See [2.02.B](scene-2.02-b.md).
