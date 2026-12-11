//! Separate planar sample frames and bounded three-dimensional real reference poses.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    // Normalized sample coordinates in percent, angle in degrees.
    x: i32,
    y: i32,
    angle: i32,
}
impl Default for Frame {
    fn default() -> Self { Self { x: 50, y: 50, angle: 0 } }
}
impl Frame {
    pub(crate) const HOME_SAMPLE: Self = Self { x: 0, y: 0, angle: 0 };
    pub(crate) fn from_sample(center: Vec2, angle: f32) -> Self {
        Self { x: (center.x*100.0).round().clamp(0.0,100.0) as i32,
            y: (center.y*100.0).round().clamp(0.0,100.0) as i32,
            angle: angle.to_degrees().rem_euclid(360.0).round() as i32 % 360 }
    }
    pub(crate) fn origin(self) -> Vec2 { Vec2::new(self.x as f32,self.y as f32)/100.0 }
    pub(crate) fn radians(self) -> f32 { (self.angle as f32).to_radians() }
    pub(crate) fn rotate(self, v: Vec2) -> Vec2 {
        let (s,c) = self.radians().sin_cos();
        Vec2::new(c*v.x-s*v.y,s*v.x+c*v.y)
    }
    pub(crate) fn inverse(self, v: Vec2) -> Vec2 {
        let (s,c) = self.radians().sin_cos();
        Vec2::new(c*v.x+s*v.y,-s*v.x+c*v.y)
    }
    pub(crate) fn to_local(self, v: Vec2) -> Vec2 { self.inverse(v-self.origin()) }
    pub(crate) fn to_sample(self, v: Vec2) -> Vec2 { self.origin()+self.rotate(v) }
    // Convert a normalized reference direction to the actual rectangular preview.
    pub(crate) fn screen_direction(self,area: Rect,direction: Vec2) -> Vec2 {
        let v = self.rotate(direction);
        Vec2::new(v.x*area.width(),v.y*area.height()).normalized()
    }
    pub(crate) fn point(self, area: Rect) -> Pos2 {
        let p = self.origin();
        area.min+Vec2::new(p.x*area.width(),p.y*area.height())
    }
    fn valid(self) -> bool { (0..=100).contains(&self.x) && (0..=100).contains(&self.y) && (-360..=360).contains(&self.angle) }
    fn ui(&mut self,ui: &mut egui::Ui,locale: Locale) {
        use crate::settings_dialogs::integer;
        integer(ui,locale,"Origin X",&mut self.x,0,100);
        integer(ui,locale,"Origin Y",&mut self.y,0,100);
        integer(ui,locale,"Rotation",&mut self.angle,-360,360);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UserGrid { frame: Frame, spacing: i32 }
impl Default for UserGrid {
    fn default() -> Self { Self { frame: Frame::default(), spacing: 10 } }
}

/// World-space origin and Euler XYZ orientation in thousandths of a unit
/// and a degree. Integer storage keeps profile equality deterministic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WorldFrame {
    position:[i32;3],
    angles:[i32;3],
}

impl WorldFrame {
    fn legacy(position:[i32;3],angle:i32)->Self {
        Self {position,angles:[0,0,angle*1000]}
    }

    fn valid(self)->bool {
        self.position.iter().all(|v|(-1_000_000_000..=1_000_000_000).contains(v))
            && self.angles.iter().all(|v|(-360_000..=360_000).contains(v))
    }

    pub(crate) fn origin(self)->maxcraft_core::CoreResult<maxcraft_core::Vec3> {
        maxcraft_core::Vec3::from_array(self.position.map(|v|f64::from(v)/1000.0))
    }

    pub(crate) fn orientation(self)->maxcraft_core::CoreResult<maxcraft_core::Quaternion> {
        crate::scene_edit::rotation_from_degrees(self.angles.map(|v|f64::from(v)/1000.0))
    }

    /// Quantize only the edited component. Translation preserves the
    /// exact stored orientation; rotation leaves the origin unchanged.
    pub(crate) fn with_origin(self,origin:maxcraft_core::Vec3)->Option<Self> {
        let values=origin.to_array();
        if values.iter().any(|v|v.abs()>1_000_000.0) {return None;}
        Some(Self {position:values.map(|v|(v*1000.0).round() as i32),..self})
    }

