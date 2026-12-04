//! Precision settings and numeric transforms for the isolated UI playground.
use eframe::egui::{self, Pos2, Rect, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::viewport_reference::Frame;

#[derive(Clone, Copy)]
pub(crate) struct GridSettings {
    pub(crate) snaps: [bool; 11],
    pub(crate) angle: f64,
    pub(crate) percent: f64,
    pub(crate) radius: i32,
    pub(crate) axis_constraints: bool,
    pub(crate) spacing: f64,
    pub(crate) major: i32,
    pub(crate) extent: i32,
    pub(crate) inhibit: bool,
    pub(crate) world_space: bool,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            snaps: [true, false, false, false, false, false, false, false, false, false, false],
            angle: 5.0, percent: 10.0, radius: 10, axis_constraints: false,
            spacing: 10.0, major: 10, extent: 7, inhibit: false, world_space: true,
        }
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SnapTools {
    pub(crate) mode: usize,
    pub(crate) position: bool,
    pub(crate) angle: bool,
    pub(crate) percent: bool,
    pub(crate) spinner: bool,
}
impl Default for SnapTools {
    fn default() -> Self { Self { mode: 2, position: false, angle: false, percent: false, spinner: false } }
}

// Fixed-point wire record preserves equality and stable workspace storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Record {
    values: [i64; 8],
    tools: SnapTools,
}
impl Default for Record {
    fn default() -> Self { Self::new(GridSettings::default(),SnapTools::default()) }
}
impl Record {
    pub(crate) fn new(grid: GridSettings, tools: SnapTools) -> Self {
        let mask = grid.snaps.iter().enumerate().fold(0_i64, |bits,(i,on)| bits | (i64::from(*on)<<i));
        let flags = i64::from(grid.axis_constraints) | (i64::from(grid.inhibit)<<1) | (i64::from(grid.world_space)<<2);
        Self { values: [mask,(grid.angle*1000.0).round() as i64,(grid.percent*1000.0).round() as i64,
            i64::from(grid.radius),(grid.spacing*1000.0).round() as i64,i64::from(grid.major),i64::from(grid.extent),flags], tools }
    }
    pub(crate) fn grid(self) -> GridSettings {
        let [mask,angle,percent,radius,spacing,major,extent,flags] = self.values;
        GridSettings {
            snaps: std::array::from_fn(|i| mask&(1<<i)!=0), angle: angle as f64/1000.0,
            percent: percent as f64/1000.0, radius: radius as i32, spacing: spacing as f64/1000.0,
            major: major as i32, extent: extent as i32, axis_constraints: flags&1!=0,
            inhibit: flags&2!=0, world_space: flags&4!=0,
        }
    }
    pub(crate) fn tools(self) -> SnapTools { self.tools }
    pub(crate) fn encode(self) -> String {
        let flags = u8::from(self.tools.position) | (u8::from(self.tools.angle)<<1) | (u8::from(self.tools.percent)<<2) | (u8::from(self.tools.spinner)<<3);
        let mut fields = self.values.map(|v|v.to_string()).to_vec();
        fields.push(self.tools.mode.to_string());
        fields.push(flags.to_string());
        fields.join(",")
    }
    pub(crate) fn decode(value: &str) -> Option<Self> {
        let values = value.split(',').map(str::parse::<i64>).collect::<Result<Vec<_>,_>>().ok()?;
        let [mask,angle,percent,radius,spacing,major,extent,flags,mode,tool_flags] = values.as_slice() else { return None; };
        if !(0..=2047).contains(mask) || !(10..=360000).contains(angle) || !(10..=100000).contains(percent)
            || !(1..=100).contains(radius) || !(1..=1000000000).contains(spacing)
            || !(1..=1000).contains(major) || !(1..=1000).contains(extent) || !(0..=7).contains(flags)
            || !(0..=2).contains(mode) || !(0..=15).contains(tool_flags) { return None; }
        let tools = SnapTools { mode: *mode as usize, position: tool_flags&1!=0, angle: tool_flags&2!=0,
            percent: tool_flags&4!=0, spinner: tool_flags&8!=0 };
        Some(Self { values: [*mask,*angle,*percent,*radius,*spacing,*major,*extent,*flags],tools })
    }
}

pub(crate) fn quantize(value: f32, step: f32) -> f32 {
    if !value.is_finite() || !step.is_finite() || step <= 0.0 { return value; }
    (value/step).round()*step
}

