//! Structured errors with stable codes for future UI localization.

use crate::{Axis, FaceIndex, RadiusEnd, VertexIndex};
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
    InvalidDimension { axis: Axis },
    InvalidSegments { axis: Axis },
    PrimitiveLimitExceeded,
    PrimitiveCoordinateRange { axis: Axis },
    PrimitiveAllocationFailed,
    InvalidRadius { end: RadiusEnd },
    ZeroRadii,
    InvalidSides,
    InvalidCapSegments,
    InvalidSphereRadius,
    InvalidLatitudeSegments,
    InvalidAnnularRadii,
    InvalidSectionSegments,
    AnnularCoordinateRange,
    InvalidTeapotRadius,
    NoTeapotParts,
    InvalidTeapotSegments,
    TeapotCoordinateRange,
    PrimitiveKindMismatch,
    PrimitiveEstimateMismatch,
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
            Self::InvalidDimension { .. } => "geometry.invalid_dimension",
            Self::InvalidSegments { .. } => "geometry.invalid_segments",
            Self::PrimitiveLimitExceeded => "geometry.primitive_limit_exceeded",
            Self::PrimitiveCoordinateRange { .. } => "geometry.primitive_coordinate_range",
            Self::PrimitiveAllocationFailed => "geometry.primitive_allocation_failed",
            Self::InvalidRadius { .. } => "geometry.invalid_radius",
            Self::ZeroRadii => "geometry.zero_radii",
            Self::InvalidSides => "geometry.invalid_sides",
            Self::InvalidCapSegments => "geometry.invalid_cap_segments",
            Self::InvalidSphereRadius => "geometry.invalid_sphere_radius",
            Self::InvalidLatitudeSegments => "geometry.invalid_latitude_segments",
            Self::InvalidAnnularRadii => "geometry.invalid_annular_radii",
            Self::InvalidSectionSegments => "geometry.invalid_section_segments",
            Self::AnnularCoordinateRange => "geometry.annular_coordinate_range",
            Self::InvalidTeapotRadius => "geometry.invalid_teapot_radius",
            Self::NoTeapotParts => "geometry.no_teapot_parts",
            Self::InvalidTeapotSegments => "geometry.invalid_teapot_segments",
            Self::TeapotCoordinateRange => "geometry.teapot_coordinate_range",
            Self::PrimitiveKindMismatch => "geometry.primitive_kind_mismatch",
            Self::PrimitiveEstimateMismatch => "geometry.primitive_estimate_mismatch",
        }
    }
}

impl fmt::Display for GeometryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for GeometryError {}
