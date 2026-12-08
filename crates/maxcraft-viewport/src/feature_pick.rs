//! Scene-wide read-only topology picking. The caller supplies all visible
//! geometry for occlusion and an independent eligibility predicate.
use crate::{feature::projected_edge, raycast::{raycast_validated,validate_ray_objects},
    PlacementTarget,RayMesh,ScreenPoint,SurfaceHit,ViewProjection,ViewportError,ViewportResult};
use maxcraft_core::{NodeId,Vec2,Vec3};
use maxcraft_geometry::{FaceIndex,Mesh,VertexIndex};

/// Cap the number and aggregate worst-case work of additional visibility
/// queries. Exhaustion is an error, never a partial or hidden selection.
pub const MAX_FEATURE_VISIBILITY_QUERIES:usize=32;
pub const MAX_FEATURE_VISIBILITY_WORK:usize=128_000_000;
// Only feature visibility rays use a slightly relaxed barycentric edge
// tolerance: screen projection/unprojection can perturb exact silhouettes.
// The world-space destination must still agree with the resulting hit.
const BOUNDARY_TOLERANCE:f64=1e-9;

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
enum Feature {
    Vertex(VertexIndex),
    Edge(VertexIndex,VertexIndex),
}

impl Feature {
    fn incident(self,mesh:&Mesh,face:FaceIndex)->bool {
        let Some(corners)=mesh.face(face) else {return false;};
        match self {
            Self::Vertex(index)=>corners.contains(&index),
            Self::Edge(a,b)=>corners.iter().copied().zip(corners.iter().copied().cycle().skip(1))
                .any(|(x,y)|(x==a && y==b)||(x==b && y==a)),
        }
    }
}

#[derive(Clone,Copy)]
struct Candidate {
    node:NodeId,
    feature:Feature,
    screen:ScreenPoint,
    point:Vec3,
    distance:f64,
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct FeatureHit {
    pub point:Vec3,
    /// Incident surface for normal alignment. Prefer the actual cursor
    /// face if incident; otherwise use the visible face at the feature.
    pub surface:SurfaceHit,
}

/// Find the nearest visible source vertex or edge within the screen radius.
/// Search all eligible objects, including outside their projected outlines.
/// A directly hit ineligible surface blocks the gesture. Hidden geometry
/// must be excluded by the caller; frozen/filtered geometry remains in the
/// occlusion batch. Unattached vertices and triangulation diagonals are
/// intentionally excluded. Equal distance: depth, node and topology ID.
pub fn pick_feature(objects:&[RayMesh<'_>],view:ViewProjection,cursor:Vec2,radius:f64,
    target:PlacementTarget,eligible:impl Fn(NodeId)->bool)->ViewportResult<Option<FeatureHit>>
{
    if !radius.is_finite() || radius<0.0 {return Err(ViewportError::CoordinateRange);}
    if !matches!(target,PlacementTarget::Vertex|PlacementTarget::Edge) {return Ok(None);}
    let work=validate_ray_objects(objects)?;
    let cursor_hit=raycast_validated(view.ray_query(cursor)?,objects,32.0*f64::EPSILON)?;
    if cursor_hit.is_some_and(|hit|!eligible(hit.surface.node)) {return Ok(None);}
    let mut candidates=Vec::new();
    for object in objects.iter().filter(|object|eligible(object.node)) {
        let count=object.mesh.faces().iter().map(Vec::len).sum();
        let mut keys=Vec::new();
        keys.try_reserve_exact(count).map_err(|_|ViewportError::AllocationFailed)?;
        for face in object.mesh.faces() {
            for (a,b) in face.iter().copied().zip(face.iter().copied().cycle().skip(1)) {
                keys.push(if target==PlacementTarget::Vertex {Feature::Vertex(a)}
                    else {Feature::Edge(a.min(b),a.max(b))});
            }
        }
        // Welded shared features are evaluated only once per object.
        keys.sort_unstable();
        keys.dedup();
        let mut points=Vec::new();
        points.try_reserve_exact(object.mesh.vertex_count()).map_err(|_|ViewportError::AllocationFailed)?;
        for &point in object.mesh.vertices() {points.push(object.model.transform_point(point)?);}
        for feature in keys {
            let projected=match feature {
                Feature::Vertex(index)=>view.project(points[index.0])?.map(|screen|(screen,points[index.0])),
                Feature::Edge(a,b)=>projected_edge(view,cursor,points[a.0],points[b.0])?,
            };
            let Some((screen,point))=projected else {continue;};
            let distance=cursor.distance(screen.position())?;
            if distance>radius {continue;}
            candidates.try_reserve(1).map_err(|_|ViewportError::AllocationFailed)?;
            candidates.push(Candidate {node:object.node,feature,screen,point,distance});
        }
    }
    candidates.sort_unstable_by(|a,b|a.distance.total_cmp(&b.distance)
        .then_with(||a.screen.depth().total_cmp(&b.screen.depth()))
        .then_with(||a.node.cmp(&b.node))
        .then_with(||a.feature.cmp(&b.feature)));
    for (index,candidate) in candidates.into_iter().enumerate() {
        // Count the initial cursor ray too in the total work bound.
        if index>=MAX_FEATURE_VISIBILITY_QUERIES
            || work.saturating_mul(index+2)>MAX_FEATURE_VISIBILITY_WORK
        {return Err(ViewportError::WorkLimitExceeded);}
        let query=view.ray_query(candidate.screen.position())?;
        let Some(visible)=raycast_validated(query,objects,BOUNDARY_TOLERANCE)? else {continue;};
        if visible.surface.node!=candidate.node {continue;}
        let tolerance=1e-8*visible.intersection.distance.max(1.0);
        if visible.intersection.point.distance(candidate.point)?>tolerance {continue;}
        let object=objects.iter().find(|object|object.node==candidate.node).ok_or(ViewportError::CoordinateRange)?;
        if !candidate.feature.incident(object.mesh,visible.surface.face) {continue;}
        let surface=cursor_hit.filter(|hit|hit.surface.node==candidate.node
            && candidate.feature.incident(object.mesh,hit.surface.face)).unwrap_or(visible);
        return Ok(Some(FeatureHit {point:candidate.point,surface}));
    }
    Ok(None)
}
