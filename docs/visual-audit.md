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
