//! Bounded planar reference frames for the workspace preview, not scene objects.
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
    /// Real 3D math uses the stored integer degrees without a lossy f32 round trip.
    pub(crate) fn radians_f64(self) -> f64 { f64::from(self.angle).to_radians() }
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    // 0 = home, 1/2 = independent reusable user-grid slots.
    active: usize,
    grids: [UserGrid;2],
    pub(crate) auto_grid: bool,
    pub(crate) use_pivot: bool,
    pub(crate) show_pivot: bool,
    pivot: Frame,
    // Real world position in thousandths of a scene unit. The old
    // normalized sample origin remains completely independent.
    real_position: [i32;3],
}
impl Settings {
    pub(crate) fn encode(self) -> String {
        let mut values = vec![self.active as i32,i32::from(self.auto_grid),i32::from(self.use_pivot),i32::from(self.show_pivot)];
        for grid in self.grids { values.extend([grid.frame.x,grid.frame.y,grid.frame.angle,grid.spacing]); }
        values.extend([self.pivot.x,self.pivot.y,self.pivot.angle]);
        if self.real_position != [0;3] { values.extend(self.real_position); }
        values.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
    }
    pub(crate) fn decode(value: &str) -> Option<Self> {
        let values = value.split(',').map(str::parse::<i32>).collect::<Result<Vec<_>,_>>().ok()?;
        // Accept the original 15-field record without migration and the
        // new optional three-field world position. Never reinterpret old
        // normalized sample coordinates as scene units.
        let (legacy, suffix) = values.split_at_checked(15)?;
        let [active,auto,use_pivot,show,x1,y1,a1,s1,x2,y2,a2,s2,px,py,pa] = legacy else { return None; };
        let real_position = match suffix {
            [] => [0;3],
            [x,y,z] if [x,y,z].into_iter().all(|v| (-1_000_000_000..=1_000_000_000).contains(v)) => [*x,*y,*z],
            _ => return None,
        };
        let flag = |v: i32| match v { 0=>Some(false),1=>Some(true),_=>None };
        let grids = [UserGrid { frame: Frame { x:*x1,y:*y1,angle:*a1 },spacing:*s1 },
            UserGrid { frame: Frame { x:*x2,y:*y2,angle:*a2 },spacing:*s2 }];
        let pivot = Frame { x:*px,y:*py,angle:*pa };
        if !(0..=2).contains(active) || !pivot.valid() || grids.iter().any(|g|!g.frame.valid() || !(1..=1000).contains(&g.spacing)) { return None; }
        Some(Self { active:*active as usize,grids,auto_grid:flag(*auto)?,use_pivot:flag(*use_pivot)?,show_pivot:flag(*show)?,pivot,real_position })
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
    pub(crate) fn real_pivot_position(self) -> maxcraft_core::CoreResult<maxcraft_core::Vec3> {
        maxcraft_core::Vec3::from_array(self.real_position.map(|v| f64::from(v) / 1000.0))
    }

    pub(crate) fn reset_pivot(&mut self) {
        self.pivot = Frame::default();
        self.real_position = [0;3];
    }
    pub(crate) fn set_pivot(&mut self, frame: Frame) { self.pivot = frame; self.show_pivot = true; }
    pub(crate) fn user_ui(&mut self,ui: &mut egui::Ui,locale: Locale) {
        ui.label(locale.text("Active Grid"));
        ui.horizontal_wrapped(|ui| {
            for (i,key) in ["Home Grid","User Grid 1","User Grid 2"].iter().enumerate() {
                ui.radio_value(&mut self.active,i,locale.text(key));
            }
        });
        for (i,grid) in self.grids.iter_mut().enumerate() {
            ui.push_id(i,|ui| {
                ui.collapsing(locale.text(["User Grid 1","User Grid 2"][i]),|ui| {
                    grid.frame.ui(ui,locale);
                    crate::settings_dialogs::integer(ui,locale,"Grid Spacing",&mut grid.spacing,1,1000);
                    if ui.button(locale.text("Reset User Grid")).clicked() { *grid = UserGrid::default(); }
                });
            });
        }
        ui.checkbox(&mut self.auto_grid,locale.text("AutoGrid"));
        ui.weak(locale.text("AutoGrid uses the selected sample as a temporary grid."));
    }
    pub(crate) fn pivot_ui(&mut self,ui: &mut egui::Ui,locale: Locale) {
        ui.checkbox(&mut self.show_pivot,locale.text("Show Working Pivot"));
        ui.checkbox(&mut self.use_pivot,locale.text("Use Working Pivot"));
        self.pivot.ui(ui,locale);
        ui.collapsing(locale.text("World Space"), |ui| {
            for (axis, value) in ["X","Y","Z"].into_iter().zip(&mut self.real_position) {
                let mut units = f64::from(*value) / 1000.0;
                ui.horizontal(|ui| {
                    ui.label(locale.text(axis));
                    if ui.add(egui::DragValue::new(&mut units).speed(0.1)
                        .range(-1_000_000.0..=1_000_000.0).max_decimals(3)).changed()
                        && units.is_finite()
                    {
                        *value = (units.clamp(-1_000_000.0,1_000_000.0)*1000.0).round() as i32;
                    }
                });
            }
        });
        if ui.button(locale.text("Reset Working Pivot")).clicked() { self.reset_pivot(); }
    }
    /// Draw a read-only marker in scene coordinates, using the same optical
    /// projection as the real geometry and never allocating layout space.
    pub(crate) fn paint_real_pivot(self, painter:&egui::Painter, rect:Rect, locale:Locale,
        view:maxcraft_viewport::ViewProjection) -> maxcraft_viewport::ViewportResult<()> {
        use maxcraft_core::{Quaternion,Vec3};
        use maxcraft_viewport::{project_gizmo,GizmoFrame,GizmoHandle,GizmoMode,GizmoAxis};
        if !(self.use_pivot || self.show_pivot) {return Ok(());}
        let origin = self.real_pivot_position()?;
        let q = Quaternion::from_axis_angle(Vec3::Z,self.pivot.radians_f64())?;
        let frame = GizmoFrame::new(origin,q.rotate(Vec3::X)?,q.rotate(Vec3::Y)?,q.rotate(Vec3::Z)?)?;
        let Some(gizmo) = project_gizmo(view,frame,GizmoMode::Move,f64::from(theme::REFERENCE_AXIS_LENGTH))? else {return Ok(());};
        let screen = |p:maxcraft_core::Vec2| rect.min + Vec2::new(p.x() as f32,p.y() as f32);
        let point = screen(gizmo.pivot().position());
        let highlight = theme::SELECTION_PREVIEW_HIGHLIGHT;
        painter.circle_stroke(point,theme::SNAP_PREVIEW_MARKER,Stroke::new(theme::AXIS_STROKE,highlight));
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
            locale.text("Working Pivot"),egui::FontId::proportional(theme::SMALL_TEXT_SIZE),highlight);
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
