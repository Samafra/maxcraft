# Architecture

## Current Cargo workspace

- Root maxcraft: native/web entry points and runtime setup.
- maxcraft-ui: workspace, command catalog and UI interaction; depends on theme, i18n, core and scene. Phase 2.02.F.1 adds a workspace-owned scene adapter; F.2 connects Scene Explorer to real nodes with a separate sample mode; F.3 connects real layer management and object property drafts; F.4 connects real selection, filters, lock and named sets; F.5 connects local numeric transforms, hierarchical link/unlink and document history; F.6 audits and consolidates command availability and source isolation.
- maxcraft-theme: centralized provisional colors, visual sizes and egui configuration; no engine dependency.
- maxcraft-i18n: dependency-free UTF-8 catalog, locale selection and English fallback.

- maxcraft-core: dependency-free typed identifiers, structured errors, checked vectors (2.01.A) spatial transforms (2.01.B), and typed commands with bounded snapshot history (2.01.C); see [core contracts](core-2.01-a.md), [spatial math](core-2.01-b.md), and [history contracts](core-2.01-c.md).

- maxcraft-scene: in-memory document, nodes, hierarchy, layers, selection and transactional commands (2.02.A/B/C/D/E), depends on core and geometry (2.04.A). See [scene contracts](scene-2.02-a.md), [hierarchy](scene-2.02-b.md), [layers](scene-2.02-c.md) and [selection](scene-2.02-d.md) [scene history](scene-2.02-e.md) and [scene primitive ownership](scene-2.04-a.md).

- maxcraft-geometry: independent polygon mesh foundation and deterministic topology diagnostics (2.03.A); depends only on core. See [mesh contracts](geometry-2.03-a.md) [polygon evaluation](geometry-2.03-b.md) [primitive generators](geometry-2.03-c.md) [revolution generators](geometry-2.03-d.md) [spherical generators](geometry-2.03-e.md) [annular generators](geometry-2.03-f.md) [pyramid generator](geometry-2.03-g.md) [teapot generator](geometry-2.03-h.md) and [unified primitive contract](geometry-2.03-i.md).

## Engine crates (core and initial scene accepted; geometry started)

