# Phase 2.05.F.9.D.2.B.3.A — Face-local Working Pivot feature placement

Baseline: develop e4bbb2155124; B.2 accepted 6 new tests, 93 regression tests, complete workspace validations and 202 manual checks.

## Implemented

- Place on Surface offers Surface Point (the unchanged default), Vertex, Edge and Face Center. Choices are transient per editing session. Alignment option and capture lifecycle are retained.
- The independent viewport solver uses the original eligible polygon hit by the cursor ray. Vertex picks the nearest projected source corner; Edge picks the closest screen point of consecutive polygon corners within seven logical pixels, with clipping and perspective-correct depth. Internal triangulation diagonals are excluded. Face Center uses the area-weighted world centroid of the original face, not the hit triangle or mean of corners.
- The adapter performs a second full-precision ray query at the candidate to reject occlusion, other nodes, hidden parts of the same node, or a centroid outside the original face. Shared vertex/edge points may belong to a neighboring face of the same object. Boundary ray misses conservatively reject placement. Alignment uses the original hit face triangle normal; no smoothing or averaged adjacent normals.
- Existing detached preview, physical click release, cancellation, preference persistence, scene selection/history protection remain. No schema or dependency changes. English/Spanish controls reuse Vertex/Edge and add Surface Point/Face Center.

## Validation

Eight new tests (f9d2b3): five in maxcraft-viewport, two adapter and one UI gesture in maxcraft-ui. Repeat 99 previous targeted tests and complete workspace checks. Author-side Cargo not executed.

## Pending

B.3.B: screen-space search beyond the hit polygon, including just outside silhouettes, candidate fallback/occlusion at boundaries and broader topology picking. B.4: pre-press hover preview. Exact native feature semantics, visual fidelity and other-platform certification remain unverified.