pub(crate) fn grid_candidates(candidates: &mut Vec<(Pos2,&'static str)>, target: Pos2, area: Rect, grid: GridSettings, reference: (Frame,f32)) {
    let (frame,spacing) = reference;
    let local = frame.to_local(Vec2::new((target.x-area.left())/area.width(),(target.y-area.top())/area.height()));
    let step = spacing/100.0;
    let x = quantize(local.x,step);
    let y = quantize(local.y,step);
    let point = |v| {
        let p=frame.to_sample(v);
        area.min+Vec2::new(p.x*area.width(),p.y*area.height())
    };
    let p=point(Vec2::new(x,y));
    if grid.snaps[0] && area.contains(p) { candidates.push((p,"Grid Points")); }
    if grid.snaps[1] {
        for p in [point(Vec2::new(x,local.y)),point(Vec2::new(local.x,y))] {
            if area.contains(p) { candidates.push((p,"Grid Lines")); }
        }
    }
}

// Bounded rotated grid, clipped to the local sample plane.
pub(crate) fn paint_grid(painter: &egui::Painter, area: Rect, record: Record, reference: (Frame,f32)) {
    let grid = record.grid();
    if !record.tools().position || !(grid.snaps[0] || grid.snaps[1]) { return; }
    let (frame,spacing) = reference;
    if !(1.0..=1000.0).contains(&spacing) { return; }
    let painter=painter.with_clip_rect(area.intersect(painter.clip_rect()));
    let count=(150.0/spacing).ceil() as i32;
    let point=|x,y| {
        let p=frame.to_sample(Vec2::new(x,y));
        area.min+Vec2::new(p.x*area.width(),p.y*area.height())
    };
    for i in -count..=count {
        let t=i as f32*spacing/100.0;
        let stroke=if i%grid.major.max(1)==0 { egui::Stroke::new(theme::GRID_MAJOR_STROKE,theme::GRID_MAJOR) }
            else { egui::Stroke::new(theme::GRID_STROKE,theme::GRID) };
        painter.line_segment([point(t,-1.5),point(t,1.5)],stroke);
        painter.line_segment([point(-1.5,t),point(1.5,t)],stroke);
    }
}

pub(crate) fn nearest(target: Pos2, candidates: &[(Pos2,&'static str)], radius: f32, constraint: Option<(Pos2,Vec2)>) -> Option<(Pos2,&'static str)> {
    candidates.iter().copied().filter(|(point,_)| {
        if target.distance(*point)>radius { return false; }
        constraint.is_none_or(|(origin,axis)| {
            let delta = *point-origin;
            (delta-axis*delta.dot(axis)).length() <= 1.0
        })
    }).min_by(|(a,_),(b,_)|target.distance(*a).total_cmp(&target.distance(*b)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TransformMode {
    #[default]
    Move,
    Rotate,
    Scale,
}
impl TransformMode {
    pub(crate) fn from_key(key: &str) -> Self {
        match key { "Rotate" => Self::Rotate, "Scale" => Self::Scale, _ => Self::Move }
    }
    fn title(self) -> &'static str {
        match self { Self::Move => "Move Transform Type-In", Self::Rotate => "Rotate Transform Type-In", Self::Scale => "Scale Transform Type-In" }
    }
    pub(crate) fn axis_enabled(self, axis: usize) -> bool {
        match self { Self::Move | Self::Scale => axis<2, Self::Rotate => axis==2 }
    }
    fn step(self, grid: GridSettings) -> f32 {
        match self { Self::Move => grid.spacing as f32, Self::Rotate => grid.angle as f32, Self::Scale => grid.percent as f32 }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct NumericCommand {
    pub(crate) index: usize,
    pub(crate) mode: TransformMode,
    pub(crate) relative: bool,
    pub(crate) values: [f32;3],
    pub(crate) reference: Option<Frame>,
}
struct Draft {
    index: usize,
    mode: TransformMode,
    has_selection: bool,
    absolute: [f32;3],
    offset: [f32;3],
    relative: bool,
    reference: Option<Frame>,
}
#[derive(Default)]
pub(crate) struct TypeIn { draft: Option<Draft> }
impl TypeIn {
    pub(crate) fn open(&mut self,index: usize,mode: TransformMode,values: Option<[f32;3]>,reference: Option<Frame>) {
        self.draft = Some(Draft { index,mode,has_selection: values.is_some(),absolute: values.unwrap_or([0.0;3]),
            offset:[0.0;3],relative:false,reference });
    }
    pub(crate) fn is_open(&self) -> bool { self.draft.is_some() }
    pub(crate) fn cancel(&mut self) { self.draft = None; }
    pub(crate) fn show(&mut self,ctx: &egui::Context,locale: Locale,record: Record) -> Option<NumericCommand> {
        if ctx.input(|input|input.key_pressed(egui::Key::Escape)) { self.cancel(); return None; }
        let draft = self.draft.as_mut()?;
        let mut open = true;
        let mut accept = false;
        let mut cancel = false;
        let grid = record.grid();
        let spinner = record.tools().spinner;
        let step = draft.mode.step(grid);
        egui::Window::new(locale.text(draft.mode.title())).id(egui::Id::new("transform_type_in"))
            .open(&mut open).collapsible(false).constrain(true)
            .default_width(theme::DIALOG_WIDTH)
            .show(ctx,|ui| {
                ui.weak(locale.text("Sample coordinates (0–100), degrees and percentages; no scene geometry."));
                ui.weak(locale.text("Only projected X/Y position, Z rotation and X/Y scale are supported."));
                if draft.reference.is_some() { ui.weak(locale.text("Reference coordinates are relative to the active frame.")); }
                if !draft.has_selection { ui.label(locale.text("Select a sample first")); }
                ui.add_enabled_ui(draft.has_selection,|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(&mut draft.relative,false,locale.text("Absolute"));
                        ui.radio_value(&mut draft.relative,true,locale.text("Offset"));
                    });
                    let mode = draft.mode;
                    let relative = draft.relative;
                    let framed = draft.reference.is_some();
                    let values = if relative { &mut draft.offset } else { &mut draft.absolute };
                    for (axis,value) in values.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(["X","Y","Z"][axis]);
                            ui.add_enabled_ui(mode.axis_enabled(axis),|ui| {
                                let bounds: std::ops::RangeInclusive<f32> = match (mode,relative) {
                                    (TransformMode::Move,false) if !framed => 8.0..=92.0,
                                    (TransformMode::Scale,false) => 25.0..=300.0,
                                    _ => -360.0..=360.0,
                                };
                                let response = ui.add_sized([theme::DIALOG_NUMBER_WIDTH,theme::PRIMITIVE_BUTTON_HEIGHT],
                                    egui::DragValue::new(value).range(bounds.clone()).speed(if spinner {step as f64} else {0.1}).max_decimals(3));
                                if spinner && response.changed() {
                                    *value = quantize(*value,step).clamp(*bounds.start(),*bounds.end());
                                }
                            });
                        });
                    }
                    if spinner { ui.label(format!("{}: {:.3}",locale.text("Spinner increment"),step)); }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    accept = ui.add_enabled(draft.has_selection,egui::Button::new(locale.text("OK"))).clicked();
                    cancel = ui.button(locale.text("Cancel")).clicked();
                });
            });
        if accept {
            let command = NumericCommand { index:draft.index,mode:draft.mode,relative:draft.relative,
                values: if draft.relative { draft.offset } else { draft.absolute }, reference: draft.reference };
            self.cancel();
            Some(command)
        } else {
            if cancel || !open { self.cancel(); }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_round_trip_rejects_invalid() {
        let mut grid = GridSettings { angle: 22.5, ..Default::default() };
        grid.snaps[4] = true;
        let value = Record::new(grid,SnapTools { mode: 1, angle: true, ..Default::default() });
        assert_eq!(Record::decode(&value.encode()),Some(value));
        assert_eq!(value.grid().angle,22.5);
        assert!(value.grid().snaps[4]);
        assert!(Record::decode("2048,5000,10000,10,10000,10,7,4,2,0").is_none());
        assert!(Record::decode("1,0,10000,10,10000,10,7,4,2,0").is_none());
        assert!(Record::decode("1,5000,10000,10,10000,10,7,4,3,0").is_none());
    }
    #[test]
    fn rotated_grid_candidates_follow_the_reference_frame() {
        let area = Rect::from_min_size(Pos2::ZERO,Vec2::new(400.0,200.0));
        let frame = Frame::from_sample(Vec2::splat(0.5),90_f32.to_radians());
        let target = Pos2::new(162.0,118.0);
        let mut candidates = Vec::new();
        grid_candidates(&mut candidates,target,area,GridSettings::default(),(frame,10.0));
        assert_eq!(candidates.len(),1);
        assert!(candidates[0].0.distance(Pos2::new(160.0,120.0))<0.001);
        assert_eq!(candidates[0].1,"Grid Points");
    }
    #[test]
    fn nearest_respects_radius_and_axis() {
        let p = Pos2::new(10.0,10.0);
        let targets = [(Pos2::new(11.0,12.0),"Vertex"),(Pos2::new(13.0,10.0),"Edge")];
        assert_eq!(nearest(p,&targets,5.0,None),Some(targets[0]));
        assert_eq!(nearest(p,&targets,5.0,Some((p,Vec2::X))),Some(targets[1]));
        assert_eq!(nearest(p,&targets,0.5,None),None);
        assert_eq!(quantize(18.0,5.0),20.0);
        assert_eq!(quantize(-18.0,5.0),-20.0);
    }
}
