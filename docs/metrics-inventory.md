# Layout metrics baseline — phase 1.13.D

Reference target: 3ds Max 2027 default English dark workspace. Exact reference dimensions, resolution and DPI have not been measured. This increment preserves the already reviewed MaxCraft layout, not certified Autodesk parity.

Moved 103 existing constants verbatim from lib.rs into metrics.rs, keeping public crate-root re-exports. Added explicit spacing bindings based on egui 0.31.1 and two named local layout offsets (timeline label top, viewport menu vertical padding). No intentional geometry change.

| Global metric | Logical UI points |
|---|---|
| Horizontal / vertical item spacing | 8 / 3 |
| Window / menu margin | 6 / 6 |
| Horizontal / vertical button padding | 4 / 1 |
| Minimum interaction width / height | 40 / 18 |
| Indent | 18 |
| Slider width / rail height | 100 / 8 |
| Combo width / maximum height | 100 / 200 |
| Text edit preferred width | 280 |
| Checkbox/radio outer / inner icon width | 14 / 8 |
| Control icon spacing | 4 |
| Default area width / height | 600 / 400 |
| Tooltip / menu width | 500 / 400 |
| Menu spacing | 2 |
| Expanded scrollbar width / minimum handle | 10 / 12 |
| Scrollbar inner / outer margin | 4 / 0 |
| Floating scrollbar width / allocated width | 2 / 0 |

Existing compact toolbar spacing (2), panel width limits, docking sizes, dialog dimensions, viewport labels and timeline geometry remain unchanged. Actual widget dimensions can vary with text length, available space and layout; interact_size is a minimum, not a fixed row height. Scrollbar opacity/color, geometry of egui frames, separator strokes, interaction hit radii and per-widget layout algorithms remain unchanged and are not claimed fully centralized. Remaining visual state and DPI work belong to subsequent increments.

Source for global spacing defaults: https://github.com/emilk/egui/blob/0.31.1/crates/egui/src/style.rs .

## Verification record

| Reference | Sample | Expected | Actual | Tolerance | Status |
|---|---|---|---|---|---|
| MaxCraft 8700b60f6639 | Existing metrics | Original constants | Moved verbatim | Exact source values | Static review |
| egui 0.31.1 | Spacing and scrollbar geometry | Default spacing | Explicit bindings | Exact equality | Test added, execution pending |
| MaxCraft 8700b60f6639 | Style after applying metrics | Other settings unchanged | Dedicated apply | Exact equality | Test added, execution pending |
| 3ds Max 2027 | Matching layout | Unknown | Provisional | Not established | Not measured |

Existing viewport and docking regression tests retained. User reported six iconography checks successful on macOS. Local checks and additional target builds remain pending. No new dependencies, assets, translations or Actions.
