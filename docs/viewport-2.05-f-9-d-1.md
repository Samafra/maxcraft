# Phase 2.05.F.9.D.1 — Three-dimensional reference poses

## Baseline

F.9.C accepted 8/8 new tests, 60/60 regression tests, complete workspace checks and 209/209 manual checks at eaeff96bcd89 (format-only correction).

Official references:
- https://help.autodesk.com/cloudhelp/2025/ENU/3DSMax-Basics/files/GUID-0F3E2822-9296-42E5-A572-B600884B07E3.htm
- https://help.autodesk.com/cloudhelp/2025/ENU/3DSMax-Animation/files/GUID-A7F865D8-7887-4AF0-9976-0CA59E420D6B.htm
- https://help.autodesk.com/cloudhelp/2025/ENU/3DSMax-Basics/files/GUID-663A4DA2-427C-4134-832E-79A166520F8B.htm

## Implemented contract

- Grid uses the active grid's orientation and, for Rotate/Scale coordinate-center mode, its world origin. Working uses the working-pivot pose, including the existing Use Working Pivot override. Shared and individual transform paths use the existing mathematical compatibility checks. Move keeps its established gizmo-center policy.
- Two independent User Grid slots and Working Pivot store XYZ world positions in thousandths of a scene unit and Euler XYZ angles in thousandths of a degree (Rz Ry Rx). Position range is +/-1,000,000 units; angle range is +/-360 degrees. Use the existing Grid and Snap Settings tabs User Grids and Working Pivot, expanding World Space; numeric controls commit with the existing dialog transaction. The Hierarchy panel also exposes the working-pivot controls. Reset restores the relevant pose to identity.
- Active User Grid draws its transformed local XY plane with its own spacing in every real viewport, with existing bounded extent/major line settings. Home Grid retains its established view-dependent drawing planes and global reference basis. Drawing is separate from primitive construction and snapping; those are not migrated to the tilted plane by this delivery.
- Set Working Pivot from Selection is available for one real selected node whose world pose fits the bounds. Copy world pivot origin and composed world rotation without scale/shear, quantized to 0.001 units/degrees. Show the pivot, without implicitly enabling Use Working Pivot. Zero/multiple selections or invalid poses reject. No document revision/history change. Existing sample action remains independent.
- Read legacy 15-field planar records and 18-field records including working world position. Grid origins migrate as world zero, legacy Z angles preserve their previous effective orientations. Normalized sample origins are never interpreted as world units. Explicit real poses use a 36-field record: legacy 15 + working position 3 + three poses of 6 integers (position XYZ, rotation XYZ). The duplicate working position must agree. Reject invalid length, out-of-range values and inconsistent position. Preserve original encodings when no explicit pose is required. Editing sample pose freezes prior real poses, preventing accidental changes. Reset commands reset the corresponding real and sample pose.
- Existing workspace persistence, Constant, center memory, Pick identity and gesture guards retained. No new translation keys or dependencies.

## Validation

Six new UI tests (f9d1 filter): migration and bounds; separate poses and sample isolation; world-pivot alignment through hierarchy; tilted-grid projection and spacing; three-dimensional shared gizmo axes and coordinate centers; workspace alignment and persistence without document changes. Run all previous F.8 (43), F.9.A/B/C (6+6+8), four older preferences tests, Pick viewport test, and targeted reference/grid/center regressions. Run full workspace check/test/clippy. Author-side Cargo not executed.

## Deliberate phase split

F.9.D.2 will address interactive working-pivot gizmos, edit-mode lifecycle, surface alignment and effective toolbar/center override semantics. Native scene grid objects, arbitrary construction-plane creation, advanced snap behavior and exact native Home Grid orientation semantics remain pending. The two existing workspace User Grid slots are not scene objects. Exact visual and multiplatform certification is deferred.
