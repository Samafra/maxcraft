//! Ribbon presentation for the actual empty-scene context.
//! No mesh, paint or crowd simulation is performed here.
use eframe::egui::{self, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

struct Panel {
    title: &'static str,
    icon: &'static str,
    tools: &'static [&'static str],
}

const TABS: &[(&str, &[Panel])] = &[
    ("Modeling", &[Panel { title: "Polygon Modeling", icon: "Modify", tools: &["Vertex", "Edge", "Border", "Polygon", "Element", "Toggle Command Panel", "Pin Stack", "Show End Result", "Preview Off", "Preview SubObject", "Preview Multi", "Ignore Backfacing", "Use Soft Selection", "Collapse Stack", "Convert to Poly", "Apply Edit Poly Mod", "Generate Topology", "Symmetry Tools", "Full Interactivity", "Object", "Select Edit Modifier"] }]),
    ("Freeform", &[Panel { title: "Defaults", icon: "Utilities", tools: &["Set Current Settings as Default", "Load Defaults"] }]),
    ("Selection", &[]),
    ("Object Paint", &[Panel { title: "Paint Objects", icon: "Geometry", tools: &["Paint With Selected Object(s)", "Paint With Object(s) in List", "Pick Object(s)", "Edit Object List", "Fill", "Paint On"] }, Panel { title: "Brush Settings", icon: "Utilities", tools: &["Spacing", "Commit", "Cancel"] }]),
    ("Populate", &[Panel { title: "Define Flows", icon: "Space Warps", tools: &["Create Flow"] }, Panel { title: "Define Idle Areas", icon: "Region", tools: &["Create Seat", "Create Free Idle Area", "Create Rectangle Idle Area", "Create Circle Idle Area"] }, Panel { title: "Simulate", icon: "Play Animation", tools: &["Simulate", "Delete People"] }, Panel { title: "Display", icon: "Display", tools: &["Show Flows and Idle Areas"] }]),
];

// Contextual panels are appended only for a sample target. Engine-only tools stay disabled.
const MODELING: &[Panel]=&[
    Panel{title:"Edit Geometry",icon:"Geometry",tools:&["Cut","Slice","Attach","Detach","Remove","Tessellate"]},
    Panel{title:"Edit Vertices",icon:"Vertex",tools:&["Weld","Target Weld","Connect"]},
    Panel{title:"Edit Edges",icon:"Edge",tools:&["Chamfer","Bridge","Connect","Ring","Loop"]},
    Panel{title:"Edit Polygons",icon:"Polygon",tools:&["Extrude","Bevel","Inset","Outline","Bridge"]},
    Panel{title:"Tool Settings",icon:"Utilities",tools:&["Save Tool Settings","Cancel Tool","Clear Tool Settings"]},
];
const SELECTION: &[Panel]=&[
    Panel{title:"Selection",icon:"Region",tools:&["Select All","Select None","Select Invert","Grow","Shrink","Ring","Loop","Ignore Backfacing","Use Soft Selection"]},
];
const FREEFORM: &[Panel]=&[
    Panel{title:"Paint Deformation",icon:"Geometry",tools:&["Push/Pull","Relax","Shift"]},
];
pub(crate) const TOPOLOGY_TOOLS:&[&str]=&["Select All","Select None","Select Invert","Grow","Shrink","Ring","Loop","Ignore Backfacing","Use Soft Selection",
    "Extrude","Bevel","Inset","Outline","Chamfer","Weld","Target Weld","Connect","Bridge","Cut","Slice","Save Tool Settings","Cancel Tool","Clear Tool Settings"];
#[derive(Default)]
pub(crate) struct Context{
    pub(crate) present:bool,
    pub(crate) enabled:Vec<&'static str>,
    pub(crate) active:Vec<&'static str>,
}

const ICON_TOOLS: &[&str] = &["Vertex", "Edge", "Border", "Polygon", "Element", "Toggle Command Panel", "Pin Stack", "Show End Result"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    Tabs,
    #[default]
    Titles,
    Buttons,
    Full,
}

