//! Isolated UI selection playground. No scene, geometry engine or real object mutations.
use crate::main_toolbar::SelectionTools;
use crate::viewport_precision::{self as precision, Record, TransformMode, NumericCommand};
use crate::viewport_reference::{Frame, Settings as References};
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

const AXES: [&str; 7] = ["X", "Y", "Z", "XY", "XZ", "YZ", "XYZ"];
const MAX_POINTS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    pub(crate) sample: bool,
    pub(crate) gizmo: bool,
    pub(crate) axis: usize,
}
impl Default for Settings {
    fn default() -> Self { Self { sample: false, gizmo: true, axis: 6 } }
}
impl Settings {
    pub(crate) fn encode(self) -> String { format!("{},{},{}", u8::from(self.sample), u8::from(self.gizmo), self.axis) }
    pub(crate) fn decode(value: &str) -> Option<Self> {
        let fields = value.split(',').map(str::parse::<usize>).collect::<Result<Vec<_>, _>>().ok()?;
        let [sample, gizmo, axis] = fields.as_slice() else { return None; };
        if *sample > 1 || *gizmo > 1 || *axis >= AXES.len() { return None; }
        Some(Self { sample: *sample == 1, gizmo: *gizmo == 1, axis: *axis })
    }
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, locale: Locale) {
        ui.checkbox(&mut self.sample, locale.text("Show Selection Sample"));
        ui.checkbox(&mut self.gizmo, locale.text("Show Transform Gizmo"));
        self.axis_ui(ui,locale);
    }

    /// Reuse the same persisted control in viewport configuration and the
    /// active real viewport's toolbar. No duplicate constraint state.
    pub(crate) fn axis_ui(&mut self,ui:&mut egui::Ui,locale:Locale) {
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text("Axis Constraint"));
            for (i,key) in AXES.iter().enumerate() {
                ui.selectable_value(&mut self.axis,i,locale.text(key));
            }
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Item {
    pub(crate) center: Vec2,
    pub(crate) angle: f32,
    pub(crate) scale: Vec2,
    pub(crate) category: usize,
    pub(crate) clone_kind: crate::viewport_operations::CloneKind,
}
impl Item {
    pub(crate) fn bounds(self, area: Rect) -> Rect {
        let points = self.points(area);
        points.iter().fold(Rect::NOTHING, |r,p| r.union(Rect::from_min_max(*p,*p)))
    }
    pub(crate) fn points(self, area: Rect) -> [Pos2;4] {
        let center = area.min + Vec2::new(area.width()*self.center.x,area.height()*self.center.y);
        let size = area.width().min(area.height()) * 0.095;
        let (sin,cos) = self.angle.sin_cos();
        [Vec2::new(-1.0,-1.0),Vec2::new(1.0,-1.0),Vec2::new(1.0,1.0),Vec2::new(-1.0,1.0)].map(|p| {
            let p = Vec2::new(p.x*self.scale.x,p.y*self.scale.y)*size;
            center+Vec2::new(p.x*cos-p.y*sin,p.x*sin+p.y*cos)
        })
    }
}

struct Gesture {
    start: Pos2,
    points: Vec<Pos2>,
    region: usize,
    transform: bool,
    original: Vec<Item>,
    selected: u64,
    visible: u64,
}

#[derive(Clone, PartialEq)]
struct ObjectSnapshot {
    items: Vec<Item>,
    selected: u64,
    objects: crate::sample_objects::Objects,
}

