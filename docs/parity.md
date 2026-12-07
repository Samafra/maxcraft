# Parity inventory — phase 1

Reference: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/GUID-F8326C68-F2F9-47F7-AC1D-BA41D7825C7C.html

States: pending / UI scaffold / visually verified / functionally verified. No entry is verified yet.

| Area | State | Remaining |
|---|---|---|
| Menu bar | UI scaffold | Exact menu order, nesting, context, icons, shortcuts, all commands |
| Main toolbar | UI scaffold | Original icon set, flyouts, placement, tooltips, controls |
| Ribbon | UI scaffold | Full tabs, groups, docking and context states |
| Scene explorer | UI scaffold | Tree, columns, filters, layers, docking |
| Viewport layouts | UI scaffold | All layouts, draggable dividers, preferences |
| Viewports | UI scaffold | Real 3D renderer, camera, navigation, labels, gizmos, view cube |
| Command panel | UI scaffold | Complete rollouts, category lists, parameters and state |
| Timeline and track bar | UI scaffold | Editing, playback, keyframes, time configuration |
| Status and coordinates | UI scaffold | Live scene state and scripting listener |
| Quad menus | UI scaffold | Context-sensitive four-quadrant layout |
| Workspace selector | Pending | Presets, docking, persistence |
| Dialogs and editors | Pending | Full inventory and interaction |
| Shortcuts and command search | Pending | Complete mapping, conflict and focus rules |
| Projects toolbar | Pending | Project settings and interaction |
| Platform builds | Pending | Native, universal and browser verification |

Every engine operation is pending. Visual acceptance requires reference screenshots at matched DPI/window size, comparison of layouts and interactive states, and manual sign-off. The menu catalog is a preliminary subset, not an authoritative full inventory.

## Visual and localization gate

Palette, typography, icons, metrics, state colors and DPI behavior are unverified. Record approved reference measurements in the visual audit before claiming equivalence. Spanish and English runtime UI scaffolding is available in source, not yet compiled or visually validated. Other languages and locale persistence are pending. See [architecture](architecture.md).

## 2026-11-29 baseline

See [visual audit](visual-audit.md) for user-confirmed local compilation/tests/Clippy and the first graphical capture. Exact reference colors and metrics remain unverified.

## Viewport controls increment

Pointer-only shrink regression and compact color row accepted by the user. Viewport label menus, local grid state, original orientation pictogram and lower navigation buttons now have UI scaffolding; exact layout and new native behavior remain to be validated. Cameras, scene navigation, real shading, full cube rotation, remaining viewpoints and full command inventory are pending.

## Explorer and timeline increment

Initial Explorer filter/search/mode UI and interactive preview frame slider, ruler and playback counter. Scene queries, hierarchy data, layer editing, keyframes, animation playback, docking and full factory control inventory remain pending. Exact visual parity unverified.

## Main menu increment 1

See [menu inventory](menu-inventory.md). Expanded source catalog, not a verified complete 2027 factory menu. Local compilation, Clippy, tests, native interaction and exact visual comparison remain pending.

## Main menu increment 2

All thirteen top-level families now have initial inventories; see [menu inventory](menu-inventory.md). Full factory parity, all context-dependent commands, exact ordering and command shortcuts remain unverified. Shared UI toggles are not engine operations.

## Quad menu increment

Empty-scene right-side groups and four modifier variants scaffolded. Full command sets, customization, object-specific left quadrants, cascading menus, exact styling and native interaction remain pending. No engine implementation.

## Graphite Modeling Ribbon increment

See [ribbon inventory](ribbon-inventory.md). Initial empty-scene context, five tabs and four presentation modes. Full selected-object catalog, custom panels, docking, factory visual/behavior parity and engines remain pending.

## Command Panel Create increment

See [command panel inventory](command-panel-inventory.md). Partial object catalogs and seven parameter forms; all scene operations and full factory UI parity remain pending.

## Command Panel continuation

Six tabs have initial UI catalogs. Full selected-object behavior, all rollouts, exact layout and factory parity remain pending.

## Settings dialogs increment

Three initial settings windows; see [dialog inventory](dialog-inventory.md). Exact factory behavior and layout, further windows and engine integration pending.

## Rendering dialogs

