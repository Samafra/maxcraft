# Phase 2.05.F.9.C — Recent Pick references

## Baseline

F.9.B accepted 6/6 new tests, 53/53 regression tests, complete workspace checks and 205/205 manual checks at 2f64f022b1d7.

Official reference: https://help.autodesk.com/cloudhelp/2023/ENU/3DSMax-Basics/files/GUID-0F3E2822-9296-42E5-A572-B600884B07E3.htm
Autodesk documents a dropdown containing the four most recently picked object names, and selecting a prior object to reuse its coordinates.

## Contract

- The real-scene Reference Coordinate System dropdown retains the nine stable reference indices. Pick initiates a new viewport pick, even if already selected; recent object names recall a valid identity immediately. The selected label displays the live reference name. Sample mode retains its prior reference UI and does not display real object identities.
- MRU order is newest first, with a maximum of four distinct identities; choosing an existing entry promotes it, and choosing a fifth evicts the oldest. All names resolve from the current scene; equal names display their numeric ID as a disambiguator. The recent list is document-wide, while each workspace's Move/Rotate/Scale slots retain actual reference identities independently. All Scale variants share the slot. Constant synchronizes identities within the current profile. Creating a workspace copies that profile's session slots, switching and renaming preserve them, deleting removes that profile's slots.
- Deleted identities remain within the bounded MRU until evicted, but are omitted from the dropdown and cannot be recalled. No fallback to a different object or World coordinates. Undo can restore the same ID and name; Redo hides it again. A previously deleted active reference does not silently enter picking mode or hijack selection clicks when switching tools. Use Pick to replace it. A tool with Pick and no chosen identity can still enter the prior picking flow. Cancel/Escape preserve the previous reference and list.
- The current Pick ID can remain valid in a tool slot after being evicted from the four-item MRU; the active label still identifies that object. This distinction preserves tool preferences without exceeding the recent-list capacity.
- A session token on SceneAdapter guards document replacement even if numeric scene and node IDs repeat. Clear all recent and profile IDs when the token changes; reject stale Recent requests not present in the current history. Node IDs are never serialized. A restart can restore the Pick index but requires a fresh object choice.
- Picking or recalling a reference does not alter selection, geometry or document revision/history. Captured transforms and region gestures are canceled. The existing Pick orientation and center math, Local/Gimbal policies and Working Pivot override remain unchanged. No new UI translation keys, no new dependencies or storage migration.

## Validation

Eight new tests (f9c): MRU limit/dedup/order; rename/delete/Undo/Redo/duplicate names; independent slots and Constant; tool switch and direct recall with unchanged document; missing reference and Undo; profile isolation and no ID serialization; replacement scene with reused IDs and stale request rejection; reselect Pick and Escape. The existing viewport_reference_pick_preserves_selection_and_history test now also checks MRU registration.

Run cargo test -p maxcraft-ui --locked f9c. Regressions: F.8 (43 unique tests, exclude f8_audit from heterogeneous filter), F.9.A (6), F.9.B (6), four older preferences tests, and existing viewport reference pick test (60 unique). Then full workspace checks. Author-side Cargo not executed. No main, Cargo.lock or Actions changes.

The H-key Pick Object dialog and XRef picking documented by Autodesk are not implemented here. Native ordering on recall, deleted-entry handling, profile/session behavior and visual parity require native comparison; the deterministic policies above are MaxCraft decisions. Other platform certification remains pending. F.9.D Grid/Working Pivot is next.
