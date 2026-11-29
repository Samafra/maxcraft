# Ribbon inventory — initial empty-scene UI

The Graphite Modeling Ribbon is a contextual UI. This increment has five tabs, an initial empty-scene panel inventory, four presentation modes and original sub-object pictograms. The existing hidden-by-default workspace preference is retained; when opened, panel titles are the default mode.

| Tab | Panels in this increment |
|---|---|
| Modeling | Polygon Modeling |
| Freeform | Defaults |
| Selection | None without sub-object selection |
| Object Paint | Paint Objects, Brush Settings |
| Populate | Define Flows, Define Idle Areas, Simulate, Display |

Modeling displays only Polygon Modeling in an empty scene. Selection remains empty. Freeform Defaults, Object Paint and Populate groups are preliminary UI catalogs; actual context conditions and factory placement still require validation. The Toggle Command Panel control changes visibility and selects Modify. Populate creation commands report pending operations; all other engine-dependent tools are disabled. No simulated selection, objects, modeling or simulation engine. Eight original vector icons; remaining controls use localized text. Menu-style panel dropdowns stand in for native hover/tear-off panels; clicking a tab in tabs-only mode restores panel titles. Horizontal docking only; visibility customization, vertical/floating docking, persistence, expanded catalog for selected objects, icon artwork, contextual controls and exact visual parity remain pending. The global search still indexes the main menu inventory, not all ribbon commands.

## Sources

- 2027 Polygon Modeling: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/surface_modeling/graphite_modeling_tools/modeling_tab/GUID-95AF3FBB-6A81-4E6F-9DC3-5B775F23A479.html
- 2027 Selection: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/surface_modeling/graphite_modeling_tools/GUID-694580CD-2CEA-49B6-A5EE-278C50390616.html
- 2027 Freeform: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/surface_modeling/graphite_modeling_tools/GUID-2D8C6EFA-6073-4CCF-ABE7-E87FF6F0ADA0.html
- 2027 Object Paint: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/surface_modeling/graphite_modeling_tools/GUID-2C745521-EAD4-4A9E-A2CF-7A4B6DDC486D.html
- 2027 customization/context: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/surface_modeling/graphite_modeling_tools/GUID-97A3921F-145F-4C30-B972-69D6F9581C93.html
- Presentation modes from 2025; Populate and paint details from 2026/2023, provisional for 2027.

New metrics are centralized in maxcraft-theme. Existing palette, font and workspace layout tokens unchanged. Local Rust and GUI checks pending. No Actions.
