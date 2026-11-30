# Integrated UI audit — 1.14.A (2026-11-30)

Audited immutable source: 703dcb8b56ba65738d5530ded21fbcebc51eba86. Scope: static source and official documentation review; no new native run, screenshot measurement, or engine implementation. User explicitly confirmed A–G visual refinement checklists on macOS (5+6+6+6+7+8+10 = 48 checks). These are user acceptance of the tested behaviors, not independently executed automated tests or measured factory parity. The current gate remains OPEN.

## Static inventory

| Item | Count / state |
|---|---|
| Top-level menu families | 13 |
| Distinct static menu action labels | 291 |
| Static menu action labels with icon lookup | 67/291, before checked-state suppression |
| Original vector designs | 101 |
| Main toolbar icon tools / flyout groups | 32 / 8 |
| Command panel tabs / creation categories | 6 / 7 |
| Standard primitive labels / editable parameter forms | 11 / 7 |
| Ribbon tabs / presentation modes | 5 / 4 |
| Preview viewpoints / navigation buttons | 4 / 8 |
| Settings/editor kinds / window identities | 15 / 16 |
| Customizable hotkey assignments | 9 |
| Interface zoom choices | 5 |
| Runtime languages / Spanish catalog entries | 2 / 912 |
| UI source test annotations | 62 (not execution results) |
| Workspace engine crates | 0 |

Count excludes dynamic UI actions from static menu count, and counts identities rather than open concurrent windows. A label can describe different commands in different contexts; it is not a formal unique command ID. The Spanish TSV has 912 distinct nonempty records and no duplicate keys. Static scan across all 22 UI implementation modules found no absent catalog entries for literal locale.text("…") / self.locale.text("…") calls or static menu action/submenu keys. Dynamic keys, raw UI text, title localization, language quality, non-Latin/RTL and locale persistence still need separate verification. Main and browser title localization remains pending.

## Reference comparison

Official 2027 overview documents the principal interface areas; its own warning notes that some illustrations may depict older releases. Consequently these sources establish feature inventory, not pixel measurement.

| Area | MaxCraft source evidence | Gap and classification |
|---|---|---|
| Account menu | No account menu | Autodesk licensing/account service deliberately excluded; independent product account only if required |
| Workspaces | docking.rs, layout_storage.rs: four edges, float, group, lock, one saved snapshot, layout v3 | Missing named profiles, active profile selector, manager and profile-specific defaults; UI priority |
| Menus | menus.rs, menu_ui.rs: nested catalog, checked states, shortcuts, icons | Alternate menu system, menu scrolling, floating menus, access keys, tooltips and exhaustive catalog pending |
| Main toolbar | main_toolbar.rs: 32 icon tools, 8 flyouts, horizontal scroll | Secondary toolbars, modular docking, context display menu and complete inventory pending |
| Ribbon | ribbon.rs: five tabs, four modes, empty-scene context | Selected-object catalog and custom docking incomplete; selected context needs scene |
| Scene Explorer | scene_explorer.rs: filters, search text, hierarchy/layer mode, empty columns | Real rows, frozen property, editing, scene queries and custom columns depend on scene data; menu presentation can be expanded independently |
| Viewport layouts | Four/single switch in scene_explorer.rs, fixed grid in workspace.rs | Independent layout tabs, presets, two/three/asymmetric arrangements and draggable dividers missing; UI priority |
| Command panel | create_panel.rs, command_panels.rs: six tabs, seven parameter forms | Additional parameter forms, selected-object rollouts and modifiers incomplete; no geometry operation |
| Viewports | viewport_preview.rs, viewport_controls.rs: drawn grids, labels, three-face orientation pictogram | Real cameras, picking, render modes and 3D navigation pending engine; additional viewpoint UI can be expanded |
| Mini Listener | script_editors.rs has standalone listener drafts; no bottom mini listener | UI surface missing; execution belongs to scripting engine |
| Status/prompt | status text in workspace.rs | separate prompt and richer context presentation pending; scene-derived status engine-dependent |
| Isolate/Selection Lock | no dedicated status toggles | UI controls missing, actual operation requires selection engine; distinguish from Lock UI Layout |
| Coordinates | editable XYZ draft in workspace.rs | No transform binding or absolute/relative scene data |
| Time | timeline.rs and preview counter | No keyframes or real animation; settings drafts not wired to engine |
| Navigation | eight buttons, maximization and local preview state | Navigation requests do not implement camera operations |
| Projects toolbar | File > Project catalog only | Dedicated toolbar and project dialogs missing; actual filesystem work belongs to platform/interchange |
| Quad menu | quad_menu.rs: empty-scene groups and modifier variants | Full four-quadrant context, cascading groups and customization incomplete |
| Dialogs/editors | settings_dialogs.rs: 15 kinds/16 IDs, independent windows, fixed footer; material and script drafts | Remaining dialogs, actual scene, rendering, scripting, graph and file functionality pending |
| Theme and DPI | theme crate: central palette, type, metrics, state, scale and dialog bounds | Measured factory reference, full accessibility, GPU and physical DPI validation pending |

