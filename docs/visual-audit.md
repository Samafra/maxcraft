# Visual audit — 2026-11-29

## Baseline and validation

- Source baseline: 8e134affb072980f6abcb7bc01183280c9b24ec9.
- User reported successful local cargo check, test and strict Clippy.
- User supplied a 2048 × 1168 PNG showing MaxCraft running on their Mac. Perspective viewport maximized, English UI, empty scene.
- Screenshot confirms window and UI rendering on user's Mac. It is not a four-viewport reference or an independent test of every interaction.
- No user screenshot is published to this public repository.
- Rustfmt, universal, Windows, Linux and WASM builds remain unverified.

## Observed rendered colors (MaxCraft only)

| Region | Sample RGB hex | Source token |
|---|---|---|
| Panel and menu background | #373737 | PANEL |
| Perspective background | #2A2A2A | VIEW_PERSPECTIVE |
| Track background | #242424 | TRACK_BACKGROUND |
| Active border, dominant sample | #DDB939 | ACTIVE_BORDER (#DCB846 before rendering) |

Sampled flat regions or dominant pixels in the supplied PNG; output colors can differ from source tokens. The window appeared inactive in the capture. Capture DPI and reference display color profile are not established. These are not Autodesk color measurements.

## Reference sources

- [3ds Max 2027 interface overview](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/GUID-F8326C68-F2F9-47F7-AC1D-BA41D7825C7C.html)
- [Main toolbar](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/toolbars/GUID-D60DB151-D25D-498D-AF02-410D4237A140.html)
- [Command panel](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-E3CB809D-94ED-4C30-892B-1D12B8721EA5.html)
- [2027 viewport grid and display changes](https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-What-s-New/files/GUID-5ADB2162-8023-4DE4-9827-74A37D24F933.htm)
- [Configuring viewports](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/viewing_and_navigating_3d_space/GUID-B39C0590-058C-4E59-B03D-AEC52DE830AB.html)

Autodesk warns that help illustrations may depict older releases. Use the overview illustration for arrangement, not as proof of exact 2027 color values. 2027 documentation describes solid default viewport background and colored grid axes. Do not infer exact palette, font or DPI from a scaled illustration.

## Findings and acceptance backlog

| Area | Observed MaxCraft | Required work |
|---|---|---|
| Main toolbar | Text labels and ribbon checkbox | Original licensed icon artwork, compact controls, flyouts, overflow and docking |
| Top area | No workspace selector visible | Workspace selector, missing documented UI regions and appropriate account-independent equivalents |
| Command panel | Text tabs wrap, primitive list looks flat | Six compact tabs, category controls, selector, two-column buttons, rollouts and color control |
| Scene Explorer | Empty name/type area and text layout buttons | Explorer controls, tree, filters and viewport layout strip |
| Viewport | Maximized perspective, 2D horizon grid, simple two-axis marker | Finite projected grid preview, axes, orientation cube equivalent, label menus, splitters; engine deferred |
| Time controls | Generic short slider and clipped endpoint labels | Full-width time slider, track bar, readable endpoints, status/prompt, coordinate and playback/navigation groups |
| Visual tokens | Provisional gray palette and egui defaults | Matched native-resolution reference captures, licensed typography and measured dimensions |

## Gate

Next capture: active MaxCraft window, four viewports, English and same window size. Obtain an unscaled 3ds Max 2027 default-workspace capture if available; record resolution, scaling and theme. Reference screenshots need not be committed. Compare equivalent UI states and separately record intentional licensed substitutions and operating-system window decorations. Until then exact palette, typography and dimensions are unverified. Source-level structural changes may use the documented layout but must be described as provisional. No engine work in this phase. No Actions.

## Four-view baseline and public-reference policy

The user provided a second active-window capture (2048 × 1163), confirming the four-view layout, and reported no access to 3ds Max. Use official public documentation and version-labelled public reference images instead; don't block structural UI work on the user's access. Never infer exact 2027 palette/font metrics from an older or rescaled image. The user image is not committed.

### First visual refinement (pending local tests)

