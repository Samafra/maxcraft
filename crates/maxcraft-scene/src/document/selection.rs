//! Selection state and queries. A child module of document so that all
//! mutation stays inside the document's private ownership boundary.

use super::{checked_name, Scene, SceneState};
use crate::{NodeKind, SceneError, SceneResult};
use maxcraft_core::{LayerId, NodeId};
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SelectionFilter {
    #[default]
    All,
    Kind(NodeKind),
}

impl SelectionFilter {
    pub fn allows(self, kind: NodeKind) -> bool {
        match self {
            Self::All => true,
            Self::Kind(allowed) => allowed == kind,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionMode {
    Replace,
    Add,
    Remove,
    Toggle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameMatch {
    Exact,
    Contains,
    /// Unicode lowercase substring comparison; not full Unicode case folding.
    ContainsIgnoreCase,
}

/// Queries locate nodes regardless of selection filters and visibility.
/// Applying a query as a selection subsequently filters eligible nodes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionQuery<'a> {
    All,
    Name { text: &'a str, matching: NameMatch },
    Kind(NodeKind),
    Layer(LayerId),
    ParentOf(NodeId),
    ChildrenOf(NodeId),
    AncestorsOf(NodeId),
    DescendantsOf(NodeId),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct SelectionState {
    selected: BTreeSet<NodeId>,
    filter: SelectionFilter,
    locked: bool,
    named: BTreeMap<String, BTreeSet<NodeId>>,
}

impl SceneState {
    /// Ascending ID order. No active/primary node is implied by ordering.
    pub fn selected_nodes(&self) -> impl ExactSizeIterator<Item = NodeId> + DoubleEndedIterator + '_ {
        self.selection.selected.iter().copied()
    }

    pub fn selection_count(&self) -> usize {
        self.selection.selected.len()
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selection.selected.contains(&id)
    }

    pub fn selection_filter(&self) -> SelectionFilter {
        self.selection.filter
    }

    pub fn selection_locked(&self) -> bool {
        self.selection.locked
    }

    /// Eligibility is independent of the lock, which guards selection edits.
    pub fn is_selectable(&self, id: NodeId) -> SceneResult<bool> {
        let node = self.require_node(id)?;
        let properties = self.effective_properties(id)?;
        Ok(!properties.hidden && !properties.frozen && self.selection.filter.allows(node.kind()))
    }

    /// Scene queries are read-only and always sorted by ID. The original
    /// hierarchy methods keep their separate traversal order contracts.
    pub fn query_nodes(&self, query: SelectionQuery<'_>) -> SceneResult<Vec<NodeId>> {
        let mut result = match query {
            SelectionQuery::All => self.nodes().map(|node| node.id()).collect(),
            SelectionQuery::Kind(kind) => self.nodes().filter(|node| node.kind() == kind).map(|node| node.id()).collect(),
            SelectionQuery::Layer(layer) => self.layer_nodes(layer)?,
            SelectionQuery::ParentOf(id) => self.require_node(id)?.parent().into_iter().collect(),
            SelectionQuery::ChildrenOf(id) => self.children(id)?,
            SelectionQuery::AncestorsOf(id) => self.ancestors(id)?,
            SelectionQuery::DescendantsOf(id) => self.descendants(id)?,
            SelectionQuery::Name { text, matching } => {
                let needle = text.to_lowercase();
                self.nodes().filter(|node| match matching {
                    NameMatch::Exact => node.name() == text,
                    NameMatch::Contains => node.name().contains(text),
                    NameMatch::ContainsIgnoreCase => node.name().to_lowercase().contains(&needle),
                }).map(|node| node.id()).collect()
            }
        };
        result.sort_unstable();
        Ok(result)
    }

    pub fn selection_set(&self, name: &str) -> Option<&BTreeSet<NodeId>> {
        self.selection.named.get(name)
    }

    /// Exact stored names, lexicographically ordered; members by ID.
    pub fn selection_sets(&self) -> impl ExactSizeIterator<Item = (&str, &BTreeSet<NodeId>)> {
        self.selection.named.iter().map(|(name, ids)| (name.as_str(), ids))
    }

    fn require_unlocked(&self) -> SceneResult<()> {
        if self.selection.locked {
            Err(SceneError::SelectionLocked)
        } else {
            Ok(())
        }
    }

    /// Invalidated active selection is pruned even while locked. Named sets
    /// retain temporarily ineligible members so they can be recalled later.
    pub(super) fn prune_selection(&mut self) {
        let valid = self.selection.selected.iter().copied()
            .filter(|id| self.is_selectable(*id).unwrap_or(false))
            .collect();
        self.selection.selected = valid;
    }

    /// Deleted IDs cannot reappear in either current or saved selections.
    /// Empty named sets are retained, including after clearing the scene.
    pub(super) fn forget_deleted_nodes(&mut self) {
        let nodes = &self.nodes;
        self.selection.selected.retain(|id| nodes.contains_key(id));
        for ids in self.selection.named.values_mut() {
            ids.retain(|id| nodes.contains_key(id));
        }
    }

    fn eligible_ids(&self, ids: impl IntoIterator<Item = NodeId>) -> SceneResult<BTreeSet<NodeId>> {
        let mut eligible = BTreeSet::new();
        for id in ids {
            if self.is_selectable(id)? {
                eligible.insert(id);
            }
        }
        Ok(eligible)
    }

    fn apply_valid_selection(&mut self, mode: SelectionMode, ids: BTreeSet<NodeId>) {
        let selected = &mut self.selection.selected;
        match mode {
            SelectionMode::Replace => *selected = ids,
            SelectionMode::Add => selected.extend(ids),
            SelectionMode::Remove => selected.retain(|id| !ids.contains(id)),
            SelectionMode::Toggle => {
                for id in ids {
                    if !selected.remove(&id) {
                        selected.insert(id);
                    }
                }
            }
        }
    }
}

impl SceneState {
    pub(super) fn set_selection_locked(&mut self, locked: bool) {
        self.selection.locked = locked;
    }

    pub(super) fn set_selection_filter(&mut self, filter: SelectionFilter) -> SceneResult<()> {
        self.require_unlocked()?;
        self.selection.filter = filter;
        self.prune_selection();
        Ok(())
    }

    pub(super) fn select_nodes(&mut self, mode: SelectionMode, ids: &[NodeId]) -> SceneResult<()> {
        self.require_unlocked()?;
        let ids: BTreeSet<_> = ids.iter().copied().collect();
        for &id in &ids {
            self.require_node(id)?;
            if mode != SelectionMode::Remove && !self.is_selectable(id)? {
                return Err(SceneError::NodeNotSelectable(id));
            }
        }
        self.apply_valid_selection(mode, ids);
        Ok(())
    }

    pub(super) fn select_query(&mut self, mode: SelectionMode, query: SelectionQuery<'_>) -> SceneResult<()> {
        self.require_unlocked()?;
        let matches = self.query_nodes(query)?;
        let eligible = self.eligible_ids(matches)?;
        self.apply_valid_selection(mode, eligible);
        Ok(())
    }

    pub(super) fn select_all(&mut self) -> SceneResult<()> {
        self.select_query(SelectionMode::Replace, SelectionQuery::All)
    }

    pub(super) fn invert_selection(&mut self) -> SceneResult<()> {
        self.select_query(SelectionMode::Toggle, SelectionQuery::All)
    }

    pub(super) fn clear_selection(&mut self) -> SceneResult<()> {
        self.select_nodes(SelectionMode::Replace, &[])
    }

    pub(super) fn create_selection_set(&mut self, name: &str) -> SceneResult<()> {
        let name = checked_name(name)?;
        match self.selection.named.entry(name) {
            Entry::Vacant(entry) => {
                entry.insert(self.selection.selected.clone());
                Ok(())
            }
            Entry::Occupied(_) => Err(SceneError::DuplicateSelectionSetName),
        }
    }

    pub(super) fn update_selection_set(&mut self, name: &str) -> SceneResult<()> {
        let name = checked_name(name)?;
        let selection = &mut self.selection;
        let ids = selection.named.get_mut(&name).ok_or(SceneError::SelectionSetNotFound)?;
        ids.clone_from(&selection.selected);
        Ok(())
    }

    pub(super) fn rename_selection_set(&mut self, name: &str, new_name: &str) -> SceneResult<()> {
        let name = checked_name(name)?;
        let new_name = checked_name(new_name)?;
        let sets = &mut self.selection.named;
        if !sets.contains_key(&name) {
            return Err(SceneError::SelectionSetNotFound);
        }
        if name == new_name {
            return Ok(());
        }
        if sets.contains_key(&new_name) {
            return Err(SceneError::DuplicateSelectionSetName);
        }
        let ids = sets.remove(&name).ok_or(SceneError::SelectionSetNotFound)?;
        sets.insert(new_name, ids);
        Ok(())
    }

    pub(super) fn remove_selection_set(&mut self, name: &str) -> SceneResult<BTreeSet<NodeId>> {
        let name = checked_name(name)?;
        self.selection.named.remove(&name).ok_or(SceneError::SelectionSetNotFound)
    }

    pub(super) fn recall_selection_set(&mut self, name: &str, mode: SelectionMode) -> SceneResult<()> {
        self.require_unlocked()?;
        let name = checked_name(name)?;
        let ids = self.selection_set(&name).ok_or(SceneError::SelectionSetNotFound)?;
        let eligible = self.eligible_ids(ids.iter().copied())?;
        self.apply_valid_selection(mode, eligible);
        Ok(())
    }
}

impl Scene {
    pub fn set_selection_locked(&mut self, locked: bool) {
        self.state.set_selection_locked(locked)
    }

    /// A filter change can shrink the current selection, so it is blocked
    /// while locked. Relaxing a filter never auto-selects old members.
    pub fn set_selection_filter(&mut self, filter: SelectionFilter) -> SceneResult<()> {
        self.state.set_selection_filter(filter)
    }

    /// Strict explicit batch operation: deduplicate IDs and validate the
    /// entire batch before mutation. Remove only requires existing nodes;
    /// other modes require eligibility. An empty Replace clears selection.
    pub fn select_nodes(&mut self, mode: SelectionMode, ids: &[NodeId]) -> SceneResult<()> {
        self.state.select_nodes(mode, ids)
    }

    /// Bulk queries skip ineligible matches. Invalid query references are
    /// still errors and leave the selection untouched.
    pub fn select_query(&mut self, mode: SelectionMode, query: SelectionQuery<'_>) -> SceneResult<()> {
        self.state.select_query(mode, query)
    }

    pub fn select_all(&mut self) -> SceneResult<()> {
        self.state.select_all()
    }

    pub fn invert_selection(&mut self) -> SceneResult<()> {
        self.state.invert_selection()
    }

    pub fn clear_selection(&mut self) -> SceneResult<()> {
        self.state.clear_selection()
    }

    /// Named sets capture the current selection by ID. Creating, editing or
    /// deleting a saved set does not modify active selection and is permitted
    /// while locked. Only recall is subject to the lock.
    pub fn create_selection_set(&mut self, name: &str) -> SceneResult<()> {
        self.state.create_selection_set(name)
    }

    pub fn update_selection_set(&mut self, name: &str) -> SceneResult<()> {
        self.state.update_selection_set(name)
    }

    pub fn rename_selection_set(&mut self, name: &str, new_name: &str) -> SceneResult<()> {
        self.state.rename_selection_set(name, new_name)
    }

    pub fn remove_selection_set(&mut self, name: &str) -> SceneResult<BTreeSet<NodeId>> {
        self.state.remove_selection_set(name)
    }

    /// Recall eligible members only. Temporarily hidden/frozen/filtered
    /// members remain saved; deleted IDs have already been pruned.
    pub fn recall_selection_set(&mut self, name: &str, mode: SelectionMode) -> SceneResult<()> {
        self.state.recall_selection_set(name, mode)
    }
}