Initial render and environment/effects UI drafts only. Renderer, materials, exposure and actual image effects pending; see dialog-inventory.md.

## Material editors

Initial Compact and Slate UI drafts. Full catalog, native workflow and material engine pending; see dialog-inventory.md.

## Customization

Initial preferences, UI visibility, top-level menu visibility and session hotkey editor. Full factory customization, presets, persistence and exact appearance pending.

## Graph and scripting editors

Initial five editor surfaces, empty-scene UI and script drafts only. Full tool catalogs, engine integration, native editor workflow and exact visual parity pending.

## Workspace docking

Initial lateral and floating docking, session layout snapshot and lock. See [workspace inventory](workspace-inventory.md). Full docking, persistence and reference parity pending.

## Docking drag and persistence

Initial explicit drag handles, lateral drop targets, and versioned layout persistence. Exact dimensions, native and grouped docking and full workspace management pending.

## Advanced docking C1

Four-edge placement and explicit tab grouping; backward compatible layout v2. Geometry persistence and exact parity pending.

## Docking geometry C2

Version 3 layout includes panel preferred dimensions and floating geometry; exact visual parity, native interaction validation and platform verification pending.

## Palette baseline 1.13.A

Central palette and widget color bindings; no intentional RGB changes. Exact 2027 reference comparison and local tests pending. See [palette inventory](palette-inventory.md).

## Typography baseline 1.13.B

Existing licensed font baseline explicitly configured. Exact reference font, weights, line metrics and broader language coverage remain unverified; see [typography inventory](typography-inventory.md).

## Icon catalog 1.13.C

Original vector catalog expanded; menu coverage remains partial and exact visual comparison pending. See [icon inventory](icon-inventory.md).

## Layout metrics 1.13.D

Centralized existing metrics and pinned spacing baseline. Exact reference measurements pending; see [metrics inventory](metrics-inventory.md).

## Widget states 1.13.E

State baseline centralized and custom icon response improved. Exact reference state comparison and accessibility validation pending; see [widget state inventory](widget-state-inventory.md).

## DPI 1.13.F

Native density retained; guarded relative UI scale selector and simulated DPI tests added. Exact reference and platform validation pending; see [DPI inventory](dpi-inventory.md).

## Windows and dialogs 1.13.G

Shared window chrome and dialog bounds, independent IDs and scrollable bodies with fixed transaction actions. Reference and platform verification pending; see [dialog inventory](dialog-inventory.md).

## Current gate — integrated audit 1.14.A

The historical entries above describe their respective increments. Current status supersedes their original pending local-acceptance labels: user confirmed 48 refinement checklist checks on macOS, not full reference parity. [Integrated UI audit](integrated-ui-audit.md) identifies remaining UI work and engine-dependent operations. Phase 1 remains open; no engines added.

## Named workspace profiles 1.14.B

Named profiles, selector, management and backward-compatible separate storage added; see [workspace inventory](workspace-inventory.md). Physical interaction and platform validation pending.

## Current gate — 1.14.AL

The earlier entries are historical and do not describe the latest acceptance state. See [phase 1 final audit](phase-1-final-audit.md) for current measured coverage, user-reported checks, locale persistence and outstanding visual/platform/engine work. No full reference parity is certified.

## Phase 2.02 — scene integration audit

The historical phase-1 rows above are not current functional claims. F.1–F.5 have user-confirmed local acceptance (32, 66+8, 84, 99, 101 checks). F.6 source audit and fixes are ready for local validation; see [scene integration audit](scene-2.02-f6.md). Real metadata nodes, hierarchy, layers, selection, sets, numeric local transforms and transactional history are implemented. Exact 3ds Max parity, full command migration, geometry, picking, world/pivot transforms, persistence, platform builds and rendering remain unverified or pending. No proprietary assets or Actions.

## Phase 2.03.A — geometry foundation

F.6 accepted by the user (118/118 manual checks). Independent validated polygon meshes and edge incidence diagnostics are implemented in source; see [geometry contracts](geometry-2.03-a.md). Local validation pending. No scene mesh attachment, picking, render integration, primitive generation or exact parity claim.

## Phase 2.03.B — polygon evaluation

