//! Search the existing menu inventory without introducing an engine.
use crate::menus::{self, Entry};
use eframe::egui::{self, Pos2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ResultEntry {
    key: &'static str,
    path: String,
}

fn collect(locale: Locale, path: &str, entries: &[Entry], out: &mut Vec<ResultEntry>) {
    for entry in entries {
        match *entry {
            Entry::Action(key) if key != "Search Commands" => {
                out.push(ResultEntry { key, path: path.to_owned() });
            }
            Entry::Submenu(key, children) => {
                collect(locale, &format!("{path} > {}", locale.text(key)), children, out);
            }
            _ => {}
        }
    }
}

fn results(locale: Locale, query: &str) -> Vec<ResultEntry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut entries = Vec::new();
    for (key, children) in menus::MENUS {
        collect(locale, locale.text(key), children, &mut entries);
    }
    // Include registered non-menu commands without inventing menu paths.
    for &(_, key) in crate::command_registry::COMMANDS {
        if key != "Search Commands" && !entries.iter().any(|entry| entry.key == key) {
            entries.push(ResultEntry { key, path: locale.text("Other Commands").to_owned() });
        }
    }
    entries.retain(|entry| {
        locale.text(entry.key).to_lowercase().contains(&query)
            || entry.key.to_lowercase().contains(&query)
            || entry.path.to_lowercase().contains(&query)
            || crate::command_registry::id(entry.key).is_some_and(|id| id.contains(&query))
    });
    entries.sort_by_key(|entry| {
        let label = locale.text(entry.key).to_lowercase();
        (!label.starts_with(&query), label, entry.path.clone())
    });
    entries
}

#[derive(Default)]
pub(crate) struct Search {
    pub(crate) open: bool,
    focus: bool,
    origin: Option<Pos2>,
    query: String,
    selected: usize,
    history: Vec<&'static str>,
}

impl Search {
    pub(crate) fn open(&mut self, position: Option<Pos2>) {
        self.open = true;
        self.focus = true;
        self.origin = position;
        self.query.clear();
        self.selected = 0;
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, locale: Locale, customization: &crate::customization::Customization, enabled: impl Fn(&str)->bool) -> Option<&'static str> {
        if !self.open {
            return None;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.open = false;
            return None;
        }
        let mut open = self.open;
        let mut chosen = None;
        let mut window = egui::Window::new(locale.text("Search Commands"))
            .id(egui::Id::new("command_search"))
            .open(&mut open)
            .default_width(theme::SEARCH_WIDTH)
            .collapsible(false);
        if let (true, Some(position)) = (self.focus, self.origin) {
            window = window.current_pos(position);
        }
        window.show(ctx, |ui| {
            ui.horizontal(|ui| {
                let response = ui.add(egui::TextEdit::singleline(&mut self.query)
                    .hint_text(locale.text("Search for a command"))
                    .desired_width(theme::SEARCH_INPUT_WIDTH));
                if self.focus {
                    response.request_focus();
                    self.focus = false;
                }
                if response.changed() {
                    self.selected = 0;
                }
                if ui.button("X").on_hover_text(locale.text("Clear Search")).clicked() {
                    self.query.clear();
                    self.selected = 0;
                    response.request_focus();
                }
            });
            let entries = if self.query.trim().is_empty() {
                ui.weak(locale.text("Recent Commands"));
                self.history.iter().map(|&key| ResultEntry { key, path: String::new() }).collect()
            } else {
                results(locale, &self.query)
            };
            let entries: Vec<_> = entries.into_iter().filter(|entry| enabled(entry.key)).collect();
            if entries.is_empty() {
                ui.weak(locale.text(if self.query.trim().is_empty() { "Type to search" } else { "No matching commands" }));
                return;
            }
            self.selected = self.selected.min(entries.len() - 1);
            if ui.input(|input| input.key_pressed(egui::Key::ArrowDown)) {
                self.selected = (self.selected + 1).min(entries.len() - 1);
            }
            if ui.input(|input| input.key_pressed(egui::Key::ArrowUp)) {
                self.selected = self.selected.saturating_sub(1);
            }
            if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                chosen = Some(entries[self.selected].key);
            }
            egui::ScrollArea::vertical().max_height(theme::SEARCH_RESULTS_HEIGHT).show(ui, |ui| {
                for (index, entry) in entries.iter().enumerate() {
                    let label = if entry.path.is_empty() {
                        locale.text(entry.key).to_owned()
                    } else {
                        format!("{}   ({})", locale.text(entry.key), entry.path)
                    };
                    let shortcut = customization.shortcut(entry.key);
                    let label = if shortcut.is_empty() { label } else { format!("{label}  [{shortcut}]") };
                    let response = ui.selectable_label(index == self.selected, label)
                        .on_hover_text(crate::command_registry::id(entry.key).unwrap_or(entry.key));
                    if response.clicked() {
                        chosen = Some(entry.key);
                    }
                    if index == self.selected && ui.input(|input| input.key_pressed(egui::Key::ArrowDown) || input.key_pressed(egui::Key::ArrowUp)) {
                        response.scroll_to_me(None);
                    }
                }
            });
        });
        self.open = open && chosen.is_none();
        if let Some(key) = chosen {
            self.history.retain(|item| *item != key);
            self.history.insert(0, key);
            self.history.truncate(5);
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_supports_both_locales_and_nested_paths() {
        assert!(results(Locale::En, "box").iter().any(|item| item.key == "Box" && item.path.contains("Standard Primitives")));
        assert!(results(Locale::Es, "caja").iter().any(|item| item.key == "Box"));
        assert!(results(Locale::Es, "box").iter().any(|item| item.key == "Box"));
        assert!(results(Locale::En, "zzzz-no-match").is_empty());
        assert!(results(Locale::En, "").is_empty());
    }

    #[test]
    fn search_accepts_stable_ids_and_non_menu_commands() {
        assert!(results(Locale::Es, "maxcraft.command.zoom").iter().any(|item| item.key == "Zoom"));
        assert!(results(Locale::En, "quad menu editor").iter().any(|item| item.key == "Quad Menu Editor"));
    }

    #[test]
    fn prefix_results_precede_substring_results() {
        let entries = results(Locale::En, "box");
        assert_eq!(entries.first().map(|item| item.key), Some("Box"));
    }
}
