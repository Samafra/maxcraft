# Phase 2.05.F.9.B — Centers by selection count

## Baseline and references

F.9.A accepted 6/6 new tests, 47/47 regression tests, full workspace checks and 175/175 manual checks at 10ed7be18663.

Autodesk documents Pivot Point Center for one object, Selection Center for multiple objects, separate remembered center choices during the current session, and Constant to prevent automatic center changes:
- https://help.autodesk.com/cloudhelp/2023/ENU/3DSMax-Basics/files/GUID-3D3DB646-42A1-4B7D-9A32-9CCDD65DE357.htm
- https://help.autodesk.com/cloudhelp/2022/ENU/3DSMax-Basics/files/GUID-4B35174B-AAC4-470D-8A4E-89608EB6914D.htm
- https://help.autodesk.com/cloudhelp/2021/ENU/3DSMax-Customizing/files/GUID-86205F0D-6143-432A-B0D4-5CCC4DB2699F.htm

## Implemented contract

- With Constant off, each of Move, Rotate, Scale has two requested centers. Uniform, Non-Uniform and Squash share Scale. Non-transform modes keep the last transform slot. Reference directions remain per tool, independent of selection count.
- One selected object defaults to Pivot Point Center; two or more default to Selection Center. Moving between nonempty count classes recalls the corresponding center. No selection retains the last class; changing between two and three objects does not reset a chosen center.
- Constant shares reference and center across tools and both classes. Enabling or disabling seeds all slots from visible values, retaining F.9.A policy. The preference is still accepted/canceled in General preferences.
- Local and Gimbal Rotate keep their established effective pivot/disabled selector behavior; stored requested centers are retained. Working Pivot remains an override under the previously validated behavior. Mathematical constraints and actual center solvers are unchanged.
- Synchronize real selection count before toolbar and gesture consumption, on command dispatch and after selection changes, and during profile capture and restoration. Real views share one count; inactive sample viewports use a count-aware snapshot without mutating the toolbar. Scene revision checks and detached preview cancellation are retained.
- Workspace persistence deliberately exceeds the documented session-only memory. Old seven-field or fifteen-field records remain readable. Since they did not store count class, old non-Constant centers initialize single-object slots and multiple slots start at Selection Center. Old Constant records initialize all six centers identically. Optional four-field suffix stores class flag and three opposite-class centers (19 total). Validated indices/flags, invalid lengths and inconsistent Constant values reject. No rewrite required for a representable old record.
- Switching count or center does not issue scene commands or add history entries. Selection changes may still have their established Undo/Redo entries. No changes to the scene engine or transform mathematics. No new translations or dependencies.

## Tests

Six new UI tests (f9b filter): default/independent banks and inactive sample snapshots; Constant across classes; migration/validation; locked reference centers; live selection and Undo/Redo; workspace persistence. Existing real filter test checks unchanged reference and sample filter rather than incorrectly requiring all toolbar fields to stay unchanged as count changes. Run all F.8 regression commands (43 unique tests), F.9.A (6 tests), four prior preference regression tests and full workspace check/test/clippy. Author-side Cargo was not executed.

Native behavior for disabling Constant, the exact geometric selection-center calculation, native visual certification and other-platform validation remain outstanding. F.9.C Pick history is next.
