//! Real hierarchy view. Presentation focus/collapse never changes scene
//! selection. All document edits use the adapter's typed commands.
use super::Columns;
use crate::{history_error_text, node_kind_text, scene_error_text, SceneAdapter, SceneNodeRow};
use eframe::egui;
use maxcraft_core::{HistoryError, NodeId, Transform};
use maxcraft_i18n::Locale;
use maxcraft_scene::{NodeKind, SceneCommand, SceneCommandOutcome, SceneError, SceneState, SelectionQuery, MAX_NAME_CHARS};
use maxcraft_theme as theme;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct RealExplorer {
    pub(super) empty_filter: bool,
    collapsed: BTreeSet<NodeId>,
    focused: Option<NodeId>,
    name: String,
    kind: NodeKind,
    error: Option<HistoryError<SceneError>>,
    properties: super::properties::NodeEditor,
    scroll_to_properties: bool,
}

#[derive(Clone, Copy)]
struct TreeRow<'a> {
    row: SceneNodeRow<'a>,
    depth: usize,
    has_children: bool,
    matches: bool,
}

fn category_index(kind: NodeKind) -> Option<usize> {
    match kind {
        NodeKind::Empty => None,
        NodeKind::Geometry => Some(0),
        NodeKind::Shape => Some(1),
        NodeKind::Light => Some(2),
        NodeKind::Camera => Some(3),
        NodeKind::Helper => Some(4),
        NodeKind::SpaceWarp => Some(5),
        NodeKind::System => Some(6),
    }
}

/// Sort siblings only; ties always retain ascending stable node identity.
fn compare_rows(a: &SceneNodeRow<'_>, b: &SceneNodeRow<'_>, columns: &Columns, locale: Locale) -> std::cmp::Ordering {
    let order = match columns.sort {
        1 => node_kind_text(locale, a.kind).to_lowercase().cmp(&node_kind_text(locale, b.kind).to_lowercase()),
        2 => a.layer_name.to_lowercase().cmp(&b.layer_name.to_lowercase()),
        3 => a.effective.hidden.cmp(&b.effective.hidden),
        4 => a.effective.frozen.cmp(&b.effective.frozen),
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    };
    (if columns.descending { order.reverse() } else { order }).then_with(|| a.id.cmp(&b.id))
}

impl RealExplorer {
    pub(super) fn follow_viewport_selection(&mut self, id: Option<NodeId>) {
        if self.focused != id {
            self.focused = id;
            self.error = None;
            self.properties.reset();
        }
    }

    pub(super) fn focus_node(&mut self, id: NodeId) {
        self.focused = Some(id);
        self.error = None;
        self.properties.reset();
    }

    pub(super) fn has_focus(&self, scene: &SceneAdapter) -> bool {
        self.focused.is_some_and(|id| scene.state().node(id).is_some())
    }

    pub(super) fn request_properties(&mut self) {
        self.scroll_to_properties = true;
    }

    pub(super) fn filtering(&self, search: &str, filters: [bool; 7]) -> bool {
        !search.trim().is_empty() || self.empty_filter || filters.iter().any(|&v| v)
    }

    pub(super) fn expand_all(&mut self) {
        self.collapsed.clear();
    }

    pub(super) fn collapse_all(&mut self, state: &SceneState) {
        self.collapsed = state.nodes().filter_map(|node| node.parent()).collect();
    }

