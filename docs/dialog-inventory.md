# Settings dialogs — initial UI increment

Grid and Snap Settings, Units Setup and Time Configuration are floating in-workspace windows using the existing theme. Grid has four tabs (Snaps, Options, Home Grid, User Grids), Units has display and inline system settings, Time has frame-rate, display, playback and animation range groups. All editable fields are session drafts; OK commits to in-memory settings, Cancel/Escape/window close discards. Opening a different settings window discards the previous draft. Only one settings window is opened at once. Global shortcuts and quad invocation are suppressed while a settings window is open. No scene engine, actual snapping, grid spacing, unit conversion, frame rate or timeline-range changes occur. These are not full factory dialogs: Grid uses provisional transactional OK/Cancel instead of documented close/live behavior; system units are inline rather than separate; unit formats and time controls incomplete, defaults/limits provisional; native modality, persistence, exact visual parity and platform testing pending.

Sources:
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/precision_and_drawing_aids/using_snaps/GUID-F5B8D8DC-1B77-42F4-9C0F-7CCB320E0BA9.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/precision_and_drawing_aids/GUID-F48CFCBC-AFC7-43E0-95B2-E28985FF1EC5.html
- https://help.autodesk.com/cloudhelp/2025/ENU/3DSMax-Customizing/files/GUID-69E92759-6CD9-4663-B993-635D081853D2.htm
- https://help.autodesk.com/cloudhelp/2026/ENU/3DSMax-Animation/files/GUID-9473CAF3-AF73-4127-A98C-58ACEF01ACAC.htm

Existing command panel Pivot screenshot accepted for visual presence only. Existing lockfile/manifests unchanged. No Actions. Local fmt/check/test/Clippy and platform checks pending.
