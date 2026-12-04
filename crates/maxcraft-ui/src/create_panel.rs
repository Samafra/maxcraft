//! Creation catalogs and UI-only primitive parameter drafts.
use crate::menus;
use eframe::egui::{self, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

pub(crate) fn groups(category: usize) -> &'static [&'static str] {
    match category {
        0 => menus::GEOMETRY_GROUPS,
        1 => &["Splines"],
        2 => &["Photometric", "Standard"],
        3 => &["Standard"],
        4 => &["Standard"],
        5 => &["Forces", "Deflectors", "Geometric/Deformable"],
        6 => &["Standard"],
        _ => &[],
    }
}

pub(crate) fn object_types(category: usize, group: &str) -> &'static [&'static str] {
    match (category, group) {
        (0, "Standard Primitives") => menus::PRIMITIVES,
        (0, "Extended Primitives") => &["Hedra", "Torus Knot", "Chamfer Box", "Chamfer Cylinder", "Oil Tank", "Capsule", "Spindle", "L-Ext", "Gengon", "C-Ext", "RingWave", "Hose", "Prism"],
        (0, "Compound Objects") => &crate::sample_compounds::KINDS,
        (0, "Particle Systems") => &["Spray", "Snow", "Super Spray", "Blizzard", "PArray", "PCloud"],
        (0, "Patch Grids") => &["Quad Patch", "Tri Patch"],
        (0, "NURBS Surfaces") => &["Point Surf", "CV Surf"],
        (1, "Splines") => &["Line", "Rectangle", "Circle", "Ellipse", "Arc", "NGon", "Star", "Text", "Helix", "Donut", "Section"],
        (2, "Photometric") => &crate::sample_lights_cameras::PHOTOMETRIC,
        (2, "Standard") => &crate::sample_lights_cameras::LIGHTS,
        (3, "Standard") => &crate::sample_lights_cameras::CAMERAS,
        (4, "Standard") => &crate::sample_utilities::HELPERS,
        (5, "Forces") => &crate::sample_utilities::FORCES,
        (5, "Deflectors") => &crate::sample_utilities::DEFLECTORS,
        (5, "Geometric/Deformable") => &crate::sample_utilities::DEFORMERS,
        (6, "Standard") => &crate::sample_utilities::SYSTEMS,
        _ => &[],
    }
}

// Only unambiguous existing menu entries are routed here. Names such as
// Boolean and Push can also identify modifiers, so do not route those by label.
pub(crate) fn primitive_group(key: &str) -> Option<&'static str> {
    ["Standard Primitives", "Extended Primitives"]
        .into_iter().find(|group| object_types(0, group).contains(&key))
}

