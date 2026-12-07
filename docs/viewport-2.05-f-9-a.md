# Phase 2.05.F.9.A — Independent references and Constant

## Baseline and documentation

F.8 consolidation accepted 5/5 new tests, 38/38 regression tests, complete workspace checks and 109/109 manual checks at 1868f3fab57c. F.8 totals 43 new tests and 1,103 manual checks.

Autodesk documents per-transform reference memory and the Constant setting (Customize > Preferences > General > Ref. Coord. System). The General Preferences documentation also specifies that Constant shares the center:
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/moving_rotating_and_scaling_objects/transform_coordinates_and_coordinate_center/GUID-0F3E2822-9296-42E5-A572-B600884B07E3.html
- https://help.autodesk.com/cloudhelp/2024/ENU/3DSMax-Customizing/files/GUID-86205F0D-6143-432A-B0D4-5CCC4DB2699F.htm

## Implemented policy

- Independent Move, Rotate and Scale reference and requested-center slots when Constant is off; all three scale variants share Scale. Non-transform modes retain the last slot and do not allocate a fourth one. New workspaces start with View and the existing pivot-center default.
- All toolbar mode transitions use one method, including main tool buttons, flyouts and workspace command dispatch (menu/search/hotkey routes). The currently displayed values are remembered before switching; tool re-selection is a no-op.
- Constant is an accepted General preference (Cancel or Escape discard its draft). When enabled, the visible reference and requested center seed all three slots; changes remain shared. Disabling Constant uses the shared values as the new independent baseline; restoration of pre-Constant hidden choices is intentionally not claimed. Existing Local/Gimbal Rotate effective-pivot policy and Working Pivot override continue to apply.
- Workspace profile stores the preference, not the document or scene history. No transforms, selection edits or Undo records are produced by changing preferences. Legacy records seed all slots from their previously visible reference/center. The optional suffix is constant flag, last transform slot, three coordinate indices and three center indices. Reject invalid flags, indices, lengths, last-tool mismatch or inconsistent Constant values. Unchanged representable legacy records remain seven fields. New extended records can only be read by versions supporting this suffix; no backwards reader compatibility is claimed.
- Pick continues using a session-scoped document reference; recalled Pick enters the picking flow when no valid reference is present. Persistent reference object identities and recent-reference history are out of scope (F.9.C).
- Center defaults by single vs. multiple selection and separate memory for each count remain F.9.B. Axis constraints per tool, full grid/working reference orientations, exact native switching semantics and visual/platform certification remain pending.

## Validation

Six new UI tests (f9a filter): independent slots, Constant transitions, legacy/extended record validation, workspace command dispatch and Pick, profile persistence, dialog acceptance/cancel. Existing toolbar test adapted to assert the new independent semantics. Run the F.8 audit and earlier regressions; exclude f8_audit from heterogeneous filter to avoid counting the stale-gesture test twice. Run the existing toolbar round-trip, settings transaction, profile independence and viewport preference migration tests, then full workspace checks. Author-side Cargo execution not performed. No dependencies, Cargo.lock, GitHub Actions or main changes.
