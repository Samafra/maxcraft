# Phase 2.05.F.9.D.2.B.1 — Working Pivot surface positioning

Baseline: develop 8a9590116bd3; F.9.D.2.A accepted 8 new tests, 81 targeted regressions, complete workspace validations and 215 manual checks.

## Implemented

- Within real Edit Working Pivot, choose Place on Surface (English/Spanish) in the dedicated edit toolbar or command panel. Move/Rotate return to the corresponding existing gizmo and retain their reference choices. The object tool banks are untouched.
- A plain primary click places the pivot origin at the nearest eligible world-space ray intersection, using the existing camera, clipping, hierarchy and geometry matrices. Orientation is preserved exactly. Hidden objects do not occlude; frozen/filtered geometry blocks rather than allowing a click through. Selection lock does not disable this read-only operation.
- On press, render a detached candidate and numeric position. Commit only on a completed click with physical release; drags, stale camera/rect/document/preferences, disabled viewport, modified input, scroll, secondary click or pointer loss cancel capture. Escape cancels a held placement, then returns to the previous gizmo, then exits edit mode. Existing preference persistence is reused, without scene mutation, revision or Undo entry.
- Placement remains available independently of object gizmo visibility; selection and ordinary scene editing remain blocked in the editing session.

## Validation

Four new tests (f9d2b1): world point/occlusion/lock, display/filter, UI press/release preference-only with preserved orientation, stale document and drag rejection. Run previous 8 F.9.D.2.A tests, the previous 81 unique targeted regression tests and full workspace check/test/clippy. Author-side Cargo not executed.

## Pending

F.9.D.2.B.2: orientation aligned to actual geometric normals, edge/vertex/face placement and pre-press hover preview; exact native layout, placement commands and modes remain unverified. No new dependencies or persistence schema. Existing native visual/platform certification backlog remains.
