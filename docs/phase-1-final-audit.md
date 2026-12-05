# Phase 1.14.AL — final UI audit and engine entry gate

## Scope and evidence

Immutable audited baseline: e3a7e8bdcea0d66d504f0c6056844ad4053d25ee (1.14.AK). User reported 58/58 AK checks and 1,611/1,611 cumulative manual checks; these are user-reported acceptance of individual increments, not independent execution, exhaustive coverage or percentage parity. No source from Autodesk was copied. The 2027 English factory workspace remains the provisional reference; matched 2027 captures and physical comparison are unavailable. Do not mark visual equivalence as certified.

Static repository inventory: root binary and three libraries (UI, theme, i18n); 13 planned engine/service libraries are not implemented. Cargo.lock tracked; no GitHub workflow files. Eframe/egui pinned to 0.31.1 with Glow. Original artwork and licensed bundled font baseline; documented tokens are provisional.

| Metric | Baseline result | Meaning |
|---|---:|---|
| Static top-level menu families | 13 | Dynamic language/theme/scale menus excluded |
| Static action occurrences | 355 | Repeated actions included |
| Unique static action labels | 338 | Not a count of working commands |
| Static submenu occurrences | 40 | Nested occurrences |
| Stable registry identities | 351 | All static action labels covered |
| Original icon catalog match arms | 101 | Not one icon per command |
| Spanish TSV keys | 1445 | Unique, nonempty |
| Editable hotkey actions | 24 | Not every command |
| Command Panel tabs | 6 | Partial catalogs |
| Ribbon tabs / display modes | 5 / 4 | Contextual preview only |

Static scan of all 46 maxcraft-ui Rust modules: no missing Spanish key for the literal pattern locale.text("...") (565 per-file distinct occurrences, counted separately per module). Escaped strings, dynamic keys, formatted strings, hardcoded visible strings, accessibility labels and translation quality are not exhaustively covered by this scan. Registry test extended to require Spanish coverage for each identity. Existing catalog checks cover duplicate and empty records. Neither English nor Spanish is certified as exact Autodesk terminology.

## Changes in AL

- Persist global language by stable locale code (en/es) in workspace format v4, independent of workspace and theme. Default English. Legacy raw docking layouts, v1, v2 and v3 still decode with English default; existing theme, command preferences and layouts preserved. Unknown codes or invalid records rejected; unreadable/future files remain protected against overwrite.
- Same native filename workspaces-v1.txt and browser localStorage key maxcraft.workspaces.v1. Old applications cannot decode v4. Back up the settings file before upgrading. No write of a migration solely on load; normal preference persistence can write v4 after changes.
- Added locale round-trip, v3 migration and storage protection tests. Registry test expanded. No dependency, Cargo.lock, engine, existing theme token or font change.
- Root native window title and HTML title remain English. Additional languages, RTL, localized numeric formatting and full text overflow review remain pending. A write failure is reported in the existing status; Save Session Workspace can explicitly retry. No change to platform storage implementation.

## Area-by-area status

| Area | Current evidence | UI work still open | Engine-dependent boundary |
|---|---|---|---|
| Menu bar / search | 13 families, registry, localized search | Complete reference catalog, arbitrary reorder/submenus, context-specific IDs | Domain command execution |
| Main toolbar / Workspaces | Docking, independent profiles, secondary toolbar, global theme and language | Complete custom toolbar/docking, floating Projects Toolbar geometry, factory presets | Real scene continuity across workspace changes |
| Quad menus | Five variants, ten editable groups | Factory four-quadrant contexts, arbitrary command assignment | Selection context from actual scene |
| Ribbon / Create / Modify | Contextual sample tools and drafts, 14 deferred creation forms | Full factory rollouts and tool inventory | Geometry, topology, modifier evaluation |
| Hierarchy / Motion / Display / Utilities | Shared preview pivot, time and style controls, sample Measure | Full selected-object controls and utility inventory | Scene graph, IK, controllers, true units, display flags |
| Explorer / Layers | Sample hierarchy, columns, sort/filter, visibility | Full factory columns, independent explorer instances | Real scene/layer queries |
| Viewports | Original planar previews, navigation, visual styles, splitter/layout settings | Matched captures, remaining view controls, high-DPI visual acceptance | Cameras, picking, GPU renderer |
| Time / status / numeric controls | Preview transport/time formats, sample transforms, mini listener | Complete track editing, focus/accessibility/overflow | Animation evaluation, real transforms and script runtime |
| File / Projects | Session-only requests and project path drafts | Native/web file selectors, complete file dialog options | Native scene persistence, interchange, project I/O |
| Render / Materials | Output and effect drafts, outline window, graph and slot drafts | Full material/map/renderer catalog and controls | Shaders, lighting, offline render, image output |
| Graph / Script editors | Empty graph navigation, draft editing | Full key/controller tools, graph/editor workflows | Animation, scene graph, interpreter |
| Theme / typography / icons | Centralized tokens, original vector art, font glyph checks | Matched color/font/spacing/state measurements, remaining icons and glyphs | None |
| Localization / keyboard | English/Spanish runtime, v4 persistence, shortcut focus guard | Full dynamic coverage, additional locales, RTL, numeric formatting, title localization, manual keyboard/focus review | Localize errors at UI boundary |
| Platform | Native/web entry points, storage adapters, DPI tests in source | Physical Monterey Intel/Apple Silicon, Windows/Linux, browser/WebGL and universal package builds | Platform library capability contracts |

