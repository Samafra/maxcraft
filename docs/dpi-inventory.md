# DPI and UI scaling — 1.13.F

Native density is provided by eframe/egui 0.31.1 (OS monitor scale, or browser devicePixelRatio). Logical UI geometry remains in points. The existing font atlas and vector rendering use egui's effective pixels per point. No manual pixel conversion is added to icons, fonts or docking storage.

Customize > UI Scale offers 100, 125, 150, 175 and 200 percent **relative to native scaling**. At 100% a Retina display with native factor 2 uses 2 physical pixels per logical point, not 1. 150% on that display yields 3. Scale is session-only and uses egui's set_zoom_factor; the next pass applies it. No storage format change. A conservative increase guard projects available logical space and disables menu increases that would leave less than 1024 x 720 logical points. Reset to 100 and decreases remain available; OS resize, built-in egui zoom shortcuts and browser zoom are not constrained by this menu guard. This is not a guarantee of no clipping at arbitrary tiny window sizes. No automatic scale change on resize.

Tests added: exact scale factors and guard, native density multiplied by app zoom, workspace rendering stability and unchanged saved docking geometry across native DPI changes 100/125/150/175/200/100 in both current locales. Headless checks do not certify GPU output, physical Retina sharpness, monitor transitions, or browser rendering. Physical validation and target builds pending.

Reference: egui 0.31.1 context.rs and data/input.rs:
https://github.com/emilk/egui/blob/0.31.1/crates/egui/src/context.rs
https://github.com/emilk/egui/blob/0.31.1/crates/egui/src/data/input.rs

Autodesk reference capture at matching DPI unavailable. All layout metrics remain provisional. User confirmed 7/7 state checks on macOS. No Actions.
