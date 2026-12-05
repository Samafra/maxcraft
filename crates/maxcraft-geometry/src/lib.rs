//! Validated local-space polygon meshes and deterministic topology analysis.
//! No scene, UI, platform, renderer or localization dependency.
#![forbid(unsafe_code)]

mod annular;
mod error;
mod mesh;
mod polygon;
mod primitives;
mod primitive;
mod revolution;
mod sphere;
mod teapot;
mod topology;

pub use error::{GeometryError, GeometryResult};
pub use mesh::{FaceIndex, Mesh, VertexIndex};
pub use topology::{Edge, EdgeKey, EdgeUse, Topology};

pub use polygon::{FaceEvaluation, Triangle};

pub use primitives::{Axis, BoxParams, PlaneParams, PyramidParams, MAX_PRIMITIVE_FACES};

pub use revolution::{ConeParams, CylinderParams, RadiusEnd};

pub use sphere::{GeoSphereBase, GeoSphereParams, SphereParams};

pub use annular::{TorusParams, TubeParams};

pub use teapot::{TeapotPart, TeapotParts, TeapotParams};

pub use primitive::{EvaluatedPrimitive, PrimitiveEstimate, PrimitiveKind, PrimitiveParams};