| Crate | Responsibility |
|---|---|
| maxcraft-core | Initial IDs, checked math, transforms, bounds, commands and transactional history implemented in A/B/C; integrated with scene commands in 2.02.E |
| maxcraft-scene | In-memory document, node registry, hierarchy, layers, properties, selection and transactional commands in 2.02.A/B/C/D/E; workspace adapter in 2.02.F.1, real Scene Explorer in F.2, layers and property editing in F.3, selection in F.4, numeric local transforms and real history in F.5; cross-component integration audit in F.6 (118 user-confirmed checks); optional evaluated primitive payload and history integration (2.04.A; 52 accepted checks); real Create/Modify adapter and forms (2.04.B; 93 accepted checks) |
| maxcraft-geometry | Validated polygon meshes, bounds and edge incidence (2.03.A; 42 accepted checks), polygon evaluation and triangulation (2.03.B; 54 accepted checks), Box and Plane generators (2.03.C; 55 accepted checks), Cylinder and Cone generators (2.03.D; 60 accepted checks), Sphere and GeoSphere generators (2.03.E; 58 accepted checks), Tube and Torus generators (2.03.F; 63 accepted checks), Pyramid generator (2.03.G; 51 accepted checks), original Teapot generator (2.03.H; 52 accepted checks), unified primitive contract (2.03.I; 49 accepted checks); parameter parity, other primitives, splines and modeling pending |
| maxcraft-modifiers | Non-destructive modifier stack |
| maxcraft-viewport | CPU camera/projection, unprojection, homogeneous clipping and mesh wireframe extraction (2.05.A; 64 accepted checks); real scene wireframe adapter and viewport integration (2.05.B; 106 accepted checks); world-space framing and camera history (2.05.C.1; 83 accepted checks); world-space navigation and optical lens control (2.05.C.2.A; 66 accepted checks); independent source camera banks and post-optical screen framing (2.05.C.2.B; 76 accepted checks); surface triangulation/projection and homogeneous polygon clipping (2.05.D.1; 58 accepted checks); bounded CPU visibility rasterization with depth and provenance (2.05.D.2; 52 accepted checks); original flat lighting and shaded viewport integration (2.05.D.3; 77 accepted checks); depth-tested polygon edges and visible selection outlines (2.05.D.4; 96 accepted checks); constant-size bounds proxies, Clay and Consistent Colors (2.05.D.5; 94 accepted checks); viewport consolidation with incremental rasterization, streaming face attributes, line caches and local CPU timings (2.05.D.6; 80 accepted checks); bounded spatial ray queries and closest world-space surface intersections (2.05.E.1; 60 accepted checks); plain real viewport point selection via scene history (2.05.E.2; 97 accepted checks); modifier point selection (2.05.E.3; 67 accepted checks); rectangular Window/Crossing region picking (2.05.E.4; 106 accepted checks); circular Window/Crossing region picking (2.05.E.5; 113 accepted checks); Fence polygon region picking (2.05.E.6; 135 accepted checks); Lasso freehand region picking (2.05.E.7; 138 accepted checks); Paint continuous brush region picking (2.05.E.8; 141 accepted checks; block E accepted 857/857); independent transform-gizmo projection, hit tests and constrained drag math (2.05.F.1; 63 accepted checks); real single-object Move Gizmo with isolated preview snapshots (2.05.F.2; 140 accepted checks); real single-object Rotate Gizmo with continuous signed angle accumulation and shared preview/history (2.05.F.3; 156 accepted checks); real single-object Scale Gizmo with TRS-compatible world factors, Squash and shared preview/history (2.05.F.4; 198 accepted checks); real axis/plane constraints, toolbar synchronization and direct selected-surface transform gestures (2.05.F.5; 148 accepted checks); real reference coordinate systems and nonorthogonal Euler rotation rings (2.05.F.6; 176 accepted checks); single-object transform centers and persisted real working-pivot position (2.05.F.7.A; 134 accepted checks); independent node/geometry/child-link matrices and Center to Object (2.05.F.7.B.1; 86 accepted checks); interactive independent pivot/object/hierarchy edits, alignment and reset (2.05.F.7.B.2; local acceptance pending); smooth shading, additional display modes, other region types and interactive GPU rendering pending |
| maxcraft-materials | Materials, node graphs, maps and UV data |
| maxcraft-render | Offline rendering, lighting, image output |
| maxcraft-animation | Tracks, keyframes, controllers, rigging, IK |
| maxcraft-simulation | Physics, particles, cloth and hair |
| maxcraft-interchange | Native document format, import/export |
| maxcraft-scripting | Script runtime and public command API |
| maxcraft-platform | Files, clipboard, storage, native/browser adapters |
| maxcraft-automation | Headless commands, CLI and optional MCP |

Dependencies point toward core and domain libraries, never toward UI. Separate interactive rendering from offline rendering. Engines use structured errors and stable IDs; UI localizes presentation. Platform-specific functionality must expose capability checks and documented fallback on WASM. Introduce crates when work on those engines begins; no empty placeholders.

## Visual and localization contract

Current colors are inherited from the initial scaffold, not sampled from 3ds Max. Font is the existing egui default. Widths are logical points. A visual audit must document reference capture, DPI, viewport size, theme, font license, token value and comparison. Do not silently substitute proprietary assets or assert exact parity. The initial Spanish catalog is a working draft, not verified Autodesk terminology.

The language menu is Customize > Language. English is the default and fallback; Spanish can be selected at runtime. Locale persistence uses the global stable language code in workspace v4; 351 explicit namespaced command IDs coexist with the legacy dispatch keys. Existing canonical labels are stable lookup keys and are never replaced by localized strings in dispatch. New languages add a catalog and locale variant with coverage tests. Browser page title and native title localization remain pending.

## Validation without Actions

Run local checks with cargo fmt --all -- --check, cargo check --workspace, cargo test --workspace and cargo clippy --workspace --all-targets -- -D warnings. Generate and commit Cargo.lock after validated dependency resolution. Build each native target on a supported host and check wasm32 plus browser execution. Visual regression requires actual reference and MaxCraft screenshots. No GitHub Actions or remote workflow runs.

## Integrated UI audit gate

See [phase 1 final audit](phase-1-final-audit.md) for the current gate, outstanding UI and platform checks, and engine-dependent boundaries. The [integrated UI audit](integrated-ui-audit.md) is historical. The audit is historical. The initial core plan is accepted; maxcraft-scene development has started. The initial geometry and scene integration gates are accepted; the viewport foundation has started. Remaining engine/service crates are not implemented.

