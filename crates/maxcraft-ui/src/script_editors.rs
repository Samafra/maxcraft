//! Script text drafts, without file access, interpreter or execution.
use eframe::egui;
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

#[derive(Clone)]
pub(crate) struct ScriptEditors {
    buffers: Vec<String>,
    active: usize,
    input: String,
    find: String,
    pending_close: bool,
}

impl Default for ScriptEditors {
    fn default() -> Self {
        Self { buffers: vec![String::new()], active: 0, input: String::new(), find: String::new(), pending_close: false }
    }
}

// The compact listener edits the last line without discarding earlier lines.
fn replace_last_line(input: &mut String, line: &str) {
    let start = input.rfind('\n').map_or(0, |index| index + 1);
    input.truncate(start);
    input.push_str(line);
}

impl ScriptEditors {
    pub(crate) fn mini_listener(&mut self, ui: &mut egui::Ui, locale: Locale) -> Option<&'static str> {
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(locale.text("Mini Listener"));
            if ui.small_button(locale.text("Open")).on_hover_text(locale.text("Script Listener")).clicked() {
                action = Some("Script Listener");
            }
        });
        // No macro recorder or interpreter exists yet: never fabricate output.
        ui.weak(locale.text("No recorded macros"));
        let mut line = self.input.rsplit('\n').next().unwrap_or_default().to_owned();
        let response = ui.add(egui::TextEdit::singleline(&mut line)
            .font(egui::TextStyle::Monospace)
            .hint_text(locale.text("Script draft - execution unavailable"))
            .desired_width(ui.available_width()));
        if response.changed() {
            replace_last_line(&mut self.input, &line);
        }
        response.context_menu(|ui| {
            for key in ["Script Listener", "Script Editor"] {
                if ui.button(locale.text(key)).clicked() {
                    action = Some(key);
                    ui.close_menu();
                }
            }
        });
        action
    }

    pub(crate) fn new_script(&mut self) {
        if self.buffers.len() < theme::SCRIPT_TAB_LIMIT {
            self.buffers.push(String::new());
            self.active = self.buffers.len() - 1;
            self.pending_close = false;
        }
    }

    fn duplicate_script(&mut self) {
        if self.buffers.len() < theme::SCRIPT_TAB_LIMIT {
            self.buffers.push(self.buffers[self.active].clone());
            self.active = self.buffers.len() - 1;
            self.pending_close = false;
        }
    }

    fn close_script(&mut self) {
        if self.buffers.len() > 1 {
            self.buffers.remove(self.active);
            self.active = self.active.min(self.buffers.len() - 1);
        }
        self.pending_close = false;
    }

    fn find_count(&self) -> usize {
        if self.find.is_empty() { 0 } else { self.buffers[self.active].match_indices(self.find.as_str()).count() }
    }

    pub(crate) fn editor(&mut self, ui: &mut egui::Ui, locale: Locale) {
        egui::menu::bar(ui, |ui| {
            ui.menu_button(locale.text("File"), |ui| {
                if ui.add_enabled(self.buffers.len() < theme::SCRIPT_TAB_LIMIT, egui::Button::new(locale.text("New Script"))).clicked() {
                    self.new_script();
                    ui.close_menu();
                }
                for key in ["Open Script...", "Save", "Save As..."] {
                    let _ = ui.add_enabled(false, egui::Button::new(locale.text(key)));
                }
            });
            ui.menu_button(locale.text("Tools"), |ui| {
                let _ = ui.add_enabled(false, egui::Button::new(locale.text("Evaluate All")));
                let _ = ui.add_enabled(false, egui::Button::new(locale.text("Evaluate Selection")));
            });
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for i in 0..self.buffers.len() {
                let label = format!("{} {}", locale.text("Untitled"), i + 1);
                if ui.selectable_value(&mut self.active, i, label).changed() {
                    self.pending_close = false;
                }
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.buffers.len() < theme::SCRIPT_TAB_LIMIT, egui::Button::new(locale.text("Duplicate Script Draft"))).clicked() {
                self.duplicate_script();
            }
            if ui.add_enabled(self.buffers.len() > 1, egui::Button::new(locale.text("Close Script Tab"))).clicked() {
                if self.buffers[self.active].is_empty() { self.close_script(); } else { self.pending_close = true; }
            }
        });
        if self.pending_close {
            ui.label(locale.text("Discard this script draft?"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(locale.text("Discard Draft")).clicked() { self.close_script(); }
                if ui.button(locale.text("Cancel")).clicked() { self.pending_close = false; }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text(locale.text("Find Text")));
            ui.label(format!("{}: {}", locale.text("Matches"), self.find_count()));
            if ui.button(locale.text("Clear Search")).clicked() { self.find.clear(); }
        });
        ui.push_id(("script_buffer", self.active), |ui| {
            let _ = ui.add(egui::TextEdit::multiline(&mut self.buffers[self.active])
                .code_editor()
                .desired_rows(theme::SCRIPT_EDITOR_ROWS)
                .desired_width(theme::GRAPH_CANVAS_WIDTH));
        });
        ui.weak(locale.text("Script draft - execution unavailable"));
    }

    pub(crate) fn listener(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.strong(locale.text("Macro Recorder"));
        ui.group(|ui| {
            ui.weak(locale.text("No recorded macros"));
        });
        ui.strong(locale.text("Output"));
        ui.group(|ui| {
            ui.weak(locale.text("No script output"));
            ui.weak(locale.text("Pending scripting engine"));
        });
        ui.separator();
        ui.strong(locale.text("Input"));
        let _ = ui.add(egui::TextEdit::multiline(&mut self.input)
            .code_editor()
            .desired_rows(theme::SCRIPT_LISTENER_ROWS)
            .desired_width(theme::GRAPH_CANVAS_WIDTH));
        if ui.button(locale.text("Clear Input Draft")).clicked() { self.input.clear(); }
        let _ = ui.add_enabled(false, egui::Button::new(locale.text("Evaluate")));
        ui.weak(locale.text("Script draft - execution unavailable"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_input_preserves_previous_lines_and_unicode() {
        let mut input = "first\nsegundo\núltimo".to_owned();
        replace_last_line(&mut input, "nuevo");
        assert_eq!(input, "first\nsegundo\nnuevo");
        replace_last_line(&mut input, "");
        assert_eq!(input, "first\nsegundo\n");
        replace_last_line(&mut input, "三");
        assert_eq!(input, "first\nsegundo\n三");
        let mut single = String::new();
        replace_last_line(&mut single, "x");
        assert_eq!(single, "x");
    }

    #[test]
    fn duplicate_find_and_close_keep_other_buffers_intact() {
        let mut editor = ScriptEditors::default();
        editor.buffers[0] = "alpha beta alpha".to_owned();
        editor.find = "alpha".to_owned();
        assert_eq!(editor.find_count(), 2);
        editor.duplicate_script();
        assert_eq!(editor.find_count(), 2);
        editor.buffers[1].push_str(" alpha");
        assert_eq!(editor.find_count(), 3);
        editor.close_script();
        assert_eq!(editor.active, 0);
        assert_eq!(editor.find_count(), 2);
        editor.close_script();
        assert_eq!(editor.buffers.len(), 1);
    }

    #[test]
    fn script_buffers_are_independent_and_bounded() {
        let mut editor = ScriptEditors::default();
        editor.buffers[0] = "draft".to_owned();
        editor.new_script();
        assert_eq!(editor.active, 1);
        assert!(editor.buffers[1].is_empty());
        assert_eq!(editor.buffers[0], "draft");
        for _ in 0..theme::SCRIPT_TAB_LIMIT {
            editor.new_script();
        }
        assert_eq!(editor.buffers.len(), theme::SCRIPT_TAB_LIMIT);
        assert_eq!(editor.active, theme::SCRIPT_TAB_LIMIT - 1);
    }
}
