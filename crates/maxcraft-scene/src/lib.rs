//! Scene data independent of graphics, UI and platform services.
//! The document owns identity allocation; the read-only snapshot can be
//! cloned separately for future transactional commands.
#![forbid(unsafe_code)]

mod document;
mod error;
mod node;
mod layer;

pub use layer::{EffectiveProperties, Layer, LayerProperties, NodeProperties, ObjectColor};

pub use document::{RootTransform, PivotEdit, NameMatch, Scene, SceneCommand, SceneCommandOutcome, SceneHistory, SceneState, SelectionFilter, SelectionMode, SelectionQuery};
pub use error::{SceneError, SceneResult};
pub use node::{Node, NodeKind, MAX_NAME_CHARS};