## Scene integration

See [scene adapter and integration plan](scene-2.02-f1.md). One in-memory functional scene per Workspace; no dependency from engines back to UI, no automatic conversion of preview samples.

See [real Scene Explorer](scene-2.02-f2.md) for the hierarchy presentation and limited node creation/reparenting UI.

See [real layers and properties](scene-2.02-f3.md) for layer membership, RGB8 inheritance and explicit transactional drafts.

See [real selection tools](scene-2.02-f4.md) for command routing, modifier clicks, live filter, lock and named set editor.

See [real transforms and history](scene-2.02-f5.md) for numeric XYZ entry, grouped edits and history routing.

See [scene integration audit and contracts](scene-2.02-f6.md) for verified source boundaries, known limitations and the next geometry gate.

See [viewport camera and projection contracts](viewport-2.05-a.md). The viewport crate depends only on core and geometry; real scene traversal and drawing are in a read-only UI adapter (2.05.B). See [wireframe integration](viewport-2.05-b.md).

See [world-space framing](viewport-2.05-c-1.md): independent Framing math in viewport, exact scene world bounds gathered by UI, optional fixed-point pose suffix retains compatibility with earlier preferences.

### Multi-selection viewport Move (2.05.F.8.B)
The existing real viewport drag owns a common frame and exact world displacement, delegating candidate construction and grouped history to the F.8.A scene engine. The representative root ID is a cache token only; selected descendant roots are deduplicated by the scene engine. The adapter increments revision only on effective commits. All viewports render the same candidate; the preview cache distinguishes world deltas at a fixed scene revision. Selection bounds center is used for Move regardless of the center selector. Ambiguous per-object Local/Parent/Gimbal axes are not approximated. Individual and sample tools remain separate.

### Multi-selection Rotate (2.05.F.8.C)
Scene rotation accepts a world axis, radians and optional common center; None rotates independent selected roots at their own pivots. Proper-similarity effective parents permit exact world rotation with preserved local scale. The UI freezes the press reference and center, uses the existing accumulated ring solver, and submits a typed release distinct from the preview cache token. All descendant branches are validated before commit.

### Multi-selection Scale and Squash (2.05.F.8.D)
The independent scene engine checks an orthonormal world frame, positive bounded factors and each independent root's local basis against the equal-factor eigenspaces. Uniform scale accepts any invertible parent; unequal factors require compatible columns. A common center moves roots by the same world scaling map, whereas individual pivot mode fixes root positions. The UI intersects handle availability across roots, uses the existing factor solver and volume compensation, freezes the press frame, and commits the typed scale payload as one history entry. Preview caches reset at new gesture capture.

### Compatible selection reference frames (2.05.F.8.E.1)
The presentation reference resolver derives each independent root's actual labeled directions and accepts a shared frame only after every root agrees within 1e-8 direction distance. Gimbal Rotate can have nonorthogonal axes; no averaged quaternion or arbitrary first-object fallback is used. Parent-coordinate center requires identical resolved origins. Local and Gimbal Rotate enforce per-root pivot policy. The existing common-world scene engine and cache contracts remain unchanged; differing root frames are explicitly deferred.

### Heterogeneous root-transform engine (2.05.F.8.E.2.A)
RootTransform is an independent scene operation payload with Move, Rotate and Scale variants; Squash uses Scale factors with volume compensation supplied by the existing factor solver. A batch must match sorted independent selected root IDs exactly and use one operation kind. All local TRS calculations read the baseline scene; all changed branches validate before a single grouped history commit. The same per-root solvers serve common and heterogeneous requests. The viewport will supply frozen per-root frame data in the next integration phase; the engine does not infer a reference system or camera.

### Heterogeneous viewport references (2.05.F.8.E.2.B)
Target::group retains the common-frame path when applicable, otherwise resolves one independent target per selected root for Parent, Local and Gimbal. Each gizmo is projected separately; handle capture compares distances and breaks exact ties by root ID. Direct dragging a selected descendant routes to its independent selected root. A captured Drag freezes all root frames and centers and converts the initiating gesture into common labeled components, angle or factors applied in each individual basis. RootTransform batches go through the independent engine for preview and grouped commit. Scale handle compatibility intersects every root before exposure. During preview Move gizmos follow their own root pivots; Rotate/Scale keep captured centers and orientation. Existing scene revision/cancellation and cache reset policies remain. The real toolbar disables the center selector in Local and Gimbal Rotate without overwriting the user's saved choice.

