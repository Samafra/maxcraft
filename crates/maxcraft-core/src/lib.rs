//! Common engine foundations. This crate has no UI, renderer, platform or
//! localization dependency. All public numerical constructors and operations
//! reject non-finite results rather than silently contaminating scene state.
#![forbid(unsafe_code)]

pub mod error;
pub mod id;
pub mod math;
pub mod quaternion;
pub mod matrix;
pub mod transform;
pub mod bounds;
pub mod command;
pub mod history;

pub use error::{CoreError, CoreResult};
pub use id::{Id, IdAllocator, LayerId, MaterialId, MeshId, NodeId, SceneId};
pub use math::{Vec2, Vec3};

pub use bounds::Bounds;
pub use matrix::Matrix4;
pub use quaternion::Quaternion;
pub use transform::Transform;

pub use command::{Command, CommandKey, HistoryError};
pub use history::History;
