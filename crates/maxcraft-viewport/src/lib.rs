//! CPU-only viewport math. Right-handed world and view coordinates;
//! the camera looks along negative view Z. Clip/NDC depth is [-1, 1],
//! screen depth is [0, 1], and screen Y increases downwards.
#![forbid(unsafe_code)]

mod bounds;
mod camera;
mod clip;
mod error;
mod framing;
mod feature;
mod feature_pick;
mod gizmo;
mod navigation;
mod overlay;
mod raster;
mod raycast;
mod region;
mod region_polygon;
mod region_brush;
mod shading;
mod surface;
mod wireframe;

pub use bounds::{project_bounds, BOUNDS_EDGE_COUNT, BOUNDS_VERTEX_COUNT};
pub use camera::{Camera, Projection, ScreenPoint, ScreenRay, ScreenSegment, ViewProjection, ViewportSize};
pub use clip::{clip_segment, clip_triangle, ClipPoint, ClippedPolygon, MAX_CLIPPED_TRIANGLE_VERTICES};
pub use error::{ViewportError, ViewportResult};
pub use framing::{Framing, MIN_FRAME_SPAN};
pub use feature::{face_feature, PlacementTarget};
pub use feature_pick::{pick_feature, FeatureHit, MAX_FEATURE_VISIBILITY_QUERIES, MAX_FEATURE_VISIBILITY_WORK};
pub use gizmo::{axis_delta, axis_parameter, axis_scale_factor, gizmo_world_length, plane_delta, project_gizmo, project_scale_feedback, rotation_delta, uniform_scale_factor, GizmoAxis, GizmoFrame, GizmoHandle, GizmoHit, GizmoMode, GizmoPlane, GizmoQuad, GizmoSegment, ProjectedGizmo, GIZMO_RING_SEGMENTS};
pub use navigation::{orbit_direction, target_plane_offset};
pub use overlay::{compose_edges, EdgeInput, EdgeOverlay, MAX_OVERLAY_EDGES, MAX_OVERLAY_SAMPLES};
pub use raster::{rasterize, RasterFrame, RasterSample, RasterSize, RasterTriangle, SurfaceId, MAX_RASTER_DIMENSION, MAX_RASTER_PIXELS, MAX_RASTER_PIXEL_TESTS, MAX_RASTER_TRIANGLES, RASTER_SUBPIXEL_BITS};
pub use raycast::{raycast, RayInterval, RayMesh, RayQuery, SurfaceHit, TriangleHit, MAX_RAY_OBJECTS};
pub use region::{region_matches, selection_region_matches, SelectionCircle, SelectionRect, SelectionRegion};
pub use region_brush::{brush_matches, SelectionBrush, MAX_BRUSH_POINTS, MAX_BRUSH_WORK};
pub use region_polygon::{SelectionPolygon, MAX_POLYGON_REGION_POINTS, MAX_POLYGON_REGION_WORK};
pub use shading::{project_colored_surface, project_lit_surface, render_color, ColorFrame, FlatLight, LitTriangle};
pub use surface::{project_surface, ScreenTriangle, ScreenVertex, SurfaceTriangle, MAX_SURFACE_CORNERS, MAX_SURFACE_FACE_CORNERS, MAX_SURFACE_INPUT_TRIANGLES, MAX_SURFACE_OUTPUT_TRIANGLES, MAX_SURFACE_TRIANGULATION_WORK, MAX_SURFACE_VERTICES};
pub use wireframe::{project_depth_edges, project_wireframe, DepthEdge, WireEdge, MAX_WIREFRAME_CORNERS, MAX_WIREFRAME_VERTICES};