pub(crate) struct Sample {
    items: Vec<Item>,
    objects: crate::sample_objects::Objects,
    modifier_editor: crate::sample_modifiers::Editor,
    undo: Vec<ObjectSnapshot>,
    redo: Vec<ObjectSnapshot>,
    selected: u64,
    selection_locked: bool,
    gesture: Option<Gesture>,
    fence: Vec<Pos2>,
    fence_area: Option<Rect>,
    snap_marker: Option<(Pos2, &'static str)>,
}

impl Default for Sample {
    fn default() -> Self {
        let item = |x,y,category| Item { center: Vec2::new(x,y), angle: 0.0, scale: Vec2::splat(1.0), category, clone_kind: Default::default() };
        let mut objects=crate::sample_objects::Objects::default();
        objects.sync(3);
        Self { objects, modifier_editor: Default::default(), undo: Vec::new(), redo: Vec::new(), items: vec![item(0.25,0.36,1),item(0.70,0.38,1),item(0.47,0.72,2)], selected: 0, selection_locked: false, gesture: None, fence: Vec::new(), fence_area: None, snap_marker: None }
    }
}

// Convex rectangle/circle and polygon regions share one selection rule.
// Use actual rotated sample corners for containment, and segment intersections for crossing.
fn segment_intersects(a: Pos2,b: Pos2,c: Pos2,d: Pos2) -> bool {
    let cross = |a: Pos2,b: Pos2,c: Pos2| (b.x-a.x)*(c.y-a.y)-(b.y-a.y)*(c.x-a.x);
    let ab = Rect::from_two_pos(a,b);
    let cd = Rect::from_two_pos(c,d);
    ab.intersects(cd) && cross(a,b,c)*cross(a,b,d) <= 0.0 && cross(c,d,a)*cross(c,d,b) <= 0.0
}
fn inside_polygon(p: Pos2, polygon: &[Pos2]) -> bool {
    if polygon.len()<3 { return false; }
    let mut inside = false;
    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[(i+1)%polygon.len()];
        if (a.y>p.y)!=(b.y>p.y) && p.x<(b.x-a.x)*(p.y-a.y)/(b.y-a.y)+a.x { inside = !inside; }
    }
    inside
}
fn distance_to_segment(p: Pos2,a: Pos2,b: Pos2) -> f32 {
    let delta = b-a;
    if delta.length_sq() <= f32::EPSILON { return p.distance(a); }
    p.distance(a + delta*((p-a).dot(delta)/delta.length_sq()).clamp(0.0,1.0))
}
fn polygon_hit(points: &[Pos2], item: &[Pos2;4], crossing: bool) -> bool {
    if points.len()<3 { return false; }
    if !crossing { return item.iter().all(|p| inside_polygon(*p,points)) &&
        !(0..points.len()).any(|i| (0..4).any(|j| segment_intersects(points[i],points[(i+1)%points.len()],item[j],item[(j+1)%4]))); }
    item.iter().any(|p| inside_polygon(*p,points)) || points.iter().any(|p| inside_polygon(*p,item))
        || (0..points.len()).any(|i| (0..4).any(|j| segment_intersects(points[i],points[(i+1)%points.len()],item[j],item[(j+1)%4])))
}
fn region_hit(gesture: &Gesture, item: [Pos2;4], crossing: bool) -> bool {
    let end = *gesture.points.last().unwrap_or(&gesture.start);
    match gesture.region {
        0 => {
            let r = Rect::from_two_pos(gesture.start,end);
            polygon_hit(&[r.left_top(),r.right_top(),r.right_bottom(),r.left_bottom()],&item,crossing)
        }
        1 => {
            let r = gesture.start.distance(end);
            if crossing {
                inside_polygon(gesture.start,&item) || (0..4).any(|i| distance_to_segment(gesture.start,item[i],item[(i+1)%4]) <= r)
            } else { item.iter().all(|p| p.distance(gesture.start) <= r) }
        }
        4 => {
            let hit = |p: Pos2| gesture.points.windows(2).any(|pair| distance_to_segment(p,pair[0],pair[1]) <= theme::GIZMO_PREVIEW_HIT);
            if crossing { hit(item.iter().fold(Pos2::ZERO,|sum,p| sum+p.to_vec2()/4.0)) || item.iter().any(|p|hit(*p)) ||
                gesture.points.iter().any(|p|inside_polygon(*p,&item)) }
            else { item.iter().all(|p|hit(*p)) }
        }
        _ => polygon_hit(&gesture.points,&item,crossing),
    }
}
fn basis(tools: SelectionTools, angle: f32, reference: References, area: Rect) -> [Vec2;3] {
    if let Some(frame) = reference.coordinate_frame(tools.coordinates) {
        return [Vec2::X,Vec2::Y,-Vec2::new(0.7,0.7)].map(|axis|frame.screen_direction(area,axis));
    }
    // Illustrative 2D reference frames; not real world/parent/grid matrices.
    let rotation = match tools.coordinates { 4|5 => angle, 3 => -0.25, 6|7 => 0.35, 8 => 0.6, _ => 0.0 };
    let (sin,cos) = rotation.sin_cos();
    let axes = if tools.coordinates == 1 { [Vec2::X,Vec2::new(0.7,0.7),-Vec2::Y] }
        else { [Vec2::new(1.0,0.28),Vec2::new(-1.0,0.40),-Vec2::Y] };
    axes.map(|p| Vec2::new(p.x*cos-p.y*sin,p.x*sin+p.y*cos).normalized())
}
fn constrain(delta: Vec2, axis: usize, axes: [Vec2;3]) -> Vec2 {
    if axis<3 { axes[axis]*delta.dot(axes[axis]) } else { delta }
}
fn transform(items: &mut [Item], gesture: &Gesture, tools: SelectionTools, axis: usize, delta: Vec2, area: Rect, settings: (Record,References)) -> Option<(Pos2, &'static str)> {
    let (record,reference) = settings;
    let selected = gesture.selected;
    let first = selected.trailing_zeros() as usize;
    if first>=items.len() { return None; }
    let axes = basis(tools,gesture.original[first].angle,reference,area);
    let d = constrain(delta,axis,axes);
    let grid = record.grid();
    let snaps = record.tools();
    let mut motion = Vec2::new(d.x/area.width().max(1.0),d.y/area.height().max(1.0));
    let mut marker = None;
    if tools.mode_key() == "Move" && snaps.position {
        let origin = gesture.original[first].bounds(area).center();
        let target = origin + d;
        let mut candidates = Vec::new();
        let item = gesture.original[first];
        let auto = Frame::from_sample(item.center,if grid.world_space {0.0} else {item.angle});
        precision::grid_candidates(&mut candidates,target,area,grid,reference.sample_grid(grid.spacing,Some(auto)));
        // 2.5D/3D expose projected features as well as local grid targets.
        if snaps.mode != 0 {
            for (i,item) in gesture.original.iter().enumerate() {
                if selected & (1<<i) != 0 || gesture.visible & (1<<i)==0 { continue; }
                let corners = item.points(area);
                let center = item.bounds(area).center();
                for j in 0..4 {
                    let a = corners[j];
                    let b = corners[(j+1)%4];
                    if grid.snaps[2] { candidates.push((a,"Vertex")); }
                    if grid.snaps[5] { candidates.push((b,"Endpoint")); }
                    if grid.snaps[4] { candidates.push((a+(b-a)*0.5,"Midpoint")); }
                    if grid.snaps[3] || grid.snaps[9] {
                        let edge = b-a;
                        let t = ((target-a).dot(edge)/edge.length_sq().max(f32::EPSILON)).clamp(0.0,1.0);
                        candidates.push((a+edge*t,if grid.snaps[3] {"Edge"} else {"Perpendicular"}));
                    }
                }
                if grid.snaps[7] || grid.snaps[8] || grid.snaps[6] {
                    candidates.push((center,if grid.snaps[7] {"Center"} else if grid.snaps[8] {"Pivot"} else {"Face"}));
                }
            }
        }
        let constraint = if grid.axis_constraints && axis < 3 { Some((origin,axes[axis])) } else { None };
        // Reject points outside the allowed reference-position bounds instead of
        // showing a snap marker where the sample cannot actually move.
        let bounds = Rect::from_min_max(
            area.min+area.size()*0.08,area.max-area.size()*0.08);
        candidates.retain(|(point,_)| bounds.contains(*point));
        if let Some((point,key)) = precision::nearest(target,&candidates,grid.radius as f32,constraint) {
            let snapped = point-origin;
            motion = Vec2::new(snapped.x/area.width().max(1.0),snapped.y/area.height().max(1.0));
            marker = Some((point,key));
        }
    }
    let working = reference.working(tools.coordinates);
    let center = if working { reference.coordinate_frame(tools.coordinates).unwrap_or_default().origin() } else { match tools.center {
        2 => reference.coordinate_frame(tools.coordinates).map_or(Vec2::splat(0.5),Frame::origin),
        1 => gesture.original.iter().enumerate().filter(|(i,_)| selected & (1<<*i)!=0)
            .fold(Vec2::ZERO,|sum,(_,item)|sum+item.center)/selected.count_ones() as f32,
        _ => gesture.original[first].center,
    }};
    for (i,item) in items.iter_mut().enumerate() {
        if selected & (1<<i)==0 { continue; }
        *item = gesture.original[i];
        match tools.mode_key() {
            "Move" => item.center += motion,
            "Rotate" => {
                let raw = (d.x-d.y)*0.012;
                let radians = if snaps.angle { precision::quantize(raw.to_degrees(),grid.angle as f32).to_radians() } else { raw };
                item.angle = (item.angle+radians).rem_euclid(std::f32::consts::TAU);
                if working || tools.center!=0 {
                    let relative = item.center-center;
                    let (sin,cos) = radians.sin_cos();
                    item.center = center+Vec2::new(relative.x*cos-relative.y*sin,relative.x*sin+relative.y*cos);
                }
            }
            "Scale" => {
                let raw = ((d.x-d.y)*0.009).clamp(-1.4,1.4).exp();
                let factor = if snaps.percent { (1.0 + precision::quantize((raw-1.0)*100.0,grid.percent as f32)/100.0).clamp(0.25,4.0) } else { raw };
                let factors = match tools.scale {
                    1 if axis==2 || axis==5 => Vec2::new(1.0,factor),
                    1 if axis==0 || axis==1 => Vec2::new(factor,1.0),
                    2 => Vec2::new(factor,1.0/factor),
                    _ => Vec2::splat(factor),
                };
                item.scale = Vec2::new((item.scale.x*factors.x).clamp(0.25,3.0),(item.scale.y*factors.y).clamp(0.25,3.0));
                if working || tools.center!=0 {
                    let offset = item.center-center;
                    item.center = center+Vec2::new(offset.x*factors.x,offset.y*factors.y);
                }
            }
            _ => {}
        }
        item.center.x = item.center.x.clamp(0.08,0.92);
        item.center.y = item.center.y.clamp(0.08,0.92);
    }
    marker
}
fn gizmo_origin(items: &[Item], selected: u64, area: Rect, tools: SelectionTools, reference: References) -> Option<Pos2> {
    let first = selected.trailing_zeros() as usize;
    let item = items.get(first)?;
    if reference.working(tools.coordinates) { return reference.coordinate_frame(tools.coordinates).map(|frame|frame.point(area)); }
    Some(match tools.center {
        2 => reference.coordinate_frame(tools.coordinates).map_or(area.center(),|frame|frame.point(area)),
        1 => Pos2::ZERO + items.iter().enumerate().filter(|(i,_)|selected&(1<<*i)!=0)
            .fold(Vec2::ZERO,|sum,(_,item)|sum+item.bounds(area).center().to_vec2())/selected.count_ones() as f32,
        _ => item.bounds(area).center(),
    })
}
fn gizmo_handles(origin: Pos2, axes: [Vec2;3], length: f32) -> [Pos2;7] {
    [origin+axes[0]*length,origin+axes[1]*length,origin+axes[2]*length,
        origin+(axes[0]+axes[1])*length*0.48,
        origin+(axes[0]+axes[2])*length*0.48,
        origin+(axes[1]+axes[2])*length*0.48,origin]
}
// Return the closest handle or projected axis/ring, with endpoints taking priority.
fn gizmo_hit(p: Pos2, origin: Pos2, axes: [Vec2;3], length: f32, tools: SelectionTools) -> Option<usize> {
    let handles = gizmo_handles(origin, axes, length);
    if let Some((i,_)) = handles.iter().enumerate()
        .filter(|(_,handle)| p.distance(**handle) <= theme::GIZMO_PREVIEW_HIT)
        .min_by(|(_,a),(_,b)| p.distance(**a).total_cmp(&p.distance(**b))) {
        return Some(i);
    }
    let distance = |i: usize| {
        if tools.mode_key() == "Rotate" {
            let axis = axes[i];
            let normal = Vec2::new(-axis.y,axis.x);
            let point = |j: usize| {
                let angle = j as f32 * std::f32::consts::TAU / 48.0;
                origin + axis*angle.cos()*length + normal*angle.sin()*length*0.42
            };
            (0..48).map(|j| distance_to_segment(p,point(j),point(j+1))).fold(f32::INFINITY,f32::min)
        } else {
            distance_to_segment(p,origin,handles[i])
        }
    };
    (0..3).map(|i|(i,distance(i))).filter(|(_,d)| *d<=theme::GIZMO_PREVIEW_HIT)
        .min_by(|(_,a),(_,b)| a.total_cmp(b)).map(|(i,_)|i)
}
fn draw_gizmo(painter: &egui::Painter, origin: Pos2, axes: [Vec2;3], length: f32, tools: SelectionTools, axis: usize) {
    let handles = gizmo_handles(origin,axes,length);
    let colors = [theme::AXIS_X,theme::AXIS_YZ,theme::AXIS_Z];
    let stroke = |i: usize| Stroke::new(theme::SELECTION_SAMPLE_STROKE,if axis==i { theme::SELECTION_PREVIEW_HIGHLIGHT } else { colors[i] });
    for i in 0..3 {
        if tools.mode_key()=="Rotate" {
            let perpendicular = Vec2::new(-axes[i].y,axes[i].x);
            let points = (0..=48).map(|j| {
                let angle = j as f32*std::f32::consts::TAU/48.0;
                origin+axes[i]*angle.cos()*length+perpendicular*angle.sin()*length*0.42
            }).collect();
            painter.add(egui::Shape::line(points,stroke(i)));
        } else {
            painter.line_segment([origin,handles[i]],stroke(i));
            if tools.mode_key()=="Scale" {
                painter.rect_filled(Rect::from_center_size(handles[i],Vec2::splat(7.0)),0.0,stroke(i).color);
            } else {
                let normal = Vec2::new(-axes[i].y,axes[i].x);
                painter.add(egui::Shape::convex_polygon(vec![handles[i],handles[i]-axes[i]*8.0+normal*4.0,handles[i]-axes[i]*8.0-normal*4.0],stroke(i).color,Stroke::NONE));
            }
        }
        painter.text(handles[i]+axes[i]*8.0,egui::Align2::CENTER_CENTER,AXES[i],egui::FontId::proportional(theme::SMALL_TEXT_SIZE),stroke(i).color);
    }
    for (i,handle) in handles.iter().enumerate().skip(3) {
        painter.rect_stroke(Rect::from_center_size(*handle,Vec2::splat(8.0)),0.0,
            Stroke::new(theme::SELECTION_SAMPLE_STROKE,if i==axis { theme::SELECTION_PREVIEW_HIGHLIGHT } else { theme::TEXT }),egui::StrokeKind::Inside);
    }
}

