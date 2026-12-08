# Phase 2.05.F.9.D.2.B.4 — Dynamic Working Pivot placement preview

Baseline: develop 2b22a3a22596; B.3.B accepted 8 new tests, 107 targeted regressions, complete workspace validations and 320 manual checks.

## Implemented

- Idle plain pointer hover on a viewport previews Surface Point, Vertex, Edge and Face Center with optional geometric normal alignment. The provisional marker has a second ring and localized Working Pivot Preview label; confirmed marker stays in the other viewports during idle hover. Command panel shows provisional coordinates.
- One shared read-only placement resolver for hover and press. A complete cache key includes viewport index, rectangle, view, scene revision, reference settings, edit options and exact pointer position; hits and misses are cached. No repeated identical query, no background worker or time throttle.
- Hover never changes active viewport, document, selection, Undo or persistent reference pose. A real press resolves again and establishes the existing detached capture; only a valid physical release confirms. Button transitions, leaving the view, invalid candidates, modal/navigation conditions, mode changes, Escape and absent slots clear or invalidate preview. Escape with idle preview returns to the preceding gizmo as before; Escape during capture cancels the gesture first.
- No dependency, storage schema or geometry-picking policy change. English/Spanish preview label.

## Validation

Four new workspace tests filtered by f9d2b4: cache hits/misses, all four modes and slot isolation, fresh press/commit, and reference/scene/mode invalidation. Repeat 115 previous targeted tests and full workspace check/test/clippy. Author-side Cargo not executed.

## Pending

Exact native UI and interaction equivalence, performance benchmarks on large scenes, other-platform certification and previously deferred Working Pivot features remain open. CPU picking remains bounded and synchronous, with no spatial acceleration.