2.03.A accepted 42/42. Simple approximately planar polygons have independent normal/area evaluation, self-intersection diagnostics and deterministic ear clipping; see [polygon evaluation](geometry-2.03-b.md). Local validation pending. No scene mesh attachment or rendering.

## Phase 2.03.C — parametric Box and Plane

2.03.B accepted 54/54. Independent quad generators use shared lattice vertices, outward box winding, positive-Z plane winding and bounded face counts; see [primitive contracts](geometry-2.03-c.md). Local validation pending. UI, scene attachment and rendering remain separate; exact reference behavior is not certified.

## Phase 2.03.D — Cylinder and Cone

2.03.C accepted 55/55. Closed rotational polygon meshes support equal/unequal radii, either pointed end, shared seam indices and radial cap subdivision; see [revolution contracts](geometry-2.03-d.md). Local validation pending. No scene or UI integration, no verified reference parity.

## Phase 2.03.E — Sphere and GeoSphere

2.03.D accepted 60/60. Closed spherical meshes with unique poles and shared longitude seams, plus recursive triangle subdivision of tetrahedron/octahedron/icosahedron bases; see [spherical contracts](geometry-2.03-e.md). Local validation pending. No scene or UI integration, no verified reference parity.

## Phase 2.03.F — Tube and Torus

2.03.E accepted 58/58. Closed all-quad annular meshes with shared seams, segmented inner/outer tube walls and annular caps, and ring-torus cross sections; see [annular contracts](geometry-2.03-f.md). Local validation pending. No scene or UI integration, no verified reference parity.

## Phase 2.03.G — Pyramid

2.03.F accepted 63/63. Rectangular pyramid with independent axis subdivisions, shared base and lateral boundaries, and a single apex; see [pyramid contracts](geometry-2.03-g.md). Local validation pending. No scene or UI integration, no verified reference parity.

## Phase 2.03.H — Teapot

2.03.G accepted 51/51. Original procedural teapot with four independently selectable tessellated shells; see [teapot contracts](geometry-2.03-h.md). Not the reference teapot control-point dataset; no Boolean union, scene/UI integration or verified shape/parameter parity. Local validation pending.

## Phase 2.03.I — Standard Primitives audit and common API

2.03.H accepted 52/52. All ten initial generators retain their own parameters and use a typed unified descriptor, stable keys, shared count preflight, evaluated snapshot and atomic regeneration. See [audit and contracts](geometry-2.03-i.md). No reference parity claim or scene/UI integration. Local validation pending.

## Phase 2.04.A — Scene primitive ownership

2.03.I accepted 49/49. Explicit primitive creation, attachment, same-kind editing, detachment, exact sampled local/world bounds and transactional scene history. Metadata-only nodes remain supported. No interactive creation, rendering, sample conversion or file persistence. See [scene contracts](scene-2.04-a.md). Local validation pending.

## Phase 2.04.B — Real primitive Create and Modify

2.04.A accepted 52/52. Ten real keyboard-entry primitive forms and same-kind Modify drafts, exact-name automatic naming, conditional atomic selection, active layer ownership and Undo/Redo. Unsupported controls and TextPlus are not functional real geometry; sample forms remain independent. Rendering and reference parity pending. See [contracts](scene-2.04-b.md).

## Phase 2.05.A — Viewport camera and projection foundation

2.04.B accepted 93/93. Independent CPU camera and projection matrices, screen depth, unprojection/rays, homogeneous six-plane segment clipping and deterministic unique polygon wireframes. No actual viewport rendering or visual parity claim. See [viewport contracts](viewport-2.05-a.md). Local validation pending.

## Phase 2.05.B — Real scene wireframe in Quad View

2.05.A accepted 64/64 after formatting correction. All eight view orientations project actual mesh polygon edges and world transforms; effective layer/node visibility, geometry filter, color, frozen/selected display and Undo/Redo. Real mode reports Wireframe only; sample styling remains separate. Initial pose mapping and real world grid, no picking, depth buffer, exact reference camera, full scene fit or GPU rendering. See [contracts](viewport-2.05-b.md). Local validation pending.

## Phase 2.05.C.1 — World-space framing

