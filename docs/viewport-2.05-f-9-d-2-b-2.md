# Phase 2.05.F.9.D.2.B.2 — Working Pivot geometric normal alignment

Baseline: develop 3f29e3c84b75; F.9.D.2.B.1 accepted 4 new tests, 89 targeted regressions, complete workspace validations and 128 manual checks.

## Implemented

- Place on Surface offers Align to Surface Normal (English/Spanish), initially off and remembered only within the current edit session. Turning it off preserves the pivot's current orientation during subsequent placement.
- The viewport library derives a unit geometric normal from the exact hit triangle's world-space vertices using the same mesh and geometry matrix as picking. This accounts for nonuniform scaling, geometry offsets, hierarchy, shear and mirrored winding. Winding determines the sign, independent of the camera; no smoothing normals or inverse transform are used. Collapsed/invalid normal calculations reject the complete candidate.
- The pivot's positive local Z aligns to this normal by the shortest quaternion rotation from the current orientation. Already aligned poses preserve the exact stored angles; opposite normals use the previous local X as a deterministic 180-degree axis. Existing 0.001 unit/degree quantization applies.
- Position and orientation are one detached candidate, previewed on press and committed together on the existing valid click release. All previous capture guards, selection isolation, object tool/reference banks, persistence, and absence of scene Undo entries remain. Option changes invalidate an active capture. The option itself is not persisted.

## Validation

Six new tests: two in maxcraft-viewport raycast integration (f9d2b2), three pose solver tests and one viewport click integration test in maxcraft-ui (f9d2b2). Run the preceding 4 B.1 tests, 8 A tests, 81 earlier targeted tests (93 regressions total), and full workspace check/test/clippy. Author-side Cargo not executed.

## Pending

F.9.D.2.B.3: vertex, real polygon edge and face placement. F.9.D.2.B.4: pre-press hover preview and consolidation. Native exact roll/sign policy, UI fidelity, smooth normals and native visual/platform certification are not verified. No dependency or persistence schema changes.
