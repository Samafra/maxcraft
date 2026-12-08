# Phase 2.05.F.9.D.2.B.3.B — Expanded Working Pivot topology picking

Baseline: develop f2eece1fde10; B.3.A accepted 8 new tests, 99 targeted regressions, complete workspace validations and 257 manual checks.

## Implemented

- Vertex and Edge search all visible eligible meshes within the existing seven logical pixel radius, including just outside projected silhouettes. Original face boundaries only; no loose vertices or triangulation diagonals. Shared topology keys are deduplicated.
- Rank by screen distance, normalized depth, node ID and source feature indices. Check candidates in order; an occluded candidate can fall back to the next visible candidate. A directly hit ineligible surface blocks the query. Hidden objects are excluded, frozen/filtered objects occlude. Selection lock remains irrelevant.
- Feature visibility uses a narrowly relaxed dimensionless barycentric boundary tolerance (1e-9) and verifies the world point against the nearest hit. The ordinary surface ray tolerance is unchanged. Normal alignment prefers the cursor face when incident to the chosen feature, otherwise the visible incident face at the destination.
- Share clipped perspective-correct edge positioning with face-local solver. Face Center and Surface Point retain their existing behavior. No new UI controls or persistence schema.
- Reuse the aggregate raycast preflight. At most 32 additional candidate rays and 128 million aggregate worst-case work units; exhaustion rejects the operation without partial commit. This is a bounded linear CPU scan, not a BVH or persistent cache.

## Validation

Eight new tests filtered by f9d2b3b (six viewport integration, two UI). Repeat all prior 107 targeted tests and full workspace check/test/clippy. Author-side Cargo not executed.

## Pending

B.4 pre-press hover preview and consolidation. Native exact snap priority, tolerance and normal policy, visual fidelity and other-platform certification remain unverified. Projected point-sized edges and unattached vertices are not supported. Extreme boundary cases may be conservatively rejected.
