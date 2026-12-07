//! Command-panel UI for an empty scene. No object or engine state is fabricated.
use eframe::egui;
use maxcraft_i18n::Locale;
use crate::pivot_tools::{self,Controls,Request};

const HIERARCHY: &[&str] = &["Pivot", "IK", "Link Info"];
const MOTION: &[&str] = &["Parameters", "Trajectories"];
const CATEGORIES: &[&str] = &["Geometry", "Shapes", "Lights", "Cameras", "Helpers", "Space Warps", "Particle Systems", "Bones"];
const UTILITIES: &[&str] = &["Measure", "Reset XForm", "Collapse", "Resource Collector", "Channel Info", "Link Inheritance", "Color Clipboard"];
const OTHER_UTILITIES: &[&str] = &["Asset Tracking", "Motion Capture", "Object Properties"];
const STACK: &[&str] = &["Pin Stack", "Show End Result", "Make Unique", "Remove Modifier", "Configure Modifier Sets"];

#[derive(Default)]
pub(crate) struct Panels {
    hierarchy: usize,
    motion: usize,
    hidden: [bool; 8],
    wire_material: bool,
    shaded_object: bool,
    utility: Option<&'static str>,
}

fn tabs(ui: &mut egui::Ui, locale: Locale, labels: &[&str], selected: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        for (index, key) in labels.iter().enumerate() {
            ui.selectable_value(selected, index, locale.text(key));
        }
    });
}

fn rollout(ui: &mut egui::Ui, locale: Locale, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(locale.text(title))
        .id_salt(title)
        .default_open(true)
        .show(ui, body);
}

fn disabled_buttons(ui: &mut egui::Ui, locale: Locale, keys: &[&str]) {
    ui.add_enabled_ui(false, |ui| {
        for key in keys {
            let _ = ui.button(locale.text(key));
        }
    });
}

fn disabled_axes(ui: &mut egui::Ui, locale: Locale, initial: bool) {
    ui.add_enabled_ui(false, |ui| {
        for key in ["Move", "Rotate", "Scale"] {
            ui.horizontal_wrapped(|ui| {
                ui.label(locale.text(key));
                for axis in ["X", "Y", "Z"] {
                    let mut value = initial;
                    ui.checkbox(&mut value, locale.text(axis));
                }
            });
        }
    });
}

fn selection_label(ui: &mut egui::Ui, locale: Locale, real_count: Option<usize>) {
    if let Some(count) = real_count {
        ui.label(format!("{}: {}", locale.text("Selected scene nodes"), count));
    } else {
        ui.label(locale.text("No object selected"));
    }
}

fn modify(ui: &mut egui::Ui, locale: Locale, real_count: Option<usize>) {
    selection_label(ui, locale, real_count);
    ui.add_enabled(false, egui::Button::new(locale.text("Modifier List")));
    rollout(ui, locale, "Modifier Stack", |ui| {
        let message = if real_count.is_some_and(|count| count > 0) { "Real modifier stack not connected" } else { "Modifier stack - no object selected" };
        ui.weak(locale.text(message));
        ui.horizontal_wrapped(|ui| {
            for key in STACK {
                let response = ui.add_enabled(false, egui::Button::new(locale.text(key)));
                response.on_disabled_hover_text(locale.text(message));
            }
        });
    });
}

impl Panels {
    pub(crate) fn selected_utility(&self) -> Option<&'static str> { self.utility }
    pub(crate) fn pivot_tab(&self) -> bool { self.hierarchy == 0 }