pub(crate) struct Interaction {
    pub(crate) gizmo: (bool,i32),
    pub(crate) interactive: bool,
    pub(crate) index: usize,
    pub(crate) precision: Record,
    pub(crate) reference: References,
}

impl Sample {
    fn snapshot(&self) -> ObjectSnapshot {
        ObjectSnapshot { items:self.items.clone(), selected:self.selected, objects:self.objects.clone() }
    }
    fn record(&mut self, before:ObjectSnapshot) {
        if self.snapshot()==before {return;}
        if self.undo.len()>=32 {self.undo.remove(0);}
        self.undo.push(before);
        self.redo.clear();
    }
    fn restore(&mut self, snapshot:ObjectSnapshot) {
        self.items=snapshot.items;self.selected=snapshot.selected;self.objects=snapshot.objects;
    }
    pub(crate) fn selection_locked(&self) -> bool {
        self.selection_locked
    }

    pub(crate) fn toggle_selection_lock(&mut self) {
        self.cancel();
        if self.selection_locked || self.has_selection() {
            self.selection_locked = !self.selection_locked;
        }
    }

    pub(crate) fn management_enabled(&self,key:&str)->bool {
        if self.selection_locked && matches!(key, "Select By Name" | "Select by Name" | "Named Selection Sets" | "Edit Named Selection Sets") {
            return false;
        }
        match key {
            "Undo"=>!self.undo.is_empty(),
            "Redo"=>!self.redo.is_empty(),
            _=>self.objects.enabled(key,self.selected),
        }
    }
    pub(crate) fn management_action(&mut self,key:&str,filter:usize) {
        self.cancel();
        if key=="Undo" || key=="Redo" {
            let current=self.snapshot();
            let next=if key=="Undo" {self.undo.pop()}else{self.redo.pop()};
            if let Some(next)=next{
                if key=="Undo"{self.redo.push(current);}else{self.undo.push(current);}
                self.restore(next);
                self.selected &= self.allowed(filter);
            }
            return;
        }
        let before=self.snapshot();
        self.objects.immediate(key,self.selected);
        let allowed=self.allowed(filter);
        self.selected=self.objects.expand(self.selected,allowed);
        self.record(before);
    }
    pub(crate) fn management_draft(&mut self,key:&'static str,index:usize,name:String)->crate::sample_objects::Draft {
        self.cancel();
        crate::sample_objects::Draft::new(key,index,self.objects.clone(),self.selected,name)
    }
    pub(crate) fn show_management(&self,draft:&mut crate::sample_objects::Draft,ctx:&egui::Context,locale:Locale,filter:usize)->Option<bool>{
        draft.show(ctx,locale,&self.items,filter)
    }
    pub(crate) fn accept_management(&mut self,draft:crate::sample_objects::Draft,filter:usize){
        let before=self.snapshot();
        let (objects,selected)=draft.finish();
        self.objects=objects;
        let selected = if self.selection_locked { before.selected } else { selected };
        self.selected=self.objects.expand(selected,self.allowed(filter));
        // Pure selection changes are not entries in the object undo history.
        if self.objects!=before.objects {self.record(before);}
    }
    // Read-only measurements of existing projected sample coordinates.
    // Percentages are not world units or real geometry dimensions.
    fn sample_center_distance(&self) -> Option<f32> {
        if self.selected.count_ones() != 2 { return None; }
        let mut selected = self.items.iter().enumerate().filter(|(index, _)| self.selected & (1_u64 << index) != 0);
        let (_, first) = selected.next()?;
        let (_, second) = selected.next()?;
        Some((second.center - first.center).length() * 100.0)
    }

    pub(crate) fn measure_ui(&self, ui: &mut egui::Ui, locale: Locale) {
        ui.label(format!("{}: {}", locale.text("Selected Samples"), self.selected_count()));
        if let Some(item) = self.items.get(self.selected.trailing_zeros() as usize).filter(|_| self.selected_count() == 1) {
            ui.label(format!("{}: {:.2}% / {:.2}%", locale.text("Sample Center"), item.center.x * 100.0, item.center.y * 100.0));
            ui.label(format!("{}: {:.2}°", locale.text("Rotation"), item.angle.to_degrees()));
            ui.label(format!("{}: {:.2}% / {:.2}%", locale.text("Scale"), item.scale.x * 100.0, item.scale.y * 100.0));
        } else if let Some(distance) = self.sample_center_distance() {
            ui.label(format!("{}: {:.2}%", locale.text("Normalized Center Distance"), distance));
        } else {
            ui.weak(locale.text("Select one or two samples to measure."));
        }
    }