impl Mode {
    const ALL: [Self; 4] = [Self::Tabs, Self::Titles, Self::Buttons, Self::Full];

    fn label(self) -> &'static str {
        match self {
            Self::Tabs => "Minimize to Tabs",
            Self::Titles => "Minimize to Panel Titles",
            Self::Buttons => "Minimize to Panel Buttons",
            Self::Full => "Show Full Ribbon",
        }
    }
}

#[derive(Default)]
pub(crate) struct Ribbon {
    tab: usize,
    mode: Mode,
    available_only: bool,
}

fn enabled(key: &str) -> bool {
    // No scene exists. Object-specific tools must not pretend to be usable.
    // Creation commands can be requested but report pending engine behavior.
    matches!(key, "Toggle Command Panel" | "Create Flow" | "Create Seat"
        | "Create Free Idle Area" | "Create Rectangle Idle Area" | "Create Circle Idle Area")
}

fn tool(ui: &mut egui::Ui, locale: Locale, key: &'static str, context:&Context) -> bool {
    let active = tool_available(key, context);
    let selected=context.active.contains(&key);
    if ICON_TOOLS.contains(&key) {
        let response = ui.add_enabled_ui(active, |ui| {
            let button=if selected{egui::Button::new("").fill(ui.visuals().selection.bg_fill)}else{egui::Button::new("")};
            ui.add_sized(Vec2::splat(theme::RIBBON_TOOL_SIZE), button)
        }).inner;
        let color = crate::icons::response_color(ui, &response, selected);
        crate::icons::paint(ui, key, response.rect, color, theme::ICON_DRAW_SIZE);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), locale.text(key)));
        response.on_hover_text(locale.text(key)).clicked()
    } else {
        let button=if selected{egui::Button::new(locale.text(key)).fill(ui.visuals().selection.bg_fill)}else{egui::Button::new(locale.text(key))};
        ui.add_enabled(active,button).clicked()
    }
}

fn tool_available(key: &str, context: &Context) -> bool {
    enabled(key) || context.enabled.contains(&key)
}

fn panel_tools(ui: &mut egui::Ui, locale: Locale, panel: &Panel, action: &mut Option<&'static str>, context:&Context, available_only: bool) {
    let tools: Vec<_> = panel.tools.iter().copied().filter(|key| !available_only || tool_available(key, context)).collect();
    for chunk in tools.chunks(theme::RIBBON_TOOLS_PER_ROW) {
        ui.horizontal(|ui| {
            for &key in chunk {
                if tool(ui, locale, key,context) {
                    *action = Some(key);
                    ui.close_menu();
                }
            }
        });
    }
}

