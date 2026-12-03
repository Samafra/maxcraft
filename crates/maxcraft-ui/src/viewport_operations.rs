//! Transactional tools for the isolated selection playground.
//! No scene nodes or shared geometry are created. A draft always evaluates
//! from the same immutable snapshot, so preview never accumulates mutations.
use crate::viewport_reference::Frame;
use crate::viewport_selection::Item;
use crate::settings_dialogs::integer;
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

pub(crate) const MAX_ITEMS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CloneKind {
    #[default]
    Copy,
    Instance,
    Reference,
}
impl CloneKind {
    fn from_id(id: i32) -> Option<Self> {
        match id { 0=>Some(Self::Copy),1=>Some(Self::Instance),2=>Some(Self::Reference),_=>None }
    }
    fn label(self) -> &'static str {
        match self { Self::Copy=>"Copy",Self::Instance=>"Instance",Self::Reference=>"Reference" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool { Align, QuickAlign, Mirror, Array, Clone, Spacing }
impl Tool {
    pub(crate) fn for_action(action: &str) -> Option<Self> {
        match action {
            "Align"=>Some(Self::Align),"Quick Align"=>Some(Self::QuickAlign),
            "Mirror"=>Some(Self::Mirror),"Array"=>Some(Self::Array),
            "Clone"|"Clone Options"=>Some(Self::Clone),"Spacing Tool"=>Some(Self::Spacing),_=>None,
        }
    }
    fn title(self) -> &'static str {
        match self { Self::Align=>"Align",Self::QuickAlign=>"Quick Align",Self::Mirror=>"Mirror",
            Self::Array=>"Array",Self::Clone=>"Clone Options",Self::Spacing=>"Spacing Tool" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    align_axes: u8,
    source_anchor: usize,
    target_anchor: usize,
    align_angle: bool,
    align_scale: bool,
    mirror_axis: usize,
    mirror_offset: i32,
    mirror_clone: bool,
    kind: CloneKind,
    clone_count: i32,
    clone_x: i32,
    clone_y: i32,
    dimensions: usize,
    counts: [i32;3],
    steps: [i32;3],
    total: bool,
    rotation: i32,
    scale: i32,
    spacing_count: i32,
    spacing_distance: i32,
    spacing_axis: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self { align_axes:3,source_anchor:1,target_anchor:1,align_angle:false,align_scale:false,
            mirror_axis:0,mirror_offset:0,mirror_clone:false,kind:CloneKind::Copy,clone_count:1,
            clone_x:10,clone_y:0,dimensions:0,counts:[3,2,2],steps:[10,10,5],total:false,
            rotation:0,scale:100,spacing_count:3,spacing_distance:10,spacing_axis:0 }
    }
}
impl Settings {
    pub(crate) fn encode(self) -> String {
        [i32::from(self.align_axes),self.source_anchor as i32,self.target_anchor as i32,
            i32::from(self.align_angle),i32::from(self.align_scale),self.mirror_axis as i32,
            self.mirror_offset,i32::from(self.mirror_clone),self.kind as i32,self.clone_count,
            self.clone_x,self.clone_y,self.dimensions as i32,self.counts[0],self.counts[1],self.counts[2],
            self.steps[0],self.steps[1],self.steps[2],i32::from(self.total),self.rotation,self.scale,
            self.spacing_count,self.spacing_distance,self.spacing_axis as i32]
            .iter().map(i32::to_string).collect::<Vec<_>>().join(",")
    }
    pub(crate) fn decode(value: &str) -> Option<Self> {
        let v = value.split(',').map(str::parse::<i32>).collect::<Result<Vec<_>,_>>().ok()?;
        let [axes,source,target,angle,scale,mirror,offset,clone,kind,count,x,y,dims,nx,ny,nz,
            dx,dy,dz,total,rotation,ratio,spacing_count,distance,spacing_axis] = v.as_slice() else { return None; };
        let flag = |n: i32| match n { 0=>Some(false),1=>Some(true),_=>None };
        if !(0..=3).contains(axes) || !(0..=3).contains(source) || !(0..=3).contains(target)
            || !(0..=2).contains(mirror) || !(0..=2).contains(dims)
            || !(1..=31).contains(count) || !(1..=31).contains(spacing_count)
            || ![nx,ny,nz].iter().all(|n|(1..=32).contains(*n))
            || ![offset,x,y,dx,dy,dz,distance].iter().all(|n|(-100..=100).contains(*n))
            || !(-360..=360).contains(rotation) || !(25..=300).contains(ratio)
            || !(0..=1).contains(spacing_axis) { return None; }
        Some(Self { align_axes:*axes as u8,source_anchor:*source as usize,target_anchor:*target as usize,
            align_angle:flag(*angle)?,align_scale:flag(*scale)?,mirror_axis:*mirror as usize,
            mirror_offset:*offset,mirror_clone:flag(*clone)?,kind:CloneKind::from_id(*kind)?,
            clone_count:*count,clone_x:*x,clone_y:*y,dimensions:*dims as usize,counts:[*nx,*ny,*nz],
            steps:[*dx,*dy,*dz],total:flag(*total)?,rotation:*rotation,scale:*ratio,
            spacing_count:*spacing_count,spacing_distance:*distance,spacing_axis:*spacing_axis as usize })
    }
}

/// Session-only sample state; the 32-item bound keeps all selection bit shifts safe.
#[derive(Clone)]
pub(crate) struct Source {
    pub(crate) items: Vec<Item>,
    pub(crate) selected: u64,
    pub(crate) visible: u64,
    pub(crate) colors: Vec<Option<egui::Color32>>,
    pub(crate) can_create: bool,
    pub(crate) new_color: Option<egui::Color32>,
    pub(crate) stacks: Vec<crate::sample_modifiers::Stack>,
}
impl Source {
    fn chosen(&self) -> impl Iterator<Item=(usize,Item)> + '_ {
        self.items.iter().enumerate().filter(|(i,_)| self.selected & (1_u64<<*i)!=0).map(|(i,item)|(i,*item))
    }
    fn target(&self) -> Option<usize> {
        (0..self.items.len()).find(|i|self.selected & (1_u64<<*i)==0 && self.visible & (1_u64<<*i)!=0)
    }
}
const NO_SELECTION: &str = "Select a sample first";
const NO_TARGET: &str = "Select a different target sample";
const TOO_MANY: &str = "Sample limit exceeded (32)";
const OUTSIDE: &str = "Result outside sample bounds";
const NO_CHANGE: &str = "Choose at least one transformation option";

// Alignment anchors are measured in a canonical square sample plane. This
// is deliberately independent of a screen's aspect ratio or real world units.
fn anchor(item: Item, frame: Frame, mode: usize) -> Vec2 {
    if mode==3 { return frame.to_local(item.center); }
    let area=Rect::from_min_size(Pos2::ZERO,Vec2::splat(100.0));
    let local=item.points(area).map(|p|frame.to_local(p.to_vec2()/100.0));
    let min=local.iter().fold(Vec2::splat(f32::INFINITY),|a,b|Vec2::new(a.x.min(b.x),a.y.min(b.y)));
    let max=local.iter().fold(Vec2::splat(f32::NEG_INFINITY),|a,b|Vec2::new(a.x.max(b.x),a.y.max(b.y)));
    match mode { 0=>min,2=>max,_=>(min+max)*0.5 }
}
fn append(result: &mut Source, mut item: Item, kind: CloneKind, stack:crate::sample_modifiers::Stack) -> Result<(), &'static str> {
    if !result.can_create { return Err("Current layer is hidden or frozen"); }
    if result.items.len()>=MAX_ITEMS { return Err(TOO_MANY); }
    item.clone_kind=kind;
    result.selected |= 1_u64<<result.items.len();
    result.visible |= 1_u64<<result.items.len();
    result.colors.push(result.new_color);
    result.items.push(item);
    result.stacks.push(stack);
    Ok(())
}
fn evaluate(source: &Source, tool: Tool, s: Settings, frame: Frame, target: Option<usize>) -> Result<Source,&'static str> {
    if source.selected==0 { return Err(NO_SELECTION); }
    let mut result=source.clone();
    match tool {
        Tool::Align|Tool::QuickAlign => {
            let target=target.filter(|i|*i<source.items.len() && source.selected & (1_u64<<*i)==0 && source.visible & (1_u64<<*i)!=0).ok_or(NO_TARGET)?;
            let target=source.items[target];
            let quick=tool==Tool::QuickAlign;
            if !quick && s.align_axes==0 && !s.align_angle && !s.align_scale { return Err(NO_CHANGE); }
            for (i,item) in result.items.iter_mut().enumerate() {
                if source.selected & (1_u64<<i)==0 { continue; }
                if !quick && s.align_angle { item.angle=target.angle; }
                if !quick && s.align_scale { item.scale=target.scale; }
                let delta=anchor(target,frame,if quick {1} else {s.target_anchor})-anchor(*item,frame,if quick {1} else {s.source_anchor});
                let delta=Vec2::new(if quick || s.align_axes&1!=0 {delta.x}else{0.0},if quick || s.align_axes&2!=0 {delta.y}else{0.0});
                item.center+=frame.rotate(delta);
            }
        }
        Tool::Mirror => {
            let mirror=|mut item: Item| {
                let mut local=frame.to_local(item.center);
                let angle=item.angle-frame.radians();
                let offset=s.mirror_offset as f32/100.0;
                match s.mirror_axis {
                    0=>{local.x = -local.x+offset;item.angle=frame.radians()+std::f32::consts::PI-angle;}
                    1=>{local.y = -local.y+offset;item.angle=frame.radians()-angle;}
                    _=>{local= -local+Vec2::splat(offset);item.angle=frame.radians()+angle+std::f32::consts::PI;}
                }
                item.center=frame.to_sample(local);
                item
            };
            if s.mirror_clone {
                result.selected=0;
                for (i,item) in source.chosen() { append(&mut result,mirror(item),s.kind,source.stacks.get(i).cloned().unwrap_or_default())?; }
            } else {
                for (i,item) in result.items.iter_mut().enumerate() {
                    if source.selected & (1_u64<<i)!=0 { *item=mirror(*item); }
                }
            }
        }
        Tool::Clone|Tool::Spacing => {
            result.selected=0;
            let (count,delta)=if tool==Tool::Clone {
                (s.clone_count,Vec2::new(s.clone_x as f32,s.clone_y as f32)/100.0)
            } else {
                let d=s.spacing_distance as f32/100.0;
                (s.spacing_count,if s.spacing_axis==0 {Vec2::new(d,0.0)}else{Vec2::new(0.0,d)})
            };
            for n in 1..=count {
                for (i,mut item) in source.chosen() {
                    item.center+=frame.rotate(delta*n as f32);
                    append(&mut result,item,s.kind,source.stacks.get(i).cloned().unwrap_or_default())?;
                }
            }
        }
        Tool::Array => {
            let counts=[s.counts[0],if s.dimensions>=1 {s.counts[1]}else{1},if s.dimensions>=2 {s.counts[2]}else{1}];
            let copies=counts.iter().product::<i32>()-1;
            if copies==0 { return Err(NO_CHANGE); }
            if source.items.len()+copies as usize*source.selected.count_ones() as usize>MAX_ITEMS { return Err(TOO_MANY); }
            result.selected=0;
            let fraction=|axis:usize,n:i32| if s.total { n as f32/(counts[axis]-1).max(1) as f32 }else{n as f32};
            for z in 0..counts[2] {
                for y in 0..counts[1] {
                    for x in 0..counts[0] {
                        if x==0 && y==0 && z==0 { continue; }
                        let (a,b,c)=(fraction(0,x),fraction(1,y),fraction(2,z));
                        // Third dimension has only an illustrative diagonal projection.
                        let delta=Vec2::new(a*s.steps[0] as f32+c*s.steps[2] as f32,b*s.steps[1] as f32-c*s.steps[2] as f32)/100.0;
                        let n=a+b+c;
                        for (i,mut item) in source.chosen() {
                            item.center+=frame.rotate(delta);
                            item.angle+=(s.rotation as f32*n).to_radians();
                            let ratio=(s.scale as f32/100.0).powf(n);
                            item.scale*=ratio;
                            append(&mut result,item,s.kind,source.stacks.get(i).cloned().unwrap_or_default())?;
                        }
                    }
                }
            }
        }
    }
    // Reject invalid drafts instead of silently clamping duplicates to the edge.
    if result.items.iter().any(|i| !i.center.x.is_finite() || !i.center.y.is_finite() ||
        !(0.0799..=0.9201).contains(&i.center.x) || !(0.0799..=0.9201).contains(&i.center.y) ||
        !(0.25..=3.0).contains(&i.scale.x) || !(0.25..=3.0).contains(&i.scale.y)) { return Err(OUTSIDE); }
    Ok(result)
}