    pub(crate) fn hierarchy_summary(&self,ui:&mut egui::Ui,locale:Locale){
        self.objects.selection_summary(ui,locale,self.selected);
    }
    pub(crate) fn explorer_rows(&mut self,ui:&mut egui::Ui,locale:Locale,options:(&str,bool,[bool;7],usize), columns: &mut crate::scene_explorer::Columns){
        let before=self.snapshot();
        self.objects.row_ui(ui,locale,&self.items,&mut self.selected,options,columns);
        if self.selection_locked {
            self.selected = self.objects.expand(before.selected, self.allowed(options.3));
        }
        if self.objects!=before.objects {self.record(before);}
    }

    // Both ribbon and panel resolve the same target, including a pinned stack.
    fn prepare_ribbon_target(&mut self)->Option<usize>{
        let selection=self.items.get(self.selected.trailing_zeros() as usize).map(|_|self.selected.trailing_zeros() as usize);
        let Some(target)=self.modifier_editor.target(selection,self.items.len()) else{
            self.modifier_editor.clear_target();
            return None;
        };
        self.modifier_editor.prepare(target,&self.objects.nodes[target],self.items[target].clone_kind);
        Some(target)
    }

    pub(crate) fn ribbon_context(&mut self,editable:bool)->crate::ribbon::Context{
        let Some(target)=self.prepare_ribbon_target() else{return Default::default();};
        self.modifier_editor.ribbon_context(target,editable && self.objects.selectable(target))
    }

    pub(crate) fn ribbon_action(&mut self,key:&str,editable:bool)->bool{
        let Some(target)=self.prepare_ribbon_target() else{return false;};
        self.modifier_editor.ribbon_action(key,target,editable && self.objects.selectable(target))
    }

    pub(crate) fn modify_panel(&mut self,ui:&mut egui::Ui,locale:Locale,editable:bool){
        let selection=self.items.get(self.selected.trailing_zeros() as usize).map(|_|self.selected.trailing_zeros() as usize);
        let Some(target)=self.modifier_editor.target(selection,self.items.len()) else {
            self.modifier_editor.clear_target();
            ui.label(locale.text("No object selected"));
            ui.add_enabled(false,egui::Button::new(locale.text("Modifier List")));
            return;
        };
        let enabled=editable && self.objects.selectable(target);
        let candidates=self.compound_operands();
        if let Some(change)=self.modifier_editor.show(ui,locale,target,(&self.objects.nodes[target],&candidates),self.items[target].clone_kind,enabled){
            self.accept_modifier_change(change);
        }
    }

    fn accept_modifier_change(&mut self,change:crate::sample_modifiers::Change){
        if change.target>=self.items.len() || !self.objects.selectable(change.target){return;}
        self.cancel();
        let before=self.snapshot();
        self.objects.nodes[change.target].modifiers=change.stack;
        if change.unique{self.items[change.target].clone_kind=crate::viewport_operations::CloneKind::Copy;}
        self.record(before);
    }

    pub(crate) fn can_create_spline(&self)->bool{
        self.items.len()<crate::viewport_operations::MAX_ITEMS && self.objects.layer_accepts_copies()
    }

    pub(crate) fn create_spline(&mut self,spline:crate::sample_splines::Spline,filter:usize)->bool{
        if !self.can_create_spline(){return false;}
        self.cancel();
        let before=self.snapshot();
        let index=self.items.len();
        // Bounded marker placement; not a scene geometry operation.
        let center=Vec2::new(0.18+(index%5) as f32*0.16,0.18+((index/5)%5) as f32*0.16);
        self.items.push(Item{center,angle:0.0,scale:Vec2::splat(1.0),category:2,clone_kind:Default::default()});
        self.objects.sync(self.items.len());
        self.objects.nodes[index].modifiers=crate::sample_modifiers::Stack::from_spline(spline);
        if !self.selection_locked { self.selected=self.objects.expand(1_u64<<index,self.allowed(filter)); }
        self.record(before);
        true
    }

    pub(crate) fn create_primitive(&mut self,primitive:crate::create_panel::Primitive,filter:usize)->bool{
        if !self.can_create_spline() || !primitive.valid(){return false;}
        self.cancel();
        let before=self.snapshot();
        let index=self.items.len();
        let center=primitive.keyboard_center().unwrap_or_else(||Vec2::new(0.18+(index%5) as f32*0.16,0.18+((index/5)%5) as f32*0.16));
        self.items.push(Item{center,angle:0.0,scale:Vec2::splat(1.0),category:1,clone_kind:Default::default()});
        self.objects.sync(self.items.len());
        self.objects.nodes[index].modifiers=crate::sample_modifiers::Stack::from_primitive(primitive);
        if !self.selection_locked { self.selected=self.objects.expand(1_u64<<index,self.allowed(filter)); }
        self.record(before);
        true
    }

    pub(crate) fn compound_operands(&self)->Vec<crate::sample_compounds::Operand>{
        self.items.iter().enumerate().filter(|(i,item)|self.objects.selectable(*i) && matches!(item.category,1|2))
            .map(|(i,item)|crate::sample_compounds::Operand{slot:i,name:self.objects.nodes[i].name.clone(),category:item.category}).collect()
    }

    pub(crate) fn create_compound(&mut self,compound:crate::sample_compounds::Compound,filter:usize)->bool{
        if !self.can_create_spline() || !compound.matches_candidates(&self.compound_operands()){return false;}
        self.cancel();
        let before=self.snapshot();
        let index=self.items.len();
        let center=Vec2::new(0.18+(index%5) as f32*0.16,0.18+((index/5)%5) as f32*0.16);
        self.items.push(Item{center,angle:0.0,scale:Vec2::splat(1.0),category:1,clone_kind:Default::default()});
        self.objects.sync(self.items.len());
        self.objects.nodes[index].modifiers=crate::sample_modifiers::Stack::from_compound(compound);
        if !self.selection_locked { self.selected=self.objects.expand(1_u64<<index,self.allowed(filter)); }
        self.record(before);
        true
    }

    pub(crate) fn create_device(&mut self,device:crate::sample_lights_cameras::Device,filter:usize)->bool{
        if !self.can_create_spline() || !device.matches_candidates(&self.compound_operands()){return false;}
        self.cancel();
        let before=self.snapshot();
        let index=self.items.len();
        let center=Vec2::new(0.18+(index%5) as f32*0.16,0.18+((index/5)%5) as f32*0.16);
        let category=device.category();
        self.items.push(Item{center,angle:0.0,scale:Vec2::splat(1.0),category,clone_kind:Default::default()});
        self.objects.sync(self.items.len());
        self.objects.nodes[index].modifiers=crate::sample_modifiers::Stack::from_device(device);
        if !self.selection_locked { self.selected=self.objects.expand(1_u64<<index,self.allowed(filter)); }
        self.record(before);
        true
    }

    pub(crate) fn create_utility(&mut self,utility:crate::sample_utilities::Utility,filter:usize)->bool{
        if !self.can_create_spline() || !utility.matches_candidates(&self.compound_operands()){return false;}
        self.cancel();
        let before=self.snapshot();
        let index=self.items.len();
        let center=Vec2::new(0.18+(index%5) as f32*0.16,0.18+((index/5)%5) as f32*0.16);
        let category=utility.category();
        self.items.push(Item{center,angle:0.0,scale:Vec2::splat(1.0),category,clone_kind:Default::default()});
        self.objects.sync(self.items.len());
        self.objects.nodes[index].modifiers=crate::sample_modifiers::Stack::from_utility(utility);
        if !self.selection_locked { self.selected=self.objects.expand(1_u64<<index,self.allowed(filter)); }
        self.record(before);
        true
    }

