//! Scene data independent of graphics, UI and platform services.
//! The document owns identity allocation; the read-only snapshot can be
//! cloned separately for future transactional commands.
#![forbid(unsafe_code)]

mod document;
mod error;
mod node;

pub use document::{Scene, SceneState};
pub use error::{SceneError, SceneResult};
pub use node::{Node, NodeKind, MAX_NAME_CHARS};