Keyboard review: workspace render suppresses configurable global shortcuts while search, dialogs, popup, operation, type-in or profile manager is open, or egui wants keyboard input. Dialog Escape discards its draft. This is static control-flow evidence, not proof of all native focus behavior. UI scale guard preserves native DPI; existing regression tests cover pointer-only viewport stability, panel switches, docking, dialog dispatch, theme switching and simulated DPI. No visual or platform certification follows from source review.

## Local validation matrix (not executed in audit)

From a clean checkout of develop, with supported host tooling. Do not reset or discard local changes. Record host, rustc/cargo versions, commit, test result and any failures. Use --locked. Formatting is a read-only diagnostic; report existing formatting differences separately, without treating them as functional regressions or rewriting approved code automatically.

```sh
git branch --show-current
git status --short
git log -1 --oneline
rustc -Vv
cargo -V
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt --all -- --check
```

| Target | Local verification |
|---|---|
| macOS Intel Monterey | cargo build --locked --release --target x86_64-apple-darwin; launch and manual review on physical host |
| macOS Apple Silicon | cargo build --locked --release --target aarch64-apple-darwin; launch on Apple Silicon |
| macOS universal | lipo -create both release binaries; lipo -info; both architecture launches; distribution signing/bundle separate |
| Windows x64 | cargo build --locked --release --target x86_64-pc-windows-msvc on Windows; launch |
| Linux x64 | cargo build --locked --release --target x86_64-unknown-linux-gnu on Linux; launch |
| Web | cargo check --locked --target wasm32-unknown-unknown; trunk build --release and trunk serve; WebGL, storage, keyboard and resize review in browser |

Install missing targets and tools deliberately. No GitHub Actions. No claim cross-compilation alone proves physical compatibility. Local Cargo/rustc unavailable in audit environment. None of the above builds, tests, Clippy, rustfmt or runtime comparisons executed here. User's earlier manual acceptance is preserved separately.

## Entry gate and phase 2

AL implementation and local acceptance are distinct from certification. Before marking the UI as reference-complete, obtain matched legally acquired 3ds Max captures, document measurements/tolerances, resolve UI gaps and verify target builds. The currently approved UI prototype is an integration baseline, not a finished clone. Phase 2 development can begin after local AL validation and explicit agreement to defer the remaining reference/platform gates; those gaps stay tracked rather than being marked complete.

Initial engine sequence:
1. maxcraft-core: stable typed IDs, finite math/structured errors, commands and undo/redo contracts with headless tests.
2. maxcraft-scene: hierarchy, transforms, selection, layers; depends on core.
3. maxcraft-geometry: primitives, splines, mesh/topology; depends on core.
4. maxcraft-modifiers and maxcraft-viewport: evaluate geometry and display/pick actual scene.
5. maxcraft-materials and maxcraft-render: material graph and offline rendering.
6. maxcraft-animation: tracks/controllers/rigging/IK, evaluated scene transforms.
7. maxcraft-simulation: particle/physics/cloth/hair integration.
8. maxcraft-interchange: versioned native scene format and import/export.
9. maxcraft-scripting: bounded runtime and public command API.
10. maxcraft-platform and maxcraft-automation: introduce required capability adapters when needed; headless commands, CLI and optional MCP.

Dependency order, not a claim that all work is sequential. Engine crates must not depend on UI, theme, i18n or translated labels. Each increment needs real behavior, headless tests, documented contracts and UI integration when justified. No empty crates added in AL.

## Remaining verification record

- Local AL language persistence, v3 migration, cancellation, visual regression: pending user execution.
- Cargo check/test/clippy, formatting diagnostic: pending current commit.
- Native target builds and WebAssembly/browser execution: pending.
- Exact reference comparison: blocked by unavailable matched captures.
- Full factory functional parity: not implemented.

## Phase 1 acceptance and phase 2 authorization (2026-12-05)

User reported 36/36 AL manual checks, bringing the cumulative reported manual total to 1,647/1,647. The user explicitly accepted deferring exact visual certification and verification on unavailable platforms, keeping them pending, and requested 2.01.A. This authorizes engine development, not visual or platform certification. The final AL automatic check results were not explicitly supplied. Phase 2 begins at the baseline commit 1da4a5cbcf4cd790aa9a0968dc2f0403a70cfd64. See [core contracts](core-2.01-a.md).
