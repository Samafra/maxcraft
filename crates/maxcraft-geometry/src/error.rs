//! Structured errors with stable codes for future UI localization.

use crate::{FaceIndex, VertexIndex};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GeometryError {
    FaceTooSmall {
        face: FaceIndex,
        corners: usize,
    },
    InvalidVertex {
        face: FaceIndex,
        vertex: VertexIndex,
    },
    RepeatedVertex {
        face: FaceIndex,
        vertex: VertexIndex,
    },
    VertexNotFound {
        vertex: VertexIndex,
    },
}

pub type GeometryResult<T> = Result<T, GeometryError>;

impl GeometryError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::FaceTooSmall { .. } => "geometry.face_too_small",
            Self::InvalidVertex { .. } => "geometry.invalid_vertex",
            Self::RepeatedVertex { .. } => "geometry.repeated_vertex",
            Self::VertexNotFound { .. } => "geometry.vertex_not_found",
        }
    }
}

impl fmt::Display for GeometryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for GeometryError {}
