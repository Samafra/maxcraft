//! Validated local-space polygon meshes and deterministic topology analysis.
//! No scene, UI, platform, renderer or localization dependency.
#![forbid(unsafe_code)]

mod error;
mod mesh;
mod polygon;
mod topology;

pub use error::{GeometryError, GeometryResult};
pub use mesh::{FaceIndex, Mesh, VertexIndex};
pub use topology::{Edge, EdgeKey, EdgeUse, Topology};

pub use polygon::{FaceEvaluation, Triangle};
