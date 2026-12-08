//! Read-only feature positioning on the original polygon hit by a ray.
//! Screen proximity uses logical viewport pixels, not world distances.
use crate::{ScreenPoint, SurfaceHit, ViewProjection, ViewportError, ViewportResult, MAX_SURFACE_FACE_CORNERS};
use maxcraft_core::{Matrix4, Vec2, Vec3};
use maxcraft_geometry::{Mesh, VertexIndex};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlacementTarget {
    #[default]
    Surface,
    Vertex,
    Edge,
    FaceCenter,
}

/// Choose a feature of the source polygon, not of its triangulation.
/// Vertex and edge require a hit within radius; center requires a
/// visible projected center. The caller must check scene occlusion
/// at the returned point before committing. A concave polygon centroid
/// can lie outside its boundary, so it is only a candidate.
pub fn face_feature(
    mesh: &Mesh, model: Matrix4, hit: SurfaceHit, view: ViewProjection,
    cursor: Vec2, radius: f64, target: PlacementTarget,
) -> ViewportResult<Option<Vec3>> {
    if !radius.is_finite() || radius < 0.0 { return Err(ViewportError::CoordinateRange); }
    if !model.is_affine() { return Err(ViewportError::NonAffineModel); }
    if target == PlacementTarget::Surface { return Ok(Some(hit.intersection.point)); }
    let corners = mesh.face(hit.surface.face).ok_or(ViewportError::CoordinateRange)?;
    if corners.len() > MAX_SURFACE_FACE_CORNERS { return Err(ViewportError::WorkLimitExceeded); }
    let point = |index: VertexIndex| -> ViewportResult<Vec3> {
        Ok(model.transform_point(mesh.vertex(index).ok_or(ViewportError::CoordinateRange)?)?)
    };
    if target == PlacementTarget::FaceCenter {
        let evaluated = mesh.evaluate_face(hit.surface.face)?;
        // World-space area-weighted centroid, with common edge scale
        // and a relative origin to avoid unnecessary overflow.
        let origin = point(*corners.first().ok_or(ViewportError::CoordinateRange)?)?;
        let mut scale = 0.0_f64;
        for &index in corners {
            for value in point(index)?.try_sub(origin)?.to_array() {
                scale = scale.max(value.abs());
            }
        }
        if scale == 0.0 { return Ok(None); }
        let mut weighted = Vec3::ZERO;
        let mut total = 0.0;
        for &[a,b,c] in evaluated.triangles() {
            let a = point(a)?.try_sub(origin)?.try_div(scale)?;
            let b = point(b)?.try_sub(origin)?.try_div(scale)?;
            let c = point(c)?.try_sub(origin)?.try_div(scale)?;
            let weight = b.try_sub(a)?.cross(c.try_sub(a)?)?.length()?;
            let centroid = a.try_add(b)?.try_add(c)?.try_div(3.0)?;
            weighted = weighted.try_add(centroid.try_scale(weight)?)?;
            total += weight;
        }
        if total == 0.0 { return Ok(None); }
        let center = origin.try_add(weighted.try_div(total)?.try_scale(scale)?)?;
        return Ok(view.project(center)?.map(|_| center));
    }
    let mut best: Option<(f64, Vec3)> = None;
    for (i, &index) in corners.iter().enumerate() {
        let a = point(index)?;
        let (screen, world) = if target == PlacementTarget::Vertex {
            let Some(screen) = view.project(a)? else { continue; };
            (screen.position(), a)
        } else {
            // Only consecutive polygon corners form real edges.
            let b = point(corners[(i + 1) % corners.len()])?;
            let Some((screen,world)) = projected_edge(view,cursor,a,b)? else {continue;};
            (screen.position(),world)
        };
        let distance = cursor.distance(screen)?;
        if distance <= radius && best.is_none_or(|(old,_)| distance < old) {
            best = Some((distance,world));
        }
    }
    Ok(best.map(|(_,point)| point))
}

/// Shared perspective-correct closest point on a clipped source edge.
/// A collapsed projected edge has no unique screen-space parameter.
pub(crate) fn projected_edge(view:ViewProjection,cursor:Vec2,a:Vec3,b:Vec3)
    ->ViewportResult<Option<(ScreenPoint,Vec3)>>
{
    let Some(segment)=view.project_segment(a,b)? else {return Ok(None);};
    let start=segment.start.position();
    let delta=segment.end.position().try_sub(start)?;
    let length_sq=delta.dot(delta)?;
    if length_sq==0.0 {return Ok(None);}
    let t=(cursor.try_sub(start)?.dot(delta)?/length_sq).clamp(0.0,1.0);
    let position=start.try_add(delta.try_scale(t)?)?;
    // NDC depth is affine in screen space, unlike the world parameter.
    let depth=(segment.start.depth()+t*(segment.end.depth()-segment.start.depth())).clamp(0.0,1.0);
    let screen=ScreenPoint::new(position,depth)?;
    // Keep exact original endpoints when they are the selected point.
    let world=if t==0.0 && view.project(a)?==Some(segment.start) {a}
        else if t==1.0 && view.project(b)?==Some(segment.end) {b}
        else {view.unproject(screen)?};
    Ok(Some((screen,world)))
}
