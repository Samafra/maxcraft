# Phase 2.05.F.9.D.2.A — Interactive Working Pivot Move and Rotate

## Baseline and reference

F.9.D.1 accepted 6/6 new tests, 75/75 regression tests, complete workspace checks and 198/198 manual checks at 44130c42f9e3.

Autodesk Working Pivot Rollout: https://help.autodesk.com/cloudhelp/2025/ENU/3DSMax-Animation/files/GUID-A7F865D8-7887-4AF0-9976-0CA59E420D6B.htm
It describes an edit mode for positioning/orienting the working pivot, selection isolation, Local defaults, per-tool edit reference memory and restoration of the previous transform tool when leaving the mode.

## Implemented contract

- Enter via Tools > Working Pivot > Edit Working Pivot or Hierarchy > Pivot > Working Pivot. Real mode only; the old sample dialog route is retained. The normal object toolbar is replaced temporarily by compact dedicated edit controls, also available in the command panel. Move (default) and Rotate may be selected via these controls or normal W/E command bindings. Local is default independently for each tool; World is available and remembered during this edit session. Scale is not a pivot edit tool. The ordinary object tool, references, Constant and center banks are not replaced or mutated by editing.
- The edit frame is a world-space pose with either Local or World orientation. Existing project_gizmo, hit testing, axis_delta, plane_delta and signed Rotation solvers are reused. Translate along available axes/planes; rotate via available rings. The press basis/camera and pose stay frozen. Translation preserves stored angles; rotation preserves origin and applies a world-axis quaternion delta to the original orientation before quantization. Existing position/angle bounds and 0.001 precision retained. Full-turn or return-to-origin gestures preserve the exact baseline.
- Working Pivot captures only a plain primary drag on a valid projected handle; other clicks and selection gestures do not modify scene membership. Existing navigation scroll/pinch can change the camera and cancel a capture. No scene entity, scene history or scene revision changes are produced by pivot editing. Standard scene-edit dispatch, explorer controls, normal toolbar and bottom editing controls are guarded.
- Candidate pose is detached until physical release; valid changed release commits to existing Settings and shows the pivot. No commit for invalid, stale or absent release. Numeric feedback and gizmo render the candidate in drawn real slots; rotation marker shows candidate orientation while the rings keep the frozen basis. The initiating slot shows active handle/angle. A slot drawn before the initiating slot updates on the next repaint.
- Escape while dragging discards that gesture; Escape when idle exits the edit mode. OK or Edit Working Pivot toggle exits and keeps previously released changes. Secondary press, pointer loss, changed view/rect, revision, reference, mode or size cancel a capture. Profile restoration, document replacement and sample source switch exit edit mode. Existing object settings are already intact when exiting. No Undo entry for a preference pose change; Undo/Redo remain document operations.
- Numeric pose readout is read-only in interactive mode; the existing World Space numeric editor remains available outside it. Committed poses persist using existing preference schema. Transient mode/reference memory and previews are not persisted. No new translations/dependencies.

## Validation

Eight new UI tests (f9d2a): absolute Move and unchanged orientation; Rotate and no-op; plane/local/bounds; independent edit reference slots; command protection and object preferences; physical release Move plus persistence; Rotate release and stale document guard; Escape and profile switch. Run prior F.8 (43), F.9.A/B/C (6+6+8), F.9.D.1 (6), five previous preference/Pick tests and seven reference/grid/center tests (81 unique targeted regressions). Run full workspace check/test/clippy. Author-side Cargo not executed.

## Pending

F.9.D.2.B: view/surface placement and normal alignment, edge/vertex/face selection and preview, placement mode lifecycle. Full native edit reference choices, exact standard-toolbar integration/caddy, Pin Working Pivot and native reset semantics remain pending. The existing per-workspace pose policy is retained rather than claiming native scene-global parity. Advanced snapping, actual Grid scene objects, construction-plane creation, native visual certification and other-platform validation remain outstanding.
