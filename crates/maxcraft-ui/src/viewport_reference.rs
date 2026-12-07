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
}
impl Settings {
    pub(crate) fn encode(self) -> String {
        let mut values = vec![self.active as i32,i32::from(self.auto_grid),i32::from(self.use_pivot),i32::from(self.show_pivot)];
        for grid in self.grids { values.extend([grid.frame.x,grid.frame.y,grid.frame.angle,grid.spacing]); }
        values.extend([self.pivot.x,self.pivot.y,self.pivot.angle]);
        values.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
    }
    pub(crate) fn decode(value: &str) -> Option<Self> {
        let values = value.split(',').map(str::parse::<i32>).collect::<Result<Vec<_>,_>>().ok()?;
        let [active,auto,use_pivot,show,x1,y1,a1,s1,x2,y2,a2,s2,px,py,pa] = values.as_slice() else { return None; };
        let flag = |v: i32| match v { 0=>Some(false),1=>Some(true),_=>None };
        let grids = [UserGrid { frame: Frame { x:*x1,y:*y1,angle:*a1 },spacing:*s1 },
            UserGrid { frame: Frame { x:*x2,y:*y2,angle:*a2 },spacing:*s2 }];
        let pivot = Frame { x:*px,y:*py,angle:*pa };
        if !(0..=2).contains(active) || !pivot.valid() || grids.iter().any(|g|!g.frame.valid() || !(1..=1000).contains(&g.spacing)) { return None; }
        Some(Self { active:*active as usize,grids,auto_grid:flag(*auto)?,use_pivot:flag(*use_pivot)?,show_pivot:flag(*show)?,pivot })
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
    pub(crate) fn reset_pivot(&mut self) { self.pivot = Frame::default(); }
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
        if ui.button(locale.text("Reset Working Pivot")).clicked() { self.reset_pivot(); }
        ui.weak(locale.text("Reference preview only; no scene pivot is changed."));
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