2.05.B accepted 106/106 at d511f8faf35c. Real Zoom Extents, Zoom Extents All and Zoom Extents Selected use visible real mesh bounds, fitted targets, adaptive clipping, camera history and backward-compatible pose records. Navigation refinement and precise ViewCube/FOV/gesture parity remain a subsequent gate. See [contracts](viewport-2.05-c-1.md). Local validation pending.

## Phase 2.05.C.2.A — Real camera navigation

2.05.C.1 accepted 83/83. World-space Pan, stable target Orbit, optical FOV distinct from dolly, target-plane Zoom Region, exact cube diagonal directions and backward-compatible pose extensions. Existing trackpad and wheel routes use the new candidate navigation. Separate persistent real/sample camera banks, true 2D screen projection and exact reference behavior pending. See [contracts](viewport-2.05-c-2-a.md).

## Phase 2.05.C.2.B — Independent camera banks and screen framing

2.05.C.2.A accepted 66/66. Real/sample source-specific orientation, optical and screen pose, Home, saved view, shading, cube reversal and session history. Common display/layout settings remain shared. Optional validated preview bank in preferences, legacy relative-pose migration. Real screen transform affects only XY after optical projection (homogeneous equivalent before final clipping), preserving depth and inverse mapping. See [contracts](viewport-2.05-c-2-b.md). Local validation pending.

## Phase 2.05.D.1 — Surface triangle projection

2.05.C.2.B accepted 76/76. Independent surface projection of real polygon faces, deterministic triangulation, homogeneous six-plane triangle clipping, screen triangles with facing, depth, reciprocal w and source face/triangle identity. No surface drawing, back-face culling, normals/lighting, rasterization, depth testing or shaded mode claim. Wireframe UI unchanged. See [contracts](viewport-2.05-d-1.md). Local validation pending.

## Phase 2.05.D.2 — CPU visibility rasterization

2.05.D.1 accepted 58/58 (corrected boundary fixture). Bounded single-sample triangle rasterization, integer subpixel top-left coverage, screen-linear normalized depth, stable tie resolution, visible node/face/source triangle provenance and checked work/size limits. No shading, color raster, UI mode, picking or GPU claim. See [contracts](viewport-2.05-d-2.md). Local validation pending.

## Phase 2.05.D.3 — Real flat shaded preview

2.05.D.2 accepted 52/52. Original two-sided face lighting, oriented transformed normals, opaque depth-resolved RGB, transparent background, real Default Shading and Shaded with capped CPU preview resolution and per-view cache. Wireframe retained, other sample modes not certified real. See [contracts](viewport-2.05-d-3.md). Local validation pending.

## Phase 2.05.D.4 — Depth-aware edges and selection outlines

2.05.D.3 accepted 77/77. Original polygon edge incidence, bounded one-pixel depth-aware line pass, stable overlap resolution, real Edged Faces and Hidden Line, visible selected-node boundary outline in surface modes. Discrete approximation at capped preview resolution; no exact reference parity or continuous hidden-line computation. See [contracts](viewport-2.05-d-4.md). Local validation pending.

## Phase 2.05.D.5 — Bounds proxies and additional real styles

2.05.D.4 accepted 96/96. Real Bounding Box draws the affine image of cached local bounds, Clay uses original uniform lit palette, Consistent Colors uses opaque unlit effective object color. All use existing camera and filters; surface modes use shared depth and outlines. No claim of exact reference appearance or artistic/Realistic rendering. See [contracts](viewport-2.05-d-5.md). Local validation pending.

## Phase 2.05.D.6 — Viewport consolidation

2.05.D.5 accepted 94/94. Optimized integer raster stepping, streamed projection and reuse of face evaluation, reduced transient allocations, bounded per-view line caches and release of absent viewport resources. Eight real modes retained. Opt-in native timing test; performance certification pending measured hardware results. See [contracts](viewport-2.05-d-6.md). Local validation pending.

## Phase 2.05.E.1 — Spatial ray queries

2.05.D.6 accepted 80/80. Independent finite Near/Far ray queries, AABB slabs, two-sided scaled triangle intersections, original node/face/triangle/vertex identity, world position and barycentrics, full affine transforms and bounded aggregate scan. No viewport click handling, selection mutation, BVH or exact reference picking claim. See [contracts](viewport-2.05-e-1.md). Local validation pending.

