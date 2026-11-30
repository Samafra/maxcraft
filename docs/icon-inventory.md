# Icon catalog — phase 1.13.C

Original vector artwork only; no Autodesk assets imported. Target: 3ds Max 2027 default English dark UI. No matching reference captures or measured icon dimensions available. This is coverage work, not certified visual parity.

Existing 73 designs moved verbatim into icon_catalog.rs. 28 new original designs added for common File/Edit/Customize/Rendering/Scripting commands and standard primitives. Total 101. Menu aliases reuse related artwork. Checked menu rows continue to display check marks instead of icons. Existing button sizes, stroke, positions, colors and action dispatch unchanged. Unknown menu actions continue to reserve an empty icon column; no arbitrary placeholder glyph. Ribbon text-only tools remain text-only.

Static inventory: 67/291 distinct menu action keys resolve to artwork (before checked-state suppression). Remaining 224 do not; this is not a claim that every reference menu action requires an icon.

## Dimensions

Grid 24 × 24; standard drawing 20 points; menu 16 points; stroke 1.25 points. Toolbar 29, command tabs 36, creation categories 28, navigation/explorer 24, ribbon 26. Existing values preserved. Physical DPI verification pending.

## Added artwork

- New
- Open...
- Save
- Import...
- Export...
- Delete
- Clone
- Search Commands
- Grid and Snap Settings
- Preferences...
- Units Setup...
- Hotkey Editor
- Script Editor
- Script Listener
- Track View - Dope Sheet
- Environment...
- Effects...
- Box
- Sphere
- Cylinder
- Cone
- Torus
- Tube
- Pyramid
- Plane
- GeoSphere
- Teapot
- TextPlus

## Verification

Existing artwork exact source preservation, catalog geometry bounds and unique keys, toolbar/panel/category/navigation/playback/explorer/primitive coverage and ribbon icon coverage. Tests added/expanded; execution pending. No scene engine changes or Actions. User reported six typography checks correct on macOS.