    pub(crate) fn operation_source(&self) -> crate::viewport_operations::Source {
        crate::viewport_operations::Source { items: self.items.clone(), selected: self.selected,
            visible:self.objects.visible_mask(), colors:(0..self.items.len()).map(|i|self.objects.layer_color(i)).collect(),
            can_create:self.objects.layer_accepts_copies(), new_color:self.objects.layers.color(self.objects.layers.current),
            stacks:self.objects.nodes.iter().map(|n|n.modifiers.clone()).collect() }
    }

    pub(crate) fn has_selection(&self) -> bool { self.selected != 0 }

    pub(crate) fn selected_count(&self) -> u32 {
        self.selected.count_ones()
    }

    pub(crate) fn apply_operation(&mut self, source: crate::viewport_operations::Source) {
        self.cancel();
        if source.items.len() > crate::viewport_operations::MAX_ITEMS { return; }
        let before=self.snapshot();
        self.items = source.items;
        let previous_count=self.objects.nodes.len();
        self.objects.sync(self.items.len());
        for (i,node) in self.objects.nodes.iter_mut().enumerate().skip(previous_count){
            if let Some(stack)=source.stacks.get(i){node.modifiers=stack.clone();}
        }
        let selected = if self.selection_locked { before.selected } else { source.selected };
        self.selected = self.objects.expand(selected,self.allowed(0));
        self.record(before);
    }

    pub(crate) fn selected_frame(&self) -> Option<Frame> {
        let item = self.items.get(self.selected.trailing_zeros() as usize)?;
        Some(Frame::from_sample(item.center,item.angle))
    }
    pub(crate) fn numeric_values(&self, mode: TransformMode, reference: Option<Frame>) -> Option<[f32;3]> {
        let item = self.items.get(self.selected.trailing_zeros() as usize)?;
        let pos = reference.map_or(item.center,|frame|frame.to_local(item.center));
        let angle = item.angle-reference.map_or(0.0,Frame::radians);
        Some(match mode {
            TransformMode::Move => [pos.x*100.0,pos.y*100.0,0.0],
            TransformMode::Rotate => [0.0,0.0,angle.to_degrees().rem_euclid(360.0)],
            TransformMode::Scale => [item.scale.x*100.0,item.scale.y*100.0,100.0],
        })
    }

    pub(crate) fn apply_numeric(&mut self, command: NumericCommand) {
        self.cancel();
        if !command.values.iter().all(|v| v.is_finite()) { return; }
        let before=self.snapshot();
        let [x,y,z] = command.values;
        for (i,item) in self.items.iter_mut().enumerate() {
            if self.selected & (1<<i) == 0 { continue; }
            match command.mode {
                TransformMode::Move => {
                    let value = Vec2::new(x,y)/100.0;
                    item.center = match (command.reference,command.relative) {
                        (Some(frame),true)=>item.center+frame.rotate(value),
                        (Some(frame),false)=>frame.to_sample(value),
                        (None,true)=>item.center+value,
                        (None,false)=>value,
                    };
                    item.center.x = item.center.x.clamp(0.08,0.92);
                    item.center.y = item.center.y.clamp(0.08,0.92);
                }
                TransformMode::Rotate => {
                    item.angle = (if command.relative { item.angle+z.to_radians() } else { z.to_radians()+command.reference.map_or(0.0,Frame::radians) }).rem_euclid(std::f32::consts::TAU);
                }
                TransformMode::Scale => {
                    let value = Vec2::new(x,y)/100.0;
                    item.scale = if command.relative { item.scale+value } else { value };
                    item.scale.x = item.scale.x.clamp(0.25,3.0);
                    item.scale.y = item.scale.y.clamp(0.25,3.0);
                }
            }
        }
        self.record(before);
    }

    pub(crate) fn cancel(&mut self) {
        self.snap_marker = None;
        self.fence.clear();
        self.fence_area = None;
        if let Some(gesture) = self.gesture.take() {
            if gesture.transform { self.items = gesture.original; }
        }
    }
    fn allowed(&self, filter: usize) -> u64 {
        self.objects.allowed(&self.items,filter)
    }
    pub(crate) fn select_action(&mut self, action: &str, filter: usize) {
        let allowed = self.allowed(filter);
        if self.selection_locked { return; }
        let mask = match action { "Select All" => allowed, "Select Invert" => !self.selected & allowed, _ => 0 };
        self.selected = self.objects.expand(mask,allowed);
    }

