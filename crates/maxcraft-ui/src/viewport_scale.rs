//! Positive-factor scaling in the world reference frame. Only changes
//! that can be represented by the existing local TRS are accepted.
use maxcraft_core::{Transform, Vec2, Vec3};
use maxcraft_viewport::{axis_scale_factor, plane_delta, GizmoAxis, GizmoFrame, GizmoHandle, ProjectedGizmo, ViewProjection, ViewportError, ViewportResult};

const ALIGN_EPS: f64 = 1e-8;
const MIN_FACTOR: f64 = 1e-4;
const MAX_FACTOR: f64 = 1e4;

fn index(axis: GizmoAxis) -> usize {
    match axis { GizmoAxis::X=>0, GizmoAxis::Y=>1, GizmoAxis::Z=>2 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScaleSpec {
    // True for world directions receiving the primary factor.
    world: [bool;3],
    // Each local basis column must lie entirely in one eigenspace
    // of the world diagonal scaling matrix.
    local: [bool;3],
    squash: bool,
}

impl ScaleSpec {
    pub(crate) fn new(handle: GizmoHandle,squash: bool,world_basis:[Vec3;3]) -> ViewportResult<Option<Self>> {
        let mut world = [false;3];
        match handle {
            GizmoHandle::Axis(axis) => world[index(axis)] = true,
            GizmoHandle::Plane(plane) => {
                for axis in plane.axes() { world[index(axis)] = true; }
            }
            GizmoHandle::Uniform if !squash => world = [true;3],
            _ => return Ok(None),
        }
        let mut local = [false;3];
        for (i,column) in world_basis.into_iter().enumerate() {
            let unit = column.normalized()?.to_array();
            let mut selected = 0.0_f64;
            let mut other = 0.0_f64;
            for (component,selected_axis) in unit.into_iter().zip(world) {
                if selected_axis { selected = selected.hypot(component); }
                else { other = other.hypot(component); }
            }
            if other <= ALIGN_EPS { local[i] = true; }
            else if selected > ALIGN_EPS { return Ok(None); }
        }
        Ok(Some(Self {world,local,squash}))
    }

    fn factors(self,factor:f64,mask:[bool;3]) -> ViewportResult<[f64;3]> {
        if !factor.is_finite() || !(MIN_FACTOR..=MAX_FACTOR).contains(&factor) {
            return Err(ViewportError::CoordinateRange);
        }
        let compensation = if self.squash {
            if self.world.iter().filter(|&&on|on).count()==1 {factor.sqrt().recip()}
            else {factor.recip().powi(2)}
        } else {1.0};
        let result=mask.map(|on|if on {factor} else {compensation});
        if result.iter().any(|f|!f.is_finite() || !(MIN_FACTOR..=MAX_FACTOR).contains(f)) {
            return Err(ViewportError::CoordinateRange);
        }
        Ok(result)
    }

    pub(crate) fn world_factors(self,factor:f64) -> ViewportResult<[f64;3]> {
        self.factors(factor,self.world)
    }

    pub(crate) fn transform(self,original:Transform,factor:f64) -> ViewportResult<Transform> {
        let factors=self.factors(factor,self.local)?;
        let original_scale=original.scale().to_array();
        let scaled=std::array::from_fn(|i|original_scale[i]*factors[i]);
        // Existing negative scale signs are preserved. Do not introduce
        // new reflections or collapse a formerly nonzero scale by underflow.
        if original_scale.contains(&0.0) || scaled.contains(&0.0) {
            return Err(ViewportError::CoordinateRange);
        }
        let next=Transform::new(original.translation(),original.rotation(),Vec3::from_array(scaled)?);
        next.to_matrix()?;
        Ok(next)
    }
}

/// A fixed press anchor. Center drag uses signed vertical screen motion,
/// avoiding division by zero at the pivot. Axis/plane drags use the
/// validated 3D ray solvers with the frozen camera and reference frame.
pub(crate) struct ScaleDrag {
    spec: ScaleSpec,
    handle: GizmoHandle,
    view: ViewProjection,
    frame: GizmoFrame,
    start: Vec2,
    center: Vec2,
    pixels:f64,
    plane_start: Option<Vec3>,
    factor: Option<f64>,
}

impl ScaleDrag {
    pub(crate) fn new(spec:ScaleSpec,handle:GizmoHandle,view:ViewProjection,frame:GizmoFrame,start:Vec2,
        gizmo:&ProjectedGizmo,pixels:f64) -> ViewportResult<Option<Self>> {
        if !pixels.is_finite() || pixels<=0.0 {return Err(ViewportError::CoordinateRange);}
        let center=gizmo.pivot().position();
        let plane_start=if let GizmoHandle::Plane(plane)=handle {
            let Some(radial)=plane_delta(view,frame,plane,center,start)? else {return Ok(None);};
            if radial.length()?<=1e-10 {return Ok(None);}
            Some(radial)
        } else {None};
        let mut drag=Self {spec,handle,view,frame,start,center,pixels,plane_start,factor:None};
        if drag.sample(start)?.is_none() {return Ok(None);}
        Ok(Some(drag))
    }

    pub(crate) fn sample(&mut self,end:Vec2) -> ViewportResult<Option<f64>> {
        self.factor=None;
        let size=self.view.size();
        if end.x()<0.0 || end.y()<0.0 || end.x()>size.width() || end.y()>size.height() {return Ok(None);}
        let factor=match self.handle {
            GizmoHandle::Uniform => 1.0+(self.start.y()-end.y())/self.pixels,
            GizmoHandle::Axis(axis) => {
                let Some(f)=axis_scale_factor(self.view,self.frame,axis,self.start,end)? else {return Ok(None);};
                f
            }
            GizmoHandle::Plane(plane) => {
                let Some(initial)=self.plane_start else {return Ok(None);};
                let Some(current)=plane_delta(self.view,self.frame,plane,self.center,end)? else {return Ok(None);};
                // Project the new radial vector onto the original one.
                // Crossing the pivot cannot silently produce a reflection.
                current.dot(initial.normalized()?)?/initial.length()?
            }
            _ => return Ok(None),
        };
        let factor=if (factor-1.0).abs()<=1e-10 {1.0} else {factor};
        if self.spec.world_factors(factor).is_err() {return Ok(None);}
        self.factor=Some(factor);
        Ok(Some(factor))
    }

    pub(crate) fn transform(&self,original:Transform,factor:f64) -> ViewportResult<Transform> {
        self.spec.transform(original,factor)
    }

    pub(crate) fn factors(&self) -> Option<[f64;3]> {
        self.factor.and_then(|factor|self.spec.world_factors(factor).ok())
    }

    pub(crate) fn invalidate(&mut self) {self.factor=None;}
}

#[cfg(test)]
mod tests {
    use super::*;
    use maxcraft_core::Quaternion;
    use maxcraft_viewport::GizmoPlane;
    const BASIS:[Vec3;3]=[Vec3::X,Vec3::Y,Vec3::Z];

    #[test]
    fn real_scale_specs_preserve_uniform_axis_and_plane_semantics() {
        let old=Transform::new(Vec3::X,Quaternion::IDENTITY,Vec3::new(-2.,3.,4.).unwrap());
        for (handle,expected) in [
            (GizmoHandle::Uniform,[-4.,6.,8.]),
            (GizmoHandle::Axis(GizmoAxis::X),[-4.,3.,4.]),
            (GizmoHandle::Plane(GizmoPlane::YZ),[-2.,6.,8.]),
        ] {
            let spec=ScaleSpec::new(handle,false,BASIS).unwrap().unwrap();
            let next=spec.transform(old,2.).unwrap();
            assert_eq!(next.scale().to_array(),expected);
            assert_eq!(next.translation(),old.translation());
            assert_eq!(next.rotation(),old.rotation());
        }
    }

    #[test]
    fn real_scale_squash_preserves_volume_for_axis_and_plane() {
        for handle in [GizmoHandle::Axis(GizmoAxis::Z),GizmoHandle::Plane(GizmoPlane::XY)] {
            let spec=ScaleSpec::new(handle,true,BASIS).unwrap().unwrap();
            for f in [0.5,2.,4.] {
                let factors=spec.world_factors(f).unwrap();
                assert!((factors.iter().product::<f64>()-1.0).abs()<1e-12);
            }
        }
        assert!(ScaleSpec::new(GizmoHandle::Uniform,true,BASIS).unwrap().is_none());
    }

    #[test]
    fn real_scale_rejects_shear_but_allows_permuted_axes_and_in_plane_rotation() {
        let rotated=[Vec3::new(1.,1.,0.).unwrap(),Vec3::new(-1.,1.,0.).unwrap(),Vec3::Z];
        assert!(ScaleSpec::new(GizmoHandle::Axis(GizmoAxis::X),false,rotated).unwrap().is_none());
        assert!(ScaleSpec::new(GizmoHandle::Plane(GizmoPlane::XY),false,rotated).unwrap().is_some());
        assert!(ScaleSpec::new(GizmoHandle::Uniform,false,rotated).unwrap().is_some());
        let swapped=[Vec3::Y,Vec3::X,Vec3::Z];
        let spec=ScaleSpec::new(GizmoHandle::Axis(GizmoAxis::X),false,swapped).unwrap().unwrap();
        assert_eq!(spec.transform(Transform::IDENTITY,2.).unwrap().scale().to_array(),[1.,2.,1.]);
    }

    #[test]
    fn real_scale_rejects_singular_and_unbounded_factors() {
        let spec=ScaleSpec::new(GizmoHandle::Uniform,false,BASIS).unwrap().unwrap();
        for factor in [0.,-1.,1e-5,1e5,f64::NAN,f64::INFINITY] {
            assert!(spec.transform(Transform::IDENTITY,factor).is_err());
        }
        let singular=Transform::new(Vec3::ZERO,Quaternion::IDENTITY,Vec3::new(1.,0.,1.).unwrap());
        assert!(spec.transform(singular,2.).is_err());
    }
}