struct Draft {
    index:usize,
    tool:Tool,
    source:Source,
    frame:Frame,
    target:Option<usize>,
    settings:Settings,
    preview:bool,
}
#[derive(Default)]
pub(crate) struct Operations {
    saved:Settings,
    draft:Option<Draft>,
}
impl Operations {
    pub(crate) fn settings(&self)->Settings { self.saved }
    pub(crate) fn restore(&mut self,settings:Settings) { self.saved=settings;self.cancel(); }
    pub(crate) fn is_open(&self)->bool { self.draft.is_some() }
    pub(crate) fn cancel(&mut self) { self.draft=None; }
    pub(crate) fn open(&mut self,index:usize,tool:Tool,source:Source,frame:Frame) {
        let target=source.target();
        self.draft=Some(Draft {index,tool,source,frame,target,settings:self.saved,preview:true});
    }
    pub(crate) fn show(&mut self,ctx:&egui::Context,locale:Locale)->Option<(usize,Source)> {
        if ctx.input(|i|i.key_pressed(egui::Key::Escape)) {self.cancel();return None;}
        let draft=self.draft.as_mut()?;
        let mut open=true;
        let mut accept=false;
        let mut cancel=false;
        let mut result=None;
        egui::Window::new(locale.text(draft.tool.title())).id(egui::Id::new("sample_operations"))
            .open(&mut open).collapsible(false).constrain(true).default_width(theme::DIALOG_WIDTH)
            .show(ctx,|ui|{
                ui.weak(locale.text("Sample operations only; no scene objects."));
                egui::ScrollArea::vertical().max_height(theme::OPERATIONS_SCROLL_HEIGHT).show(ui,|ui|{
                    ui.add_enabled_ui(draft.source.selected!=0,|ui|controls(ui,locale,draft));
                    ui.separator();
                    ui.checkbox(&mut draft.preview,locale.text("Preview"));
                    let evaluated=evaluate(&draft.source,draft.tool,draft.settings,draft.frame,draft.target);
                    match evaluated {
                        Ok(next)=>{
                            ui.label(format!("{}: {} → {}",locale.text("Sample Count"),draft.source.items.len(),next.items.len()));
                            if draft.preview {paint_preview(ui,locale,&next);}else{paint_preview(ui,locale,&draft.source);}
                            result=Some(next);
                        }
                        Err(key)=>{ui.label(locale.text(key));paint_preview(ui,locale,&draft.source);}
                    }
                });
                ui.separator();
                ui.horizontal(|ui|{
                    accept=ui.add_enabled(result.is_some(),egui::Button::new(locale.text("OK"))).clicked();
                    cancel=ui.button(locale.text("Cancel")).clicked();
                });
            });
        if accept && open && !cancel {
            let index=draft.index;
            self.saved=draft.settings;
            self.cancel();
            result.map(|source|(index,source))
        }else{
            if cancel || !open {self.cancel();}
            None
        }
    }
}
fn clone_options(ui:&mut egui::Ui,locale:Locale,kind:&mut CloneKind) {
    ui.label(locale.text("Clone Options"));
    ui.horizontal_wrapped(|ui|{
        for value in [CloneKind::Copy,CloneKind::Instance,CloneKind::Reference] {
            ui.radio_value(kind,value,locale.text(value.label()));
        }
    });
    ui.weak(locale.text("Instance and Reference are preview labels only."));
}
fn controls(ui:&mut egui::Ui,locale:Locale,draft:&mut Draft) {
    let s=&mut draft.settings;
    match draft.tool {
        Tool::Align|Tool::QuickAlign=>{
            egui::ComboBox::from_id_salt("align_sample_target").selected_text(draft.target.map_or_else(||locale.text(NO_TARGET).to_owned(),|i|format!("{} {}",locale.text("Sample"),i+1)))
                .show_ui(ui,|ui|{
                    for i in 0..draft.source.items.len() {
                        if draft.source.selected&(1_u64<<i)==0 && draft.source.visible&(1_u64<<i)!=0 {ui.selectable_value(&mut draft.target,Some(i),format!("{} {}",locale.text("Sample"),i+1));}
                    }
                });
            if draft.tool==Tool::Align {
                ui.label(locale.text("Align Position"));
                ui.horizontal(|ui|{
                    for (i,key) in ["X","Y"].iter().enumerate() {
                        let bit=1_u8<<i;
                        let mut on=s.align_axes&bit!=0;
                        if ui.checkbox(&mut on,*key).changed() {
                            if on {s.align_axes|=bit;}else{s.align_axes&=!bit;}
                        }
                    }
                    ui.add_enabled(false,egui::Checkbox::new(&mut false,"Z"));
                });
                let anchors=["Minimum","Center","Maximum","Pivot"];
                for (id,key,value) in [("source_anchor","Current Object",&mut s.source_anchor),("target_anchor","Target Object",&mut s.target_anchor)] {
                    ui.label(locale.text(key));
                    egui::ComboBox::from_id_salt(id).selected_text(locale.text(anchors[*value])).show_ui(ui,|ui|{
                        for (i,key) in anchors.iter().enumerate(){ui.selectable_value(value,i,locale.text(key));}
                    });
                }
                ui.checkbox(&mut s.align_angle,locale.text("Align Orientation"));
                ui.checkbox(&mut s.align_scale,locale.text("Match Scale"));
            }
        }
        Tool::Mirror=>{
            ui.label(locale.text("Mirror Axis"));
            ui.horizontal_wrapped(|ui|{
                for (i,key) in ["X","Y","XY"].iter().enumerate(){ui.radio_value(&mut s.mirror_axis,i,*key);}
                ui.add_enabled(false,egui::RadioButton::new(false,"Z"));
                ui.add_enabled(false,egui::RadioButton::new(false,"XZ"));
                ui.add_enabled(false,egui::RadioButton::new(false,"YZ"));
            });
            integer(ui,locale,"Offset",&mut s.mirror_offset,-100,100);
            ui.checkbox(&mut s.mirror_clone,locale.text("Clone"));
            if s.mirror_clone {clone_options(ui,locale,&mut s.kind);}
        }
        Tool::Clone=>{
            clone_options(ui,locale,&mut s.kind);
            integer(ui,locale,"Number of Copies",&mut s.clone_count,1,31);
            integer(ui,locale,"Offset X",&mut s.clone_x,-100,100);
            integer(ui,locale,"Offset Y",&mut s.clone_y,-100,100);
        }
        Tool::Array=>{
            clone_options(ui,locale,&mut s.kind);
            ui.horizontal_wrapped(|ui|{
                for (i,key) in ["1D","2D","3D"].iter().enumerate(){ui.radio_value(&mut s.dimensions,i,*key);}
            });
            ui.horizontal(|ui|{
                ui.radio_value(&mut s.total,false,locale.text("Incremental"));
                ui.radio_value(&mut s.total,true,locale.text("Totals"));
            });
            for axis in 0..=s.dimensions {
                ui.push_id(axis,|ui|{
                    ui.strong(["X","Y","Z"][axis]);
                    integer(ui,locale,"Count",&mut s.counts[axis],1,32);
                    integer(ui,locale,"Offset",&mut s.steps[axis],-100,100);
                });
            }
            if s.dimensions==2 {ui.weak(locale.text("Z uses an illustrative diagonal projection."));}
            integer(ui,locale,"Rotation",&mut s.rotation,-360,360);
            integer(ui,locale,"Scale (%)",&mut s.scale,25,300);
        }
        Tool::Spacing=>{
            clone_options(ui,locale,&mut s.kind);
            ui.horizontal(|ui|{
                ui.radio_value(&mut s.spacing_axis,0,"X");
                ui.radio_value(&mut s.spacing_axis,1,"Y");
            });
            integer(ui,locale,"Number of Copies",&mut s.spacing_count,1,31);
            integer(ui,locale,"Spacing",&mut s.spacing_distance,-100,100);
            ui.weak(locale.text("Straight-line spacing in the active reference frame."));
        }
    }
    if ui.button(locale.text("Reset")).clicked(){
        // Reset only this tool's fields, leaving the other accepted tools intact.
        let d=Settings::default();
        match draft.tool {
            Tool::Align|Tool::QuickAlign=>{s.align_axes=d.align_axes;s.source_anchor=d.source_anchor;s.target_anchor=d.target_anchor;s.align_angle=d.align_angle;s.align_scale=d.align_scale;}
            Tool::Mirror=>{s.mirror_axis=d.mirror_axis;s.mirror_offset=d.mirror_offset;s.mirror_clone=d.mirror_clone;s.kind=d.kind;}
            Tool::Clone=>{s.clone_count=d.clone_count;s.clone_x=d.clone_x;s.clone_y=d.clone_y;s.kind=d.kind;}
            Tool::Array=>{s.dimensions=d.dimensions;s.counts=d.counts;s.steps=d.steps;s.total=d.total;s.rotation=d.rotation;s.scale=d.scale;s.kind=d.kind;}
            Tool::Spacing=>{s.spacing_count=d.spacing_count;s.spacing_distance=d.spacing_distance;s.spacing_axis=d.spacing_axis;s.kind=d.kind;}
        }
    }
}
fn paint_preview(ui:&mut egui::Ui,locale:Locale,source:&Source) {
    let width=ui.available_width().clamp(1.0,theme::OPERATIONS_PREVIEW_WIDTH);
    let (area,_)=ui.allocate_exact_size(Vec2::new(width,theme::OPERATIONS_PREVIEW_HEIGHT),egui::Sense::hover());
    let painter=ui.painter_at(area);
    painter.rect_filled(area,0.0,theme::VIEW_PERSPECTIVE);
    for (i,item) in source.items.iter().enumerate(){
        if source.visible&(1_u64<<i)==0 {continue;}
        let selected=source.selected&(1_u64<<i)!=0;
        let color=source.colors.get(i).copied().flatten().unwrap_or(if item.category==2{theme::STYLE_WARM}else{theme::STYLE_BLUE});
        let edge=if selected{theme::SELECTION_PREVIEW_HIGHLIGHT}else{theme::STYLE_WIRE};
        painter.add(egui::Shape::convex_polygon(item.points(area).to_vec(),color.gamma_multiply(0.75),Stroke::new(theme::SELECTION_SAMPLE_STROKE,edge)));
        painter.text(item.bounds(area).center(),egui::Align2::CENTER_CENTER,(i+1).to_string(),
            egui::FontId::proportional(theme::SMALL_TEXT_SIZE),theme::TEXT);
    }
    if let Some((_,item))=source.chosen().next(){
        ui.weak(format!("{}: {}",locale.text("Clone Options"),locale.text(item.clone_kind.label())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source()->Source {crate::viewport_selection::Sample::default().operation_source()}
    #[test]
    fn copies_inherit_independent_modifier_metadata(){
        let mut src=source();src.selected=1;
        src.stacks[0]=crate::sample_modifiers::Stack::example();
        let result=evaluate(&src,Tool::Clone,Settings::default(),Frame::default(),None).unwrap();
        assert_eq!(result.stacks.len(),result.items.len());
        assert_eq!(result.stacks[3],src.stacks[0]);
    }
    #[test]
    fn settings_round_trip_and_reject_invalid() {
        let s=Settings{dimensions:2,kind:CloneKind::Reference,..Default::default()};
        assert_eq!(Settings::decode(&s.encode()),Some(s));
        assert!(Settings::decode("1,2").is_none());
        assert!(Settings::decode(&s.encode().replacen("3,1,1","99,1,1",1)).is_none());
    }
    #[test]
    fn align_and_clone_leave_the_original_snapshot_unchanged() {
        let mut src=source();src.selected=1;
        let aligned=evaluate(&src,Tool::QuickAlign,Settings::default(),Frame::default(),Some(1)).unwrap();
        assert!((aligned.items[0].center-src.items[1].center).length()<0.0001);
        let copied=evaluate(&src,Tool::Clone,Settings{kind:CloneKind::Instance,..Default::default()},Frame::default(),None).unwrap();
        assert_eq!(copied.items.len(),4);
        assert_eq!(copied.selected,8);
        assert_eq!(copied.items[3].clone_kind,CloneKind::Instance);
        assert_eq!(src.items.len(),3);
        assert_eq!(src.selected,1);
    }
    #[test]
    fn hidden_layer_targets_and_locked_current_layer_are_rejected(){
        let mut src=source();src.selected=1;src.visible=5;src.can_create=false;
        assert!(matches!(evaluate(&src,Tool::Align,Settings::default(),Frame::default(),Some(1)),Err(NO_TARGET)));
        assert!(matches!(evaluate(&src,Tool::Clone,Settings::default(),Frame::default(),None),Err("Current layer is hidden or frozen")));
    }

    #[test]
    fn arrays_and_mirror_are_bounded() {
        let mut src=source();src.selected=1;
        let result=evaluate(&src,Tool::Array,Settings{dimensions:1,counts:[2,2,2],..Default::default()},Frame::default(),None).unwrap();
        assert_eq!(result.items.len(),6);
        assert_eq!(result.selected.count_ones(),3);
        let mirrored=evaluate(&src,Tool::Mirror,Settings::default(),Frame::default(),None).unwrap();
        assert!((mirrored.items[0].center.x-0.75).abs()<0.0001);
        assert!(matches!(evaluate(&src,Tool::Array,Settings{dimensions:2,counts:[32;3],..Default::default()},Frame::default(),None),Err(TOO_MANY)));
        assert!(matches!(evaluate(&src,Tool::Clone,Settings{clone_x:100,..Default::default()},Frame::default(),None),Err(OUTSIDE)));
    }
}