    // One bounded, non-scene playground per viewport. Navigation always wins.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, viewport: Rect, locale: Locale, settings: &mut Settings,
        tools: SelectionTools, interaction: Interaction) -> bool {
        let Interaction { gizmo: gizmo_preferences, interactive, index, precision, reference } = interaction;
        let width = (viewport.width()*0.72).min(theme::SELECTION_SAMPLE_MAX);
        let height = (viewport.height()*0.66).min(theme::SELECTION_SAMPLE_MAX*0.72);
        if width<theme::SELECTION_SAMPLE_MIN || height<theme::SELECTION_SAMPLE_MIN*0.65 { self.cancel(); return false; }
        let panel = Rect::from_center_size(viewport.center(),Vec2::new(width,height));
        let area = Rect::from_min_max(panel.min+Vec2::new(8.0,24.0),panel.max-Vec2::new(8.0,24.0));
        let painter = ui.painter_at(panel);
        let response = ui.interact(area,ui.id().with(("selection_sample",index)),if interactive { egui::Sense::click_and_drag() } else { egui::Sense::hover() });
        let allowed = self.allowed(tools.filter);
        self.selected = self.objects.expand(self.selected,allowed);
        let mode = tools.mode_key();
        let transforming = matches!(mode,"Move"|"Rotate"|"Scale");
        let gizmo = transforming && settings.gizmo && gizmo_preferences.0;
        let length = theme::GIZMO_PREVIEW_LENGTH * (gizmo_preferences.1 as f32/100.0).clamp(0.25,2.0);
        let first = self.selected.trailing_zeros() as usize;
        let axes = basis(tools,self.items.get(first).map_or(0.0,|item|item.angle),reference,area);
        let origin = gizmo_origin(&self.items,self.selected,area,tools,reference);
        let hit_handle = |p: Pos2| {
            if !gizmo { return None; }
            gizmo_hit(p,origin?,axes,length,tools)
        };
        let items = self.items.clone();
        let hit_item = |p: Pos2| items.iter().enumerate().rev().find(|(i,item)|allowed&(1<<*i)!=0 && inside_polygon(p,&item.points(area))).map(|(i,_)|i);
        let fence_mode = tools.mode_key() == "Region" && tools.region == 2;
        if !interactive { self.cancel(); }
        if !fence_mode || self.fence_area != Some(area) {
            self.fence.clear();
            self.fence_area = Some(area);
        }
        let mut activated = false;
        if interactive && response.clicked_by(egui::PointerButton::Primary) {
            if let Some(p) = response.interact_pointer_pos() {
                if self.selection_locked {
                    if let Some(axis) = hit_handle(p) { settings.axis = axis; }
                } else if fence_mode {
                    // Click successive vertices, then double-click (or click the first
                    // vertex again) to close the polygon. Escape discards the draft.
                    let closes = self.fence.len() >= 3 && (response.double_clicked()
                        || self.fence.first().is_some_and(|first| first.distance(p) <= theme::GIZMO_PREVIEW_HIT));
                    if closes {
                        if !self.fence.first().is_some_and(|first| first.distance(p) <= theme::GIZMO_PREVIEW_HIT)
                            && !self.fence.last().is_some_and(|last| last.distance(p) <= 1.0) && self.fence.len() < MAX_POINTS {
                            self.fence.push(p);
                        }
                        self.selected = self.items.iter().enumerate().fold(0, |mask,(i,item)| {
                            if allowed & (1<<i) != 0 && polygon_hit(&self.fence,&item.points(area),tools.crossing) { mask|(1<<i) } else { mask }
                        });
                        self.selected=self.objects.expand(self.selected,allowed);
                        self.fence.clear();
                    } else if self.fence.len() < MAX_POINTS && !self.fence.last().is_some_and(|last| last.distance(p) <= 1.0) {
                        self.fence.push(p);
                    }
                } else if let Some(axis) = hit_handle(p) { settings.axis = axis; }
                else if let Some(i) = hit_item(p) {
                    let group=self.objects.expand(1<<i,allowed);
                    if ui.input(|input|input.modifiers.ctrl || input.modifiers.command) { self.selected ^= group; }
                    else { self.selected = group; }
                } else { self.selected = 0; }
                activated = true;
            }
        }
        if interactive && response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(p) = response.interact_pointer_pos() {
                self.fence.clear();
                let start = p-ui.input(|input|input.pointer.delta());
                let handle = hit_handle(start);
                if let Some(axis) = handle { settings.axis = axis; }
                let transform = gizmo && handle.is_some() && self.selected!=0;
                if transform || !self.selection_locked {
                    self.gesture = Some(Gesture { start, points: vec![start], region: tools.region, transform, original: self.items.clone(), selected: self.selected, visible:self.objects.visible_mask() });
                }
                activated = true;
            }
        }
        if interactive && response.dragged_by(egui::PointerButton::Primary) {
            if let (Some(gesture),Some(p)) = (&mut self.gesture,response.interact_pointer_pos()) {
                let p = Pos2::new(p.x.clamp(area.left(),area.right()),p.y.clamp(area.top(),area.bottom()));
                if gesture.transform { self.snap_marker = transform(&mut self.items,gesture,tools,settings.axis,p-gesture.start,area,(precision,reference)); }
                else if gesture.points.len()<MAX_POINTS { gesture.points.push(p); }
                else if let Some(last) = gesture.points.last_mut() { *last = p; }
            }
        }
        if interactive && response.drag_stopped_by(egui::PointerButton::Primary) {
            self.snap_marker = None;
            if let Some(mut gesture) = self.gesture.take() {
                if !gesture.transform {
                    if let Some(p) = ui.input(|input|input.pointer.latest_pos()) { gesture.points.push(Pos2::new(p.x.clamp(area.left(),area.right()),p.y.clamp(area.top(),area.bottom()))); }
                    let mut selected = 0;
                    for (i,item) in self.items.iter().enumerate() {
                        if allowed&(1<<i)!=0 && region_hit(&gesture,item.points(area),tools.crossing) { selected |= 1<<i; }
                    }
                    self.selected = self.objects.expand(selected,allowed);
                } else {
                    let before=ObjectSnapshot {items:gesture.original,selected:gesture.selected,objects:self.objects.clone()};
                    self.record(before);
                }
            }
        }
        painter.rect_filled(panel,0.0,theme::VIEW_PERSPECTIVE);
        painter.rect_stroke(panel,0.0,Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::SEPARATOR),egui::StrokeKind::Inside);
        painter.text(panel.center_top()+Vec2::new(0.0,10.0),egui::Align2::CENTER_CENTER,locale.text("Selection Sample — No Scene Objects"),
            egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::TEXT);
        let grid = precision.grid();
        let items = self.gesture.as_ref().map_or(&self.items,|gesture|&gesture.original);
        let selected = items.get(self.selected.trailing_zeros() as usize).map(|item| Frame::from_sample(item.center,if grid.world_space {0.0} else {item.angle}));
        precision::paint_grid(&painter,area,precision,reference.sample_grid(grid.spacing,selected));
        let hover = if interactive { response.hover_pos() } else { None };
        for (i,item) in self.items.iter().enumerate() {
            if !self.objects.shown(i){continue;}
            let points = item.points(area);
            let selected = self.selected&(1<<i)!=0;
            let hot = allowed&(1<<i)!=0 && hover.is_some_and(|p|inside_polygon(p,&points));
            let color = self.objects.layer_color(i).unwrap_or(match item.category{
                2=>theme::STYLE_WARM,3=>theme::SELECTION_PREVIEW_HIGHLIGHT,4=>theme::STYLE_WIRE,_=>theme::STYLE_BLUE,
            });
            let edge = if selected || hot { theme::SELECTION_PREVIEW_HIGHLIGHT } else { theme::STYLE_WIRE };
            let fill = if allowed&(1<<i)!=0 { color.gamma_multiply(0.75) } else { color.gamma_multiply(0.30) };
            painter.add(egui::Shape::convex_polygon(points.to_vec(),fill,Stroke::new(theme::SELECTION_SAMPLE_STROKE,edge)));
            painter.text(item.bounds(area).center(),egui::Align2::CENTER_CENTER,self.objects.nodes[i].name.as_str(),
                egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::TEXT);
            // Keep the existing selectable quadrilateral; distinguish the new
            // device markers with small original line symbols.
            if matches!(item.category,3|4){
                let bounds=item.bounds(area);
                let center=bounds.center_top()+Vec2::new(0.0,bounds.height()*0.22);
                let radius=(bounds.width().min(bounds.height())*0.12).min(theme::TOPOLOGY_HIT_RADIUS);
                let stroke=Stroke::new(theme::SELECTION_SAMPLE_STROKE,edge);
                if item.category==3{
                    painter.circle_stroke(center,radius,stroke);
                    for i in 0..4{
                        let angle=i as f32*std::f32::consts::FRAC_PI_2;
                        let dir=Vec2::new(angle.cos(),angle.sin());
                        painter.line_segment([center+dir*radius,center+dir*radius*1.6],stroke);
                    }
                }else{
                    painter.rect_stroke(Rect::from_center_size(center,Vec2::new(radius*2.0,radius*1.4)),0.0,stroke,egui::StrokeKind::Inside);
                    painter.line_segment([center+Vec2::new(radius,0.0),center+Vec2::new(radius*1.6,-radius*0.7)],stroke);
                    painter.line_segment([center+Vec2::new(radius,0.0),center+Vec2::new(radius*1.6,radius*0.7)],stroke);
                }
            }
            if matches!(item.category,5..=7){
                let bounds=item.bounds(area);
                let center=bounds.center_top()+Vec2::new(0.0,bounds.height()*0.22);
                let radius=(bounds.width().min(bounds.height())*0.12).min(theme::TOPOLOGY_HIT_RADIUS);
                let stroke=Stroke::new(theme::SELECTION_SAMPLE_STROKE,edge);
                match item.category{
                    5=>{
                        painter.line_segment([center-Vec2::new(radius,0.0),center+Vec2::new(radius,0.0)],stroke);
                        painter.line_segment([center-Vec2::new(0.0,radius),center+Vec2::new(0.0,radius)],stroke);
                    }
                    6=>{
                        painter.add(egui::Shape::line(vec![center+Vec2::new(-radius,0.0),center+Vec2::new(-radius*0.5,-radius*0.5),center,center+Vec2::new(radius*0.5,radius*0.5),center+Vec2::new(radius,0.0)],stroke));
                    }
                    _=>{
                        painter.add(egui::Shape::closed_line(vec![center+Vec2::new(-radius,0.0),center+Vec2::new(0.0,-radius*0.5),center+Vec2::new(radius,0.0),center+Vec2::new(0.0,radius*0.5)],stroke));
                    }
                }
            }
        }
        if gizmo {
            if let Some(origin) = gizmo_origin(&self.items,self.selected,area,tools,reference) {
                let first = self.selected.trailing_zeros() as usize;
                draw_gizmo(&painter,origin,basis(tools,self.items[first].angle,reference,area),length,tools,settings.axis);
            }
        }
        if let Some(gesture) = &self.gesture {
            if !gesture.transform {
                let stroke = Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::SELECTION_PREVIEW_HIGHLIGHT);
                let end = *gesture.points.last().unwrap_or(&gesture.start);
                match gesture.region {
                    0 => { let r=Rect::from_two_pos(gesture.start,end); painter.rect_filled(r,0.0,theme::SELECTION_PREVIEW_FILL); painter.rect_stroke(r,0.0,stroke,egui::StrokeKind::Inside); }
                    1 => { painter.circle(gesture.start,gesture.start.distance(end),theme::SELECTION_PREVIEW_FILL,stroke); }
                    4 => { painter.add(egui::Shape::line(gesture.points.clone(),Stroke::new(theme::GIZMO_PREVIEW_HIT*2.0,theme::SELECTION_PREVIEW_FILL))); }
                    _ => { painter.add(egui::Shape::closed_line(gesture.points.clone(),stroke)); }
                }
            }
        }
        if !self.fence.is_empty() {
            let stroke = Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::SELECTION_PREVIEW_HIGHLIGHT);
            let mut points = self.fence.clone();
            if let Some(p) = hover { points.push(p); }
            if points.len()>=2 { painter.add(egui::Shape::line(points,stroke)); }
            for p in &self.fence { painter.circle_filled(*p,3.0,theme::SELECTION_PREVIEW_HIGHLIGHT); }
        }
        if let Some((point,key)) = self.snap_marker {
            let radius = theme::SNAP_PREVIEW_MARKER;
            let stroke = Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::SELECTION_PREVIEW_HIGHLIGHT);
            painter.rect_stroke(Rect::from_center_size(point,Vec2::splat(radius*2.0)),0.0,stroke,egui::StrokeKind::Inside);
            painter.line_segment([point-Vec2::new(radius,0.0),point+Vec2::new(radius,0.0)],stroke);
            painter.line_segment([point-Vec2::new(0.0,radius),point+Vec2::new(0.0,radius)],stroke);
            painter.text(point+Vec2::new(radius,-radius),egui::Align2::LEFT_BOTTOM,locale.text(key),egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::SELECTION_PREVIEW_HIGHLIGHT);
        }
        reference.paint_pivot(&painter,area,locale);
        let info = if interactive && fence_mode && !self.fence.is_empty() { locale.text("Click to add vertices; double-click to close").to_owned() }
            else if interactive { format!("{}: {}/{} · {} · {}",locale.text("Selected Samples"),self.selected.count_ones(),self.items.len(),locale.text(if tools.crossing {"Crossing"} else {"Window"}),AXES[settings.axis]) }
            else { locale.text("Navigation takes priority").to_owned() };
        painter.text(panel.center_bottom()-Vec2::new(0.0,10.0),egui::Align2::CENTER_CENTER,info,egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::TEXT);
        activated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_and_crossing_differ() {
        let item = [Pos2::new(2.0,2.0),Pos2::new(8.0,2.0),Pos2::new(8.0,8.0),Pos2::new(2.0,8.0)];
        let region = [Pos2::ZERO,Pos2::new(5.0,0.0),Pos2::new(5.0,5.0),Pos2::new(0.0,5.0)];
        assert!(polygon_hit(&region,&item,true));
        assert!(!polygon_hit(&region,&item,false));
        let region = [Pos2::ZERO,Pos2::new(10.0,0.0),Pos2::new(10.0,10.0),Pos2::new(0.0,10.0)];
        assert!(polygon_hit(&region,&item,false));
    }
    #[test]
    fn ring_and_axis_hits_are_available() {
        let origin = Pos2::ZERO;
        let axes = [Vec2::new(1.0,0.0),Vec2::new(0.0,1.0),Vec2::new(-0.7,-0.7).normalized()];
        let length = 50.0;
        let rotate = SelectionTools { mode: 3, ..Default::default() };
        let move_tool = SelectionTools { mode: 2, ..Default::default() };
        assert_eq!(gizmo_hit(Pos2::new(50.0,0.0),origin,axes,length,rotate),Some(0));
        assert_eq!(gizmo_hit(Pos2::new(39.0,0.0),origin,axes,length,move_tool),Some(0));
        assert!(gizmo_hit(Pos2::new(500.0,500.0),origin,axes,length,rotate).is_none());
    }
    #[test]
    fn numeric_absolute_and_relative_values_are_bounded() {
        let mut sample = Sample::default();
        sample.select_action("Select All",1);
        sample.apply_numeric(NumericCommand { index: 0, mode: TransformMode::Move, relative: false, values: [50.0,60.0,0.0], reference: None });
        let values = sample.numeric_values(TransformMode::Move,None).unwrap();
        assert!((values[0]-50.0).abs()<0.001 && (values[1]-60.0).abs()<0.001);
        sample.apply_numeric(NumericCommand { index: 0, mode: TransformMode::Move, relative: true, values: [10.0,0.0,0.0], reference: None });
        assert!((sample.numeric_values(TransformMode::Move,None).unwrap()[0]-60.0).abs()<0.001);
        sample.apply_numeric(NumericCommand { index: 0, mode: TransformMode::Scale, relative: false, values: [500.0,1.0,100.0], reference: None });
        assert_eq!(sample.numeric_values(TransformMode::Scale,None),Some([300.0,25.0,100.0]));
        assert_eq!(sample.items[2].scale,Vec2::splat(1.0));
    }

    #[test]
    fn numeric_move_uses_the_captured_reference_frame() {
        let mut sample = Sample { selected: 1, ..Default::default() };
        let frame = Frame::from_sample(Vec2::splat(0.5),90_f32.to_radians());
        sample.apply_numeric(NumericCommand { index:0,mode:TransformMode::Move,relative:false,values:[10.0,0.0,0.0],reference:Some(frame) });
        let values = sample.numeric_values(TransformMode::Move,None).unwrap();
        assert!((values[0]-50.0).abs()<0.001 && (values[1]-60.0).abs()<0.001);
        let local = sample.numeric_values(TransformMode::Move,Some(frame)).unwrap();
        assert!((local[0]-10.0).abs()<0.001 && local[1].abs()<0.001);
    }

    #[test]
    fn copied_samples_participate_in_selection_and_numeric_transforms() {
        let mut sample = Sample::default();
        let mut source=sample.operation_source();
        for _ in 3..crate::viewport_operations::MAX_ITEMS { source.items.push(source.items[0]); }
        source.selected=1_u64<<31;
        sample.apply_operation(source);
        assert!(sample.has_selection());
        sample.apply_numeric(NumericCommand { index:0,mode:TransformMode::Move,relative:false,values:[60.0,60.0,0.0],reference:None });
        assert!((sample.items[31].center.x-0.6).abs()<0.001);
        assert!((sample.items[0].center.x-0.25).abs()<0.001);
        sample.select_action("Select All",0);
        assert_eq!(sample.selected.count_ones(),32);
        sample.select_action("Select Invert",0);
        assert!(!sample.has_selection());
    }

    #[test]
    fn utility_creation_respects_categories_and_history(){
        let mut sample=Sample::default();
        for (key,category) in [("Dummy",5),("Wind",6),("Bones",7)]{
            assert!(sample.create_utility(crate::sample_utilities::Utility::example(key),category));
            assert_eq!(sample.items.last().unwrap().category,category);
            assert_eq!(sample.selected,1_u64<<(sample.items.len()-1));
        }
        let stack=sample.objects.nodes[5].modifiers.clone();
        sample.management_action("Undo",0);
        assert_eq!(sample.items.len(),5);
        sample.management_action("Redo",0);
        assert_eq!(sample.objects.nodes[5].modifiers,stack);
    }

    #[test]
    fn device_creation_respects_categories_and_history(){
        let mut sample=Sample::default();
        assert!(sample.create_device(crate::sample_lights_cameras::Device::example("Target Spot"),3));
        assert_eq!(sample.items[3].category,3);
        assert_eq!(sample.selected,8);
        assert!(sample.create_device(crate::sample_lights_cameras::Device::example("Physical Camera"),3));
        assert_eq!(sample.items[4].category,4);
        assert_eq!(sample.selected,0);
        let stack=sample.objects.nodes[4].modifiers.clone();
        sample.management_action("Undo",0);
        assert_eq!(sample.items.len(),4);
        sample.management_action("Redo",0);
        assert_eq!(sample.objects.nodes[4].modifiers,stack);
    }

    #[test]
    fn compound_creation_preserves_operands_and_history(){
        let mut sample=Sample::default();
        let original=sample.objects.clone();
        let candidates=sample.compound_operands();
        assert_eq!(candidates.len(),3);
        assert!(sample.create_compound(crate::sample_compounds::Compound::example(),0));
        assert_eq!(sample.items.len(),4);
        assert_eq!(&sample.objects.nodes[..3],&original.nodes[..]);
        let stack=sample.objects.nodes[3].modifiers.clone();
        sample.management_action("Undo",0);
        assert_eq!(sample.items.len(),3);
        assert_eq!(sample.objects,original);
        sample.management_action("Redo",0);
        assert_eq!(sample.objects.nodes[3].modifiers,stack);
    }

    #[test]
    fn sample_measurement_is_read_only_and_requires_two_centers() {
        let mut sample = Sample {
            selected: 0,
            items: vec![
                Item {
                    center: Vec2::new(0.1, 0.2),
                    angle: 0.0,
                    scale: Vec2::splat(1.0),
                    category: 1,
                    clone_kind: crate::viewport_operations::CloneKind::Copy,
                },
                Item {
                    center: Vec2::new(0.4, 0.6),
                    angle: 0.0,
                    scale: Vec2::splat(1.0),
                    category: 1,
                    clone_kind: crate::viewport_operations::CloneKind::Copy,
                },
            ],
            ..Default::default()
        };
        sample.objects.sync(sample.items.len());
        assert!(sample.sample_center_distance().is_none());
        sample.selected = 3;
        let before = sample.snapshot();
        assert!((sample.sample_center_distance().unwrap() - 50.0).abs() < 0.001);
        assert!(sample.snapshot() == before);
        sample.selected = 1;
        assert!(sample.sample_center_distance().is_none());
    }

    #[test]
    fn primitive_creation_participates_in_sample_history(){
        let mut sample=Sample::default();
        assert!(sample.create_primitive(crate::create_panel::Primitive::example(),0));
        assert_eq!(sample.items.len(),4);
        assert_eq!(sample.items[3].category,1);
        assert_eq!(sample.selected,8);
        let stack=sample.objects.nodes[3].modifiers.clone();
        assert_ne!(stack,Default::default());
        sample.management_action("Undo",0);
        assert_eq!(sample.items.len(),3);
        sample.management_action("Redo",0);
        assert_eq!(sample.objects.nodes[3].modifiers,stack);
    }

    #[test]
    fn spline_creation_participates_in_sample_history(){
        let mut sample=Sample::default();
        assert!(sample.create_spline(Default::default(),0));
        assert_eq!(sample.items.len(),4);
        assert_eq!(sample.items[3].category,2);
        assert_eq!(sample.selected,8);
        assert_ne!(sample.objects.nodes[3].modifiers,Default::default());
        sample.management_action("Undo",0);
        assert_eq!(sample.items.len(),3);
        sample.management_action("Redo",0);
        assert_eq!(sample.items.len(),4);
        assert_ne!(sample.objects.nodes[3].modifiers,Default::default());
    }
    #[test]
    fn modifier_changes_and_unique_label_are_undoable(){
        let mut sample=Sample::default();
        sample.items[0].clone_kind=crate::viewport_operations::CloneKind::Instance;
        let stack=crate::sample_modifiers::Stack::example();
        sample.accept_modifier_change(crate::sample_modifiers::Change{target:0,stack:stack.clone(),unique:true});
        assert_eq!(sample.objects.nodes[0].modifiers,stack);
        assert_eq!(sample.items[0].clone_kind,crate::viewport_operations::CloneKind::Copy);
        sample.management_action("Undo",0);
        assert_eq!(sample.items[0].clone_kind,crate::viewport_operations::CloneKind::Instance);
        assert_eq!(sample.objects.nodes[0].modifiers,Default::default());
        sample.management_action("Redo",0);
        assert_eq!(sample.items[0].clone_kind,crate::viewport_operations::CloneKind::Copy);
        assert_eq!(sample.objects.nodes[0].modifiers,stack);
    }

    #[test]
    fn layer_metadata_and_new_copies_are_undoable(){
        let mut sample=Sample::default();
        let before=sample.snapshot();
        let layer=sample.objects.layers.create("Copies").unwrap();
        sample.record(before);
        let mut source=sample.operation_source();
        source.items.push(source.items[0]);source.selected=8;
        sample.apply_operation(source);
        assert_eq!(sample.objects.nodes[3].layer,layer);
        sample.management_action("Undo",0);
        assert_eq!(sample.objects.nodes.len(),3);
        sample.management_action("Undo",0);
        assert!(sample.objects.layers.get(layer).is_none());
        sample.management_action("Redo",0);
        sample.management_action("Redo",0);
        assert_eq!(sample.objects.nodes[3].layer,layer);
    }

    #[test]
    fn selection_lock_blocks_direct_selection_actions() {
        let mut sample = Sample::default();
        sample.select_action("Select All", 0);
        let selected = sample.selected;
        sample.toggle_selection_lock();
        assert!(sample.selection_locked());
        sample.select_action("Select None", 0);
        assert_eq!(sample.selected, selected);
        assert!(!sample.management_enabled("Select By Name"));
        sample.toggle_selection_lock();
        sample.select_action("Select None", 0);
        assert_eq!(sample.selected, 0);
    }

    #[test]
    fn management_undo_redo_and_copy_metadata(){
        let mut sample=Sample::default();
        sample.select_action("Select All",0);
        sample.management_action("Hide Selection",0);
        assert!(!sample.has_selection());
        sample.management_action("Undo",0);
        assert_eq!(sample.selected.count_ones(),3);
        sample.management_action("Redo",0);
        assert!(!sample.has_selection());
        sample.management_action("Undo",0);
        let mut source=sample.operation_source();
        source.items.push(source.items[0]);source.selected=8;
        sample.apply_operation(source);
        assert_eq!(sample.objects.nodes.len(),4);
        sample.management_action("Undo",0);
        assert_eq!(sample.objects.nodes.len(),3);
        sample.management_action("Redo",0);
        assert_eq!(sample.objects.nodes.len(),4);
    }

    #[test]
    fn selection_settings_and_axis_constraints() {
        let s = Settings { sample: true, axis: 2, ..Default::default() };
        assert_eq!(Settings::decode(&s.encode()),Some(s));
        assert!(Settings::decode("1,1,9").is_none());
        let delta = Vec2::new(10.0,20.0);
        assert_eq!(constrain(delta,0,[Vec2::X,Vec2::Y,-Vec2::Y]),Vec2::new(10.0,0.0));
        let mut sample = Sample::default();
        sample.select_action("Select All",1);
        assert_eq!(sample.selected.count_ones(),2);
        sample.select_action("Select Invert",1);
        assert_eq!(sample.selected,0);
    }
}
