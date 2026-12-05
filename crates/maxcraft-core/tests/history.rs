//! Exercise the public command API without a GUI or a scene engine.
use maxcraft_core::{Command, CommandKey, CoreError, History, HistoryError, Vec3};

fn key(value: &'static str) -> CommandKey {
    CommandKey::new(value).unwrap()
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Model {
    position: Vec3,
    values: Vec<i32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EditError {
    Math(CoreError),
    InvalidValue,
}

struct Move(Vec3);

impl Command<Model> for Move {
    type Error = EditError;

    fn key(&self) -> CommandKey {
        key("maxcraft.command.move")
    }

    fn apply(&self, state: &mut Model) -> Result<(), EditError> {
        state.position = state.position.try_add(self.0).map_err(EditError::Math)?;
        Ok(())
    }
}

struct Append(i32);

impl Command<Model> for Append {
    type Error = EditError;

    fn key(&self) -> CommandKey {
        key("test.append")
    }

    fn apply(&self, state: &mut Model) -> Result<(), EditError> {
        // Deliberately mutate before validation, to exercise candidate rollback.
        state.values.push(self.0);
        if self.0 < 0 {
            return Err(EditError::InvalidValue);
        }
        Ok(())
    }
}

struct RequireLast(i32);

impl Command<Model> for RequireLast {
    type Error = EditError;

    fn key(&self) -> CommandKey {
        key("test.require_last")
    }

    fn apply(&self, state: &mut Model) -> Result<(), EditError> {
        if state.values.last() != Some(&self.0) {
            return Err(EditError::InvalidValue);
        }
        Ok(())
    }
}

#[test]
fn command_keys_validate_stable_ascii_namespaces() {
    let move_key = key("maxcraft.command.move_2d");
    assert_eq!(move_key.as_str(), "maxcraft.command.move_2d");
    assert_eq!(move_key.to_string(), "maxcraft.command.move_2d");
    for invalid in ["", "move", ".move", "test.", "test..move", "test.Move",
        "test.2move", "test.é", "test.a-b", "test.a b", "test.a\n", "_test.move"] {
        assert!(CommandKey::new(invalid).is_none(), "{invalid:?}");
    }
}

#[test]
fn history_error_preserves_typed_source_and_context() {
    use std::error::Error;
    let err = HistoryError::Rejected {
        index: 2,
        command: key("test.move"),
        source: CoreError::NonFiniteResult,
    };
    assert_eq!(err.code(), "core.history.command_rejected");
    assert_eq!(err.source().unwrap().downcast_ref::<CoreError>(), Some(&CoreError::NonFiniteResult));
    assert!(err.to_string().contains("test.move at 2"));
    let empty: HistoryError<CoreError> = HistoryError::EmptyTransaction;
    assert_eq!(empty.code(), "core.history.empty_transaction");
    assert!(empty.source().is_none());
}

#[test]
fn initial_history_is_empty() {
    let mut history = History::new(Model::default(), 4);
    assert_eq!(history.capacity(), 4);
    assert_eq!(history.state(), &Model::default());
    assert_eq!((history.undo_len(), history.redo_len()), (0, 0));
    assert!(!history.can_undo() && !history.can_redo());
    assert_eq!(history.undo_key(), None);
    assert_eq!(history.redo_key(), None);
    assert_eq!(history.undo(), None);
    assert_eq!(history.redo(), None);
}

#[test]
fn single_command_commits_state_and_history_key() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Move(Vec3::X)).unwrap();
    assert_eq!(history.state().position, Vec3::X);
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.undo_key(), Some(key("maxcraft.command.move")));
    assert!(history.can_undo());
    assert!(!history.can_redo());
}

#[test]
fn undo_redo_restore_exact_snapshots_in_order() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Move(Vec3::new(0.1, 0.2, 0.3).unwrap())).unwrap();
    let first = history.state().clone();
    history.execute(&Move(Vec3::new(0.2, 0.3, 0.4).unwrap())).unwrap();
    let second = history.state().clone();
    history.execute(&Append(7)).unwrap();
    let third = history.state().clone();

    assert_eq!(history.undo(), Some(key("test.append")));
    assert_eq!(history.state(), &second);
    assert_eq!(history.undo(), Some(key("maxcraft.command.move")));
    assert_eq!(history.state(), &first);
    assert_eq!(history.undo(), Some(key("maxcraft.command.move")));
    assert_eq!(history.state(), &Model::default());
    assert_eq!(history.undo(), None);

    assert_eq!(history.redo(), Some(key("maxcraft.command.move")));
    assert_eq!(history.state(), &first);
    assert_eq!(history.redo(), Some(key("maxcraft.command.move")));
    assert_eq!(history.state(), &second);
    assert_eq!(history.redo(), Some(key("test.append")));
    assert_eq!(history.state(), &third);
    assert_eq!(history.redo(), None);
}

