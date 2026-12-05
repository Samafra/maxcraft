//! Bounded, transactional snapshot history. No platform or UI dependencies.

use crate::{Command, CommandKey, HistoryError};
use std::collections::VecDeque;
use std::mem;

struct Entry<S> {
    key: CommandKey,
    state: S,
}

/// Owns the live state and its undo/redo snapshots. A successful command
/// commits a candidate cloned from the current state; an error drops it.
///
/// IMPORTANT: S::clone must be logically independent for all mutable domain
/// data (deep copy or correctly implemented copy-on-write). Shared mutable
/// aliases and external side effects are outside the transaction guarantee.
/// Do not store monotonic identity allocators inside rollbackable snapshots.
/// Panics, allocation failures and external I/O are not recovered here.
///
/// Capacity counts retained snapshots across BOTH stacks, not bytes.
/// Capacity zero allows transactions but retains no undo/redo snapshots.
/// One additional candidate clone may exist while a transaction is running.
pub struct History<S> {
    state: S,
    undo: VecDeque<Entry<S>>,
    redo: VecDeque<Entry<S>>,
    capacity: usize,
}

impl<S> History<S> {
    pub fn new(state: S, capacity: usize) -> Self {
        Self {
            state,
            undo: VecDeque::new(),
            redo: VecDeque::new(),
            capacity,
        }
    }

    /// The live model is read-only through this API. Mutations go through
    /// execute/execute_group, or an explicit replacement with history reset.
    pub fn state(&self) -> &S {
        &self.state
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Keys of the nearest undo and redo entries, suitable for UI adapters.
    pub fn undo_key(&self) -> Option<CommandKey> {
        self.undo.back().map(|entry| entry.key)
    }

    pub fn redo_key(&self) -> Option<CommandKey> {
        self.redo.back().map(|entry| entry.key)
    }

    /// Resize without changing the current document. Drop the oldest undo
    /// snapshots first, then the furthest redo snapshots if necessary.
    /// The remaining reachable undo/redo sequences stay contiguous.
    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity;
        while self.undo.len() + self.redo.len() > capacity {
            if self.undo.pop_front().is_none() {
                self.redo.pop_front();
            }
        }
    }

    /// Forget past and future without changing the live model.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Load a new logical document, discarding both histories. No file I/O.
    /// The previous live state is returned to its caller.
    pub fn replace_state(&mut self, state: S) -> S {
        self.clear();
        mem::replace(&mut self.state, state)
    }

    /// Restore the nearest previous snapshot. No command is rerun, so exact
    /// stored values are recovered even for floating-point edits.
    pub fn undo(&mut self) -> Option<CommandKey> {
        let entry = self.undo.pop_back()?;
        let old = mem::replace(&mut self.state, entry.state);
        self.redo.push_back(Entry {
            key: entry.key,
            state: old,
        });
        Some(entry.key)
    }

    /// Restore the nearest future snapshot, again without re-execution.
    pub fn redo(&mut self) -> Option<CommandKey> {
        let entry = self.redo.pop_back()?;
        let old = mem::replace(&mut self.state, entry.state);
        self.undo.push_back(Entry {
            key: entry.key,
            state: old,
        });
        Some(entry.key)
    }

    /// Consume the history and retain the current model.
    pub fn into_state(self) -> S {
        self.state
    }
}

impl<S: Clone> History<S> {
    /// Run one command as one history entry.
    pub fn execute<E>(
        &mut self,
        command: &dyn Command<S, Error = E>,
    ) -> Result<(), HistoryError<E>> {
        self.execute_group(command.key(), &[command])
    }

    /// Run heterogeneous commands with a common state and error type as one
    /// transaction. Later commands see earlier changes to the candidate.
    /// Any returned error drops the candidate, leaving both stacks untouched.
    /// Successful new edits invalidate the redo branch. Successful no-op
    /// commands are recorded too; domains decide whether to submit them.
    pub fn execute_group<E>(
        &mut self,
        key: CommandKey,
        commands: &[&dyn Command<S, Error = E>],
    ) -> Result<(), HistoryError<E>> {
        if commands.is_empty() {
            return Err(HistoryError::EmptyTransaction);
        }

        // All potentially fallible domain work precedes the commit.
        let mut candidate = self.state.clone();
        for (index, command) in commands.iter().enumerate() {
            command.apply(&mut candidate).map_err(|source| HistoryError::Rejected {
                index,
                command: command.key(),
                source,
            })?;
        }

        // Commit one state transition and one history entry for the group.
        self.redo.clear();
        let previous = mem::replace(&mut self.state, candidate);
        if self.capacity > 0 {
            if self.undo.len() == self.capacity {
                self.undo.pop_front();
            }
            self.undo.push_back(Entry {
                key,
                state: previous,
            });
        }
        Ok(())
    }
}