- Finite perspective grid preview replaces the horizon grid; orthographic major/minor grids and colored axes. Correct X/Y, X/Z and Y/Z view-axis labels, with a three-axis perspective marker. These are 2D drawings, not a renderer.
- Active border changes to red when Auto Key or Set Key is toggled, matching documented state behavior. Alt+W and G shortcuts operate on existing UI state (grid toggle remains global in this prototype, not per viewport).
- Primitive buttons have rectangular backgrounds and fixed minimum sizes. Timeline endpoint labels receive padding.
- Existing provisional palette and font are preserved except for new provisional axis/major-grid/key-state colors. Full toolbar, tabs, viewport menus, cube, splitters, docking and exact visual audit remain pending.
- Reference: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/viewing_and_navigating_3d_space/GUID-B39C0590-058C-4E59-B03D-AEC52DE830AB.html and https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-What-s-New/files/GUID-5ADB2162-8023-4DE4-9827-74A37D24F933.htm

## Toolbar and command panel refinement

Third user capture (2048 × 1166) confirms native display of four views, finite perspective grid, colored axes, primitive buttons and complete track endpoints. It does not independently verify compilation/tests or shortcut behavior. Screenshot not committed.

Pending local validation: original vector pictograms for 15 existing toolbar actions, six panel tabs, seven categories and ribbon toggle; localized tooltips and accessible labels; toolbar horizontal scrolling, selection filter and reference-coordinate dropdowns, geometry subcategory selector and object color swatch. Selectors change prototype UI state only; underlying scene operations remain pending. Main Toolbar visibility toggle now works. Metrics and icon designs are provisional and no Autodesk assets are included. Full factory toolbar inventory, flyouts, docking, exact colors and typography remain pending.

References: official [2027 Main Toolbar](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/toolbars/GUID-D60DB151-D25D-498D-AF02-410D4237A140.html), [Command Panel](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-E3CB809D-94ED-4C30-892B-1D12B8721EA5.html), and [Reference Coordinate System](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/moving_rotating_and_scaling_objects/transform_coordinates_and_coordinate_center/GUID-0F3E2822-9296-42E5-A572-B600884B07E3.html).

## Layout regression — pointer-only viewport shrink

User observed central viewports progressively shrinking without clicks after the toolbar update. Screenshot shows clipped object color control and widened Command Panel. Likely cause: child width feedback into egui's persistent side-panel measurement, especially the Name and Color row's fixed reservation being less than the actual swatch plus spacing. This is a hypothesis pending local reproduction and retest, not a verified root cause.

Fix: allocate the color swatch before the remaining text field; constrain primitive button and selector widths; use bounded resizable side panels and a two-axis command scroll area with an explicit content width; use columns for explorer labels. Added a headless egui regression test simulating 80 pointer-only frames at two window sizes in both locales. No changes to grid, icon art, engine or palette. Rust checks and native reproduction pending. No Actions.

## Follow-up — compact Name and Color row

The next user screenshot shows four visible viewports and a large vertical gap in Name and Color, with the swatch near the edge. A static screenshot cannot establish pointer stability, but it confirms a row layout regression. The right-to-left layout was allowed to consume the remaining scroll-area height and center its contents. Replace it with a natural-height horizontal row, reserve explicit swatch width, spacing and text padding, and retain the existing side-panel bounds. Add a headless test for row width and height across four widths, two locales and a long object name; retain the pointer-motion regression test. Local Rust and native GUI checks pending. No Actions.

## Pointer regression accepted and viewport control phase

The user confirmed manual side-panel resizing and that pointer movement without clicks no longer reduces the viewport area. The latest screenshot shows a compact Name and Color row and fully visible swatch. Native interaction acceptance is limited to those checks; no screenshot is committed.

New source changes, pending local validation: independent UI state for each viewport, active-view grid toggle, four clickable label menus, original three-face orientation cube with show/hide/active/all choices and saved home orientation, and compact bottom navigation controls. Top, Front, Left and Perspective are implemented as static grid preview selections; other POVs, shading/preset effects and scene navigation are pending. The cube is not a full rotating 3D camera control. All new visual tokens are provisional. The detached overlay does not intentionally change parent layout. Existing layout regression tests retained and new state, face hit test and localization tests added. No Actions.

References: [General menu](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/viewing_and_navigating_3d_space/viewport_menus/GUID-6C424DA3-B0AA-406A-9DD5-D111CB680366.html), [Viewport menus](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/viewing_and_navigating_3d_space/GUID-BE30312F-5765-4BE1-9890-8CD5CAA4EFE5.html), [Viewport navigation](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/viewing_and_navigating_3d_space/GUID-010B3CF4-0D7E-4886-8C65-BF332313D423.html).

## Scene Explorer and time controls

