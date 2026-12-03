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
        (0, "Compound Objects") => &["Morph", "Scatter", "Conform", "Connect", "ShapeMerge", "Boolean", "Terrain", "Loft", "Mesher", "BlobMesh", "ProBoolean", "ProCutter"],
        (0, "Particle Systems") => &["Spray", "Snow", "Super Spray", "Blizzard", "PArray", "PCloud"],
        (0, "Patch Grids") => &["Quad Patch", "Tri Patch"],
        (0, "NURBS Surfaces") => &["Point Surf", "CV Surf"],
        (1, "Splines") => &["Line", "Rectangle", "Circle", "Ellipse", "Arc", "NGon", "Star", "Text", "Helix", "Donut", "Section"],
        (2, "Photometric") => &["Target Light", "Free Light"],
        (2, "Standard") => &["Target Spot", "Free Spot", "Target Direct", "Free Direct", "Omni", "Skylight"],
        (3, "Standard") => &["Physical Camera", "Target Camera", "Free Camera"],
        (4, "Standard") => &["Dummy", "Point", "Tape", "Grid", "Compass", "Protractor"],
        (5, "Forces") => &["Push", "Motor", "Vortex", "Drag", "Gravity", "Wind"],
        (5, "Deflectors") => &["Deflector", "SDeflector", "UDeflector"],
        (5, "Geometric/Deformable") => &["Wave", "Ripple", "Displace", "Bomb"],
        (6, "Standard") => &["Bones", "Ring Array"],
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
    pub(crate) auto_grid: bool,
    pub(crate) splines: crate::sample_splines::Creation,
}

impl CreateDrafts {
    fn values(&mut self, form: &Form) -> &mut Values {
        self.values.entry(form.key).or_insert_with(|| Values {
            method: form.method,
            fields: form.fields.to_vec(),
            position: [0.0; 3],
        })
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, primitive: Option<&str>, category: usize, group: &str) {
        let form = if category == 0 && group == "Standard Primitives" {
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
            return;
        };
        let values = self.values(form);
        ui.push_id(form.key, |ui| {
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
                            egui::DragValue::new(&mut values.position[index]).speed(theme::PARAMETER_SPEED));
                    });
                }
                ui.add_enabled(false, egui::Button::new(locale.text("Create")))
                    .on_disabled_hover_text(locale.text("Pending geometry engine"));
            });
            egui::CollapsingHeader::new(locale.text("Parameters")).default_open(true).show(ui, |ui| {
                let slice_on = values.fields.iter().any(|field| matches!(field, Field::Flag("Slice On", true)));
                let mapping = values.fields.iter().any(|field| matches!(field, Field::Flag("Generate Mapping Coords", true)));
                for field in &mut values.fields {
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
                ui.weak(locale.text("Creation settings only"));
            });
        });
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
    fn drafts_are_independent_and_preserve_settings() {
        let mut drafts = CreateDrafts::default();
        let box_form = &FORMS[0];
        let sphere_form = &FORMS[1];
        drafts.values(box_form).fields[0] = Field::Number("Length", 42.0, 0.0, 1000000.0);
        assert!(matches!(drafts.values(sphere_form).fields[0], Field::Number("Radius", v, _, _) if v == 0.0));
        assert!(matches!(drafts.values(box_form).fields[0], Field::Number("Length", v, _, _) if v == 42.0));
    }

    #[test]
    fn form_fields_are_localized_and_defaults_are_in_range() {
        for form in FORMS {
            assert!(menus::PRIMITIVES.contains(&form.key));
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
