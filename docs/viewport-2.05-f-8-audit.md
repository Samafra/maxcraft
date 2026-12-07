# Phase 2.05.F.8 — Multi-selection transform consolidation audit

## Accepted baseline

All seven implementation subphases were accepted by local macOS checks, at the following commits. Regression runs are repeated checks, not unique test cases.

| Phase | Commit | New tests | Manual checks |
|---|---|---:|---:|
| A | 4e36b116156c | 5 | 34 |
| B | 8f8c8d064fcf | 3 | 115 |
| C | a6ffb216b468 | 5 | 153 |
| D | d1bc96b6e2f8 | 7 | 208 |
| E.1 | f4f4d6721f8b | 5 | 177 |
| E.2.A | 2ad606976808 | 6 | 77 |
| E.2.B | 841b9d413fff | 7 | 230 |
| Total | | 38 | 994 |

The reported full workspace checks passed at each accepted phase. Audit changes are not yet locally accepted.

## Findings and changes

1. Repeated descendant-index construction: each changed root previously called descendants(), which built the full adjacency map, and each descendant recomputed its world matrix for geometry and child-frame validation. All common and heterogeneous selection preview paths now use a single forest validation pass. Roots obtain the canonical world matrix; descendants inherit the checked effective child frame, preserving multiplication order and compensated geometry/link offsets. Affected branches are disjoint, and a visited set guards repeated nodes/cycles. No adjacency work for an empty change list. Single-node branch validation uses the same implementation. Root selection and per-root TRS solvers are unchanged.
2. Heterogeneous scale handle intersection previously recomputed each member's basis for each possible handle. Compute it once per member per intersection and retain only supported handles, including for offscreen objects. This removes repeated matrix inversions but does not certify performance on any platform.
3. Rendering filtered candidate geometry by scene revision, but could still consume the captured frame before the initiating slot canceled a stale gesture. Use the same revision-filtered capture for frozen gizmos, scale feedback and active-handle highlighting. Existing release guards remain.
4. Batch identity/order, operation kind, finite numbers, positive bounded scale, proper similarity rotation parents, selected-ancestor deduplication, detached preview, grouped history, and no-op/failed redo preservation reviewed. No additional algorithm changes claimed.
5. The existing shared and heterogeneous routes intentionally coexist to retain accepted behavior; no broad redesign. CPU rendering, repeated scene clones, per-view projections and deep-root ancestor resolution remain possible performance costs. No wall-clock or memory measurements were collected in this delivery.

## Native parity review (documentation, not execution of Autodesk)

Reference Coordinate System (3ds Max 2027):
https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/moving_rotating_and_scaling_objects/transform_coordinates_and_coordinate_center/GUID-0F3E2822-9296-42E5-A572-B600884B07E3.html
Choosing a Transform Center:
https://help.autodesk.com/cloudhelp/2023/ENU/3DSMax-Basics/files/GUID-3D3DB646-42A1-4B7D-9A32-9CCDD65DE357.htm
Select and Scale (3ds Max 2027):
https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/moving_rotating_and_scaling_objects/transform_commands/GUID-DB3190F4-8110-4488-8ABA-7D4C801037A8.html

The documented View/Screen distinction, Parent orientation, individual Local axes/centers, Euler-axis Gimbal Rotate and Parent-like Gimbal Move/Scale correspond to the current object-level design. Nine reference systems are implemented with existing limitations. Outstanding differences: reference preference per transform and Constant preference, separate remembered center for single/multiple selections and native defaults, Pick recent-reference list (four), full grid/working-pivot orientation capabilities, native gizmo overlap and center presentation, exact uniform/non-uniform mode semantics, supported shear/reflection and negative scale behavior, Euler animation/controller tracks, absolute and offset Type-In parity, advanced snaps and sub-object Local Aligned. These are not silently considered complete; they remain parity backlog, and native visual and other-platform certification are deferred. No Autodesk assets copied.

## New checks

- Engine: 128 roots + 128 descendants (one grouped history operation); compensated multi-level geometry and links; finite local scale with descendant matrix overflow rejects the complete batch and preserves redo.
- UI: offscreen incompatible root constrains visible scale handles; revision change during heterogeneous drag rejects release.
- Run cargo test -p maxcraft-scene --locked --test f8_audit, cargo test -p maxcraft-ui --locked f8_audit, prior root_transforms, selection_move/rotate/scale, multi_move/rotate/scale/reference, heterogeneous, then full workspace checks. Five new tests plus 38 existing specific tests expected; author-side Cargo not executed. No new dependencies, Cargo.lock, Actions or main changes.

After local acceptance, distinguish F.8 implementation consolidation from outstanding native parity. Next planning: resolve reference/center preference parity and subsequent transform precision/snap contracts; do not mark unsupported features complete.
