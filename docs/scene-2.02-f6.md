# Phase 2.02.F.6 — scene integration audit and synchronization

## Baseline and acceptance

F.1–F.5 and the lateral scrolling correction were accepted by the user: 32 + 66 + 8 + 84 + 99 + 101 = 390 checklist confirmations for F.1–F.5 and the correction. Overall accepted checklist count: 2,191 (1,647 phase 1; 544 phase 2). F.6 is implemented, awaiting local compilation/tests/Clippy/manual acceptance. No claim of exact reference parity.

## Source audit and corrective changes

| Boundary | Findings and correction |
|---|---|
| Command availability | Menu, main toolbar, registered shortcuts, search and quad use one CommandAvailability policy. Relevant direct dispatch rechecks eligibility. Real selection/edit/layer/property commands route to SceneAdapter. Unmigrated sample commands are disabled in Real scene even if the sample preference is enabled. |
| Real / 2D samples | In Real scene no sample selection overlay is evaluated; legacy Sample::show can prune selection even when noninteractive. Sample visibility preference is retained and overlay becomes available on switching to 2D samples. Explicit style previews remain visual-only. Sample creation, modify, display, ribbon and working-pivot actions require explicit sample mode. Sample reset is also mode-gated. Switching sources cancels in-progress gestures and closes real operation windows; no scene conversion. |
| Explorer presentation | Separate search, category filters and column state for real and sample trees. Real Layer Explorer owns its search; resetting it does not reset hierarchy filters. Existing real hierarchy collapse state and lateral scroll retained. |
| Inspector | Object Properties can focus a unique selected real node if no valid inspector focus exists. Existing valid focus takes precedence. Modify, Hierarchy and Motion show real selection counts rather than misleading empty-scene labels. Real modifier stack remains unavailable; Create panel explains the preview boundary. |
| History | Repeated unchanged row selection does not consume history or invalidate Redo. Engine still records successful explicit no-op commands by contract; only unchanged row-click submission is suppressed here. All real mutations share the single history. |
| Dialogs | Transform and link drafts validate their captured scene snapshot. Property drafts refresh their baseline. Selection windows are closed on mode/profile changes and real edit dispatch; obsolete error text cleared. |

## Contracts retained

One Workspace owns one SceneAdapter and SceneHistory with default capacity 64. IDs are monotonic within a session; deletion and Undo do not recycle IDs. All real projections derive from SceneState, not sample masks, cached counts or translated labels. Engines depend only on core, never on egui, platform services or i18n. Selection eligibility comes from effective node/layer hidden/frozen properties and the active kind filter. Named sets retain ineligible members but prune deleted identities. Local TRS uses f64 translation, unit quaternion and nonuniform scale; composition is T*R*S; Link/Unlink preserve local transforms, not world transforms. Layer tree is flat. Real document is in memory only. Workspace preferences remain independent; historical sample behavior of resetting sample state on profile restore is unchanged. No dependency, Cargo.lock, theme or engine changes.

## Validation

6 new tests: 2 workspace audit tests (routing and source separation; headless render without mutation), 1 explorer filter isolation test, 1 row-click history test, 2 public adapter integration tests (256-node/255-edge hierarchy, layer/selection projections and exact restoration; failed group rollback and bounded history). This is a functional large-document check, not a timed performance benchmark. Prior 162 engine tests and 56 additional integration/correction tests retained. Total additional integration/correction tests expected: 62. Catalog 1,553 unique Spanish keys, 3 new keys. No Actions. Compiler, tests, Clippy, rustfmt and platform builds not run in authoring environment; local results required. No exact visual certification.

```sh
cargo test -p maxcraft-ui --locked scene_audit
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

## Remaining boundaries and next gate

Real metadata nodes do not contain meshes or actual lights/cameras. Real bulk hide/freeze, isolate, group, clone/delete tools, geometry creation, modifier stack, picking/gizmos, advanced references/pivots, animation, materials, render, file persistence, scripting and automation are not claimed migrated. Per-node/layer properties and engine-level commands are functional. Existing UI previews remain available explicitly in 2D samples. The exact visual reference and unavailable-platform checks were deferred by the user, not passed. After F.6 acceptance, start 2.03.A maxcraft-geometry: define independent validated mesh data structures and topology contracts, with headless tests and no fabricated render integration.

## Acceptance update — 2026-12-05

User confirmed 118/118 checks. Accepted checklist total: 2,309 (1,647 phase 1; 662 phase 2). Exact reference and unavailable-platform checks remain deferred. Proceed to 2.03.A.
