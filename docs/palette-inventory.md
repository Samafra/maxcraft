# Visual palette baseline — phase 1.13.A

Reference target: 3ds Max 2027 default dark English workspace. No matching version/DPI reference capture or measured Autodesk RGB values is available in this increment. All MaxCraft colors remain provisional. No proprietary assets were imported.

The previous MaxCraft theme is the compatibility baseline, not the reference application. Existing exported color constants are moved unchanged into palette.rs and re-exported at the crate root. The global egui dark color assignments are explicit in widgets.rs, including text, widget fills, selection, input, links, warnings, shadows and cursor. Non-color geometry, widget expansion, stroke widths, fonts and interactions stay unchanged. In particular inactive bg_fill (#484848) and weak_bg_fill (#3C3C3C) are intentionally distinct; changing both would alter the existing appearance.

Source for inherited colors: egui 0.31.1, https://github.com/emilk/egui/blob/0.31.1/crates/egui/src/style.rs . The test reconstructs the previous Visuals and compares the entire structure, including geometry. Another test checks application does not change text_styles or spacing. Local execution pending.

## Contrast inventory

Ratios calculated from nominal opaque sRGB tokens using relative luminance, not sampled screenshots. Actual compositing, antialiasing, disabled opacity and widget-specific foreground choices may differ. A 4.5:1 text target is an internal legibility diagnostic, not a requirement for exact parity or a conformance claim; decorative grid lines and disabled controls are not evaluated as normal text.

| Pair | Foreground | Background | Ratio |
|---|---|---|---|
| Normal label / panel | #8C8C8C | #373737 | 3.54 |
| Button text / optional button fill | #B4B4B4 | #3C3C3C | 5.32 |
| Button text / mandatory widget fill | #B4B4B4 | #484848 | 4.41 |
| Selection text / selection fill | #C0DEFF | #41698C | 4.18 |
| Disabled custom menu icon / panel | #646464 | #373737 | 2.01 |
| Hovered text / hover fill | #F0F0F0 | #464646 | 8.28 |
| Grid / perspective | #454545 | #2A2A2A | 1.50 |
| Active border / perspective | #DCB846 | #2A2A2A | 7.51 |

No contrast changes are introduced in this increment. The weak normal label contrast is tracked as a candidate for a subsequent measured adjustment, not silently brightened. Material preview shading and environment/object colors are data rather than UI chrome. Disabled opacity remains egui behavior. More detailed control-state, typography, metrics, DPI and screenshot comparisons are deferred.

## Verification record

| Reference | Sample | Expected | Actual | Tolerance | Status |
|---|---|---|---|---|---|
| MaxCraft 4dfdee0d934b | Global dark Visuals | Previous structure | Explicit bindings | Exact equality | Test added; execution pending |
| MaxCraft 4dfdee0d934b | Existing palette tokens | Prior definitions | Moved unchanged | Exact source values | Static review |
| 3ds Max 2027 | Matching default dark workspace | Unknown | Provisional | Not established | Not measured |

User reported 10/10 docking C2 functional checks successful on macOS. That is not validation of the palette or other platforms.
