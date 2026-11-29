# Main menu inventory — increment 1

Reference: 3ds Max 2027 public English documentation. This inventory is an original implementation of command labels, not an exported factory menu. Exact default order, grouping, presence of context-dependent actions, localization terminology and installed renderer/plugin commands are not certified.

| Measure | Before | After |
|---|---:|---:|
| Action entries (including repeated commands in different paths) | 142 | 242 |
| Submenu entries | 13 | 26 |

## Source evidence and limitations

- File handling: https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Manage-Scenes/files/GUID-B21BA733-2749-4EBF-B6A3-FC8912389518.htm
- References: https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Manage-Scenes/files/GUID-44BF82EC-6193-4610-8C06-307A26893CBB.htm
- Project: https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Manage-Scenes/files/GUID-50275CEE-01E1-4023-897D-E9B573C38126.htm
- Properties: https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Manage-Scenes/files/GUID-A3BAE02C-C0B9-44B9-ABC6-130A2E277D88.htm
- Selection Region: https://help.autodesk.com/cloudhelp/2026/ENU/3DSMax-Basics/files/GUID-35216345-561C-460D-82AD-00E4C2F6716E.htm (2026, provisional in 2027).
- Extended primitives: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/creating_geometry/geometric_primitives/GUID-BF868DCF-12E3-431C-A73B-C16C0FD67C98.html
- Object-space modifiers: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modifiers/files/object-space_modifiers/GUID-B7A81C86-8FAF-4D03-B7D8-4FA5BEAC9CA0.html (feature inventory, not proof of exact menu groups).
- Controllers: https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Animation/files/GUID-3F72F38A-5DE2-4C48-996E-CB0E89CFDAA1.html
- Wire parameters: https://help.autodesk.com/cloudhelp/2027/ENU/3DSMax-Animation/files/GUID-B084D14B-2925-4EA6-890F-4F2564BB9D9A.html

File References/Project are supported by explicit menu-path documentation; extended primitives and modifier groups are provisional inventories. Properties children and individual controller placement need factory comparison. Existing unsupported commands remain pending. No file, geometry, animation or scripting operation is implemented by this change. Next: verify Tools, Group, Views, Graph Editors, Rendering, Customize, Scripting, Help and remaining Create/Modifiers/Animation paths, then audit context states and shortcuts.

## Toolbar visual correction

Replace unavailable flyout glyph with a painted original triangle, retain localized accessibility label, expose horizontal scroll bar even when not hovered. This is a provisional overflow solution, not a certified match of the factory toolbar. Local Rust and GUI checks pending.