    pub(crate) fn with_orientation(self,rotation:maxcraft_core::Quaternion)->Option<Self> {
        let frame=Self {angles:crate::scene_edit::rotation_degrees(rotation).map(|v|(v*1000.0).round() as i32),..self};
        frame.valid().then_some(frame)
    }

    fn ui(&mut self,ui:&mut egui::Ui,locale:Locale) {
        for (label,values,limit) in [("Position",&mut self.position,1_000_000.0),("Rotation",&mut self.angles,360.0)] {
            ui.label(locale.text(label));
            for (axis,value) in ["X","Y","Z"].into_iter().zip(values) {
                let mut units=f64::from(*value)/1000.0;
                ui.horizontal(|ui| {
                    ui.label(locale.text(axis));
                    if ui.add(egui::DragValue::new(&mut units).speed(0.1).range(-limit..=limit).max_decimals(3)).changed() && units.is_finite() {
                        *value=(units.clamp(-limit,limit)*1000.0).round() as i32;
                    }
                });
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    // 0 = home, 1/2 = independent reusable user-grid slots.
    active: usize,
    grids: [UserGrid;2],
    pub(crate) auto_grid: bool,
    pub(crate) use_pivot: bool,
    pub(crate) show_pivot: bool,
    pub(crate) pin_pivot: bool,
    pivot: Frame,
    // None retains the legacy planar Z rotation and zero grid origins.
    // Once a real pose is edited, sample settings no longer affect it.
    real_position:[i32;3],
    real_frames:Option<[WorldFrame;3]>,
}
impl Settings {
    pub(crate) fn encode(self) -> String {
        let mut values = vec![self.active as i32,i32::from(self.auto_grid),i32::from(self.use_pivot),i32::from(self.show_pivot)];
        for grid in self.grids { values.extend([grid.frame.x,grid.frame.y,grid.frame.angle,grid.spacing]); }
        values.extend([self.pivot.x,self.pivot.y,self.pivot.angle]);
        if self.real_position != [0;3] || self.real_frames.is_some() { values.extend(self.real_position); }
        if let Some(frames)=self.real_frames {
            for frame in frames {values.extend(frame.position);values.extend(frame.angles);}
        }
        // Append only when pinned; unpinned legacy records stay byte-identical.
        if self.pin_pivot { values.push(1); }
        values.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
    }
    pub(crate) fn decode(value: &str) -> Option<Self> {
        let values = value.split(',').map(str::parse::<i32>).collect::<Result<Vec<_>,_>>().ok()?;
        // Accept 15-field planar records and 18-field world-position
        // records, plus the 36-field explicit 3D poses. Never reinterpret
        // the normalized sample origin as a scene-unit position.
        let (values, pin_pivot) = match values.len() {
            16 | 19 | 37 => {
                let (last, prefix) = values.split_last()?;
                if *last != 1 { return None; }
                (prefix, true)
            }
            _ => (values.as_slice(), false),
        };
        let (legacy, suffix) = values.split_at_checked(15)?;
        let [active,auto,use_pivot,show,x1,y1,a1,s1,x2,y2,a2,s2,px,py,pa] = legacy else { return None; };
        let (real_position,real_frames)=match suffix {
            []=>([0;3],None),
            [x,y,z,rest @ ..] if [x,y,z].into_iter().all(|v|(-1_000_000_000..=1_000_000_000).contains(v))=>{
                let position=[*x,*y,*z];
                let frames=match rest {
                    []=>None,
                    [a,b,c,d,e,f,g,h,i,j,k,l,m,n,o,p,q,r]=>{
                        let frames=[WorldFrame {position:[*a,*b,*c],angles:[*d,*e,*f]},
                            WorldFrame {position:[*g,*h,*i],angles:[*j,*k,*l]},
                            WorldFrame {position:[*m,*n,*o],angles:[*p,*q,*r]}];
                        if !frames.iter().all(|frame|frame.valid()) || frames[2].position!=position {return None;}
                        Some(frames)
                    }
                    _=>return None,
                };
                (position,frames)
            }
            _=>return None,
        };
        let flag = |v: i32| match v { 0=>Some(false),1=>Some(true),_=>None };
        let grids = [UserGrid { frame: Frame { x:*x1,y:*y1,angle:*a1 },spacing:*s1 },
            UserGrid { frame: Frame { x:*x2,y:*y2,angle:*a2 },spacing:*s2 }];
        let pivot = Frame { x:*px,y:*py,angle:*pa };
        if !(0..=2).contains(active) || !pivot.valid() || grids.iter().any(|g|!g.frame.valid() || !(1..=1000).contains(&g.spacing)) { return None; }
        Some(Self { active:*active as usize,grids,auto_grid:flag(*auto)?,use_pivot:flag(*use_pivot)?,show_pivot:flag(*show)?,pin_pivot,pivot,real_position,real_frames })
    }
    pub(crate) fn active_key(self) -> &'static str { ["Home Grid","User Grid 1","User Grid 2"][self.active] }
    pub(crate) fn activate(&mut self, key: &str) -> bool {
        self.active = match key { "Home Grid"=>0,"User Grid 1"=>1,"User Grid 2"=>2,_=>return false };
        true
    }
    fn active_user(self) -> Option<UserGrid> { self.active.checked_sub(1).and_then(|i| self.grids.get(i).copied()) }
    pub(crate) fn view_grid(self, home: f64) -> (Frame,f32) {
        self.active_user().map_or((Frame::default(),home as f32),|g|(g.frame,g.spacing as f32))
    }
    pub(crate) fn sample_grid(self,home: f64,selected: Option<Frame>) -> (Frame,f32) {
        if let Some(g) = self.active_user() { return (g.frame,g.spacing as f32); }
        if let Some(frame) = selected.filter(|_|self.auto_grid) { return (frame,home as f32); }
        (Frame::HOME_SAMPLE,home as f32)
    }
    pub(crate) fn coordinate_frame(self,coordinates: usize) -> Option<Frame> {
        if self.use_pivot || coordinates==7 { Some(self.pivot) }
        else if coordinates==6 { Some(self.active_user().map_or(Frame::HOME_SAMPLE,|g|g.frame)) }
        else { None }
    }
    pub(crate) fn working(self,coordinates: usize) -> bool { self.use_pivot || coordinates==7 }
    fn world_frames(self)->[WorldFrame;3] {
        self.real_frames.unwrap_or_else(||[
            WorldFrame::legacy([0;3],self.grids[0].frame.angle),
            WorldFrame::legacy([0;3],self.grids[1].frame.angle),
            WorldFrame::legacy(self.real_position,self.pivot.angle),
        ])
    }

    pub(crate) fn real_coordinate_frame(self,coordinates:usize)->Option<WorldFrame> {
        if self.working(coordinates) {Some(self.world_frames()[2])}
        else if coordinates==6 {Some(self.active_grid_frame().map_or_else(WorldFrame::default,|(frame,_)|frame))}
        else {None}
    }

    pub(crate) fn active_grid_frame(self)->Option<(WorldFrame,f64)> {
        self.active_user().map(|grid|(self.world_frames()[self.active-1],f64::from(grid.spacing)))
    }

    pub(crate) fn real_pivot_position(self) -> maxcraft_core::CoreResult<maxcraft_core::Vec3> {
        self.world_frames()[2].origin()
    }

    pub(crate) fn set_working_frame(&mut self,frame:WorldFrame) {
        self.set_world_frame(2,frame);
    }

    fn set_world_frame(&mut self,index:usize,frame:WorldFrame) {
        let mut frames=self.world_frames();
        frames[index]=frame;
        self.real_position=frames[2].position;
        self.real_frames=Some(frames);
    }

    /// Align to one real object's world pivot and composed rotation.
    /// No scale/shear enters the reference. Reject out-of-range poses
    /// atomically rather than clamping the object to a misleading origin.
    pub(crate) fn align_real_pivot(&mut self,scene:&maxcraft_scene::SceneState)->bool {
        if scene.selection_count()!=1 {return false;}
        let Some(id)=scene.nodes().find(|node|scene.is_selected(node.id())).map(|node|node.id()) else {return false;};
        let Ok(matrix)=scene.world_matrix(id) else {return false;};
        let Ok(position)=matrix.transform_point(maxcraft_core::Vec3::ZERO) else {return false;};
        let Ok(rotation)=scene.world_orientation(id) else {return false;};
        let position=position.to_array();
        if position.iter().any(|v|v.abs()>1_000_000.0) {return false;}
        let frame=WorldFrame {
            position:position.map(|v|(v*1000.0).round() as i32),
            angles:crate::scene_edit::rotation_degrees(rotation).map(|v|(v*1000.0).round() as i32),
        };
        if !frame.valid() {return false;}
        self.set_world_frame(2,frame);
        self.show_pivot=true;
        true
    }

    pub(crate) fn reset_pivot(&mut self) {
        self.pivot = Frame::default();
        self.real_position = [0;3];
        if self.real_frames.is_some() {self.set_world_frame(2,WorldFrame::default());}
    }
    pub(crate) fn set_pivot(&mut self, frame: Frame) {
        // Freeze migrated real frames before a sample-only edit.
        if self.pivot!=frame {self.real_frames=Some(self.world_frames());}
        self.pivot=frame;
        self.show_pivot=true;
    }
    pub(crate) fn user_ui(&mut self,ui: &mut egui::Ui,locale: Locale) {
        ui.label(locale.text("Active Grid"));
        ui.horizontal_wrapped(|ui| {
            for (i,key) in ["Home Grid","User Grid 1","User Grid 2"].iter().enumerate() {
                ui.radio_value(&mut self.active,i,locale.text(key));
            }
        });
        for (i,key) in ["User Grid 1","User Grid 2"].into_iter().enumerate() {
            let frames=self.world_frames();
            let mut world=frames[i];
            let mut sample_edited=false;
            let mut edited=false;
            let mut reset=false;
            let grid=&mut self.grids[i];
            ui.push_id(i,|ui| {
                ui.collapsing(locale.text(key),|ui| {
                    let before=world;
                    ui.collapsing(locale.text("World Space"),|ui|world.ui(ui,locale));
                    edited=world!=before;
                    let sample_before=grid.frame;
                    ui.collapsing(locale.text("Sample"),|ui|grid.frame.ui(ui,locale));
                    sample_edited=grid.frame!=sample_before;
                    crate::settings_dialogs::integer(ui,locale,"Grid Spacing",&mut grid.spacing,1,1000);
                    if ui.button(locale.text("Reset User Grid")).clicked() { *grid = UserGrid::default();reset=true; }
                });
            });
            if reset {self.set_world_frame(i,WorldFrame::default());}
            else {
                if sample_edited {self.real_frames=Some(frames);}
                if edited {self.set_world_frame(i,world);}
            }
        }
        ui.checkbox(&mut self.auto_grid,locale.text("AutoGrid"));
        ui.weak(locale.text("AutoGrid uses the selected sample as a temporary grid."));
    }
    pub(crate) fn pivot_ui(&mut self,ui: &mut egui::Ui,locale: Locale) {
        ui.checkbox(&mut self.show_pivot,locale.text("Show Working Pivot"));
        ui.checkbox(&mut self.use_pivot,locale.text("Use Working Pivot"));
        ui.checkbox(&mut self.pin_pivot,locale.text("Pin Working Pivot"));
        let mut frame=self.world_frames()[2];
        let before=frame;
        ui.collapsing(locale.text("World Space"),|ui|frame.ui(ui,locale));
        if frame!=before {self.set_world_frame(2,frame);}
        let frames=self.world_frames();
        let sample_before=self.pivot;
        ui.collapsing(locale.text("Sample"),|ui|self.pivot.ui(ui,locale));
        if self.pivot!=sample_before {self.real_frames=Some(frames);}
        if ui.button(locale.text("Reset Working Pivot")).clicked() { self.reset_pivot(); }
    }
    /// Draw a read-only marker in scene coordinates, using the same optical
    /// projection as the real geometry and never allocating layout space.
    pub(crate) fn paint_real_pivot(self, painter:&egui::Painter, rect:Rect, locale:Locale,
        view:maxcraft_viewport::ViewProjection) -> maxcraft_viewport::ViewportResult<()> {
        self.paint_real_pivot_marker(painter,rect,locale,view,false)
    }

    /// Detached candidate marker: a second ring and a localized label
    /// distinguish provisional placement without changing axis colors.
    pub(crate) fn paint_real_pivot_preview(self,painter:&egui::Painter,rect:Rect,locale:Locale,
        view:maxcraft_viewport::ViewProjection)->maxcraft_viewport::ViewportResult<()> {
        self.paint_real_pivot_marker(painter,rect,locale,view,true)
    }

    fn paint_real_pivot_marker(self,painter:&egui::Painter,rect:Rect,locale:Locale,
        view:maxcraft_viewport::ViewProjection,preview:bool)->maxcraft_viewport::ViewportResult<()> {
        use maxcraft_core::Vec3;
        use maxcraft_viewport::{project_gizmo,GizmoFrame,GizmoHandle,GizmoMode,GizmoAxis};
        if !(self.use_pivot || self.show_pivot) {return Ok(());}
        let origin = self.real_pivot_position()?;
        let q=self.world_frames()[2].orientation()?;
        let frame = GizmoFrame::new(origin,q.rotate(Vec3::X)?,q.rotate(Vec3::Y)?,q.rotate(Vec3::Z)?)?;
        let Some(gizmo) = project_gizmo(view,frame,GizmoMode::Move,f64::from(theme::REFERENCE_AXIS_LENGTH))? else {return Ok(());};
        let screen = |p:maxcraft_core::Vec2| rect.min + Vec2::new(p.x() as f32,p.y() as f32);
        let point = screen(gizmo.pivot().position());
        let highlight = theme::SELECTION_PREVIEW_HIGHLIGHT;
        painter.circle_stroke(point,theme::SNAP_PREVIEW_MARKER,Stroke::new(theme::AXIS_STROKE,highlight));
        if preview {
            painter.circle_stroke(point,theme::SNAP_PREVIEW_MARKER*1.7,Stroke::new(theme::AXIS_STROKE,highlight));
        }
        for line in gizmo.segments() {
            let GizmoHandle::Axis(axis) = line.handle else {continue;};
            let (ink,label) = match axis {
                GizmoAxis::X => (theme::AXIS_X,"X"),
                GizmoAxis::Y => (theme::AXIS_YZ,"Y"),
                GizmoAxis::Z => (theme::AXIS_Z,"Z"),
            };
            let end = screen(line.segment.end.position());
            painter.line_segment([screen(line.segment.start.position()),end],Stroke::new(theme::AXIS_STROKE,ink));
            painter.text(end,egui::Align2::CENTER_CENTER,label,egui::FontId::proportional(theme::SMALL_TEXT_SIZE),ink);
        }
        painter.text(point+Vec2::new(0.0,-theme::REFERENCE_AXIS_LENGTH*0.5),egui::Align2::CENTER_BOTTOM,
            locale.text(if preview {"Working Pivot Preview"} else {"Working Pivot"}),egui::FontId::proportional(theme::SMALL_TEXT_SIZE),highlight);
        Ok(())
    }

    pub(crate) fn paint_pivot(self,painter: &egui::Painter,rect: Rect,locale: Locale) {
        if !(self.use_pivot || self.show_pivot) { return; }
        let origin = self.pivot.point(rect);
        let length = theme::REFERENCE_AXIS_LENGTH;
        painter.circle_stroke(origin,theme::SNAP_PREVIEW_MARKER,Stroke::new(theme::AXIS_STROKE,theme::SELECTION_PREVIEW_HIGHLIGHT));
        for (axis,color,label) in [(Vec2::X,theme::AXIS_X,"X"),(Vec2::Y,theme::AXIS_YZ,"Y")] {
            let end = origin+self.pivot.screen_direction(rect,axis)*length;
            painter.line_segment([origin,end],Stroke::new(theme::AXIS_STROKE,color));
            painter.text(end,egui::Align2::CENTER_CENTER,label,egui::FontId::proportional(theme::SMALL_TEXT_SIZE),color);
        }
        painter.text(origin+Vec2::new(0.0,-length*0.5),egui::Align2::CENTER_BOTTOM,locale.text("Working Pivot"),
            egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::SELECTION_PREVIEW_HIGHLIGHT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn f9d2c1_pin_round_trip_legacy_and_world() {
        let mut settings = Settings::default();
        let legacy = settings.encode();
        settings.pin_pivot = true;
        assert_eq!(Settings::decode(&settings.encode()), Some(settings));
        assert!(Settings::decode(&format!("{legacy},2")).is_none());
        settings.set_working_frame(WorldFrame {position:[1000,2000,3000],angles:[0,0,90000]});
        assert_eq!(settings.encode().split(',').count(),37);
        assert_eq!(Settings::decode(&settings.encode()),Some(settings));
        settings.pin_pivot = false;
        assert_eq!(settings.encode().split(',').count(),36);
        assert_eq!(Settings::decode(&legacy),Some(Settings::default()));
    }

    #[test]
    fn f9d1_world_frame_migration_and_validation() {
        use maxcraft_core::Vec3;
        let legacy="1,0,0,0,50,50,90,2,50,50,-90,3,50,50,45";
        let mut settings=Settings::decode(legacy).unwrap();
        assert_eq!(settings.encode(),legacy);
        let grid=settings.real_coordinate_frame(6).unwrap();
        assert_eq!(grid.origin().unwrap(),Vec3::ZERO);
        assert!(grid.orientation().unwrap().rotate(Vec3::X).unwrap().distance(Vec3::Y).unwrap()<1e-8);
        let extended=format!("{legacy},1250,-2500,375");
        settings=Settings::decode(&extended).unwrap();
        assert_eq!(settings.encode(),extended);
        assert_eq!(settings.real_pivot_position().unwrap().to_array(),[1.25,-2.5,0.375]);
        let frame=WorldFrame {position:[1000,2000,3000],angles:[90_000,0,0]};
        settings.set_world_frame(0,frame);
        assert_eq!(settings.real_coordinate_frame(6),Some(frame));
        let encoded=settings.encode();
        assert_eq!(encoded.split(',').count(),36);
        assert_eq!(Settings::decode(&encoded),Some(settings));
        let mut fields=encoded.split(',').map(str::to_owned).collect::<Vec<_>>();
        fields[21]="360001".to_owned();
        assert!(Settings::decode(&fields.join(",")).is_none());
        fields[21]="90000".to_owned();
        fields[18]="1000000001".to_owned();
        assert!(Settings::decode(&fields.join(",")).is_none());
        fields[18]="1000".to_owned();
        fields[30]="0".to_owned();
        assert!(Settings::decode(&fields.join(",")).is_none());
    }

    #[test]
    fn f9d1_grid_and_working_pose_are_independent_from_samples() {
        use maxcraft_core::Vec3;
        let mut settings=Settings::default();
        let a=WorldFrame {position:[1000,2000,3000],angles:[90_000,0,0]};
        let b=WorldFrame {position:[4000,5000,6000],angles:[0,90_000,0]};
        let pivot=WorldFrame {position:[7000,8000,9000],angles:[0,0,90_000]};
        settings.set_world_frame(0,a);
        settings.set_world_frame(1,b);
        settings.set_world_frame(2,pivot);
        settings.activate("User Grid 1");
        assert_eq!(settings.active_grid_frame(),Some((a,10.)));
        assert!(a.orientation().unwrap().rotate(Vec3::Y).unwrap().distance(Vec3::Z).unwrap()<1e-8);
        settings.activate("User Grid 2");
        assert_eq!(settings.real_coordinate_frame(6),Some(b));
        assert!(b.orientation().unwrap().rotate(Vec3::Z).unwrap().distance(Vec3::X).unwrap()<1e-8);
        settings.activate("Home Grid");
        assert!(settings.active_grid_frame().is_none());
        assert_eq!(settings.real_coordinate_frame(6),Some(WorldFrame::default()));
        settings.set_pivot(Frame {x:20,y:80,angle:15});
        assert_eq!(settings.real_coordinate_frame(7),Some(pivot));
        settings.use_pivot=true;
        assert_eq!(settings.real_coordinate_frame(2),Some(pivot));
        settings.reset_pivot();
        assert_eq!(settings.real_pivot_position().unwrap(),Vec3::ZERO);
        assert_eq!(settings.real_coordinate_frame(7),Some(WorldFrame::default()));
        settings.use_pivot=false;
        settings.activate("User Grid 1");
        assert_eq!(settings.real_coordinate_frame(6),Some(a));
    }

    #[test]
    fn f9d1_align_pivot_uses_world_pose_and_rejects_multiple_selection() {
        use maxcraft_core::{Quaternion,Transform,Vec3};
        use maxcraft_scene::{SceneCommand,SceneCommandOutcome,SelectionMode};
        let mut scene=crate::SceneAdapter::initial();
        let create=|scene:&mut crate::SceneAdapter,name,transform| {
            let SceneCommandOutcome::NodeCreated(id)=scene.execute(SceneCommand::CreatePrimitive {
                name,transform,params:maxcraft_geometry::PrimitiveKind::Box.default_params(),
            }).unwrap() else {panic!("box");};
            id
        };
        let q=Quaternion::from_axis_angle(Vec3::X,std::f64::consts::FRAC_PI_2).unwrap();
        let parent=create(&mut scene,"Parent",Transform::new(Vec3::X,q,Vec3::ONE));
        let child=create(&mut scene,"Child",Transform::new(Vec3::Y,Quaternion::IDENTITY,Vec3::ONE));
        scene.execute(SceneCommand::SetParent {id:child,parent:Some(parent)}).unwrap();
        scene.execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&[child]}).unwrap();
        let before=scene.state().clone();
        let revision=scene.revision();
        let mut settings=Settings::default();
        assert!(settings.align_real_pivot(scene.state()));
        assert!(settings.show_pivot);
        assert_eq!(settings.real_pivot_position().unwrap(),Vec3::new(1.,0.,1.).unwrap());
        let frame=settings.real_coordinate_frame(7).unwrap();
        assert!(frame.orientation().unwrap().rotate(Vec3::Y).unwrap().distance(Vec3::Z).unwrap()<1e-8);
        assert_eq!(scene.state(),&before);
        assert_eq!(scene.revision(),revision);
        scene.execute(SceneCommand::SelectNodes {mode:SelectionMode::Replace,ids:&[parent,child]}).unwrap();
        let saved=settings;
        assert!(!settings.align_real_pivot(scene.state()));
        assert_eq!(settings,saved);
    }

    #[test]
    fn real_center_working_position_is_backward_compatible_and_bounded() {
        let legacy = "0,0,0,0,50,50,0,10,50,50,0,10,50,50,0";
        let initial = Settings::decode(legacy).unwrap();
        assert_eq!(initial.encode(),legacy);
        assert_eq!(initial.real_pivot_position().unwrap(),maxcraft_core::Vec3::ZERO);
        let extended = format!("{legacy},1250,-2500,375");
        let mut settings = Settings::decode(&extended).unwrap();
        assert_eq!(settings.encode(),extended);
        assert_eq!(settings.real_pivot_position().unwrap().to_array(),[1.25,-2.5,0.375]);
        assert!(Settings::decode(&format!("{legacy},1000000001,0,0")).is_none());
        assert!(Settings::decode(&format!("{legacy},1,2")).is_none());
        settings.reset_pivot();
        assert_eq!(settings.real_pivot_position().unwrap(),maxcraft_core::Vec3::ZERO);
    }

    #[test]
    fn settings_round_trip_and_invalid_fields() {
        let mut s = Settings { auto_grid:true,use_pivot:true,..Default::default() };
        assert!(s.activate("User Grid 2"));
        s.set_pivot(Frame { x:20,y:80,angle:90 });
        assert_eq!(Settings::decode(&s.encode()),Some(s));
        assert!(Settings::decode("3,0,0,0,50,50,0,10,50,50,0,10,50,50,0").is_none());
        assert_eq!(s.coordinate_frame(0),Some(s.pivot));
        s.reset_pivot();
        assert_eq!(s.pivot,Frame::default());
    }
    #[test]
    fn coordinate_conversion_and_grid_priority() {
        let frame = Frame { x:20,y:40,angle:90 };
        let point = Vec2::new(0.3,0.5);
        assert!((frame.to_sample(frame.to_local(point))-point).length()<0.0001);
        let mut s = Settings { auto_grid:true,..Default::default() };
        assert_eq!(s.sample_grid(10.0,Some(frame)),(frame,10.0));
        s.activate("User Grid 1");
        assert_eq!(s.sample_grid(20.0,Some(frame)),(Frame::default(),10.0));
    }
}