#[test]
fn failed_single_command_discards_partial_mutation() {
    let mut history = History::new(Model::default(), 4);
    let result = history.execute(&Append(-1));
    assert_eq!(result, Err(HistoryError::Rejected {
        index: 0,
        command: key("test.append"),
        source: EditError::InvalidValue,
    }));
    assert_eq!(history.state(), &Model::default());
    assert_eq!((history.undo_len(), history.redo_len()), (0, 0));
}

#[test]
fn checked_math_error_does_not_change_live_state() {
    let model = Model { position: Vec3::new(f64::MAX, 0.0, 0.0).unwrap(), values: vec![1] };
    let mut history = History::new(model.clone(), 4);
    assert_eq!(history.execute(&Move(model.position)), Err(HistoryError::Rejected {
        index: 0,
        command: key("maxcraft.command.move"),
        source: EditError::Math(CoreError::NonFiniteResult),
    }));
    assert_eq!(history.state(), &model);
    assert!(!history.can_undo());
}

#[test]
fn heterogeneous_group_commits_one_entry_and_sees_prior_changes() {
    let mut history = History::new(Model::default(), 4);
    let group = key("test.group");
    history.execute_group(group, &[&Append(7), &RequireLast(7), &Move(Vec3::Y)]).unwrap();
    let committed = history.state().clone();
    assert_eq!(committed.values, vec![7]);
    assert_eq!(committed.position, Vec3::Y);
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.undo(), Some(group));
    assert_eq!(history.state(), &Model::default());
    assert_eq!(history.redo_key(), Some(group));
    assert_eq!(history.redo(), Some(group));
    assert_eq!(history.state(), &committed);
}

#[test]
fn failed_group_rolls_back_all_prior_changes() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Append(1)).unwrap();
    let original = history.state().clone();
    let result = history.execute_group(key("test.group"), &[&Move(Vec3::Z), &Append(2), &Append(-3), &Append(4)]);
    assert_eq!(result, Err(HistoryError::Rejected {
        index: 2,
        command: key("test.append"),
        source: EditError::InvalidValue,
    }));
    assert_eq!(history.state(), &original);
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.undo(), Some(key("test.append")));
    assert_eq!(history.state(), &Model::default());
}

#[test]
fn rejection_preserves_existing_redo_branch() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Append(1)).unwrap();
    history.execute(&Append(2)).unwrap();
    history.undo();
    assert!(history.execute_group(key("test.group"), &[&Append(3), &Append(-1)]).is_err());
    assert_eq!(history.state().values, vec![1]);
    assert_eq!((history.undo_len(), history.redo_len()), (1, 1));
    assert_eq!(history.redo(), Some(key("test.append")));
    assert_eq!(history.state().values, vec![1, 2]);
}

#[test]
fn successful_edit_invalidates_redo_branch() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Append(1)).unwrap();
    history.execute(&Append(2)).unwrap();
    history.undo();
    history.execute(&Append(3)).unwrap();
    assert_eq!(history.state().values, vec![1, 3]);
    assert!(!history.can_redo());
    assert_eq!(history.redo(), None);
    history.undo();
    assert_eq!(history.state().values, vec![1]);
}

#[test]
fn empty_group_does_not_touch_state_or_history() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Append(1)).unwrap();
    history.undo();
    let result = history.execute_group::<EditError>(key("test.group"), &[]);
    assert_eq!(result, Err(HistoryError::EmptyTransaction));
    assert_eq!(history.state(), &Model::default());
    assert_eq!((history.undo_len(), history.redo_len()), (0, 1));
}

#[test]
fn successful_no_op_is_recorded() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Move(Vec3::ZERO)).unwrap();
    assert_eq!(history.state(), &Model::default());
    assert_eq!(history.undo_len(), 1);
    history.undo();
    assert_eq!(history.redo_len(), 1);
}