User screenshot confirms visible orientation cube, viewport labels, navigation icons and compact Name and Color row. Navigation icons are on the lower left rather than intended right. Pointer stability for this increment is not independently confirmed by the still image.

New source changes: bounded right-aligned bottom control row; full-width clickable/drag time slider and track ruler with current frame marker; preview-only playback and frame controls; separate empty-scene explorer module with hierarchy/layer display preference, search and category toggles, and compact layout icons. No objects, actual filtering, animation curves, real scene playback or time configuration dialog implemented. Preview playback uses a nominal 30 fps UI counter. New controls use original icons and English/Spanish labels; styling remains provisional. Existing layout tests retained. New scrub and counter unit tests added. No Actions; local compilation and interaction checks pending.

References: [Scene Explorer](https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Manage-Scenes/files/GUID-2569461E-C859-4D54-BAFF-C8BD078B53AC.htm), [Scene Explorer Toolbars](https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Manage-Scenes/files/GUID-12DA4CA4-95D4-4B06-8AFC-B3F3E9AD55D1.htm), [Animation and Time Controls](https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Animation/files/GUID-818205DD-D58A-495E-BD0C-DC69BDE8DAC2.html), [Status Bar Controls](https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-A62CEC88-5390-4CAF-97BB-C7D07EBC6F65.html).

## Main Toolbar expansion

The latest user capture shows the explorer, full-width slider, track ruler and right-aligned navigation. Still image only; no new interaction or Rust test results reported. New UI increment follows the control order listed in the official 2027 Main Toolbar documentation. Adds original icon paths, toggles and eight explicit dropdowns for tool variants; S and A change snap UI settings. Right-click on transform/snap buttons reports pending dialogs. Scene Explorer and Layer Explorer reuse the existing empty explorer. Named-selection entry is UI only, not saved selection data. Material, graph and render commands remain pending. Dropdown arrows substitute for press-and-hold flyouts for now; icon variants, tool docking, exact metrics and scene functionality remain pending. No GitHub Actions. Local tests and native verification pending.
Reference: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/toolbars/GUID-D60DB151-D25D-498D-AF02-410D4237A140.html

## Main menu inventory increment 1

User capture shows expanded toolbar, four visible viewports and bottom navigation. Flyout glyph appears as a square and rightmost toolbar controls extend beyond the visible region. New code uses a painted triangle and always-visible horizontal scroll bar; exact overflow behavior pending native validation. Expanded File, Edit, Create, Modifiers and Animation menu catalogs with Spanish labels. See [menu inventory](menu-inventory.md) for sources, counts and remaining gaps. Existing engine operations remain pending. No Actions.

## Remaining menu families increment

Latest user capture shows painted flyout arrows and pending Inherit Container status; rightmost toolbar entries are still outside the visible width. Scroll access not confirmed by still image. Expanded eight menu families, synchronized snap/window-crossing UI state and exposed selected state in menus. No palette or layout changes; previous regression tests retained. See menu-inventory.md for evidence and limitations. No Actions; local Rust checks pending.

## Menu presentation and command search

The latest user screenshot shows the existing workspace without visible menu popups. Added original menu icon rendering, checkmarks, initial empty-scene disabled states, shortcut labels and global command search. No new engine, palette replacement or dependencies. Search and menu presentation require local tests and visual verification. See menu-inventory.md. No Actions.

## Contextual quad menus

User capture confirms search result presentation for Box, Chamfer Box and FFD Box. Replaced the five-item viewport context menu with a detached foreground menu, two right groups for the empty scene. Shift, Ctrl, Alt and Ctrl+Alt variants are initial subsets of documented families. Added viewport association, screen-boundary placement, dismissal and repeat of recent group command. Transform, snap and standard primitive selection reuse UI state; engines remain pending. Object-dependent left quadrants, cascading submenus, customization and exact appearance are deferred. New tokens provisional; local checks pending. No Actions.

References: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-3A803F43-6F87-40FB-97CA-33844078AF9A.html and https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/quad_menu/GUID-B913CA16-7AA0-4477-85F8-38BC9519AE75.html

## Ribbon increment

Latest user capture confirms two empty-scene quad groups and hover appearance, not every interaction. Added independent Ribbon UI module; see [ribbon inventory](ribbon-inventory.md) for evidence and limitations. Retained earlier layout tests and added full-ribbon pointer-only regression, context and localization tests. Local validation pending. No Actions.

