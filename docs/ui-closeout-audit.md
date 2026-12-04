# Phase 1.14.AC — UI closeout audit (2026-12-04)

Audited immutable baseline: 8d2d19739915ade4d82d2eb955e009b923ba9a58. Static review of tree, Cargo manifest, menus, customization, workspace, explorers, ribbon, command panels, settings/editor modules and relevant historical feature documents; not an exhaustive line-by-line code audit. User reported 55/55 AB checks and running total 1050 manual checks. This is reported acceptance, not independent test execution or a parity percentage. Historical inventory docs retain original pending labels; later increments supersede earlier functionality descriptions.

## Measured inventory
13 static menu families, 350 A("...") occurrences, 333 distinct action labels, 39 M("...") submenu occurrences in menus.rs before tests; excludes dynamically generated menus and does not count supported commands. 1327 Spanish TSV rows, 1327 unique keys, zero empty second fields. This is not a full localization coverage scan. 16 configurable shortcut slots (customization.rs). Root application plus UI/theme/i18n crates; zero of 13 planned engine/service libraries. No workflow files in audited tree.

## Reference-area matrix
| Area | Source evidence | Remaining UI / engine boundary |
|---|---|---|
| Account | No Autodesk service | Excluded; own account only if required |
| Workspaces | Named profiles, docking, persisted layouts | Dedicated selector, broader docking and reference comparison |
| Menu bar | Static catalog, dynamic state, search | Stable context IDs, exhaustive paths, actual menu editor |
| Toolbar | Main toolbar and flyouts | Dockable/secondary/custom toolbars |
| Ribbon | Five tabs, contextual sample topology | Broader context, customization, actual geometry |
| Scene Explorer | Hierarchy/layers, search/category reset, sample visibility | Actual table columns, sorting, independent explorer instances; real scene data |
| Viewport layouts | Eight arrangements, splitters, profiles | Reference comparison and independent layout tabs |
| Command panel | Six tabs; 23 primitive, 8 spline, 12 compound, 11 light/camera, 21 utility sample forms | TextPlus, particle/patch/NURBS catalogs and remaining rollouts; avoid fake engine operations |
| Viewports | Original projections, selection, grid/pivot, styles, background, adaptive menu ink | Real 3D cameras, GPU, picking, shading |
| Mini Listener | Separate script editor/listener drafts | Compact bottom surface; no execution until scripting engine |
| Status/prompt | Single status message | Separate contextual prompt and status, mini curve access |
| Isolate/Selection Lock | Sample isolate action | Dedicated bottom controls; selection lock for sample state, later scene |
| Coordinates | Numeric XYZ draft and separate sample Type-In | Explicit context/absolute-relative controls; true transforms later |
| Time | Range, rates, loop, speed, real time, formats, active-only timestamps | Real keyframes, controllers, subframes, actual render suppression |
| Navigation | Sample poses, history, cube, wheel | True camera/frustum navigation |
| Projects | File > Project catalog | Dedicated toolbar, project dialog drafts; actual filesystem work later |

## Proposed remaining UI work (ordered, not exhaustive)
- AD: compact Mini Listener, separate prompt/status, explicit no-execution state, focus/shortcut checks.
- AE: dedicated isolate and selection lock controls with existing sample semantics; coordinate/status integration and mini curve editor access.
- AF: Projects toolbar and project settings surface; no fabricated filesystem operations.
- AG: Explorer column/table, sorting, selection and filter improvements.
- AH: dedicated workspace selector, secondary toolbar and docking/customization inventory.
- AI: stable command identities and coverage, menu/quad editors, contextual commands and shortcuts.
- AJ: remaining Create/Modify/Hierarchy/Motion/Display/Utilities and Ribbon UI catalog, prioritize useful controls and defer engine-dependent behavior explicitly.
- AK: file/render/material/graph/scripting dialog inventory and UI-only closeout, including remaining catalog gaps.
- AL: locale persistence and coverage, keyboard/focus, small-window/DPI, themes, visual reference and native/web target audit. Reorder or split after evidence; no claim that these nine blocks exhaust factory functionality.
- Phase 2 entry gate: document each unresolved UI gap, classify deferred engine-dependent behavior, verify local build/test/clippy, target builds and reference comparison where available. Do not equate manual check count with factory parity.

## Engine sequence
Use existing architecture.md contracts: core first, scene and geometry next, modifiers and viewport, materials/render, animation, simulation, interchange, scripting, platform and automation according to dependency requirements. Introduce platform interfaces when needed, not placeholder crates. No real scene persistence, mesh evaluation, renderer, animation, physics or script runtime today.

## Verification limitations
No Cargo commands, native runs, target builds, screenshot measurements or automated tests executed in this audit. Actual Autodesk 2027 matched reference captures unavailable; official help warns some illustrations depict older versions. No pixel parity claim. No source code, dependencies, storage format or workflows changed.

## Reference sources checked
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/GUID-F8326C68-F2F9-47F7-AC1D-BA41D7825C7C.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-A62CEC88-5390-4CAF-97BB-C7D07EBC6F65.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Manage-Scenes/files/GUID-2569461E-C859-4D54-BAFF-C8BD078B53AC.htm
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/toolbars/GUID-D60DB151-D25D-498D-AF02-410D4237A140.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-3A803F43-6F87-40FB-97CA-33844078AF9A.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Basics/files/GUID-A73E1B09-7BFE-4A22-8153-1D3F2237B8E9.htm
