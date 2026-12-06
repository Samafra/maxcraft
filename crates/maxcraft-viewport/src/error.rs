use maxcraft_core::CoreError;
use maxcraft_geometry::GeometryError;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewportError {
    Math(CoreError),
    Geometry(GeometryError),
    InvalidViewportSize,
    InvalidRasterSize,
    InvalidRayRange,
    DuplicateRayNode,
    InvalidLighting,
    ConflictingSurfaceColor,
    InvalidDepthRange,
    InvalidProjection,
    DegenerateCamera,
    InvalidScreenPoint,
    CoordinateRange,
    NonAffineModel,
    WorkLimitExceeded,
    AllocationFailed,
}

pub type ViewportResult<T> = Result<T, ViewportError>;

impl From<CoreError> for ViewportError {
    fn from(error: CoreError) -> Self {
        Self::Math(error)
    }
}

impl From<GeometryError> for ViewportError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

impl ViewportError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Math(error) => error.code(),
            Self::Geometry(error) => error.code(),
            Self::InvalidViewportSize => "viewport.invalid_size",
            Self::InvalidRasterSize => "viewport.invalid_raster_size",
            Self::InvalidRayRange => "viewport.invalid_ray_range",
            Self::DuplicateRayNode => "viewport.duplicate_ray_node",
            Self::InvalidLighting => "viewport.invalid_lighting",
            Self::ConflictingSurfaceColor => "viewport.conflicting_surface_color",
            Self::InvalidDepthRange => "viewport.invalid_depth_range",
            Self::InvalidProjection => "viewport.invalid_projection",
            Self::DegenerateCamera => "viewport.degenerate_camera",
            Self::InvalidScreenPoint => "viewport.invalid_screen_point",
            Self::CoordinateRange => "viewport.coordinate_range",
            Self::NonAffineModel => "viewport.non_affine_model",
            Self::WorkLimitExceeded => "viewport.work_limit_exceeded",
            Self::AllocationFailed => "viewport.allocation_failed",
        }
    }
}

impl fmt::Display for ViewportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for ViewportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Math(error) => Some(error),
            Self::Geometry(error) => Some(error),
            _ => None,
        }
    }
}
