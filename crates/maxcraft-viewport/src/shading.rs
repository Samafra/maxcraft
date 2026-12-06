//! Original flat, two-sided viewport lighting and opaque color resolve.
//! This is an editor preview, not a physical material or render engine.
use crate::{
    RasterFrame, RasterSize, RasterTriangle, ViewProjection,
    ViewportError, ViewportResult, ViewportSize, MAX_RASTER_TRIANGLES, MAX_RASTER_PIXEL_TESTS, MAX_SURFACE_OUTPUT_TRIANGLES,
};
use maxcraft_core::{Matrix4, NodeId, Vec3};
use maxcraft_geometry::{FaceEvaluation, Mesh};
use crate::surface::project_surfaces;
use crate::raster::rasterize_inputs;

/// Ambient + directional diffuse light in optical view coordinates.
/// Direction points from surface toward light. No distance attenuation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatLight {
    ambient: f64,
    diffuse: f64,
    direction: Vec3,
}

impl FlatLight {
    pub fn new(ambient: f64, diffuse: f64, direction: Vec3) -> ViewportResult<Self> {
        if !(0.0..=1.0).contains(&ambient) || !(0.0..=1.0).contains(&diffuse) || ambient + diffuse > 1.0 {
            return Err(ViewportError::InvalidLighting);
        }
        let direction = direction.normalized().map_err(|_| ViewportError::InvalidLighting)?;
        Ok(Self { ambient, diffuse, direction })
    }

    /// The caller supplies the visible side from projected winding. Back
    /// faces flip their normal; open surfaces remain lit on both sides.
    /// Deliberately multiply display RGB bytes, not a linear-light BRDF.
    pub fn shade(self, color: [u8; 3], normal: Vec3, front: bool) -> ViewportResult<[u8; 3]> {
        let normal = normal.normalized()?;
        let facing = if front { 1.0 } else { -1.0 };
        let cosine = (normal.dot(self.direction)? * facing).clamp(0.0, 1.0);
        let intensity = (self.ambient + self.diffuse * cosine).clamp(0.0, 1.0);
        Ok(color.map(|channel| (f64::from(channel) * intensity).round() as u8))
    }
}

/// A normal follows transformed oriented edges, not the model matrix
/// applied to a normal. This also handles reflected and rank-two models.
/// Normalize the edges before crossing to avoid squared scale overflow.
fn face_normal(mesh: &Mesh, evaluated: &FaceEvaluation, model_view: Matrix4) -> ViewportResult<Vec3> {
    let [a, b, c] = evaluated.triangles()[0].map(|index| mesh.vertices()[index.0]);
    let u = model_view.transform_direction(b.try_sub(a)?)?.normalized()?;
    let v = model_view.transform_direction(c.try_sub(a)?)?.normalized()?;
    Ok(u.cross(v)?.normalized()?)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LitTriangle {
    pub raster: RasterTriangle,
    pub color: [u8; 3],
}

/// Project a mesh with per-face flat illumination. The existing surface
/// projector owns clipping, mesh validation and source-work budgets.
/// Reuse one transformed face normal for every visible fan of that face.
/// Collapsed faces are already omitted by surface projection; a surviving
/// but numerically unresolvable normal rejects the whole result.
/// The camera's optical view matrix excludes post-projection screen pan/zoom.
pub fn project_lit_surface(
    mesh: &Mesh,
    model: Matrix4,
    view: ViewProjection,
    node: NodeId,
    color: [u8; 3],
    light: FlatLight,
) -> ViewportResult<Vec<LitTriangle>> {
    let mut model_view = None;
    let mut previous = None;
    let mut normal = Vec3::ZERO;
    // The local face triangulation is already available in the projection
    // pass. Keep the same first triangle and lazy normal computation.
    project_surfaces(mesh, model, view, MAX_SURFACE_OUTPUT_TRIANGLES, |surface, evaluated| {
        if previous != Some(surface.face) {
            let matrix = match model_view {
                Some(matrix) => matrix,
                None => {
                    let matrix = view.view_matrix().try_mul(model)?;
                    model_view = Some(matrix);
                    matrix
                }
            };
            normal = face_normal(mesh, evaluated, matrix)?;
            previous = Some(surface.face);
        }
        let color = light.shade(color, normal, surface.triangle.is_front_facing())?;
        Ok(LitTriangle { raster: RasterTriangle { node, surface }, color })
    })
}

/// Project opaque, unlit object color without transforming normals.
/// Uses the same validated surface pipeline, depth and clipping rules.
pub fn project_colored_surface(
    mesh: &Mesh, model: Matrix4, view: ViewProjection, node: NodeId, color: [u8; 3],
) -> ViewportResult<Vec<LitTriangle>> {
    project_surfaces(mesh, model, view, MAX_SURFACE_OUTPUT_TRIANGLES, |surface, _| {
        Ok(LitTriangle { raster: RasterTriangle { node, surface }, color })
    })
}

/// Completed color image with the same depth and identity buffer used for
/// resolving visibility. Transparent pixels preserve the caller's backdrop.
#[derive(Debug)]
pub struct ColorFrame {
    visibility: RasterFrame,
    pixels: Vec<[u8; 4]>,
}

impl ColorFrame {
    pub fn visibility(&self) -> &RasterFrame { &self.visibility }
    pub fn pixels(&self) -> &[[u8; 4]] { &self.pixels }
    pub(crate) fn pixels_mut(&mut self) -> &mut [[u8; 4]] { &mut self.pixels }
}

/// Resolve colors from exactly the rasterizer's winning input. A source
/// triangle can expand into several clipped triangles; require one color
/// per source identity so exact depth ties never depend on input order.
/// No blending, antialiasing, textures or transparency except background.
pub fn render_color(viewport: ViewportSize, size: RasterSize, inputs: &[LitTriangle]) -> ViewportResult<ColorFrame> {
    if inputs.len() > MAX_RASTER_TRIANGLES {
        return Err(ViewportError::WorkLimitExceeded);
    }
    let mut colors = Vec::new();
    colors.try_reserve_exact(inputs.len()).map_err(|_| ViewportError::AllocationFailed)?;
    colors.extend(inputs.iter().map(|input| (input.raster.id(), input.color)));
    colors.sort_unstable_by_key(|entry| entry.0);
    if colors.windows(2).any(|pair| pair[0].0 == pair[1].0 && pair[0].1 != pair[1].1) {
        return Err(ViewportError::ConflictingSurfaceColor);
    }
    drop(colors);
    let visibility = rasterize_inputs(viewport, size, inputs.iter().map(|input| input.raster),
        MAX_RASTER_TRIANGLES, MAX_RASTER_PIXEL_TESTS)?;
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(size.pixel_count()).map_err(|_| ViewportError::AllocationFailed)?;
    pixels.extend(visibility.owners().map(|owner| {
        if let Some(index) = owner {
            let [r, g, b] = inputs[index].color;
            [r, g, b, 255]
        } else {
            [0, 0, 0, 0]
        }
    }));
    Ok(ColorFrame { visibility, pixels })
}
