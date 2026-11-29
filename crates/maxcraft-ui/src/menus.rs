#[derive(Clone, Copy)]
pub enum Entry {
    Action(&'static str),
    Submenu(&'static str, &'static [Entry]),
    Separator,
}
use Entry::{Action as A, Separator as S, Submenu as M};

pub const MENUS: &[(&str, &[Entry])] = &[
    ("File", &[A("New"), A("Reset"), A("Open..."), A("Open Recent"), S, A("Save"), A("Save As..."), A("Save Copy As..."), S, M("Import", &[A("Import..."), A("Merge..."), A("Replace..."), A("Link FBX...")]), M("Export", &[A("Export..."), A("Export Selected...")]), A("Archive..."), A("Reference"), S, A("Exit")]),
    ("Edit", &[A("Undo"), A("Redo"), S, A("Hold"), A("Fetch"), S, A("Delete"), A("Clone"), A("Select All"), A("Select None"), A("Select Invert"), A("Select By Name"), A("Selection Region"), A("Object Properties")]),
    ("Tools", &[A("Scene Explorer"), A("Layer Explorer"), A("Select and Move"), A("Select and Rotate"), A("Select and Scale"), A("Transform Type-In"), A("Align"), A("Mirror"), A("Array"), A("Snapshot"), A("Measure Distance"), A("Manage Layers")]),
    ("Group", &[A("Group..."), A("Ungroup"), A("Open"), A("Close"), A("Attach"), A("Detach"), A("Explode")]),
    ("Views", &[A("Undo View Change"), A("Redo View Change"), A("Save Active View"), A("Restore Active View"), M("Viewport Configuration", &[A("Layout"), A("Visual Style"), A("Display Performance")]), A("Show Grids"), A("Show Transform Gizmo"), A("Expert Mode")]),
    ("Create", &[M("Standard Primitives", &[A("Box"), A("Cone"), A("Sphere"), A("GeoSphere"), A("Cylinder"), A("Tube"), A("Torus"), A("Pyramid"), A("Teapot"), A("Plane"), A("TextPlus")]), M("Shapes", &[A("Line"), A("Rectangle"), A("Circle"), A("Ellipse"), A("Arc"), A("NGon"), A("Text")]), M("Lights", &[A("Standard Light"), A("Photometric Light")]), M("Cameras", &[A("Physical Camera"), A("Free Camera"), A("Target Camera")]), A("Helpers"), A("Space Warps"), A("Systems")]),
    ("Modifiers", &[M("Selection", &[A("Mesh Select"), A("Poly Select"), A("Volume Select")]), M("Mesh Editing", &[A("Edit Mesh"), A("Edit Poly"), A("Smooth"), A("TurboSmooth"), A("Symmetry"), A("Shell")]), M("Parametric Deformers", &[A("Bend"), A("Twist"), A("Taper"), A("Noise"), A("Stretch"), A("Skew")]), M("UV Coordinates", &[A("UVW Map"), A("Unwrap UVW")]), M("Animation", &[A("Skin"), A("Morpher")])]),
    ("Animation", &[A("Auto Key"), A("Set Key"), A("Time Configuration"), A("Animation Controllers"), A("Constraints"), A("IK Solvers"), A("Motion Paths"), A("Bone Tools")]),
    ("Graph Editors", &[A("Track View - Curve Editor"), A("Track View - Dope Sheet"), A("Schematic View"), A("New Scene Explorer")]),
    ("Rendering", &[A("Render Setup..."), A("Render"), A("Render Frame Window"), A("Material Editor"), A("Environment..."), A("Effects..."), A("Render to Texture"), A("Render Elements")]),
    ("Customize", &[A("Customize User Interface..."), A("Menu Editor"), A("Hotkey Editor"), A("Preferences..."), A("Units Setup..."), A("Grid and Snap Settings"), M("Show UI", &[A("Main Toolbar"), A("Ribbon"), A("Scene Explorer"), A("Command Panel"), A("Track Bar")])]),
    ("Scripting", &[A("New Script"), A("Open Script..."), A("Run Script..."), A("Script Listener"), A("Script Editor")]),
    ("Help", &[A("Help"), A("Search Commands"), A("Keyboard Shortcuts"), A("About MaxCraft")]),
];

pub const PANELS: &[&str] = &["Create", "Modify", "Hierarchy", "Motion", "Display", "Utilities"];
pub const CATEGORIES: &[&str] = &["Geometry", "Shapes", "Lights", "Cameras", "Helpers", "Space Warps", "Systems"];
pub const PRIMITIVES: &[&str] = &["Box", "Sphere", "Cylinder", "Torus", "Teapot", "Cone", "GeoSphere", "Tube", "Pyramid", "Plane", "TextPlus"];
pub const TOOLS: &[&str] = &["Undo", "Redo", "Link", "Unlink", "Bind to Space Warp", "Select", "Select by Name", "Region", "Window/Crossing", "Move", "Rotate", "Scale", "Select and Place", "Use Center", "Select and Manipulate", "Keyboard Shortcut Override Toggle", "Snaps Toggle", "Angle Snap Toggle", "Percent Snap Toggle", "Spinner Snap Toggle", "Edit Named Selection Sets", "Mirror", "Align", "Scene Explorer", "Layer Explorer", "Ribbon", "Curve Editor", "Schematic View", "Material Editor", "Render Setup", "Render Frame Window", "Render"];

pub const SELECTION_FILTERS: &[&str] = &["All", "Geometry", "Shapes", "Lights", "Cameras", "Helpers", "Space Warps"];
pub const COORDINATE_SYSTEMS: &[&str] = &["View", "Screen", "World", "Parent", "Local", "Gimbal", "Grid", "Working", "Pick"];
pub const GEOMETRY_GROUPS: &[&str] = &["Standard Primitives", "Extended Primitives", "Compound Objects", "Particle Systems", "Patch Grids", "NURBS Surfaces"];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn top_level_menu_names_are_unique() {
        let mut names = std::collections::HashSet::new();
        for (name, entries) in MENUS {
            assert!(names.insert(name));
            assert!(!entries.is_empty());
        }
    }
    #[test]
    fn six_command_panels_and_standard_primitives() {
        assert_eq!(PANELS.len(), 6);
        assert!(PRIMITIVES.contains(&"Teapot"));
    }
}

#[cfg(test)]
mod localization_tests {
    use super::*;
    use maxcraft_i18n::Locale;

    fn check(entries: &[Entry]) {
        for entry in entries {
            match *entry {
                Entry::Action(key) => assert!(Locale::Es.has_translation(key), "{key}"),
                Entry::Submenu(key, children) => {
                    assert!(Locale::Es.has_translation(key), "{key}");
                    check(children);
                }
                Entry::Separator => {}
            }
        }
    }

    #[test]
    fn spanish_covers_initial_menu_catalog() {
        for (key, entries) in MENUS {
            assert!(Locale::Es.has_translation(key), "{key}");
            check(entries);
        }
        for key in PANELS.iter().chain(CATEGORIES).chain(PRIMITIVES).chain(TOOLS).chain(SELECTION_FILTERS).chain(COORDINATE_SYSTEMS).chain(GEOMETRY_GROUPS) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
