# Widget states — phase 1.13.E

Reference target: 3ds Max 2027 default English dark UI. No measured reference captures for individual states. This increment preserves the pinned egui 0.31.1 state geometry, colors, animation timing and text cursor timing; it makes the custom icon foreground respond consistently to selection, hover, keyboard focus, press and disabled status.

| State | Existing fill / outline | Custom icon foreground |
|---|---|---|
| Normal | Optional #3C3C3C; mandatory #484848 | #C0C0C0 |
| Hover | #464646 / #969696 | #F0F0F0 |
| Press / keyboard focus | #373737 / white | #F0F0F0 |
| Selected icon button | #41698C | #F0F0F0 |
| Disabled | egui disabled rendering | #646464 (takes precedence; inherited painter opacity may apply) |
| Open menu | egui open widget style | Highlight follows actual response for ribbon panel buttons |

Menu checkmarks and action enablement remain as before; checked rows still use a checkmark instead of artwork. Menu icon foreground remains static while enabled. Standard checkbox/radio controls, text fields, focus routing and popup behavior remain egui implementations. No capability or engine changes. Accessible button labels remain localized; enabled metadata uses the actual response for shared icon buttons and ribbon buttons. This does not certify screen-reader behavior or full keyboard navigation.

Geometry: 2-point normal corner radius, 3 hover; stroke widths 1 / 1.5 / 2, expansion 0 / 1. Animation 1/12 second; cursor blink on/off 0.5 seconds each. No intentional change to spacing, hitboxes, palette values or docking geometry.

Source: egui 0.31.1 style.rs and response.rs:
https://github.com/emilk/egui/blob/0.31.1/crates/egui/src/style.rs
https://github.com/emilk/egui/blob/0.31.1/crates/egui/src/response.rs

Tests: existing full Visuals equality retained; new icon color priority and timing tests. User reported six layout metrics checks successful on macOS. Local tests, actual focus/press/disabled visuals and physical platform checks pending. No Actions.