impl Ribbon {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale,context:&Context) -> Option<&'static str> {
        let mut action = None;
        egui::ScrollArea::horizontal().id_salt("ribbon_tabs_scroll").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (index, (name, _)) in TABS.iter().enumerate() {
                    if ui.selectable_label(self.tab == index, locale.text(name)).clicked() {
                        self.tab = index;
                        if self.mode == Mode::Tabs {
                            self.mode = Mode::Titles;
                        }
                    }
                }
                ui.separator();
                ui.menu_button(locale.text(self.mode.label()), |ui| {
                    for mode in Mode::ALL {
                        if ui.selectable_value(&mut self.mode, mode, locale.text(mode.label())).clicked() {
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut self.available_only, locale.text("Show Available Tools Only"));
                    if ui.button(locale.text("Reset Ribbon To Default")).clicked() {
                        *self = Self::default();
                        ui.close_menu();
                    }
                });
            });
        });

        if self.mode == Mode::Tabs {
            return None;
        }
        let extra=if context.present{match self.tab{0=>MODELING,1=>FREEFORM,2=>SELECTION,_=>&[]}}else{&[]};
        let panels = TABS[self.tab].1;
        if panels.is_empty() && extra.is_empty() {
            // Selection is deliberately empty without an active sub-object level.
            return None;
        }
        egui::ScrollArea::horizontal().id_salt("ribbon_panels_scroll").show(ui, |ui| {
            ui.horizontal(|ui| {
                for panel in panels.iter().chain(extra) {
                    if self.available_only && !panel.tools.iter().any(|key| tool_available(key, context)) { continue; }
                    ui.push_id(panel.title, |ui| {
                        match self.mode {
                            Mode::Tabs => {}
                            Mode::Titles => {
                                ui.menu_button(locale.text(panel.title), |ui| {
                                    panel_tools(ui, locale, panel, &mut action,context,self.available_only);
                                });
                            }
                            Mode::Buttons => {
                                let response = ui.menu_button("      ", |ui| {
                                    panel_tools(ui, locale, panel, &mut action,context,self.available_only);
                                }).response;
                                crate::icons::paint(ui, panel.icon, response.rect, crate::icons::response_color(ui, &response, false), theme::MENU_ICON_SIZE);
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), locale.text(panel.title)));
                                response.on_hover_text(locale.text(panel.title));
                            }
                            Mode::Full => {
                                ui.vertical(|ui| {
                                    panel_tools(ui, locale, panel, &mut action,context,self.available_only);
                                    ui.separator();
                                    ui.label(locale.text(panel.title));
                                });
                            }
                        }
                    });
                    ui.separator();
                }
            });
        });
        action
    }

    #[cfg(test)]
    pub(crate) fn full_for_test(&mut self) {
        self.mode = Mode::Full;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_filter_respects_context_and_default_is_unfiltered() {
        let mut context = Context::default();
        assert!(!Ribbon::default().available_only);
        assert!(!tool_available("Extrude", &context));
        assert!(tool_available("Toggle Command Panel", &context));
        context.enabled.push("Extrude");
        assert!(tool_available("Extrude", &context));
        assert!(!tool_available("Simulate", &context));
    }

    #[test]
    fn empty_scene_has_no_subobject_selection_panels() {
        assert_eq!(TABS.len(), 5);
        assert_eq!(TABS[0].1.len(), 1);
        assert_eq!(TABS[0].1[0].title, "Polygon Modeling");
        assert!(TABS[2].1.is_empty());
        assert!(!enabled("Vertex"));
        assert!(!enabled("Convert to Poly"));
        assert!(!enabled("Simulate"));
        assert!(enabled("Toggle Command Panel"));
        assert!(enabled("Create Flow"));
        assert_eq!(Ribbon::default().mode, Mode::Titles);
    }

    #[test]
    fn ribbon_icon_controls_have_artwork() {
        for key in ICON_TOOLS {
            assert!(!crate::icon_catalog::paths(key).is_empty(), "{key}");
        }
        for (_, panels) in TABS {
            for panel in *panels {
                assert!(!crate::icon_catalog::paths(panel.icon).is_empty(), "{}", panel.icon);
            }
        }
    }

    #[test]
    fn ribbon_labels_are_localized() {
        for (tab, panels) in TABS {
            assert!(Locale::Es.has_translation(tab), "{tab}");
            for panel in *panels {
                assert!(Locale::Es.has_translation(panel.title), "{}", panel.title);
                for key in panel.tools {
                    assert!(Locale::Es.has_translation(key), "{key}");
                }
            }
        }
        for panel in MODELING.iter().chain(SELECTION).chain(FREEFORM){
            assert!(Locale::Es.has_translation(panel.title),"{}",panel.title);
            assert!(!crate::icon_catalog::paths(panel.icon).is_empty(),"{}",panel.icon);
            for key in panel.tools{assert!(Locale::Es.has_translation(key),"{key}");}
        }
        for mode in Mode::ALL {
            assert!(Locale::Es.has_translation(mode.label()));
        }
    }
}