## Phase 2.05.E.2 — Real viewport point selection

2.05.E.1 accepted 60/60 at 479e98dcdc40. Plain primary click picks continuous nearest visible real geometry with shared camera, selection lock, eligibility and transactional scene history. Frozen/filtered surfaces occlude and block, hidden surfaces omitted. Background clears; repeated hits/misses preserve history. Explorer focus follows successful point selection. Existing navigation, sample source, overlays and double-click maximize retained. No real modifier clicks, region, edge/proxy picking or gizmo interaction yet. See [contracts](viewport-2.05-e-2.md). Accepted 97/97 at 7719550ae539.

## Phase 2.05.E.3 — Real viewport modifier point selection
2.05.E.2 accepted 97/97. Ctrl/Command adds; Alt/Option removes; plain click replaces; modified misses and redundant operations preserve history and focus. Shift and ambiguous combinations reserved. Existing occlusion, selection lock, filters, sample mode, and navigation retained. See [contracts](viewport-2.05-e-3.md). Accepted 67/67 at f583d4c30e0c.


## Phase 2.05.E.4 — Rectangular Window/Crossing selection
2.05.E.3 accepted 67/67 at f583d4c30e0c. Independent exact projected rectangle intersection for clipped surfaces and original edges; Window requires all original vertices within viewport and rectangle. Occluded eligible objects included. Real primary drag uses the existing rectangular and Window/Crossing controls; one atomic replace/add/remove batch at release. Other region types, transform gestures and exact reference behavior pending. See [contracts](viewport-2.05-e-4.md). Accepted 106/106 at ae020dc3552b.


## Phase 2.05.E.5 — Circular Window/Crossing selection
2.05.E.4 accepted 106/106. Exact screen-space disk containment and clipped triangle/edge intersection, shared eligibility and atomic region batch. Center at press origin, radial drag, endpoint clamped to initiating viewport, clipped paint. Rectangular region entry point retained. See [contracts](viewport-2.05-e-5.md). Accepted 113/113 at cda2c0bee76d.


## Phase 2.05.E.6 — Fence Window/Crossing selection
2.05.E.5 accepted 113/113. Independent bounded simple polygon validation, inclusive Crossing, concave Window checks original projected vertices and triangle/edge containment. Sequential primary clicks, close with double-click or first vertex, shared atomic batch and cancellation. See [contracts](viewport-2.05-e-6.md). Accepted 135/135 at 2eeed2a38b21.


## Phase 2.05.E.7 — Lasso Window/Crossing selection
2.05.E.6 accepted 135/135 including the E0597 iterator lifetime fix. Bounded logical-pixel freehand trace, multi-event sampling, implicit closure on primary release, fixed-tolerance simplification and shared simple polygon validation. Selection batch only on release; preserves prior regions, navigation, eligibility and history policy. See [contracts](viewport-2.05-e-7.md). Accepted 138/138 at e3609953fb95.


## Phase 2.05.E.8 — Paint Window/Crossing selection
2.05.E.7 accepted 138/138. Independent bounded continuous disk sweep with capsule intersection against clipped real triangles and edges, or common-center interval containment of all original projected vertices. Fixed seven-logical-pixel radius matches existing sample metric; configurable brush size and exact native reference parity remain pending. Stationary dab or open drag commits one selection batch on release. See [contracts](viewport-2.05-e-8.md). Accepted 141/141 at de60c6b8bb7c; block 2.05.E accepted 857/857.


## Phase 2.05.F.1 — Independent transform gizmo math
Block 2.05.E accepted 857/857. Validated right-handed reference frame and pivot, camera-plane logical-pixel sizing, frustum-clipped axes and sampled rotation rings, fully visible plane quads, uniform center and deterministic hit testing. Finite screen-ray axis/plane translation, principal signed rotation and positive axis/uniform scale ratios. No real UI integration or scene mutation yet. See [contracts](viewport-2.05-f-1.md). Accepted 63/63 at b95d368d9087.


