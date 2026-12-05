//! Typed domain commands and stable, untranslated history labels.

use std::fmt;

/// A static, namespaced operation key, independent of display language.
/// Each dot-separated segment starts with a lowercase ASCII letter and
/// contains only lowercase ASCII letters, digits or underscores.
/// The registry that defines commands is responsible for key uniqueness.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CommandKey(&'static str);

impl CommandKey {
    pub fn new(key: &'static str) -> Option<Self> {
        if !key.contains('.') || !key.split('.').all(|segment| {
            segment.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                && segment.bytes().all(|byte| {
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
                })
        }) {
            return None;
        }
        Some(Self(key))
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for CommandKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

/// A typed operation on one domain state. Validation and mutation happen on
/// the supplied candidate state. Return a domain-specific error if rejected.
/// Commands used by History must not modify external state, perform I/O, or
/// share mutable state with the live document. Reserve monotonic IDs outside
/// rollbackable snapshots before submitting commands, when needed.
pub trait Command<S> {
    type Error;

    fn key(&self) -> CommandKey;

    fn apply(&self, state: &mut S) -> Result<(), Self::Error>;
}

/// Transaction failure preserves the original typed domain error, and records
/// the zero-based index of the failing command inside its group.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HistoryError<E> {
    EmptyTransaction,
    Rejected {
        index: usize,
        command: CommandKey,
        source: E,
    },
}

impl<E> HistoryError<E> {
    /// Stable error code. Presentation is the responsibility of the UI.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::EmptyTransaction => "core.history.empty_transaction",
            Self::Rejected { .. } => "core.history.command_rejected",
        }
    }
}

impl<E> fmt::Display for HistoryError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTransaction => formatter.write_str(self.code()),
            Self::Rejected { index, command, .. } => {
                write!(formatter, "{}: {} at {}", self.code(), command, index)
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for HistoryError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::EmptyTransaction => None,
            Self::Rejected { source, .. } => Some(source),
        }
    }
}