    fn tree<'a>(&self, rows: &[SceneNodeRow<'a>], columns: &Columns, locale: Locale, search: (&str, [bool; 7])) -> Vec<TreeRow<'a>> {
        let (search, filters) = search;
        let needle = search.trim().to_lowercase();
        let category_filter = self.empty_filter || filters.iter().any(|&v| v);
        let filtering = self.filtering(search, filters);
        let matches: BTreeSet<_> = rows.iter().filter(|row| {
            let category = !category_filter || category_index(row.kind).map_or(self.empty_filter, |i| filters[i]);
            let text = row.name.to_lowercase().contains(&needle)
                || (columns.search_properties && (
                    row.layer_name.to_lowercase().contains(&needle)
                    || node_kind_text(locale, row.kind).to_lowercase().contains(&needle)
                    || (row.effective.hidden && locale.text("Hidden").to_lowercase().contains(&needle))
                    || (row.effective.frozen && locale.text("Frozen").to_lowercase().contains(&needle))
                ));
            category && text
        }).map(|row| row.id).collect();
        let indexed: BTreeMap<_, _> = rows.iter().map(|row| (row.id, *row)).collect();
        // Keep ancestors of matches as context, even when they do not pass
        // category filters. Stop when a previously included chain is reached.
        let mut visible = matches.clone();
        if filtering {
            for id in &matches {
                let mut parent = indexed.get(id).and_then(|row| row.parent);
                while let Some(id) = parent {
                    if !visible.insert(id) {
                        break;
                    }
                    parent = indexed.get(&id).and_then(|row| row.parent);
                }
            }
        }
        let mut children: BTreeMap<Option<NodeId>, Vec<SceneNodeRow<'a>>> = BTreeMap::new();
        for row in rows.iter().filter(|row| visible.contains(&row.id)) {
            children.entry(row.parent).or_default().push(*row);
        }
        for siblings in children.values_mut() {
            siblings.sort_by(|a, b| compare_rows(a, b, columns, locale));
        }
        // Iterative depth-first traversal; no 64-bit slot mask or recursive UI.
        let mut stack: Vec<_> = children.get(&None).into_iter().flatten().rev().map(|row| (*row, 0_usize)).collect();
        let mut result = Vec::new();
        while let Some((row, depth)) = stack.pop() {
            let descendants = children.get(&Some(row.id));
            result.push(TreeRow {
                row,
                depth,
                has_children: descendants.is_some_and(|items| !items.is_empty()),
                matches: matches.contains(&row.id),
            });
            if filtering || !self.collapsed.contains(&row.id) {
                stack.extend(descendants.into_iter().flatten().rev().map(|child| (*child, depth + 1)));
            }
        }
        result
    }

    fn create_node(&mut self, scene: &mut SceneAdapter) {
        match scene.execute(SceneCommand::CreateNode {
            name: &self.name,
            kind: self.kind,
            transform: Transform::IDENTITY,
        }) {
            Ok(SceneCommandOutcome::NodeCreated(id)) => {
                self.focus_node(id);
                self.name.clear();
            }
            Ok(_) => unreachable!("creation returns a node identity"),
            Err(error) => self.error = Some(error),
        }
    }

    fn change_parent(&mut self, scene: &mut SceneAdapter, id: NodeId, parent: Option<NodeId>) {
        self.error = scene.execute(SceneCommand::SetParent { id, parent }).err();
    }

    fn creation_ui(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter) {
        ui.weak(locale.text("Scene nodes (metadata only; no geometry)"));
        let width = (ui.available_width() - theme::NAME_FIELD_PADDING).max(0.0);
        ui.add(egui::TextEdit::singleline(&mut self.name)
            .hint_text(locale.text("Scene node name")).desired_width(width).clip_text(true).char_limit(MAX_NAME_CHARS));
        egui::ComboBox::from_id_salt("real_scene_node_kind")
            .selected_text(node_kind_text(locale, self.kind)).show_ui(ui, |ui| {
                for kind in NodeKind::ALL {
                    ui.selectable_value(&mut self.kind, kind, node_kind_text(locale, kind));
                }
            });
        if ui.add_enabled(!self.name.trim().is_empty(), egui::Button::new(locale.text("Create scene node"))).clicked() {
            self.create_node(scene);
        }
    }

    fn row_ui(&mut self, ui: &mut egui::Ui, locale: Locale, columns: &Columns, entry: TreeRow<'_>, filtering: bool) -> Option<maxcraft_scene::SelectionMode> {
        let row = entry.row;
        let mut selection = None;
        ui.push_id(("real_scene_node", row.id.get()), |ui| {
            for (column, rect) in columns.allocate_row(ui).into_iter().enumerate() {
                let Some(rect) = rect else { continue; };
                let inner = rect.shrink2(egui::vec2(theme::EXPLORER_CELL_PADDING, 0.0));
                let mut cell = ui.new_child(egui::UiBuilder::new().id_salt(column).max_rect(inner)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)));
                cell.set_clip_rect(ui.clip_rect().intersect(rect));
                match column {
                    0 => {
                        cell.add_space(entry.depth.min(4) as f32 * theme::SAMPLE_HIERARCHY_INDENT);
                        if entry.has_children {
                            let closed = !filtering && self.collapsed.contains(&row.id);
                            let response = cell.add_enabled(!filtering, egui::Button::new(if closed { "+" } else { "-" }).small());
                            if response
                                .on_hover_text(locale.text(if closed { "Expand branch" } else { "Collapse branch" }))
                                .clicked()
                                && !self.collapsed.remove(&row.id)
                            {
                                self.collapsed.insert(row.id);
                            }
                        }
                        let icon = category_index(row.kind).map_or("Hierarchy", |i| crate::menus::CATEGORIES[i]);
                        let size = theme::MENU_ICON_SIZE;
                        let (rect, _) = cell.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
                        crate::icons::paint(&cell, icon, rect, theme::icon_state_color_for(cell.visuals().dark_mode, true, false), size);
                        let text = if entry.matches { egui::RichText::new(row.name) } else { egui::RichText::new(row.name).weak() };
                        let response = cell.selectable_label(row.selected, text)
                            .on_hover_text(format!("{}: {} · {}: {} · {}", locale.text("Name"), row.name, locale.text("Node identity"), row.id.get(),
                                locale.text(if row.selectable { "Select or inspect node" } else { "Inspect node (not scene selection)" })));
                        if response.clicked() {
                            if self.focused != Some(row.id) { self.focus_node(row.id); }
                            selection = Some(crate::scene_selection::click_mode(cell.input(|input| input.modifiers)));
                        }
                        response.context_menu(|ui| {
                            if ui.button(locale.text("Inspect node (not scene selection)")).clicked() {
                                if self.focused != Some(row.id) { self.focus_node(row.id); }
                                ui.close_menu();
                            }
                        });
                    }
                    1 => { cell.label(node_kind_text(locale, row.kind)); }
                    2 => { cell.label(row.layer_name); }
                    3 => {
                        let mut hidden = row.effective.hidden;
                        cell.add_enabled(false, egui::Checkbox::new(&mut hidden, ""))
                            .on_hover_text(locale.text(if hidden && !row.properties.hidden { "Hidden by layer" } else { "Hidden" }));
                    }
                    _ => {
                        let mut frozen = row.effective.frozen;
                        cell.add_enabled(false, egui::Checkbox::new(&mut frozen, ""))
                            .on_hover_text(locale.text(if frozen && !row.properties.frozen { "Frozen by layer" } else { "Frozen" }));
                    }
                }
            }
        });
        selection
    }

    fn parent_ui(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter) {
        let Some(id) = self.focused else { return; };
        let Some(node) = scene.state().node(id) else { self.focused = None; return; };
        let current = node.parent();
        let mut proposed = current;
        ui.weak(locale.text("Inspect node (not scene selection)"));
        ui.label(format!("{}: {} ({})", locale.text("Name"), node.name(), id.get()));
        ui.label(locale.text("Parent"));
        let title = current.and_then(|id| scene.state().node(id))
            .map_or_else(|| locale.text("Root node (no parent)").to_owned(), |node| format!("{} ({})", node.name(), node.id().get()));
        // Use IDs in the choices even if display names are duplicated.
        egui::ComboBox::from_id_salt(("real_scene_parent", id.get())).selected_text(title).show_ui(ui, |ui| {
            ui.selectable_value(&mut proposed, None, locale.text("Root node (no parent)"));
            for candidate in scene.state().nodes().filter(|node| node.id() != id) {
                ui.selectable_value(&mut proposed, Some(candidate.id()), format!("{} ({})", candidate.name(), candidate.id().get()));
            }
        });
        ui.weak(locale.text("Parent changes apply immediately"));
        if proposed != current {
            self.change_parent(scene, id, proposed);
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, scene: &mut SceneAdapter, columns: &mut Columns, search: (&str, [bool; 7])) {
        self.collapsed.retain(|id| scene.state().node(*id).is_some());
        if self.focused.is_some_and(|id| scene.state().node(id).is_none()) {
            self.focused = None;
        }
        self.creation_ui(ui, locale, scene);
        let filtering = self.filtering(search.0, search.1);
        let mut request = None;
        match scene.node_rows(SelectionQuery::All) {
            Ok(rows) => {
                egui::ScrollArea::both().id_salt("real_scene_tree").max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui, |ui| {
                    columns.header(ui, locale);
                    let tree = self.tree(&rows, columns, locale, search);
                    if tree.is_empty() {
                        ui.weak(locale.text(if rows.is_empty() { "Empty scene" } else { "No matching scene nodes" }));
                    }
                    for entry in tree {
                        if let Some(mode) = self.row_ui(ui, locale, columns, entry, filtering) {
                            request = Some((entry.row.id, mode));
                        }
                    }
                });
            }
            Err(error) => { ui.label(scene_error_text(locale, error)); }
        }
        if let Some((id, mode)) = request {
            self.error = crate::scene_selection::select_node(scene, id, mode);
        }
        let summary = scene.summary();
        ui.weak(format!("{}: {} · {}: {}", locale.text("Scene node count"), summary.node_count, locale.text("Selected scene nodes"), summary.selection_count));
        self.parent_ui(ui, locale, scene);
        if let Some(id) = self.focused {
            if let Some(node) = scene.state().node(id) {
                crate::scene_edit::inspect_transform(ui, locale, node.local_transform());
            }
            self.properties.show(ui, locale, scene, id, std::mem::take(&mut self.scroll_to_properties));
        } else {
            self.properties.reset();
            self.scroll_to_properties = false;
        }
        if let Some(error) = &self.error {
            ui.label(history_error_text(locale, error));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_scene::{LayerProperties, NodeProperties, SelectionMode};

    fn node(scene: &mut SceneAdapter, name: &str, kind: NodeKind) -> NodeId {
        let SceneCommandOutcome::NodeCreated(id) = scene.execute(SceneCommand::CreateNode {
            name, kind, transform: Transform::IDENTITY,
        }).unwrap() else { panic!("expected node"); };
        id
    }

    fn link(scene: &mut SceneAdapter, child: NodeId, parent: NodeId) {
        scene.execute(SceneCommand::SetParent { id: child, parent: Some(parent) }).unwrap();
    }

    fn ids(explorer: &RealExplorer, scene: &SceneAdapter, columns: &Columns, search: (&str, [bool; 7])) -> Vec<(NodeId, usize)> {
        let rows = scene.node_rows(SelectionQuery::All).unwrap();
        explorer.tree(&rows, columns, Locale::En, search).iter().map(|row| (row.row.id, row.depth)).collect()
    }

    #[test]
    fn empty_document_has_no_fabricated_rows() {
        let scene = SceneAdapter::initial();
        assert!(ids(&RealExplorer::default(), &scene, &Columns::default(), ("", [false; 7])).is_empty());
    }

    #[test]
    fn sibling_sort_keeps_parents_before_children_and_stable_ties() {
        let mut scene = SceneAdapter::initial();
        let z = node(&mut scene, "Z", NodeKind::Empty);
        let a = node(&mut scene, "A", NodeKind::Geometry);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        let same = node(&mut scene, "B", NodeKind::Geometry);
        link(&mut scene, b, z);
        link(&mut scene, same, z);
        let explorer = RealExplorer::default();
        let mut columns = Columns::default();
        assert_eq!(ids(&explorer, &scene, &columns, ("", [false; 7])), vec![(a,0),(z,0),(b,1),(same,1)]);
        columns.descending = true;
        assert_eq!(ids(&explorer, &scene, &columns, ("", [false; 7])), vec![(z,0),(b,1),(same,1),(a,0)]);
    }

    #[test]
    fn collapsed_ids_are_independent_of_sort_and_search() {
        let mut scene = SceneAdapter::initial();
        let parent = node(&mut scene, "Z", NodeKind::Empty);
        let child = node(&mut scene, "Needle", NodeKind::Camera);
        let other = node(&mut scene, "A", NodeKind::Geometry);
        link(&mut scene, child, parent);
        let mut explorer = RealExplorer::default();
        explorer.collapse_all(scene.state());
        let mut columns = Columns::default();
        assert_eq!(ids(&explorer, &scene, &columns, ("", [false; 7])), vec![(other,0),(parent,0)]);
        columns.descending = true;
        assert_eq!(ids(&explorer, &scene, &columns, ("", [false; 7])), vec![(parent,0),(other,0)]);
        assert_eq!(ids(&explorer, &scene, &columns, ("needle", [false; 7])), vec![(parent,0),(child,1)]);
        assert_eq!(ids(&explorer, &scene, &columns, ("", [false; 7])), vec![(parent,0),(other,0)]);
        explorer.expand_all();
        assert_eq!(ids(&explorer, &scene, &columns, ("", [false; 7])), vec![(parent,0),(child,1),(other,0)]);
    }

    #[test]
    fn filters_keep_ancestors_as_context_and_do_not_change_scene_selection() {
        let mut scene = SceneAdapter::initial();
        let parent = node(&mut scene, "Parent", NodeKind::Empty);
        let child = node(&mut scene, "Cámara", NodeKind::Camera);
        let other = node(&mut scene, "Other", NodeKind::Geometry);
        link(&mut scene, child, parent);
        scene.execute(SceneCommand::SelectNodes { mode: SelectionMode::Replace, ids: &[other] }).unwrap();
        let before = scene.state().clone();
        let mut filters = [false; 7];
        filters[3] = true;
        let rows = scene.node_rows(SelectionQuery::All).unwrap();
        let columns = Columns::default();
        let explorer = RealExplorer::default();
        let tree = explorer.tree(&rows, &columns, Locale::Es, ("CÁMARA", filters));
        assert_eq!(tree.iter().map(|entry| entry.row.id).collect::<Vec<_>>(), vec![parent,child]);
        assert!(!tree[0].matches && tree[1].matches);
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn every_kind_can_be_filtered_including_empty() {
        let mut scene = SceneAdapter::initial();
        let all: Vec<_> = NodeKind::ALL.into_iter().map(|kind| (kind, node(&mut scene, kind.code(), kind))).collect();
        let columns = Columns::default();
        for (kind, id) in all {
            let explorer = RealExplorer { empty_filter: kind == NodeKind::Empty, ..Default::default() };
            let mut filters = [false; 7];
            if let Some(index) = category_index(kind) {
                filters[index] = true;
            }
            assert_eq!(ids(&explorer, &scene, &columns, ("", filters)), vec![(id,0)]);
        }
    }

    #[test]
    fn property_search_and_sort_use_effective_flags_and_localized_types() {
        let mut scene = SceneAdapter::initial();
        let a = node(&mut scene, "A", NodeKind::Camera);
        let b = node(&mut scene, "B", NodeKind::Geometry);
        let SceneCommandOutcome::LayerCreated(layer) = scene.execute(SceneCommand::CreateLayer {
            name: "Reference layer",
            properties: LayerProperties { hidden: true, ..Default::default() },
        }).unwrap() else { panic!("expected layer"); };
        scene.execute(SceneCommand::SetNodeLayer { node: a, layer }).unwrap();
        scene.execute(SceneCommand::SetNodeProperties { id: a, properties: NodeProperties { frozen: true, ..Default::default() } }).unwrap();
        let explorer = RealExplorer::default();
        let mut columns = Columns { search_properties: true, ..Default::default() };
        for query in ["reference", "hidden", "frozen", "cameras"] {
            assert_eq!(ids(&explorer, &scene, &columns, (query, [false; 7])), vec![(a,0)]);
        }
        let rows = scene.node_rows(SelectionQuery::All).unwrap();
        assert_eq!(explorer.tree(&rows, &columns, Locale::Es, ("cámaras", [false; 7]))[0].row.id, a);
        for sort in [2,3,4] {
            columns.sort = sort;
            assert_eq!(ids(&explorer, &scene, &columns, ("", [false; 7])), vec![(b,0),(a,0)]);
        }
        columns.search_properties = false;
        assert!(ids(&explorer, &scene, &columns, ("hidden", [false; 7])).is_empty());
    }

    #[test]
    fn create_and_parent_commands_operate_on_real_state_without_selecting() {
        let mut scene = SceneAdapter::initial();
        let mut explorer = RealExplorer { name: "Parent".to_owned(), ..Default::default() };
        explorer.create_node(&mut scene);
        let parent = explorer.focused.unwrap();
        explorer.name = "Child".to_owned();
        explorer.kind = NodeKind::Helper;
        explorer.create_node(&mut scene);
        let child = explorer.focused.unwrap();
        explorer.change_parent(&mut scene, child, Some(parent));
        assert!(explorer.error.is_none());
        assert_eq!(scene.state().node(child).unwrap().parent(), Some(parent));
        assert_eq!(scene.summary().node_count, 2);
        assert_eq!(scene.summary().selection_count, 0);
        let before = scene.state().clone();
        explorer.change_parent(&mut scene, parent, Some(child));
        assert!(matches!(explorer.error, Some(HistoryError::Rejected { source: SceneError::HierarchyCycle(_), .. })));
        assert_eq!(scene.state(), &before);
        explorer.change_parent(&mut scene, child, None);
        assert!(explorer.error.is_none());
        assert_eq!(scene.state().node(child).unwrap().parent(), None);
        scene.undo();
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn failed_creation_preserves_focus_and_input() {
        let mut scene = SceneAdapter::initial();
        let mut explorer = RealExplorer { name: "Valid".to_owned(), ..Default::default() };
        explorer.create_node(&mut scene);
        let id = explorer.focused;
        let before = scene.state().clone();
        explorer.name = " ".to_owned();
        explorer.create_node(&mut scene);
        assert_eq!(explorer.focused, id);
        assert_eq!(explorer.name, " ");
        assert!(matches!(explorer.error, Some(HistoryError::Rejected { source: SceneError::InvalidName, .. })));
        assert_eq!(scene.state(), &before);
    }

    #[test]
    fn hierarchy_can_exceed_sample_mask_and_traverse_deep_chains() {
        let mut scene = SceneAdapter::initial();
        let root = node(&mut scene, "Root", NodeKind::Empty);
        let mut last = root;
        for _ in 0..70 {
            let child = node(&mut scene, "Child", NodeKind::Empty);
            link(&mut scene, child, last);
            last = child;
        }
        assert!(last.get() > 64);
        let mut explorer = RealExplorer::default();
        let columns = Columns::default();
        let tree = ids(&explorer, &scene, &columns, ("", [false; 7]));
        assert_eq!(tree.len(), 71);
        assert_eq!(tree.last(), Some(&(last,70)));
        explorer.collapse_all(scene.state());
        assert_eq!(ids(&explorer, &scene, &columns, ("", [false; 7])), vec![(root,0)]);
    }
}