### F.8 consolidation
All root preview paths validate the affected forest in one adjacency traversal. Each root obtains its original world matrix from the canonical world-matrix routine; descendants reuse the validated effective parent-child frame with the same multiplication order, including pivot compensation. Geometry and child-frame checks remain mandatory, including leaves. The existing per-root TRS math and history keys remain unchanged. Heterogeneous scale preflight computes each root basis once per intersection; revision matching gates both candidate geometry and frozen gizmo rendering in every slot. No measured latency or memory claim without native profiling.

### Per-tool reference memory (2.05.F.9.A)
Toolbar owns a typed three-slot preference bank, retaining stable indices for the nine references and three requested centers. The mode transition flushes the visible reference/center to the outgoing slot, then recalls the incoming transform slot; selection-only tools retain the last transform slot. Constant synchronizes the bank to the visible values. SelectionTools remains the persisted workspace/gesture snapshot, with a backward-compatible optional suffix and validated indices/flags. Preferences General uses the existing draft/accept/cancel transaction; the workspace applies the accepted flag and restores it together with each profile's toolbar state. No scene engine, transform solver, camera or document-history changes. Recalled Pick uses the existing live document reference or the existing picking flow; no persistent node identifiers are added.

### Selection-count center memory (2.05.F.9.B)
ReferenceMemory retains three reference directions, three requested centers for the current selection class, three for the opposite class, and the active class flag. A count transition flushes current visible values then swaps the center banks; zero preserves the last class. Constant synchronizes both banks and all tool slots. The workspace synchronizes before toolbar/gesture consumption, on selection dispatch, after live selection changes and on profile capture/restore. Real viewports share the document selection; sample slots obtain count-aware snapshots without mutating the active toolbar. Changing count or preferences never invokes scene history; existing captured-revision guards and mathematical center resolution remain unchanged. The optional storage suffix is class flag plus three opposite-class centers. Legacy values are interpreted as single-object centers because prior versions did not record the selection class.

### Document-scoped Pick references (2.05.F.9.C)
PickHistory owns an MRU of at most four distinct NodeIds and the active three tool slots. Profile records carry nonserialized tool slots, inherited on profile creation and retained independently on switch/rename; Constant synchronizes only the current profile. A detached PickMenu model resolves live labels and disambiguates duplicate names by stable ID, and returns typed New/Recent requests. Workspace applies requests through the same validated identity selection route as viewport picking, cancels captured gestures and leaves scene selection/history unchanged. Missing IDs are never rendered as choices; Undo can restore the same live identity. SceneAdapter owns an Arc session token; changes clear all cached references across profiles, even if a replacement scene reuses numeric IDs. No geometry solver or preference storage format changes.

### Real reference poses (2.05.F.9.D.1)
WorldFrame stores bounded integer thousandths of scene units and degrees. The shared Euler-to-quaternion conversion uses Rz Ry Rx. Settings retain legacy records and optional explicit poses for both User Grid slots and Working Pivot. Sample origins are never converted into world positions; the old planar Z is migrated, and a sample edit freezes real poses before changing the sample. User-grid drawing resolves the same active pose as Grid transforms and uses its own spacing; Home Grid keeps its existing view-dependent drawing planes and world basis. Real working-pivot alignment reads a single selected node's world origin and composed rotation, excluding scale/shear. Reference edits are preferences, not scene commands; the existing gesture reference equality invalidates stale captures. No changes to scene engine or transform algebra.

### Independent Working Pivot gesture editing (2.05.F.9.D.2.A)
The working_pivot_edit module owns immutable press pose/basis, camera, handle, absolute translation solver or shared signed Rotation accumulator, and an optional bounded WorldFrame candidate. The Workspace owns the transient edit mode and sole captured gesture, checks revision/reference/view/rectangle/edit/size identity, and routes working gestures before object selection/manipulation. Only a physical release with a valid changed pose updates Settings; no scene command or document revision change occurs. The two edit reference slots start Local and remember Local/World independently without changing object tool settings. The command panel shows numeric feedback; all drawn real views project the candidate with frozen capture axes and a rotation pose marker. Escape cancels the gesture or exits idle edit mode; profile/document replacement and source changes terminate editing. Committed pose uses existing 36-field preferences; capture and edit state are not serialized. No engine/dependency changes.