## Phase 2.05.F.2 — Real single-object Move Gizmo
2.05.F.1 accepted 63/63. Real world-axis and plane translation on eligible single geometry selection, parent inverse conversion, colored projected handles, hover/drag highlight and detached scene rendering with cache isolation. Only a valid changed release commits the numeric Move history key once. Selection lock preserves membership without preventing movement. Press on a handle claims the unmodified gesture; off-handle and modifier gestures retain existing region behavior. See [contracts](viewport-2.05-f-2.md). Accepted 140/140 at b7cea93651d1 (includes Clippy borrow correction).


## Phase 2.05.F.3 — Real single-object Rotate Gizmo
2.05.F.2 accepted 140/140. Projected colored world rings, stable handle capture, multi-sample signed angle accumulation and shallow-angle tangent fallback, angle readout, immutable baseline quaternion and detached hierarchy preview. Proper similarity parent basis required for exact world rotation with unchanged local scale; nonuniform/sheared, singular or reflected parent bases rejected. Full-turn orientation no-ops preserve history; valid changed release commits one Rotate transaction. See [contracts](viewport-2.05-f-3.md). Accepted 156/156 at 4993c687d6bc.


## Phase 2.05.F.4 — Real single-object Scale Gizmo
2.05.F.3 accepted 156/156. Uniform center, compatible world axis/plane scale and compensated volume-preserving Squash. Positive bounded factors, immutable baseline TRS, unsupported handles filtered from rendering/picking, percentage readout and clipped stretched gizmo feedback. Detached hierarchy preview and one Scale transaction on changed release. See [contracts](viewport-2.05-f-4.md). Accepted 198/198 at ec08c14743d9.


## Phase 2.05.F.5 — Real transform axis/plane constraints
2.05.F.4 accepted 198/198. Active real viewport axis controls reuse the existing validated per-viewport settings and configuration dialog. F5–F7 select X/Y/Z; F8 cycles XY/YZ/XZ. Explicit gizmo use updates the restriction; plain direct dragging of the selected visible surface uses a compatible explicit constraint. Planar rotation maps to the normal axis, not compound two-axis rotation. XYZ retains existing off-handle region selection. No selection membership change or history until a changed transform release. See [contracts](viewport-2.05-f-5.md). Accepted 148/148 at 7ef892865752.


## Phase 2.05.F.6 — Real reference coordinate systems
2.05.F.5 accepted 148/148. Toolbar modes resolve real reference orientations, including camera basis, composed hierarchical rotations, independent canonical Euler gimbal normals and planar grid/working angles. Pick uses a single session node identity without changing selection. Reference frame is frozen on press; scale compatibility is checked in the selected orthonormal frame. See [contracts](viewport-2.05-f-6.md). Accepted 176/176 at fdd708767fd6 (includes Clippy assignment-spacing correction).


## Phase 2.05.F.7.A — Real transform centers and working-pivot position
2.05.F.6 accepted 176/176. Three center modes for a single eligible object; off-center rotation and scale compensate local translation through the parent inverse, preserve the captured center and share one transactional history entry. Working Pivot has persisted scene-unit XYZ position and projected marker. Local and Gimbal Rotate preserve local pivot; Move is independent of center choice. Independent object-pivot editing and full 3D working/grid orientation and placement remain pending. See [contracts](viewport-2.05-f-7-a.md). Accepted 134/134 at afa7bf3d0ecd.


## Phase 2.05.F.7.B.1 — Independent pivot, geometry and child frames
2.05.F.7.A accepted 134/134. Nodes retain their TRS pivot and add affine geometry and child-link offsets initialized to identity. Transactional PivotOnly and ObjectOnly scene edits preserve the appropriate matrices; renderer, point/region picking, fit bounds, selection center and gizmo parent conversion use the appropriate matrix. Center to Object is the first connected Hierarchy > Pivot action. Interactive special modes and other alignment/reset actions remain pending. See [contracts](viewport-2.05-f-7-b-1.md). Accepted 86/86 at 620a939b6e5e (includes geometry-visibility test correction).


## Phase 2.05.F.7.B.2 — Interactive independent pivots
2.05.F.7.B.1 accepted 86/86. Hierarchy Pivot/Object/Hierarchy Only modes share real gizmo projection and transactional history. Pivot-only Move/Rotate preserve geometry and descendants; object-only Move/Rotate/Scale preserve pivot and descendants; hierarchy-only Rotate/Scale alter descendant positions without changing their linear frames. Center/Align/Reset are available for compatible single geometry targets. See [contracts](viewport-2.05-f-7-b-2.md). Accepted 157/157 at 1df4af58c525.

