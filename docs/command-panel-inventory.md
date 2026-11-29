# Command Panel inventory — Create increment

Initial UI-only expansion of the seven Create categories. Catalogs are partial and include older-version names; exact 2027 ordering, plug-in dependent groups and factory defaults are not certified.

| Category | Initial groups |
|---|---|
| Geometry | Standard Primitives, Extended Primitives, Compound Objects, Particle Systems, Patch Grids, NURBS Surfaces |
| Shapes | Splines |
| Lights | Photometric, Standard |
| Cameras | Standard |
| Helpers | Standard |
| Space Warps | Forces, Deflectors, Geometric/Deformable |
| Systems | Standard |

Seven standard primitive parameter forms: Box, Sphere, Cylinder, Cone, Tube, Plane, Teapot. The forms maintain independent session-only drafts, editable methods, numeric and boolean controls, mapping and applicable slice options. Keyboard Entry provides draft coordinates only; Create is disabled. Other object types remain catalog entries with pending parameter panels. No geometry or scene changes. AutoGrid is a UI preference only. Dimension defaults and ranges are provisional unless explicitly documented. Sphere and plane defaults sourced from 2027; cone 2027; box 2022; cylinder and teapot 2023; tube 2026. No claim of complete rollouts (e.g., keyboard dimensions and render multipliers grouping remain incomplete). Existing color/name controls preserved. UI labels use existing canonical keys and Spanish catalog. Distinct context keys for duplicate object/modifier labels remain future work; only standard and extended primitive menu entries are routed automatically.

Sources:
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/GUID-E3CB809D-94ED-4C30-892B-1D12B8721EA5.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/creating_geometry/geometric_primitives/GUID-BF868DCF-12E3-431C-A73B-C16C0FD67C98.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/creating_geometry/geometric_primitives/standard_primitives/GUID-8C7ADB18-A4BF-4B44-826D-3929889939B4.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/creating_geometry/geometric_primitives/standard_primitives/GUID-60C4C0CD-F2C9-41C6-B2FD-99E91BD171EF.html
- https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Modeling/files/creating_geometry/geometric_primitives/standard_primitives/GUID-B0D89605-9F07-4DAB-8FF8-1BCF89C19747.html
- https://help.autodesk.com/cloudhelp/2022/ENU/3DSMax-Modeling/files/GUID-95F876F8-462B-4A31-A320-D339B97B049E.htm
- https://help.autodesk.com/cloudhelp/2023/ENU/3DSMax-Modeling/files/GUID-4F8C1168-C1D2-4348-AC1F-394A055DBE4C.htm
- https://help.autodesk.com/cloudhelp/2023/ENU/3DSMax-Modeling/files/GUID-72B0B5B6-8D56-4DD9-BB3E-7DB87D430C4E.htm
- https://help.autodesk.com/cloudhelp/2026/ENU/3DSMax-Modeling/files/GUID-AE358437-2C1F-459C-82D5-526DA7B20B6E.htm
- https://help.autodesk.com/cloudhelp/2026/ENU/3DSMax-Modeling/files/GUID-2B2647E7-4874-4E33-AC5A-B4684BD5E77A.htm

Pending: remaining primitive forms, complete categories and context routing, remaining five command tabs, all engines, exact visual parity and native validation. Local Cargo/Clippy checks not run. No Actions.

## Remaining command panels — empty-scene increment

Modify: empty stack and disabled controls. Hierarchy: Pivot, IK and Link Info with disabled object controls. Motion: Parameters and Trajectories with no fabricated controllers or keys. Display: independent session-only color and hide-category preferences, plus disabled object properties/hide/freeze/link controls. Utilities: provisional utility button inventory, More dropdown, selection and close; no actual utilities execute. Existing Create forms unchanged. This is an initial subset of controls, not exact factory order or complete rollouts. In particular no selected-object panels, modifier sets, utility dialog, or real display effects. No new dependencies; Cargo.lock retained byte-for-byte.

References: https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/command_panel/GUID-022DD0C5-CDC2-4118-94EB-68C3CACA7C34.html ; https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Animation/files/hierarchies_and_kinematics/hierarchy_panel_commands/pivot/GUID-6872F014-4785-43D9-A83B-C774507907B3.html ; https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Animation/files/working_with_controllers/motion_panel_commands/GUID-1E3D135A-83E2-4392-AEA8-82DA58EF3CE0.html ; https://help.autodesk.com/cloudhelp/2026/ENU/3DSMax-Basics/files/GUID-E6C6346B-436A-47B6-9952-43815529CCA5.htm ; https://help.autodesk.com/cloudhelp/2027/ENU/3dsMax-Basics/files/3ds_max_interface_overview/command_panel/utilities_panel/GUID-B5F0E068-0C57-4666-8E3A-6C1371E413BA.html . Display and some hierarchy/motion details use prior-version references; exact 2027 state pending. Local checks pending.
