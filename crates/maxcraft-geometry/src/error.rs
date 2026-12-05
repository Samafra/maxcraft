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
    FaceNotFound { face: FaceIndex },
    DegenerateFace { face: FaceIndex },
    NonPlanarFace { face: FaceIndex },
    SelfIntersectingFace { face: FaceIndex },
    TriangulationFailed { face: FaceIndex },
    NumericRange { face: FaceIndex },
    SurfaceAreaOverflow,
}

pub type GeometryResult<T> = Result<T, GeometryError>;

impl GeometryError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::FaceTooSmall { .. } => "geometry.face_too_small",
            Self::InvalidVertex { .. } => "geometry.invalid_vertex",
            Self::RepeatedVertex { .. } => "geometry.repeated_vertex",
            Self::VertexNotFound { .. } => "geometry.vertex_not_found",
            Self::FaceNotFound { .. } => "geometry.face_not_found",
            Self::DegenerateFace { .. } => "geometry.degenerate_face",
            Self::NonPlanarFace { .. } => "geometry.non_planar_face",
            Self::SelfIntersectingFace { .. } => "geometry.self_intersecting_face",
            Self::TriangulationFailed { .. } => "geometry.triangulation_failed",
            Self::NumericRange { .. } => "geometry.numeric_range",
            Self::SurfaceAreaOverflow => "geometry.surface_area_overflow",
        }
    }
}

impl fmt::Display for GeometryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for GeometryError {}