#[test]
fn zero_capacity_commits_without_history() {
    let mut history = History::new(Model::default(), 0);
    history.execute(&Append(1)).unwrap();
    assert!(history.execute(&Append(-1)).is_err());
    assert_eq!(history.state().values, vec![1]);
    assert_eq!((history.undo_len(), history.redo_len()), (0, 0));
    assert_eq!(history.undo(), None);
    assert_eq!(history.redo(), None);
}

#[test]
fn capacity_one_evicts_oldest_entry() {
    let mut history = History::new(Model::default(), 1);
    history.execute(&Append(1)).unwrap();
    history.execute(&Append(2)).unwrap();
    assert_eq!(history.undo_len(), 1);
    history.undo();
    assert_eq!(history.state().values, vec![1]);
    assert_eq!(history.undo(), None);
    assert_eq!(history.redo_len(), 1);
    history.redo();
    assert_eq!(history.state().values, vec![1, 2]);
}

#[test]
fn capacity_limits_combined_undo_and_redo() {
    let mut history = History::new(Model::default(), 3);
    for value in 1..=5 {
        history.execute(&Append(value)).unwrap();
    }
    for _ in 0..3 {
        history.undo();
        assert_eq!(history.undo_len() + history.redo_len(), 3);
    }
    assert_eq!(history.state().values, vec![1, 2]);
    assert_eq!(history.undo(), None);
    for _ in 0..3 {
        history.redo();
        assert_eq!(history.undo_len() + history.redo_len(), 3);
    }
    assert_eq!(history.state().values, vec![1, 2, 3, 4, 5]);
}

#[test]
fn shrinking_keeps_nearest_reachable_snapshots() {
    let mut history = History::new(Model::default(), 5);
    for value in 1..=5 {
        history.execute(&Append(value)).unwrap();
    }
    history.undo();
    history.undo();
    history.set_capacity(3);
    assert_eq!((history.undo_len(), history.redo_len()), (1, 2));
    history.undo();
    assert_eq!(history.state().values, vec![1, 2]);
    history.set_capacity(1);
    assert_eq!((history.undo_len(), history.redo_len()), (0, 1));
    history.redo();
    assert_eq!(history.state().values, vec![1, 2, 3]);
    assert_eq!(history.redo(), None);
}

#[test]
fn resizing_to_zero_and_increasing_does_not_resurrect_history() {
    let mut history = History::new(Model::default(), 2);
    history.execute(&Append(1)).unwrap();
    history.execute(&Append(2)).unwrap();
    history.undo();
    history.set_capacity(0);
    assert_eq!(history.state().values, vec![1]);
    assert!(!history.can_undo() && !history.can_redo());
    history.set_capacity(4);
    assert!(!history.can_undo() && !history.can_redo());
    history.execute(&Append(3)).unwrap();
    history.undo();
    assert_eq!(history.state().values, vec![1]);
}

#[test]
fn clear_retains_current_state_and_capacity() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Append(1)).unwrap();
    history.execute(&Append(2)).unwrap();
    history.undo();
    history.clear();
    assert_eq!(history.state().values, vec![1]);
    assert_eq!(history.capacity(), 4);
    assert!(!history.can_undo() && !history.can_redo());
}

#[test]
fn replacement_discards_histories_and_returns_old_document() {
    let mut history = History::new(Model::default(), 4);
    history.execute(&Append(1)).unwrap();
    history.execute(&Append(2)).unwrap();
    history.undo();
    let new = Model { position: Vec3::Z, values: vec![42] };
    let old = history.replace_state(new.clone());
    assert_eq!(old.values, vec![1]);
    assert_eq!(history.state(), &new);
    assert!(!history.can_undo() && !history.can_redo());
    assert_eq!(history.into_state(), new);
}

#[test]
fn redo_uses_snapshot_without_retaining_command_or_reexecuting_it() {
    use std::cell::Cell;
    // The test counter is only instrumentation, not domain state or a
    // supported transactional external side effect.
    struct Counted<'a>(&'a Cell<u32>);
    impl Command<Model> for Counted<'_> {
        type Error = EditError;
        fn key(&self) -> CommandKey {
            key("test.counted")
        }
        fn apply(&self, state: &mut Model) -> Result<(), EditError> {
            self.0.set(self.0.get() + 1);
            state.values.push(42);
            Ok(())
        }
    }

    let mut history = History::new(Model::default(), 4);
    {
        let calls = Cell::new(0);
        history.execute(&Counted(&calls)).unwrap();
        history.undo();
        history.redo();
        assert_eq!(calls.get(), 1);
    }
    history.undo();
    history.redo();
    assert_eq!(history.state().values, vec![42]);
}
