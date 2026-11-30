# Typography baseline — phase 1.13.B

Reference target: 3ds Max 2027 dark English workspace. The 2010 SDK identifies Tahoma as the then-default font; the 2027 SDK describes standard UI fonts dependent on language and character set. Neither source establishes exact font faces, sizes, weights or line metrics for every 2027 Qt/legacy control. No matching reference capture or measured metrics available. No proprietary font is imported.

## Existing MaxCraft typography

| Role | Family | Logical UI points |
|---|---|---|
| Small | Proportional | 9 |
| Body | Proportional | 12.5 |
| Button | Proportional | 12.5 |
| Heading | Proportional | 18 |
| Monospace | Monospace | 12 |
| View label | Existing call-site family | 12 |
| Axis label | Monospace | 9 |
| Track label | Existing proportional/monospace call sites | 10 |
| Cube label | Proportional | 9 |

Proportional primary Ubuntu-Light, with NotoEmoji-Regular and emoji-icon-font fallbacks. Monospace primary Hack, then Ubuntu-Light, NotoEmoji-Regular and emoji-icon-font. These are the exact font keys/order of egui 0.31.1; no change to font data or per-font tweaks. Existing text emphasis and line-height calculation remain egui behavior (strong text does not install a distinct bold face). The four previous exported label-size tokens are moved unchanged into typography.rs and re-exported. The five inherited text styles and fallback orders are explicitly configured at theme initialization. No new dependency, font binaries or system font requirement.

## Licensing

The dependency includes the four fonts. Retain the original upstream license texts in docs/licenses/egui-fonts/ when packaging the application; see the font attribution record. Redistribution packaging has not yet been tested.

## Verification

| Reference | Sample | Expected | Actual | Tolerance | Status |
|---|---|---|---|---|---|
| egui 0.31.1 | Default text styles | Five default font IDs | Explicit baseline | Exact equality | Test added, not run |
| egui 0.31.1 | Font definitions | Original data and fallback order | Explicit family order | Exact equality | Test added, not run |
| MaxCraft e26678ee27cc | Label size constants | Existing values | Moved unchanged | Exact source values | Static comparison |
| English/Spanish | Latin letters, numerals, accents | Glyph availability | Test for both families | All tested glyphs | Test added, not run |
| 3ds Max 2027 | Face, weight, line height and text extent | Unknown | Provisional baseline | Not established | Not measured |

The English/Spanish smoke test is not exhaustive multilingual coverage, shaping, RTL or CJK verification. Font substitution, physical DPI and line-height calibration require measured reference evidence and approval. User reported 5/5 palette checks successful on macOS; this does not establish Autodesk parity. No Actions.

Sources:
- https://help.autodesk.com/cloudhelp/2027/ENU/MAXDEV-CPP-API-REF/group___u_i_font_methods.html
- https://help.autodesk.com/cloudhelp/2021/ENU/Max-Developer-Help/developer/what_s_new/archive/what_s_new_3ds_max_2010_sdk/user_interface_updates.html
- https://github.com/emilk/egui/blob/0.31.1/crates/egui/src/style.rs
- https://github.com/emilk/egui/blob/0.31.1/crates/epaint/src/text/fonts.rs