## Phase 2.05.F.8.A — Multi-selection world Move engine
F.7.B.2 accepted 157/157. Detached world translation of eligible selected geometry roots, with hierarchy deduplication, compensated parent conversion and atomic Move history. Viewport integration and multi-selection Rotate/Scale remain pending. See [contracts](viewport-2.05-f-8-a.md). Accepted 5/5 specific tests, full workspace validation and 34/34 manual checks at 4e36b116156c.

## Phase 2.05.F.8.B — Multi-selection viewport Move
Common reference frame, world bounds midpoint, gizmo axes/planes and constrained direct selected-surface dragging. One detached scene preview shared by all real viewports and one grouped release. Multi-selection Local/Parent/Gimbal and Rotate/Scale are intentionally unavailable. See [contracts](viewport-2.05-f-8-b.md). Accepted 3/3 new tests, 5/5 regression tests, full workspace validation and 115/115 manual checks at 8f8c8d064fcf.

## Phase 2.05.F.8.C — Multi-selection Rotate
Common reference rings and three center policies; selected forest rotates exactly once, with proper similarity effective parents, detached previews and grouped history. Local/Parent/Gimbal and Scale remain pending. See [contracts](viewport-2.05-f-8-c.md). Accepted 5/5 new tests, 8/8 regression tests, full workspace validation and 153/153 manual checks at a6ffb216b468.

## Phase 2.05.F.8.D — Multi-selection Scale and Squash
Common reference factors and three center policies; selected forest scales once, with intersected compatible handles, detached previews and grouped history. Local/Parent/Gimbal remain pending. See [contracts](viewport-2.05-f-8-d.md). Accepted 7/7 new tests, 13/13 regression tests, full workspace validation and 208/208 manual checks at d1bc96b6e2f8.

## Phase 2.05.F.8.E.1 — Compatible Parent, Local and Gimbal frames
Shared gizmo only after agreement of signed labeled axes across independent roots. Local and Gimbal Rotate use individual pivots; Parent/Gimbal Move and Scale use parent orientation. Coordinate Center for Parent and Gimbal Scale requires coincident parent origins. Mixed axes and distinct origins remain pending E.2. See [contracts](viewport-2.05-f-8-e-1.md). Accepted 5/5 new tests, 20/20 regression tests, full workspace validation and 177/177 manual checks at f4f4d6721f8b.

## Phase 2.05.F.8.E.2.A — Heterogeneous root-transform engine
Typed homogeneous-kind operation batch, exactly one request per independent selected root, evaluated against the original scene and committed atomically. Individual world axes, displacements, factors and centers can differ. The established shared-frame methods reuse the same root solvers. Viewport resolution, gesture routing and individual gizmos remain pending E.2.B. See [contracts](viewport-2.05-f-8-e-2-a.md). Accepted 6/6 new tests, 25/25 regression tests, full workspace validation and 77/77 manual checks at 2ad606976808.

## Phase 2.05.F.8.E.2.B — Heterogeneous viewport references
Root-wise Parent/Local/Gimbal frames and centers, nearest projected handle capture, selected-descendant direct-drag routing, shared gesture parameters in each frozen basis, all-root scale compatibility, one detached batch and grouped release. Real Local and Gimbal Rotate lock the center selector. Coincident references retain the previous shared-gizmo behavior. See [contracts](viewport-2.05-f-8-e-2-b.md). Accepted 7/7 new tests, 31/31 regression tests, full workspace validation and 230/230 manual checks at 841b9d413fff.

## Phase 2.05.F.8 — Consolidation audit
Seven implementation subphases accepted (994 manual checks; repeated regression runs not counted as new tests). Consolidation removes repeated adjacency construction and descendant ancestor walks in transform preview validation; precomputes each heterogeneous scale basis once per compatibility intersection; rejects stale captured frames at render time. Five new audit tests cover 128 roots and descendants, pivot compensation, descendant overflow and atomic rollback, offscreen compatibility, and stale release. See [audit](viewport-2.05-f-8-audit.md). Accepted 5/5 new tests, 38/38 regression tests, full workspace validation and 109/109 manual checks at 1868f3fab57c; F.8 totals 43 new tests and 1,103 manual checks. Native 3ds Max behavioral differences and deferred certification remain explicit; F.8 acceptance does not imply full product parity.