    /// The panel returns a typed request; the workspace owns the edit.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, panel: usize, real_count: Option<usize>, controls: Controls) -> Option<Request> {
        let mut request = None;
        ui.push_id(("command_panel_page", panel), |ui| {
            match panel {
                1 => modify(ui, locale, real_count),
                2 => request = self.hierarchy(ui, locale, real_count, controls),
                3 => self.motion(ui, locale, real_count),
                4 => self.display(ui, locale),
                5 => self.utilities(ui, locale),
                _ => {}
            }
        });
        request
    }

    fn hierarchy(&mut self, ui: &mut egui::Ui, locale: Locale, real_count: Option<usize>, controls: Controls) -> Option<Request> {
        let mut request = None;
        tabs(ui, locale, HIERARCHY, &mut self.hierarchy);
        selection_label(ui, locale, real_count);
        match self.hierarchy {
            0 => {
                rollout(ui, locale, "Adjust Pivot", |ui| {
                    for (edit, key) in pivot_tools::MODES {
                        let enabled = controls.enabled && (edit != maxcraft_scene::PivotEdit::HierarchyOnly || controls.hierarchy);
                        if ui.add_enabled(enabled, egui::SelectableLabel::new(controls.active == Some(edit),locale.text(key))).clicked() {
                            request = Some(Request::Toggle(edit));
                        }
                    }
                    ui.separator();
                    for (index, action) in pivot_tools::ACTIONS.into_iter().enumerate() {
                        let key = pivot_tools::action_label(action,controls.active);
                        if ui.add_enabled(controls.enabled && controls.actions[index],egui::Button::new(locale.text(key))).clicked() {
                            request = Some(Request::Action(action));
                        }
                    }
                });
                rollout(ui, locale, "Adjust Transform", |ui| {
                    disabled_buttons(ui, locale, &["Don't Affect Children", "Reset Transform", "Reset Scale"]);
                });
            }
            1 => {
                rollout(ui, locale, "IK", |ui| {
                    disabled_buttons(ui, locale, &["Interactive IK", "Applied IK", "Bind", "Unbind"]);
                });
                for title in ["Sliding Joints", "Rotational Joints"] {
                    rollout(ui, locale, title, |ui| {
                        ui.add_enabled_ui(false, |ui| {
                            for axis in ["X", "Y", "Z"] {
                                let mut active = false;
                                ui.checkbox(&mut active, locale.text(axis));
                            }
                        });
                    });
                }
            }
            _ => {
                rollout(ui, locale, "Locks", |ui| disabled_axes(ui, locale, false));
                rollout(ui, locale, "Inherit", |ui| disabled_axes(ui, locale, true));
            }
        }
        request
    }

    fn motion(&mut self, ui: &mut egui::Ui, locale: Locale, real_count: Option<usize>) {
        tabs(ui, locale, MOTION, &mut self.motion);
        selection_label(ui, locale, real_count);
        if self.motion == 0 {
            rollout(ui, locale, "Assign Controller", |ui| {
                disabled_buttons(ui, locale, &["Assign Controller", "Position", "Rotation", "Scale"]);
            });
            rollout(ui, locale, "PRS Parameters", |ui| {
                disabled_buttons(ui, locale, &["Position", "Rotation", "Scale", "Create Key", "Delete Key"]);
            });
        } else {
            rollout(ui, locale, "Trajectories", |ui| {
                disabled_buttons(ui, locale, &["Sub-Object", "Convert To Spline", "Convert From Spline"]);
            });
        }
    }

    fn set_categories(&mut self, hidden: bool) {
        self.hidden.fill(hidden);
    }

    fn display(&mut self, ui: &mut egui::Ui, locale: Locale) {
        rollout(ui, locale, "Display Color", |ui| {
            ui.label(locale.text("Wireframe"));
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut self.wire_material, false, locale.text("Object Color"));
                ui.radio_value(&mut self.wire_material, true, locale.text("Material Color"));
            });
            ui.label(locale.text("Shaded"));
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut self.shaded_object, true, locale.text("Object Color"));
                ui.radio_value(&mut self.shaded_object, false, locale.text("Material Color"));
            });
        });
        rollout(ui, locale, "Hide By Category", |ui| {
            for (index, key) in CATEGORIES.iter().enumerate() {
                ui.checkbox(&mut self.hidden[index], locale.text(key));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(locale.text("All")).clicked() {
                    self.set_categories(true);
                }
                if ui.button(locale.text("None")).clicked() {
                    self.set_categories(false);
                }
                if ui.button(locale.text("Invert")).clicked() {
                    for value in &mut self.hidden {
                        *value = !*value;
                    }
                }
            });
            ui.weak(locale.text("Display settings only"));
        });
        rollout(ui, locale, "Display Properties", |ui| {
            ui.add_enabled_ui(false, |ui| {
                for key in ["See-Through", "Display as Box", "Backface Cull", "Edges Only", "Vertex Ticks", "Trajectory", "Show Frozen in Gray"] {
                    let mut checked = false;
                    ui.checkbox(&mut checked, locale.text(key));
                }
            });
        });
        rollout(ui, locale, "Hide", |ui| disabled_buttons(ui, locale, &["Hide Selection", "Hide Unselected", "Hide by Name", "Unhide All", "Unhide by Name"]));
        rollout(ui, locale, "Freeze", |ui| disabled_buttons(ui, locale, &["Freeze Selection", "Freeze Unselected", "Freeze by Name", "Unfreeze All", "Unfreeze by Name"]));
        rollout(ui, locale, "Link Display", |ui| {
            ui.add_enabled_ui(false, |ui| {
                for key in ["Display Links", "Link Replaces Object"] {
                    let mut checked = false;
                    ui.checkbox(&mut checked, locale.text(key));
                }
            });
        });
    }

    fn utilities(&mut self, ui: &mut egui::Ui, locale: Locale) {
        rollout(ui, locale, "Utilities", |ui| {
            ui.menu_button(locale.text("More..."), |ui| {
                for &key in OTHER_UTILITIES {
                    if ui.button(locale.text(key)).clicked() {
                        self.utility = Some(key);
                        ui.close_menu();
                    }
                }
            });
            ui.add_enabled(false, egui::Button::new(locale.text("Sets")));
            for &key in UTILITIES {
                if ui.selectable_label(self.utility == Some(key), locale.text(key)).clicked() {
                    self.utility = Some(key);
                }
            }
        });
        if let Some(key) = self.utility {
            rollout(ui, locale, key, |ui| {
                if key != "Measure" { ui.weak(locale.text("Utility not implemented")); }
                if key == "Reset XForm" {
                    disabled_buttons(ui, locale, &["Reset Selected"]);
                }
                if key == "Measure" {
                    ui.weak(locale.text("Sample measurements only; no scene units."));
                }
                if ui.button(locale.text("Close")).clicked() {
                    self.utility = None;
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_preferences_are_independent() {
        let mut panels = Panels::default();
        assert!(panels.hidden.iter().all(|v| !v));
        panels.hidden[2] = true;
        assert!(!panels.hidden[0]);
        panels.set_categories(true);
        assert!(panels.hidden.iter().all(|v| *v));
        panels.set_categories(false);
        assert!(panels.hidden.iter().all(|v| !v));
        assert!(!panels.wire_material && !panels.shaded_object);
    }

    #[test]
    fn panel_catalogs_are_localized() {
        for key in HIERARCHY.iter().chain(MOTION).chain(CATEGORIES).chain(UTILITIES).chain(OTHER_UTILITIES).chain(STACK) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
