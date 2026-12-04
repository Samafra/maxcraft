//! Session-only project configuration. Paths are text, never filesystem operations.
use eframe::egui;
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

pub(crate) const ACTIONS: &[&str] = &[
    "Recent Projects", "Set Active Project...", "Create Empty...",
    "Create Default...", "Create from Current", "Configure User Paths",
];
const PATHS: &[(&str, &str)] = &[
    ("Project Scenes", "scenes"), ("Project Images", "images"),
    ("Maps", "maps"), ("Render Output", "renderoutput"),
    ("Project Backups", "autoback"), ("Project Scripts", "scripts"),
    ("Project Materials", "materiallibraries"), ("Project Imports", "import"),
    ("Project Exports", "export"), ("Project Plugins", "plugins"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Project {
    root: String,
    paths: Vec<String>,
}

#[derive(Clone, Default)]
pub(crate) struct Projects {
    pub(crate) automatic: bool,
    active: Project,
    recent: Vec<Project>,
    root: String,
    paths: Vec<String>,
    action: String,
}

fn valid_path(value: &str) -> bool {
    !value.trim().is_empty() && value.chars().count() <= 1024
        && !value.chars().any(char::is_control)
}

impl Projects {
    pub(crate) fn root(&self) -> &str { &self.active.root }

    pub(crate) fn begin(&mut self, action: &str) {
        self.action = action.to_owned();
        self.root = if matches!(action, "Configure User Paths" | "Set Active Project..." | "Recent Projects") {
            self.active.root.clone()
        } else { String::new() };
        self.paths = match action {
            "Create Empty..." => vec![String::new(); PATHS.len()],
            "Create Default..." => PATHS.iter().map(|(_, path)| (*path).to_owned()).collect(),
            _ => self.active.paths.clone(),
        };
        self.paths.resize(PATHS.len(), String::new());
    }

    pub(crate) fn valid(&self) -> bool {
        valid_path(&self.root) && self.paths.iter().all(|p| p.trim().is_empty() || valid_path(p))
    }

    pub(crate) fn commit(&mut self) {
        if !self.valid() { return; }
        let project = Project {
            root: self.root.trim().to_owned(),
            paths: self.paths.iter().map(|p| p.trim().to_owned()).collect(),
        };
        self.recent.retain(|p| p.root != project.root);
        self.recent.insert(0, project.clone());
        self.recent.truncate(10);
        self.active = project;
    }

    pub(crate) fn toolbar(&self, ui: &mut egui::Ui, locale: Locale) -> Option<&'static str> {
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(locale.text("Projects Toolbar"));
            ui.label(if self.root().is_empty() { locale.text("No active project") } else { self.root() });
            if ui.selectable_label(self.automatic, locale.text("Automatic switch")).clicked() {
                action = Some("Automatic switch");
            }
            for &key in ACTIONS {
                if ui.small_button(locale.text(key)).clicked() { action = Some(key); }
            }
        });
        action
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.strong(locale.text(&self.action));
        ui.weak(locale.text("Project configuration preview - no filesystem access"));
        if self.action == "Recent Projects" {
            if self.recent.is_empty() { ui.weak(locale.text("No recent projects")); }
            for project in &self.recent {
                if ui.selectable_label(self.root == project.root, &project.root).clicked() {
                    self.root = project.root.clone();
                    self.paths = project.paths.clone();
                }
            }
        } else {
            ui.label(locale.text("Project Root"));
            ui.add(egui::TextEdit::singleline(&mut self.root).char_limit(1024)
                .desired_width(theme::GRAPH_CANVAS_WIDTH.min(ui.available_width())));
            for (index, (key, _)) in PATHS.iter().enumerate() {
                ui.push_id(index, |ui| {
                    ui.label(locale.text(key));
                    ui.add(egui::TextEdit::singleline(&mut self.paths[index]).char_limit(1024)
                        .desired_width(theme::GRAPH_CANVAS_WIDTH.min(ui.available_width())));
                });
            }
        }
        if !self.valid() { ui.weak(locale.text("Enter a valid project root")); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_history_is_bounded_and_templates_are_independent() {
        let mut p = Projects::default();
        p.begin("Create Default...");
        p.root = "/sample/default".into();
        p.commit();
        assert_eq!(p.active.paths[0], "scenes");
        p.begin("Create from Current");
        p.root = "/sample/copy".into();
        p.commit();
        assert_eq!(p.active.paths[0], "scenes");
        p.begin("Create Empty...");
        p.root = "/sample/empty".into();
        p.commit();
        assert!(p.active.paths.iter().all(String::is_empty));
        for i in 0..12 {
            p.begin("Set Active Project...");
            p.root = format!("/sample/{i}");
            p.commit();
        }
        assert_eq!(p.recent.len(), 10);
        p.begin("Set Active Project...");
        p.root = "/sample/5".into();
        p.commit();
        assert_eq!(p.recent.len(), 10);
        assert_eq!(p.recent[0].root, "/sample/5");
        p.root = " ".into();
        assert!(!p.valid());
    }
}