## Phase 2.05.F.9.A — Independent reference preferences and Constant
Three tool slots (Move, Rotate, Scale), each with reference and requested center; Constant shares both. The transactional General preferences control is persisted per workspace; a validated optional eight-field suffix extends the original seven-field toolbar record. Legacy records seed all three slots from the visible values without forcing a rewrite. Scale variants share a slot; selection modes keep the last slot. Local/Gimbal Rotate center locking and Working Pivot overrides remain effective without redefining stored reference choices. Native parity for toggling Constant off is not certified; MaxCraft seeds all slots with the shared values on transition. Selection-count-specific defaults/memory (F.9.B) and Pick object history (F.9.C) remain pending. See [contracts](viewport-2.05-f-9-a.md). Accepted 6/6 new tests, 47/47 regression tests, complete workspace checks and 175/175 manual checks at 10ed7be18663.

## Phase 2.05.F.9.B — Selection-count center memory
Separate requested-center banks for single and multiple selections per Move/Rotate/Scale. Fresh defaults are Pivot Point Center (single) and Selection Center (multiple); Constant shares one center across tools and both count classes. Empty selection retains the last nonempty class. Local/Gimbal Rotate effective-pivot locking remains independent of requested-center memory. Workspace persistence supports old 7- and 15-field records and an optional four-field suffix (19 total). Legacy non-Constant values seed single-object centers; multiple centers start at Selection Center. Active real selection and sample slot counts drive the toolbar, and inactive sample views read their own count without mutating the bank. Six new tests. See [contracts](viewport-2.05-f-9-b.md). Accepted 6/6 new tests, 53/53 regression tests, complete workspace checks and 205/205 manual checks at 2f64f022b1d7. Native parity of switching Constant off and cross-session defaults remains unverified.

## Phase 2.05.F.9.C — Recent Pick references
Four most recently chosen distinct object identities, live names, direct recall, same-name disambiguation, missing-node protection, independent tool/workspace Pick identity slots and Constant synchronization. Deleted identities remain within the bounded history but are not shown until restored; no world fallback. Adapter session identity prevents cross-document ID aliasing. Workspace preferences persist only the existing Pick index, never node IDs. Eight new UI tests and the prior viewport picking test extended. See [contracts](viewport-2.05-f-9-c.md). Accepted 8/8 new tests, 60/60 regression tests, complete workspace checks and 209/209 manual checks at eaeff96bcd89 (format-only correction after b4e38af6a7ab). Native H Pick Object dialog, XRef references and exact native MRU/deletion policy remain pending; visual/multiplatform certification deferred.

## Phase 2.05.F.9.D.1 — Three-dimensional Grid and Working frames
Real world poses with XYZ position and Euler XYZ rotation; migrated planar Z and working world position, bounded numeric editing, transformed user-grid planes and their spacing in real viewports, coordinate centers and orientation in the existing real transform solvers, and alignment to one selected object's world pivot. Six tests added. See [contracts](viewport-2.05-f-9-d-1.md). Accepted 6/6 new tests, 75/75 regression tests, complete workspace checks and 198/198 manual checks at 44130c42f9e3 (lint-only correction after 143330560f5b). Interactive working-pivot editing, surface alignment, native grid scene objects, construction-plane creation and real grid snapping, override presentation and certification remain outstanding.

## Phase 2.05.F.9.D.2.A — Interactive Working Pivot Move and Rotate
Separate transient edit state with independent Local/World reference memories, projected axis/plane and ring gestures, detached 3D pose candidate, physical release commit, cancellation, read-only numeric feedback and per-workspace pose persistence. The normal object toolbar, selection and scene history remain unchanged by the edit. Eight new UI tests. See [contracts](viewport-2.05-f-9-d-2-a.md). Local validation pending. Additional native edit reference systems, placement and surface/component alignment, Pin Working Pivot, native caddy and exact toolbar presentation remain outstanding.