## Command Panel Create increment

User screenshot shows Ribbon minimized to panel titles with Polygon Modeling popup; full Ribbon mode not visually confirmed. Added initial Create catalogs and seven editable primitive drafts, see [command panel inventory](command-panel-inventory.md). Added regression test for the expanded Box form; retained previous layout tests. No scene operations or Actions. Local checks pending.

## Remaining command panels

User screenshot shows Box draft fields, AutoGrid and intact viewports. User reported successful check/test/Clippy in previous validation; Cargo.lock now tracked. Added five empty-scene panels and layout regression test, no engines. Local validation pending. No Actions.

## Settings dialogs increment

User screenshot confirms Hierarchy > Pivot, disabled controls and visible viewports. Added three session-only settings windows and regression test. See [dialog inventory](dialog-inventory.md). No engine or existing palette changes; local validation pending.

## Rendering dialogs

User capture shows Grid and Snap Settings and intact viewport layout. Added Render Setup and shared Environment and Effects window; see dialog-inventory.md. Local validation pending.

## Material editors

Render Setup capture shows initial common controls; bottom requires scrolling verification. Added initial two material editors with shared drafts, graph interaction and tests. Local checks pending.

## Customization increment

Slate screenshot confirms two nodes, browser, navigator and parameters. Connection and Compact not yet visually verified. Added initial customization dialogs; local checks pending.

## Graph and scripting editors

Hotkey screenshot shows nine assignments and mismatch in initial proposal (fixed in code). No verification of reassignment interaction yet. Added initial five graph/script editor surfaces and regression tests. Local checks pending.

## Workspace docking

User capture confirms Curve Editor opens with empty tracks and stable background layout. Other editors and graph interactions not visually verified. Added initial docking and three tests; local checks pending.

## Docking drag and persistence

User screenshot shows floating Command Panel; other interaction checks are not established by that image. Added drag handles and persisted layout, local checks pending.

## Advanced docking C1

No new capture required for drag targets. Added top/bottom and explicit grouped tabs with migration test and extended viewport regression. Local checks pending.

## Docking geometry C2

User capture shows right dock with Scene Explorer and Command Panel tabs; other C1 interaction checks are not individually established by that image. Geometry persistence and restore added with regression tests; local validation pending.

## Palette baseline 1.13.A

User confirmed all ten C2 functional checks on macOS. Extracted existing colors and explicit egui color bindings without intended appearance changes; see [palette inventory](palette-inventory.md). Baseline comparison tests added, local execution and Autodesk reference measurement pending.

## Typography baseline 1.13.B

User confirmed five palette checks on macOS. Centralized existing text sizes and font fallback order; documented licenses, added three baseline/glyph tests. See [typography inventory](typography-inventory.md). No measured reference parity or local test execution yet.

## Icon catalog 1.13.C

Extracted original vector artwork, added common menu and primitive pictograms, centralized design grid and expanded coverage tests. See [icon inventory](icon-inventory.md). No measured reference parity or local execution yet.

## Layout metrics 1.13.D

User reported six iconography checks correct on macOS. Extracted layout constants and explicit global spacing, preserved dimensions, added three regression tests; see [metrics inventory](metrics-inventory.md). Local execution and measured reference parity pending.

## Widget states 1.13.E

User confirmed six metrics checks on macOS. Explicit state geometry and timing, consistent custom icon highlight and disabled priority; see [widget state inventory](widget-state-inventory.md). Local tests and visual verification pending.

## DPI 1.13.F

User confirmed seven widget-state checks on macOS. Added guarded session UI zoom and native DPI regression tests; see [DPI inventory](dpi-inventory.md). Local execution and physical platform checks pending.

## Windows and dialogs 1.13.G

User confirmed eight DPI checks successful on macOS. Centralized window chrome and bounds; independent IDs and fixed action footer outside scrolling body. See [dialog inventory](dialog-inventory.md). Local execution and visual verification pending.

## Integrated audit 1.14.A

User explicitly confirmed ten dialog checks on macOS, completing the seven refinement checklists (48 checks total). See [integrated audit](integrated-ui-audit.md) for updated evidence, gaps and proposed closeout blocks. Exact reference parity remains unverified. No new runtime validation in this audit.

## Named workspace profiles 1.14.B

Separate profile store preserves legacy data; named profile management and docking restoration tests added. Local compilation and functional validation pending.
