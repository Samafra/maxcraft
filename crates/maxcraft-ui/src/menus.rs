#[derive(Clone, Copy)]
pub enum Entry {
    Action(&'static str),
    Submenu(&'static str, &'static [Entry]),
    Separator,
}
use Entry::{Action as A, Separator as S, Submenu as M};

pub const MENUS: &[(&str, &[Entry])] = &[
    ("File", &[A("New"), A("Reset"), A("Open..."), A("Open Recent"), S, A("Save"), A("Save As..."), A("Save Copy As..."), A("Save Incremental (+)"), S, M("Import", &[A("Import..."), A("Merge..."), A("Replace..."), A("Link FBX...")]), M("Export", &[A("Export..."), A("Export Selected...")]), A("Archive..."), M("References", &[A("Inherit Container"), A("XRef Objects"), A("XRef Scene"), A("Asset Tracking")]), M("Project", &[A("Automatic switch"), A("Recent Projects"), A("Set Active Project..."), A("Create Empty..."), A("Create Default..."), A("Create from Current"), A("Configure User Paths")]), M("Properties", &[A("File Properties..."), A("Summary Info...")]), S, A("Exit")]),
    ("Edit", &[A("Undo"), A("Redo"), S, A("Hold"), A("Fetch"), S, A("Delete"), A("Clone"), A("Select All"), A("Select None"), A("Select Invert"), A("Select By Name"), A("Edit Named Selection Sets"), M("Selection Region", &[A("Window"), A("Crossing"), S, A("Rectangular Selection Region"), A("Circular Selection Region"), A("Fence Selection Region"), A("Lasso Selection Region"), A("Paint Selection Region")]), A("Object Properties"), M("Visibility", &[A("Hide Selection"), A("Hide Unselected"), A("Unhide All"), A("Freeze Selection"), A("Freeze Unselected"), A("Unfreeze All"), A("Isolate Selection"), A("End Isolate Selection")])]),
    ("Tools", &[A("Scene Explorer"), A("Layer Explorer"), A("Link"), A("Unlink"), A("Select and Move"), A("Select and Rotate"), A("Select and Scale"), A("Transform Type-In"), A("Align"), A("Quick Align"), A("Mirror"), A("Array"), A("Spacing Tool"), A("Snapshot"), A("Measure Distance"), A("Manage Layers"), S, M("All Global Explorers", &[A("Scene Explorer"), A("Layer Explorer"), A("Container Explorer")]), A("Local Scene Explorers"), A("New Scene Explorer"), M("Containers", &[A("Inherit Container"), A("Create Container From Selection")]), M("Grids and Snaps", &[A("2D Snap"), A("2.5D Snap"), A("3D Snap"), S, A("Snaps Toggle"), A("Angle Snap Toggle"), A("Percent Snap Toggle"), A("Spinner Snap Toggle"), A("Grid and Snap Settings"), S, A("Home Grid"), A("User Grid 1"), A("User Grid 2"), A("Configure User Grids"), A("AutoGrid")]), M("Working Pivot", &[A("Edit Working Pivot"), A("Use Working Pivot"), A("Show Working Pivot"), A("Pin Working Pivot"), A("Set Working Pivot from Selection"), A("Reset Working Pivot")]), M("Preview - Grab Viewport", &[A("Create Preview Animation"), A("View Preview Animation"), A("Save Preview Animation As...")])]),
    ("Group", &[A("Group..."), A("Ungroup"), A("Open"), A("Close"), A("Attach"), A("Detach"), A("Explode"), S, M("Assembly", &[A("Assemble"), A("Disassemble"), A("Open"), A("Close"), A("Attach"), A("Detach")])]),
    ("Views", &[A("Undo View Change"), A("Redo View Change"), A("Save Active View"), A("Restore Active View"), M("Viewport Configuration", &[A("Layout"), A("Visual Style"), A("Display Performance"), A("Viewport Display"), A("Display Filters"), A("Selection and Gizmos")]), A("Show Selection Sample"), A("Reset Selection Sample"), A("Show Style Sample"), A("Show Grids"), A("Show Safe Frames"), A("Show Transform Gizmo"), A("Expert Mode"), S, M("Viewport Background", &[A("Configure Viewport Background")]), M("Show Materials in Viewport As", &[A("Show Shaded Material in Viewport"), A("Show Realistic Material in Viewport")]), A("Viewport Per-View Settings"), A("SteeringWheels"), A("2D Pan Zoom Mode"), A("Reset 2D Pan Zoom"), A("Maximize Viewport")]),
    ("Create", &[M("Standard Primitives", &[A("Box"), A("Cone"), A("Sphere"), A("GeoSphere"), A("Cylinder"), A("Tube"), A("Torus"), A("Pyramid"), A("Teapot"), A("Plane"), A("TextPlus")]), M("Extended Primitives", &[A("Hedra"), A("Torus Knot"), A("Chamfer Box"), A("Chamfer Cylinder"), A("Oil Tank"), A("Capsule"), A("Spindle"), A("L-Ext"), A("Gengon"), A("C-Ext"), A("RingWave"), A("Hose"), A("Prism")]), M("Shapes", &[A("Line"), A("Rectangle"), A("Circle"), A("Ellipse"), A("Arc"), A("NGon"), A("Text")]), M("Lights", &[A("Standard Light"), A("Photometric Light")]), M("Cameras", &[A("Physical Camera"), A("Free Camera"), A("Target Camera")]), A("Helpers"), A("Space Warps"), A("Systems")]),
    ("Modifiers", &[M("Selection", &[A("Mesh Select"), A("Poly Select"), A("Volume Select"), A("Patch Select"), A("Spline Select"), A("Point Select"), A("Surface Select")]), M("Mesh Editing", &[A("Edit Mesh"), A("Edit Poly"), A("Smooth"), A("TurboSmooth"), A("Symmetry"), A("Shell"), A("Cap Holes"), A("Chamfer"), A("Boolean"), A("Conform"), A("Edit Normals"), A("Edit Patch"), A("MeshSmooth"), A("Optimize"), A("ProOptimizer"), A("Quadify Mesh"), A("Relax"), A("Slice"), A("Tessellate"), A("Vertex Weld"), A("Weighted Normals")]), M("Parametric Deformers", &[A("Bend"), A("Twist"), A("Taper"), A("Noise"), A("Stretch"), A("Skew"), A("Melt"), A("Noise Plus"), A("Push"), A("Ripple"), A("Spherify"), A("Squeeze"), A("Wave"), A("Displace"), A("XForm"), M("Free-Form Deformation", &[A("FFD 2x2x2"), A("FFD 3x3x3"), A("FFD 4x4x4"), A("FFD Box"), A("FFD Cylinder")])]), M("Surface Modeling", &[A("Extrude"), A("Bevel"), A("Bevel Profile"), A("Face Extrude"), A("Lathe"), A("Lattice"), A("Sweep"), A("CrossSection")]), M("Spline Editing", &[A("Edit Spline"), A("Spline Chamfer"), A("Normalize Spline"), A("Renderable Spline"), A("Spline Mirror"), A("Spline Relax")]), M("UV Coordinates", &[A("UVW Map"), A("Unwrap UVW"), A("MapScaler"), A("Projection")]), M("Material Modifiers", &[A("Material"), A("MaterialByElement"), A("VertexPaint")]), M("Animation", &[A("Skin"), A("Morpher"), A("Skin Morph"), A("Skin Wrap"), A("Skin Wrap Patch"), A("Flex"), A("Point Cache"), A("Spline IK Control")])]),
    ("Animation", &[A("Auto Key"), A("Set Key"), A("Time Configuration"), M("Position Controllers", &[A("Spring"), A("Attachment Constraint"), A("Path Constraint"), A("Position Constraint"), A("Surface Constraint")]), M("Rotation Controllers", &[A("Orientation Constraint"), A("LookAt Constraint")]), M("Constraints", &[A("Attachment Constraint"), A("Path Constraint"), A("Position Constraint"), A("Surface Constraint"), A("Orientation Constraint"), A("LookAt Constraint"), A("Link Constraint")]), M("Wire Parameters", &[A("Wire Parameters"), A("Parameter Wiring Dialog")]), A("Animation Controllers"), A("IK Solvers"), A("Motion Paths"), A("Bone Tools")]),
    ("Graph Editors", &[A("Track View - Curve Editor"), A("Track View - Dope Sheet"), A("Schematic View"), A("New Scene Explorer"), S, A("Track View - New Track View"), A("Track View - Track View Sets"), A("New Schematic View")]),
    ("Rendering", &[A("Render Setup..."), A("Render"), A("Render Frame Window"), A("Material Editor"), A("Environment..."), A("Effects..."), A("Render to Texture"), A("Render Elements"), S, M("Material Editors", &[A("Compact Material Editor"), A("Slate Material Editor")]), A("Material Explorer"), A("Color Management"), A("Render Message Window"), A("Bake to Texture"), A("Video Post"), A("Batch Render")]),
    ("Customize", &[A("Customize User Interface..."), A("Menu Editor"), A("Quad Menu Editor"), A("Hotkey Editor"), A("Preferences..."), A("Units Setup..."), A("Grid and Snap Settings"), M("Show UI", &[A("Main Toolbar"), A("Projects Toolbar"), A("Ribbon"), A("Scene Explorer"), A("Command Panel"), A("Track Bar")]), S, M("Workspaces", &[A("Manage Workspaces"), S, M("Scene Explorer", &[A("Dock Scene Explorer Left"), A("Dock Scene Explorer Right"), A("Dock Scene Explorer Top"), A("Dock Scene Explorer Bottom"), A("Float Scene Explorer")]), M("Command Panel", &[A("Dock Command Panel Left"), A("Dock Command Panel Right"), A("Dock Command Panel Top"), A("Dock Command Panel Bottom"), A("Float Command Panel")]), S, A("Group Dock Panels"), A("Separate Dock Panels"), S, M("Projects Toolbar", &[A("Dock Projects Toolbar Top"), A("Dock Projects Toolbar Bottom"), A("Float Projects Toolbar")]), S, A("Lock UI Layout"), A("Save Session Workspace"), A("Restore Session Workspace"), A("Restore Default Workspace")]), A("Save Custom UI Scheme"), A("Load Custom UI Scheme"), A("Custom UI and Defaults Switcher"), A("Plug-in Manager"), A("Configure User Paths"), A("Scene Security Tools")]),
    ("Scripting", &[A("New Script"), A("Open Script..."), A("Run Script..."), A("Script Listener"), A("Script Editor"), S, A("Macro Recorder"), A("Visual Script Editor")]),
    ("Help", &[A("Help"), A("Search Commands"), A("Keyboard Shortcuts"), A("About MaxCraft"), S, A("Scripting Help"), A("Python API Help"), A("Developer Help"), A("What's New"), A("Tutorials")]),
];

pub const PANELS: &[&str] = &["Create", "Modify", "Hierarchy", "Motion", "Display", "Utilities"];
pub const CATEGORIES: &[&str] = &["Geometry", "Shapes", "Lights", "Cameras", "Helpers", "Space Warps", "Systems"];
pub const PRIMITIVES: &[&str] = &["Box", "Sphere", "Cylinder", "Torus", "Teapot", "Cone", "GeoSphere", "Tube", "Pyramid", "Plane", "TextPlus"];
pub const TOOLS: &[&str] = &["Undo", "Redo", "Link", "Unlink", "Bind to Space Warp", "Select", "Select by Name", "Region", "Window/Crossing", "Move", "Rotate", "Scale", "Select and Place", "Use Center", "Select and Manipulate", "Keyboard Shortcut Override Toggle", "Snaps Toggle", "Angle Snap Toggle", "Percent Snap Toggle", "Spinner Snap Toggle", "Edit Named Selection Sets", "Mirror", "Align", "Scene Explorer", "Layer Explorer", "Ribbon", "Curve Editor", "Schematic View", "Material Editor", "Render Setup", "Render Frame Window", "Render"];

pub const SELECTION_FILTERS: &[&str] = &["All", "Geometry", "Shapes", "Lights", "Cameras", "Helpers", "Space Warps", "Systems"];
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
