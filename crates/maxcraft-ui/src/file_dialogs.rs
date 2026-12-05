//! Session-only file request drafts. No filesystem or scene access.
use eframe::egui;
use maxcraft_i18n::Locale;
use crate::settings_dialogs::combo;

const ACTIONS: &[&str] = &[
    "New", "Reset", "Open...", "Open Recent", "Save", "Save As...",
    "Save Copy As...", "Save Incremental (+)", "Import...", "Merge...",
    "Replace...", "Export...", "Archive...", "Open Script...",
    "File Properties...", "Summary Info...",
];
const SCENE_FORMATS: &[&str] = &["MAX Files", "All Files"];
const EXCHANGE_FORMATS: &[&str] = &["FBX", "OBJ", "STL", "All Files"];
const SCRIPT_FORMATS: &[&str] = &["MAXScript", "Python", "All Files"];

pub(crate) fn action(key: &str) -> Option<&'static str> {
    ACTIONS.iter().copied().find(|action| *action == key)
}

#[derive(Clone, Default)]
struct Request {
    path: String,
    format: usize,
    notes: String,
}

#[derive(Clone, Default)]
pub(crate) struct FileDrafts {
    requests: std::collections::BTreeMap<&'static str, Request>,
}

fn formats(key: &str) -> &'static [&'static str] {
    match key {
        "Import..." | "Export..." => EXCHANGE_FORMATS,
        "Open Script..." => SCRIPT_FORMATS,
        "Archive..." => &["ZIP"],
        _ => SCENE_FORMATS,
    }
}

impl FileDrafts {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, key: &'static str) {
        ui.strong(locale.text(key));
        ui.weak(locale.text("File request draft only; no files are read or written."));
        match key {
            "New" | "Reset" => {
                ui.label(locale.text("Scene file operations not connected"));
                ui.add_enabled(false, egui::Button::new(locale.text(key)));
            }
            "Open Recent" => {
                ui.label(locale.text("No opened scene files"));
            }
            "File Properties..." | "Summary Info..." => {
                ui.label(locale.text("Scene information not connected"));
                if key == "File Properties..." {
                    let request = self.requests.entry(key).or_default();
                    ui.label(locale.text("Comments"));
                    ui.add(egui::TextEdit::multiline(&mut request.notes).char_limit(4096));
                }
            }
            _ => {
                let request = self.requests.entry(key).or_default();
                ui.label(locale.text("File Path"));
                ui.add(egui::TextEdit::singleline(&mut request.path).char_limit(4096)
                    .desired_width(ui.available_width()));
                ui.label(locale.text("File Format"));
                combo(ui, locale, "file_request_format", &mut request.format, formats(key));
                ui.add_enabled(false, egui::Button::new(locale.text(key)))
                    .on_disabled_hover_text(locale.text("File operation unavailable"));
            }
        }
        if ui.button(locale.text("Reset Request Draft")).clicked() {
            self.requests.remove(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_requests_are_independent_and_not_group_commands() {
        let mut drafts = FileDrafts::default();
        drafts.requests.entry("Open...").or_default().path = "example.max".to_owned();
        assert!(drafts.requests.entry("Save As...").or_default().path.is_empty());
        assert_eq!(action("Open"), None);
        assert_eq!(action("Open..."), Some("Open..."));
        assert_eq!(formats("Import..."), EXCHANGE_FORMATS);
        drafts.requests.remove("Open...");
        assert!(drafts.requests.entry("Open...").or_default().path.is_empty());
    }
    #[test]
    fn file_catalog_is_localized() {
        for key in ACTIONS.iter().chain(SCENE_FORMATS).chain(EXCHANGE_FORMATS).chain(SCRIPT_FORMATS).chain(&["ZIP"]) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