#[derive(Clone, Copy)]
enum Field {
    Number(&'static str, f64, f64, f64),
    Integer(&'static str, i32, i32, i32),
    Flag(&'static str, bool),
    Choice(&'static str, &'static [&'static str], usize),
}

struct Form {
    key: &'static str,
    methods: &'static [&'static str],
    method: usize,
    fields: &'static [Field],
}

const FORMS: &[Form] = &[
    Form {
        key: "Box", methods: &["Cube", "Box"], method: 1,
        fields: &[Field::Number("Length", 0.0, 0.0, 1000000.0), Field::Number("Width", 0.0, 0.0, 1000000.0), Field::Number("Height", 0.0, -1000000.0, 1000000.0), Field::Integer("Length Segs", 1, 1, 1000), Field::Integer("Width Segs", 1, 1, 1000), Field::Integer("Height Segs", 1, 1, 1000), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)],
    },
    Form {
        key: "Sphere", methods: &["Edge", "Center"], method: 1,
        fields: &[Field::Number("Radius", 0.0, 0.0, 1000000.0), Field::Integer("Segments", 32, 4, 1500), Field::Flag("Smooth", true), Field::Number("Hemisphere", 0.0, 0.0, 1.0), Field::Choice("Hemisphere Method", &["Chop", "Squash"], 0), Field::Flag("Slice On", false), Field::Number("Slice From", 0.0, -360.0, 360.0), Field::Number("Slice To", 0.0, -360.0, 360.0), Field::Flag("Base To Pivot", false), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)],
    },
    Form {
        key: "Cylinder", methods: &["Edge", "Center"], method: 1,
        fields: &[Field::Number("Radius", 0.0, 0.0, 1000000.0), Field::Number("Height", 0.0, -1000000.0, 1000000.0), Field::Integer("Height Segments", 5, 1, 1000), Field::Integer("Cap Segments", 1, 1, 1000), Field::Integer("Sides", 18, 3, 1000), Field::Flag("Smooth", true), Field::Flag("Slice On", false), Field::Number("Slice From", 0.0, -360.0, 360.0), Field::Number("Slice To", 0.0, -360.0, 360.0), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)],
    },
    Form {
        key: "Cone", methods: &["Edge", "Center"], method: 1,
        fields: &[Field::Number("Radius 1", 0.0, 0.0, 1000000.0), Field::Number("Radius 2", 0.0, 0.0, 1000000.0), Field::Number("Height", 0.0, -1000000.0, 1000000.0), Field::Integer("Height Segments", 5, 1, 1000), Field::Integer("Cap Segments", 1, 1, 1000), Field::Integer("Sides", 24, 3, 1000), Field::Flag("Smooth", true), Field::Flag("Slice On", false), Field::Number("Slice From", 0.0, -360.0, 360.0), Field::Number("Slice To", 0.0, -360.0, 360.0), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)],
    },
    Form {
        key: "Tube", methods: &["Edge", "Center"], method: 1,
        fields: &[Field::Number("Radius 1", 0.0, 0.0, 1000000.0), Field::Number("Radius 2", 0.0, 0.0, 1000000.0), Field::Number("Height", 0.0, -1000000.0, 1000000.0), Field::Integer("Height Segments", 5, 1, 1000), Field::Integer("Cap Segments", 1, 1, 1000), Field::Integer("Sides", 18, 3, 1000), Field::Flag("Smooth", true), Field::Flag("Slice On", false), Field::Number("Slice From", 0.0, -360.0, 360.0), Field::Number("Slice To", 0.0, -360.0, 360.0), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)],
    },
    Form {
        key: "Plane", methods: &["Rectangle", "Square"], method: 0,
        fields: &[Field::Number("Length", 0.0, 0.0, 1000000.0), Field::Number("Width", 0.0, 0.0, 1000000.0), Field::Integer("Length Segs", 4, 1, 1000), Field::Integer("Width Segs", 4, 1, 1000), Field::Number("Scale", 1.0, 0.0, 1000000.0), Field::Number("Density", 1.0, 0.0, 1000000.0), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)],
    },
    Form {
        key: "Teapot", methods: &["Edge", "Center"], method: 1,
        fields: &[Field::Number("Radius", 0.0, 0.0, 1000000.0), Field::Integer("Segments", 4, 1, 1000), Field::Flag("Smooth", true), Field::Flag("Body", true), Field::Flag("Handle", true), Field::Flag("Spout", true), Field::Flag("Lid", true), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)],
    },
    Form { key: "GeoSphere", methods: &["Edge", "Center"], method: 1, fields: &[Field::Number("Radius", 30.0, 0.0, 1000000.0), Field::Integer("Segments", 4, 1, 16), Field::Choice("Base Type", &["Tetra", "Octa", "Icosa"], 2), Field::Flag("Hemisphere", false), Field::Flag("Smooth", true), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Torus", methods: &["Edge", "Center"], method: 1, fields: &[Field::Number("Radius 1", 35.0, 0.0, 1000000.0), Field::Number("Radius 2", 12.0, 0.0, 1000000.0), Field::Integer("Rotation", 0, -360, 360), Field::Integer("Twist", 0, -360, 360), Field::Integer("Segments", 24, 3, 128), Field::Integer("Sides", 12, 3, 64), Field::Flag("Smooth", true), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Pyramid", methods: &["Base", "Center"], method: 1, fields: &[Field::Number("Width", 40.0, 0.0, 1000000.0), Field::Number("Depth", 40.0, 0.0, 1000000.0), Field::Number("Height", 40.0, 0.0, 1000000.0), Field::Integer("Width Segs", 1, 1, 64), Field::Integer("Depth Segs", 1, 1, 64), Field::Integer("Height Segs", 1, 1, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Hedra", methods: &["Center"], method: 0, fields: &[Field::Number("Radius", 35.0, 0.0, 1000000.0), Field::Choice("Family", &["Tetra", "Cube/Octa", "Dodec/Icosa", "Star 1", "Star 2"], 0), Field::Number("P", 0.5, 0.0, 1.0), Field::Number("Q", 0.5, 0.0, 1.0), Field::Number("Scale", 1.0, 0.1, 10.0), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Torus Knot", methods: &["Center"], method: 0, fields: &[Field::Number("Radius", 35.0, 0.0, 1000000.0), Field::Number("Radius 2", 8.0, 0.0, 1000000.0), Field::Integer("P", 2, 1, 12), Field::Integer("Q", 3, 1, 12), Field::Integer("Segments", 48, 8, 128), Field::Integer("Sides", 12, 3, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Chamfer Box", methods: &["Cube", "Box"], method: 1, fields: &[Field::Number("Length", 40.0, 0.0, 1000000.0), Field::Number("Width", 30.0, 0.0, 1000000.0), Field::Number("Height", 25.0, 0.0, 1000000.0), Field::Number("Fillet", 5.0, 0.0, 1000000.0), Field::Integer("Length Segs", 1, 1, 64), Field::Integer("Width Segs", 1, 1, 64), Field::Integer("Height Segs", 1, 1, 64), Field::Integer("Fillet Segs", 3, 1, 16), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Chamfer Cylinder", methods: &["Edge", "Center"], method: 1, fields: &[Field::Number("Radius", 30.0, 0.0, 1000000.0), Field::Number("Height", 45.0, 0.0, 1000000.0), Field::Number("Fillet", 5.0, 0.0, 1000000.0), Field::Integer("Height Segments", 3, 1, 64), Field::Integer("Fillet Segs", 3, 1, 16), Field::Integer("Sides", 18, 3, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Oil Tank", methods: &["Edge", "Center"], method: 1, fields: &[Field::Number("Radius", 30.0, 0.0, 1000000.0), Field::Number("Height", 55.0, 0.0, 1000000.0), Field::Number("Cap Height", 12.0, 0.0, 1000000.0), Field::Integer("Height Segments", 3, 1, 64), Field::Integer("Cap Segments", 4, 1, 32), Field::Integer("Sides", 18, 3, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Capsule", methods: &["Edge", "Center"], method: 1, fields: &[Field::Number("Radius", 20.0, 0.0, 1000000.0), Field::Number("Height", 55.0, 0.0, 1000000.0), Field::Integer("Height Segments", 3, 1, 64), Field::Integer("Sides", 18, 3, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Spindle", methods: &["Edge", "Center"], method: 1, fields: &[Field::Number("Radius", 30.0, 0.0, 1000000.0), Field::Number("Height", 60.0, 0.0, 1000000.0), Field::Number("Cap Height", 15.0, 0.0, 1000000.0), Field::Integer("Height Segments", 3, 1, 64), Field::Integer("Sides", 18, 3, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "L-Ext", methods: &["Corner", "Center"], method: 1, fields: &[Field::Number("Length", 50.0, 0.0, 1000000.0), Field::Number("Width", 40.0, 0.0, 1000000.0), Field::Number("Height", 30.0, 0.0, 1000000.0), Field::Number("Thickness", 12.0, 0.0, 1000000.0), Field::Integer("Length Segs", 1, 1, 64), Field::Integer("Width Segs", 1, 1, 64), Field::Integer("Height Segs", 1, 1, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Gengon", methods: &["Edge", "Center"], method: 1, fields: &[Field::Number("Radius", 30.0, 0.0, 1000000.0), Field::Number("Height", 40.0, 0.0, 1000000.0), Field::Integer("Sides", 6, 3, 32), Field::Number("Fillet", 4.0, 0.0, 1000000.0), Field::Integer("Fillet Segs", 3, 1, 16), Field::Integer("Height Segments", 1, 1, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "C-Ext", methods: &["Corner", "Center"], method: 1, fields: &[Field::Number("Length", 50.0, 0.0, 1000000.0), Field::Number("Width", 40.0, 0.0, 1000000.0), Field::Number("Height", 30.0, 0.0, 1000000.0), Field::Number("Thickness", 10.0, 0.0, 1000000.0), Field::Integer("Length Segs", 1, 1, 64), Field::Integer("Height Segs", 1, 1, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "RingWave", methods: &["Center"], method: 0, fields: &[Field::Number("Radius", 35.0, 0.0, 1000000.0), Field::Number("Radius 2", 22.0, 0.0, 1000000.0), Field::Number("Height", 8.0, 0.0, 1000000.0), Field::Integer("Waves", 6, 1, 16), Field::Number("Amplitude", 5.0, 0.0, 1000000.0), Field::Integer("Segments", 48, 8, 128), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Hose", methods: &["Center"], method: 0, fields: &[Field::Number("Radius", 20.0, 0.0, 1000000.0), Field::Number("Height", 60.0, 0.0, 1000000.0), Field::Integer("Cycles", 5, 1, 16), Field::Integer("Segments", 40, 4, 128), Field::Integer("Sides", 12, 3, 64), Field::Flag("Smooth", true), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
    Form { key: "Prism", methods: &["Base", "Center"], method: 1, fields: &[Field::Number("Side 1", 40.0, 0.0, 1000000.0), Field::Number("Side 2", 40.0, 0.0, 1000000.0), Field::Number("Side 3", 40.0, 0.0, 1000000.0), Field::Number("Height", 40.0, 0.0, 1000000.0), Field::Integer("Height Segments", 1, 1, 64), Field::Flag("Generate Mapping Coords", true), Field::Flag("Real-World Map Size", false)] },
];

// These forms intentionally produce no Primitive or scene entity. Keep them
// separate from FORMS, which has a bounded graphical sample implementation.
const DEFERRED_FORMS: &[Form] = &[
    Form { key: "TextPlus", methods: &["Center"], method: 0, fields: &[Field::Number("Size", 30.0, 0.1, 100000.0), Field::Number("Extrude", 0.0, 0.0, 100000.0), Field::Number("Width", 100.0, 0.1, 100000.0), Field::Flag("Generate Mapping Coords", true)] },
    Form { key: "Text", methods: &["Center"], method: 0, fields: &[Field::Number("Size", 30.0, 0.1, 100000.0), Field::Number("Kerning", 0.0, -1000.0, 1000.0), Field::Number("Leading", 0.0, -1000.0, 1000.0)] },
    Form { key: "Donut", methods: &["Center"], method: 0, fields: &[Field::Number("Radius 1", 30.0, 0.1, 100000.0), Field::Number("Radius 2", 15.0, 0.1, 100000.0), Field::Integer("Steps", 6, 0, 100), Field::Flag("Optimize", true)] },
    Form { key: "Section", methods: &["Center"], method: 0, fields: &[Field::Number("Length", 50.0, 0.1, 100000.0), Field::Number("Width", 50.0, 0.1, 100000.0)] },
    Form { key: "Spray", methods: &["Center"], method: 0, fields: &[Field::Integer("Viewport Count", 100, 0, 100000), Field::Integer("Render Count", 1000, 0, 1000000), Field::Number("Speed", 10.0, 0.0, 100000.0), Field::Number("Variation", 0.0, 0.0, 100.0), Field::Number("Particle Size", 2.0, 0.1, 100000.0), Field::Integer("Start Frame", 0, -100000, 100000), Field::Integer("Life", 30, 1, 100000), Field::Integer("Seed", 1, 0, 1000000)] },
    Form { key: "Snow", methods: &["Center"], method: 0, fields: &[Field::Integer("Viewport Count", 100, 0, 100000), Field::Integer("Render Count", 1000, 0, 1000000), Field::Number("Speed", 10.0, 0.0, 100000.0), Field::Number("Variation", 0.0, 0.0, 100.0), Field::Number("Particle Size", 2.0, 0.1, 100000.0), Field::Integer("Start Frame", 0, -100000, 100000), Field::Integer("Life", 30, 1, 100000), Field::Integer("Seed", 1, 0, 1000000)] },
    Form { key: "Super Spray", methods: &["Center"], method: 0, fields: &[Field::Integer("Viewport Count", 100, 0, 100000), Field::Integer("Render Count", 1000, 0, 1000000), Field::Number("Speed", 10.0, 0.0, 100000.0), Field::Number("Variation", 0.0, 0.0, 100.0), Field::Number("Particle Size", 2.0, 0.1, 100000.0), Field::Integer("Start Frame", 0, -100000, 100000), Field::Integer("Life", 30, 1, 100000), Field::Integer("Seed", 1, 0, 1000000)] },
    Form { key: "Blizzard", methods: &["Center"], method: 0, fields: &[Field::Integer("Viewport Count", 100, 0, 100000), Field::Integer("Render Count", 1000, 0, 1000000), Field::Number("Speed", 10.0, 0.0, 100000.0), Field::Number("Variation", 0.0, 0.0, 100.0), Field::Number("Particle Size", 2.0, 0.1, 100000.0), Field::Integer("Start Frame", 0, -100000, 100000), Field::Integer("Life", 30, 1, 100000), Field::Integer("Seed", 1, 0, 1000000)] },
    Form { key: "PArray", methods: &["Center"], method: 0, fields: &[Field::Integer("Viewport Count", 100, 0, 100000), Field::Integer("Render Count", 1000, 0, 1000000), Field::Number("Speed", 10.0, 0.0, 100000.0), Field::Number("Variation", 0.0, 0.0, 100.0), Field::Number("Particle Size", 2.0, 0.1, 100000.0), Field::Integer("Start Frame", 0, -100000, 100000), Field::Integer("Life", 30, 1, 100000), Field::Integer("Seed", 1, 0, 1000000)] },
    Form { key: "PCloud", methods: &["Center"], method: 0, fields: &[Field::Integer("Viewport Count", 100, 0, 100000), Field::Integer("Render Count", 1000, 0, 1000000), Field::Number("Speed", 10.0, 0.0, 100000.0), Field::Number("Variation", 0.0, 0.0, 100.0), Field::Number("Particle Size", 2.0, 0.1, 100000.0), Field::Integer("Start Frame", 0, -100000, 100000), Field::Integer("Life", 30, 1, 100000), Field::Integer("Seed", 1, 0, 1000000)] },
    Form { key: "Quad Patch", methods: &["Center"], method: 0, fields: &[Field::Number("Length", 50.0, 0.1, 100000.0), Field::Number("Width", 50.0, 0.1, 100000.0), Field::Integer("Length Segs", 4, 1, 100), Field::Integer("Width Segs", 4, 1, 100), Field::Flag("Generate Mapping Coords", true)] },
    Form { key: "Tri Patch", methods: &["Center"], method: 0, fields: &[Field::Number("Length", 50.0, 0.1, 100000.0), Field::Number("Width", 50.0, 0.1, 100000.0), Field::Integer("Length Segs", 4, 1, 100), Field::Integer("Width Segs", 4, 1, 100), Field::Flag("Generate Mapping Coords", true)] },
    Form { key: "Point Surf", methods: &["Center"], method: 0, fields: &[Field::Number("Length", 50.0, 0.1, 100000.0), Field::Number("Width", 50.0, 0.1, 100000.0), Field::Integer("U Points", 4, 2, 64), Field::Integer("V Points", 4, 2, 64), Field::Flag("Generate Mapping Coords", true)] },
    Form { key: "CV Surf", methods: &["Center"], method: 0, fields: &[Field::Number("Length", 50.0, 0.1, 100000.0), Field::Number("Width", 50.0, 0.1, 100000.0), Field::Integer("U Points", 4, 2, 64), Field::Integer("V Points", 4, 2, 64), Field::Flag("Generate Mapping Coords", true)] },
];

#[derive(Default)]
struct Values {
    method: usize,
    fields: Vec<Field>,
    position: [f64; 3],
}

#[derive(Default)]
pub(crate) struct CreateDrafts {
    values: std::collections::BTreeMap<&'static str, Values>,
    deferred_text: std::collections::BTreeMap<&'static str, String>,
    pub(crate) auto_grid: bool,
    pub(crate) splines: crate::sample_splines::Creation,
    pub(crate) compounds: crate::sample_compounds::Creation,
    pub(crate) devices: crate::sample_lights_cameras::Creation,
    pub(crate) utilities: crate::sample_utilities::Creation,
}

impl CreateDrafts {
    fn values(&mut self, form: &Form) -> &mut Values {
        self.values.entry(form.key).or_insert_with(|| Values {
            method: form.method,
            fields: form.fields.to_vec(),
            position: [0.0; 3],
        })
    }

    fn deferred_ui(&mut self, ui: &mut egui::Ui, locale: Locale, form: &Form) {
        ui.push_id(("deferred_creation", form.key), |ui| {
            ui.strong(locale.text(form.key));
            ui.weak(locale.text("Parameter draft only; creation requires an engine."));
            egui::CollapsingHeader::new(locale.text("Parameters")).default_open(true).show(ui, |ui| {
                if matches!(form.key, "Text" | "TextPlus") {
                    let text = self.deferred_text.entry(form.key).or_default();
                    ui.label(locale.text("Text"));
                    ui.add(egui::TextEdit::multiline(text).char_limit(1024).desired_width(ui.available_width()));
                }
                edit_fields(ui, locale, &mut self.values(form).fields);
                if ui.button(locale.text("Reset Parameters")).clicked() {
                    self.values.remove(form.key);
                    self.deferred_text.remove(form.key);
                }
            });
            ui.add_enabled(false, egui::Button::new(locale.text("Create")))
                .on_disabled_hover_text(locale.text("Pending geometry engine"));
        });
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, primitive: Option<&str>, category: usize, group: &str, enabled:bool) -> Option<Primitive> {
        if let Some(form) = DEFERRED_FORMS.iter().find(|form| Some(form.key) == primitive && object_types(category, group).contains(&form.key)) {
            self.deferred_ui(ui, locale, form);
            return None;
        }
        let form = if category == 0 && matches!(group,"Standard Primitives"|"Extended Primitives") {
            FORMS.iter().find(|form| Some(form.key) == primitive)
        } else {
            None
        };
        let Some(form) = form else {
            egui::CollapsingHeader::new(locale.text("Creation Method")).show(ui, |ui| {
                ui.label(locale.text("Pending geometry engine"));
            });
            egui::CollapsingHeader::new(locale.text("Parameters")).default_open(true).show(ui, |ui| {
                ui.label(locale.text("Parameters will appear when implemented."));
            });
            return None;
        };
        let values = self.values(form);
        let mut keyboard=false;
        let mut create=false;
        ui.push_id(form.key, |ui| {
            // Keep the preview and creation action ahead of long parameter forms.
            // Editing a field schedules a repaint, so the preview follows the draft.
            let sample=Primitive::from_values(form,values);
            crate::sample_primitives::preview(ui,locale,&sample);
            create=ui.add_enabled(enabled && sample.valid(),egui::Button::new(locale.text("Create Primitive Sample"))).clicked();
            if !sample.valid(){ui.weak(locale.text("Enter valid primitive dimensions."));}
            egui::CollapsingHeader::new(locale.text("Creation Method")).default_open(true).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, key) in form.methods.iter().enumerate() {
                        ui.radio_value(&mut values.method, index, locale.text(key));
                    }
                });
            });
            egui::CollapsingHeader::new(locale.text("Keyboard Entry")).show(ui, |ui| {
                for (index, key) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(locale.text(key));
                        ui.add_sized(Vec2::new(theme::PARAMETER_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT),
                            egui::DragValue::new(&mut values.position[index]).range(-42.0..=42.0).speed(theme::PARAMETER_SPEED));
                    });
                }
                keyboard=ui.add_enabled(enabled && Primitive::from_values(form,values).valid(),egui::Button::new(locale.text("Create"))).clicked();
                ui.weak(locale.text("Sample coordinates only"));
            });
            egui::CollapsingHeader::new(locale.text("Parameters")).default_open(true).show(ui, |ui| {
                edit_fields(ui,locale,&mut values.fields);
                ui.weak(locale.text("Creation settings only"));
            });
        });
        if keyboard || create{
            let mut sample=Primitive::from_values(form,values);
            sample.keyboard=keyboard;
            Some(sample)
        }else{None}
    }
}

// One shared parameter renderer for creation and the editable base-object draft.
fn edit_fields(ui:&mut egui::Ui,locale:Locale,fields:&mut [Field]){
    let slice_on = fields.iter().any(|field| matches!(field, Field::Flag("Slice On", true)));
    let mapping = fields.iter().any(|field| matches!(field, Field::Flag("Generate Mapping Coords", true)));
    for field in fields {
        match field {
            Field::Number(key, value, min, max) => {
                let active = !matches!(*key, "Slice From" | "Slice To") || slice_on;
                ui.horizontal_wrapped(|ui| {
                    ui.label(locale.text(key));
                    ui.add_enabled_ui(active, |ui| {
                        ui.add_sized(Vec2::new(theme::PARAMETER_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT),
                            egui::DragValue::new(value).range(*min..=*max).speed(theme::PARAMETER_SPEED));
                    });
                });
            }
            Field::Integer(key, value, min, max) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(locale.text(key));
                    ui.add_sized(Vec2::new(theme::PARAMETER_WIDTH, theme::PRIMITIVE_BUTTON_HEIGHT),
                        egui::DragValue::new(value).range(*min..=*max).speed(1.0));
                });
            }
            Field::Flag(key, value) => {
                ui.add_enabled_ui(*key != "Real-World Map Size" || mapping, |ui| {
                    ui.checkbox(value, locale.text(key));
                });
            }
            Field::Choice(key, options, value) => {
                ui.label(locale.text(key));
                ui.horizontal_wrapped(|ui| {
                    for (index, option) in options.iter().enumerate() {
                        ui.radio_value(value, index, locale.text(option));
                    }
                });
            }
        }
    }

}

// Integer thousandths avoid floating-point equality in undo snapshots.
// UI input is bounded by the form; no actual geometry is evaluated.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Primitive{
    key:&'static str,method:usize,values:Vec<i64>,position:[i64;3],keyboard:bool,
}
impl Primitive{
    fn form(&self)->&'static Form{FORMS.iter().find(|f|f.key==self.key).expect("known primitive form")}
    fn from_values(form:&Form,values:&Values)->Self{
        let fields=values.fields.iter().map(|field|match *field{
            Field::Number(_,v,_,_)=>(v*1000.0).round() as i64,
            Field::Integer(_,v,_,_)=>i64::from(v),
            Field::Flag(_,v)=>i64::from(u8::from(v)),
            Field::Choice(_,_,v)=>v as i64,
        }).collect();
        Self{key:form.key,method:values.method,values:fields,position:values.position.map(|v|(v*1000.0).round() as i64),keyboard:false}
    }
    fn to_values(&self)->Values{
        let mut fields=self.form().fields.to_vec();
        for (field,v) in fields.iter_mut().zip(&self.values){
            match field{
                Field::Number(_,n,min,max)=>*n=(*v as f64/1000.0).clamp(*min,*max),
                Field::Integer(_,n,min,max)=>*n=(*v as i32).clamp(*min,*max),
                Field::Flag(_,n)=>*n = *v!=0,
                Field::Choice(_,options,n)=>*n=(*v as usize).min(options.len()-1),
            }
        }
        Values{method:self.method,fields,position:self.position.map(|v|v as f64/1000.0)}
    }
    pub(crate) fn key(&self)->&'static str{self.key}
    pub(crate) fn number(&self,key:&str,fallback:f32)->f32{
        self.form().fields.iter().zip(&self.values).find_map(|(field,value)|match *field{
            Field::Number(k,_,_,_) if k==key=>Some(*value as f32/1000.0),
            Field::Integer(k,_,_,_) if k==key=>Some(*value as f32),
            _=>None,
        }).unwrap_or(fallback)
    }
    pub(crate) fn flag(&self,key:&str)->bool{
        self.form().fields.iter().zip(&self.values).any(|(field,v)|matches!(field,Field::Flag(k,_) if *k==key)&&*v!=0)
    }
    pub(crate) fn method(&self)->&'static str{self.form().methods[self.method]}
    pub(crate) fn valid(&self)->bool{
        let positive=|key|self.number(key,1.0)>0.0;
        let height=self.number("Height",1.0);
        match self.key{
            "Box"|"Chamfer Box"=>positive("Length")&&(self.method()=="Cube"||positive("Width")&&height.abs()>0.0),
            "Plane"=>positive("Length")&&(self.method()=="Square"||positive("Width")),
            "Cone"=>(self.number("Radius 1",0.0)>0.0||self.number("Radius 2",0.0)>0.0)&&height.abs()>0.0,
            "Tube"|"Torus"|"Torus Knot"|"RingWave"=>self.number("Radius 1",self.number("Radius",0.0))>self.number("Radius 2",0.0)&&positive("Radius 2")&&height.abs()>0.0,
            "Pyramid"=>positive("Width")&&positive("Depth")&&height.abs()>0.0,
            "L-Ext"|"C-Ext"=>positive("Length")&&positive("Width")&&height.abs()>0.0&&self.number("Thickness",0.0)<self.number("Width",0.0).min(self.number("Length",0.0)),
            "Prism"=>{let a=self.number("Side 1",0.0);let b=self.number("Side 2",0.0);let c=self.number("Side 3",0.0);a>0.0&&b>0.0&&c>0.0&&a+b>c&&a+c>b&&b+c>a&&height.abs()>0.0},
            _=>positive("Radius")&&height.abs()>0.0,
        }
    }
    pub(crate) fn keyboard_center(&self)->Option<Vec2>{
        self.keyboard.then(||Vec2::new(0.5+self.position[0] as f32/100000.0,0.5+self.position[1] as f32/100000.0))
    }
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale){
        let form=self.form();let mut values=self.to_values();
        ui.strong(locale.text(self.key));
        ui.weak(locale.text("Primitive base sample — no mesh evaluation"));
        ui.horizontal_wrapped(|ui|{
            for (i,key) in form.methods.iter().enumerate(){ui.radio_value(&mut values.method,i,locale.text(key));}
        });
        // Keep the diagram visible before the editable fields in Modify as well.
        crate::sample_primitives::preview(ui,locale,self);
        edit_fields(ui,locale,&mut values.fields);
        let mut next=Self::from_values(form,&values);next.keyboard=self.keyboard;
        *self=next;
        if !self.valid(){ui.weak(locale.text("Enter valid primitive dimensions."));}
    }
    #[cfg(test)]
    pub(crate) fn all_examples()->Vec<Self>{
        FORMS.iter().map(|form|Self::from_values(form,&Values{method:form.method,fields:form.fields.to_vec(),position:[0.0;3]})).collect()
    }
    #[cfg(test)]
    pub(crate) fn example()->Self{
        let form=FORMS.iter().find(|f|f.key=="GeoSphere").unwrap();
        Self::from_values(form,&Values{method:form.method,fields:form.fields.to_vec(),position:[0.0;3]})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creation_catalog_has_seven_categories_and_localized_entries() {
        for category in 0..menus::CATEGORIES.len() {
            assert!(!groups(category).is_empty());
            for group in groups(category) {
                assert!(Locale::Es.has_translation(group), "{group}");
                let types = object_types(category, group);
                assert!(!types.is_empty());
                for key in types {
                    assert!(Locale::Es.has_translation(key), "{key}");
                }
            }
        }
        assert_eq!(primitive_group("Chamfer Box"), Some("Extended Primitives"));
        assert_eq!(primitive_group("Box"), Some("Standard Primitives"));
        assert_eq!(primitive_group("Boolean"), None);
    }

    #[test]
    fn deferred_forms_are_separate_and_localized() {
        assert_eq!(DEFERRED_FORMS.len(), 14);
        let mut keys = std::collections::HashSet::new();
        for form in DEFERRED_FORMS {
            assert!(keys.insert(form.key));
            assert!(!FORMS.iter().any(|existing| existing.key == form.key));
            assert!((0..menus::CATEGORIES.len()).any(|category| groups(category).iter().any(|group| object_types(category, group).contains(&form.key))));
            assert!(Locale::Es.has_translation(form.key));
            for field in form.fields {
                match *field {
                    Field::Number(key, value, min, max) => {
                        assert!((min..=max).contains(&value));
                        assert!(Locale::Es.has_translation(key), "{key}");
                    }
                    Field::Integer(key, value, min, max) => {
                        assert!((min..=max).contains(&value));
                        assert!(Locale::Es.has_translation(key), "{key}");
                    }
                    Field::Flag(key, _) => assert!(Locale::Es.has_translation(key), "{key}"),
                    Field::Choice(_, _, _) => panic!("unexpected deferred choice"),
                }
            }
        }
        let mut drafts = CreateDrafts::default();
        drafts.values(&DEFERRED_FORMS[0]).fields[0] = Field::Number("Size", 75.0, 0.1, 100000.0);
        assert!(matches!(drafts.values(&DEFERRED_FORMS[1]).fields[0], Field::Number("Size", v, _, _) if v == 30.0));
        drafts.values.remove(DEFERRED_FORMS[0].key);
        assert!(matches!(drafts.values(&DEFERRED_FORMS[0]).fields[0], Field::Number("Size", v, _, _) if v == 30.0));
    }

    #[test]
    fn drafts_are_independent_and_preserve_settings() {
        let mut drafts = CreateDrafts::default();
        let box_form = &FORMS[0];
        let sphere_form = &FORMS[1];
        drafts.values(box_form).fields[0] = Field::Number("Length", 42.0, 0.0, 1000000.0);
        assert!(matches!(drafts.values(sphere_form).fields[0], Field::Number("Radius", v, _, _) if v == 0.0));
        assert!(matches!(drafts.values(box_form).fields[0], Field::Number("Length", v, _, _) if v == 42.0));
    }

    #[test]
    fn primitive_samples_cover_catalog_and_roundtrip(){
        assert_eq!(FORMS.len(),23);
        for form in FORMS{
            let v=Values{method:form.method,fields:form.fields.to_vec(),position:[0.0;3]};
            let sample=Primitive::from_values(form,&v);
            assert_eq!(sample,Primitive::from_values(form,&sample.to_values()));
        }
        assert!(Primitive::example().valid());
    }

    #[test]
    fn form_fields_are_localized_and_defaults_are_in_range() {
        for form in FORMS {
            assert!(primitive_group(form.key).is_some());
            assert!(form.method < form.methods.len());
            for method in form.methods {
                assert!(Locale::Es.has_translation(method), "{method}");
            }
            for field in form.fields {
                let key = match *field {
                    Field::Number(key, v, min, max) => { assert!((min..=max).contains(&v)); key }
                    Field::Integer(key, v, min, max) => { assert!((min..=max).contains(&v)); key }
                    Field::Flag(key, _) => key,
                    Field::Choice(key, opts, value) => {
                        assert!(value < opts.len());
                        for opt in opts { assert!(Locale::Es.has_translation(opt), "{opt}"); }
                        key
                    }
                };
                assert!(Locale::Es.has_translation(key), "{key}");
            }
        }
    }
}