## Prioritized UI closeout plan (proposal)

1. 1.14.B — named workspace selector and management, profile persistence with backward-compatible v3 migration; protect the confirmed docking behavior.
2. 1.14.C — independent viewport layout selector, layout presets and dividers; preserve preview-only semantics.
3. 1.14.D — remaining status controls, compact listener surface, prompt, and project/secondary toolbar surfaces; use explicit pending/disabled states for engine-dependent operations.
4. 1.14.E — complete the reference menu/dialog/toolbar/quad inventory and close remaining UI-only gaps; formalize stable command identities and coverage. Do not copy proprietary artwork.
5. 1.14.F — final cross-platform/visual and localization audit, record actual baseline captures and remaining engine-dependent exceptions. Mark exact parity as unverified until matched legal reference captures and explicit acceptance.

This is an implementation proposal, not a claim that the listed blocks exhaust all reference differences. Do not advance to engines as if UI parity were complete. Object-dependent controls can be implemented with real engine data later rather than fake scene objects.

## Platform and architecture gate

Current Cargo workspace: root app plus UI, theme and i18n. The planned thirteen engine/service crates in architecture.md are not present. UI holds preview/draft state. Phase 2 should start with real core IDs/commands/math and headless tests, then scene/geometry; no empty placeholder libraries. No engine depends on UI or translations.

User's Mac acceptance establishes the reported checks on that machine only. Full cargo fmt/check/test/Clippy, target builds, universal packaging, Windows/Linux physical validation, browser execution, measured factory comparison and font packaging notices are not certified by this audit. Preserve Cargo.lock, do not add workflows, do not force-push. No files outside documentation changed by this increment.

## Verified public references

- Interface overview (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/GUID-F8326C68-F2F9-47F7-AC1D-BA41D7825C7C.html
- Workspaces (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-CC462067-0788-4EB2-ACE9-D3897085E5F3.html
- Menu bar (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-90D08333-ADB3-4E8C-9579-1A0A71985604.html
- Toolbars (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-C2BA500F-1289-41B9-9C53-404E0A0C4909.html
- Main toolbar (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/toolbars/GUID-D60DB151-D25D-498D-AF02-410D4237A140.html
- Command panel (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-E3CB809D-94ED-4C30-892B-1D12B8721EA5.html
- Scene Explorer (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Manage-Scenes/files/GUID-2569461E-C859-4D54-BAFF-C8BD078B53AC.htm
- Viewport Layouts (2026 supplementary source, 2027 English crossbook link could not be retrieved): https://help.autodesk.com/cloudhelp/2026/ENU/3DSMax-Customizing/files/GUID-6640623A-4931-4C09-81CB-C798D1396B94.htm
- Viewport configuration (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/viewing_and_navigating_3d_space/GUID-B39C0590-058C-4E59-B03D-AEC52DE830AB.html
- Projects toolbar (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/toolbars/GUID-FE3BF712-DE69-4E5C-9B36-1C2D5BFFAE14.html
- Mini Listener (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/status_bar_controls/GUID-628797AF-5233-4007-AAD7-8CDB8A6A930E.html
- Isolate selection (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/status_bar_controls/GUID-DFA0A6EB-0062-44CA-A578-EBDE1FCA0F5C.html
- Selection lock (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/status_bar_controls/GUID-AF0D75B5-4CD4-463F-8B53-5DD486D3D8E0.html
- Quad menu (2027): https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-3A803F43-6F87-40FB-97CA-33844078AF9A.html
- Typography sources in typography-inventory.md were reopened: the 2010 historical update describes Tahoma; the 2027 SDK lists font APIs including legacy 8/6-point descriptions. Neither proves exact typography across the modern factory UI. No token change justified without measurement.
