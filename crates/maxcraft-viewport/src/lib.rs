//! CPU-only viewport math. Right-handed world and view coordinates;
//! the camera looks along negative view Z. Clip/NDC depth is [-1, 1],
//! screen depth is [0, 1], and screen Y increases downwards.
#![forbid(unsafe_code)]

mod camera;
mod clip;
mod error;
mod framing;
mod navigation;
mod wireframe;

pub use camera::{Camera, Projection, ScreenPoint, ScreenRay, ScreenSegment, ViewProjection, ViewportSize};
pub use clip::{clip_segment, ClipPoint};
pub use error::{ViewportError, ViewportResult};
pub use framing::{Framing, MIN_FRAME_SPAN};
pub use navigation::{orbit_direction, target_plane_offset};
pub use wireframe::{project_wireframe, WireEdge, MAX_WIREFRAME_CORNERS, MAX_WIREFRAME_VERTICES};
