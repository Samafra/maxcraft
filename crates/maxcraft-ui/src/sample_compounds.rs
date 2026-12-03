//! Bounded compound-object UI drafts. Operands are descriptive snapshots,
//! not live scene links. The diagrams deliberately do not evaluate meshes.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::settings_dialogs::integer;

const MAX_OPERANDS:usize=8;
pub(crate) const KINDS:[&str;12]=["Morph","Scatter","Conform","Connect","ShapeMerge","Boolean","Terrain","Loft","Mesher","BlobMesh","ProBoolean","ProCutter"];
const OPERATIONS:[&str;5]=["Union","Intersection","Subtraction (A-B)","Subtraction (B-A)","Cut"];
const MODES:[&str;3]=["Copy","Instance","Reference"];

/// Captured name, category and sample slot. Never dereferenced after creation.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Operand{
    pub(crate) slot:usize,
    pub(crate) name:String,
    pub(crate) category:usize,
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Compound{
    key:&'static str,
    operands:Vec<Operand>,
    operation:usize,
    mode:usize,
    values:[i32;3],
    flag:bool,
    selected:usize,
}

impl Compound{
    fn new(key:&'static str)->Self{
        let values=match key{
            "Morph"=>[50,0,0],"Scatter"=>[8,10,1],"Conform"=>[10,0,0],
            "Connect"=>[3,0,0],"ShapeMerge"=>[10,0,0],"Terrain"=>[30,6,0],
            "Loft"=>[100,8,0],"Mesher"=>[0,0,0],"BlobMesh"=>[20,5,0],
            "ProCutter"=>[10,0,0],_=>[0;3],
        };
        Self{key,operands:Vec::new(),operation:0,mode:0,values,flag:false,selected:0}
    }
    pub(crate) fn key(&self)->&'static str{self.key}
    fn limit(&self)->usize{
        match self.key{"Boolean"|"Scatter"|"Conform"|"ShapeMerge"|"Loft"=>2,"Mesher"=>1,_=>MAX_OPERANDS}
    }
    fn minimum(&self)->usize{if matches!(self.key,"Mesher"|"BlobMesh"){1}else{2}}
    fn category_allowed(&self,category:usize,index:usize)->bool{
        match self.key{
            "Terrain"|"Loft"=>category==2,
            "ShapeMerge"=>category==if index==0{1}else{2},
            "Mesher"=>matches!(category,1|2),
            _=>category==1,
        }
    }
    fn can_add(&self,operand:&Operand)->bool{
        self.operands.len()<self.limit() && self.category_allowed(operand.category,self.operands.len())
            && !self.operands.iter().any(|o|o.slot==operand.slot)
    }
    fn add(&mut self,operand:Operand)->bool{
        if !self.can_add(&operand){return false;}
        self.operands.push(operand);
        self.selected=self.operands.len()-1;
        true
    }
    pub(crate) fn valid(&self)->bool{
        self.operands.len()>=self.minimum() && self.operands.len()<=self.limit()
            && self.operands.iter().enumerate().all(|(i,o)|self.category_allowed(o.category,i)
                && !self.operands[..i].iter().any(|prev|prev.slot==o.slot))
    }
    pub(crate) fn matches_candidates(&self,candidates:&[Operand])->bool{
        self.valid() && self.operands.iter().all(|operand|candidates.contains(operand))
    }
    fn move_target(&self,up:bool)->Option<usize>{
        let next=if up{self.selected.checked_sub(1)?}else{self.selected.checked_add(1)?};
        if self.selected>=self.operands.len()||next>=self.operands.len(){return None;}
        (self.category_allowed(self.operands[next].category,self.selected)
            && self.category_allowed(self.operands[self.selected].category,next)).then_some(next)
    }
    fn move_operand(&mut self,up:bool)->bool{
        let Some(next)=self.move_target(up) else{return false;};
        self.operands.swap(self.selected,next);self.selected=next;true
    }
    fn remove_operand(&mut self){
        if self.selected<self.operands.len(){
            self.operands.remove(self.selected);
            self.selected=self.selected.min(self.operands.len().saturating_sub(1));
        }
    }
    fn role(&self,index:usize)->&'static str{
        match self.key{
            "Loft"=>if index==0{"Path"}else{"Shape"},
            "ShapeMerge"=>if index==0{"Geometry"}else{"Shape"},
            "Scatter"|"Conform"|"Morph"=>if index==0{"Source"}else{"Target"},
            "Terrain"=>"Contour",
            "Mesher"|"BlobMesh"=>"Source",
            _=>if index==0{"Operand A"}else{"Operand B"},
        }
    }
    fn operand_list(&mut self,ui:&mut egui::Ui,locale:Locale){
        ui.strong(locale.text("Operands"));
        ui.weak(locale.text("Captured sample operands; no live geometry links."));
        for (i,o) in self.operands.iter().enumerate(){
            let label=format!("{} {} · {}",i+1,locale.text(self.role(i)),o.name);
            if ui.selectable_label(self.selected==i,label).clicked(){self.selected=i;}
        }
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(self.move_target(true).is_some(),egui::Button::new(locale.text("Move Up"))).clicked(){self.move_operand(true);}
            if ui.add_enabled(self.move_target(false).is_some(),egui::Button::new(locale.text("Move Down"))).clicked(){self.move_operand(false);}
            if ui.add_enabled(!self.operands.is_empty(),egui::Button::new(locale.text("Remove Operand"))).clicked(){self.remove_operand();}
        });
    }
    fn parameters(&mut self,ui:&mut egui::Ui,locale:Locale){
        ui.strong(locale.text("Parameters"));
        if matches!(self.key,"Boolean"|"ProBoolean"){
            for (i,key) in OPERATIONS.iter().enumerate(){ui.radio_value(&mut self.operation,i,locale.text(key));}
        }
        match self.key{
            "Morph"=>{integer(ui,locale,"Weight (%)",&mut self.values[0],0,100);ui.checkbox(&mut self.flag,locale.text("Normalize Weights"));}
            "Scatter"=>{integer(ui,locale,"Duplicates",&mut self.values[0],1,32);integer(ui,locale,"Spacing",&mut self.values[1],1,100);integer(ui,locale,"Seed",&mut self.values[2],0,999);}
            "Conform"=>{integer(ui,locale,"Offset",&mut self.values[0],-100,100);ui.checkbox(&mut self.flag,locale.text("Hide Target"));}
            "Connect"=>{integer(ui,locale,"Segments",&mut self.values[0],1,16);ui.checkbox(&mut self.flag,locale.text("Smooth"));}
            "ShapeMerge"=>{integer(ui,locale,"Offset",&mut self.values[0],-100,100);ui.checkbox(&mut self.flag,locale.text("Invert"));}
            "Terrain"=>{integer(ui,locale,"Height",&mut self.values[0],1,100);integer(ui,locale,"Segments",&mut self.values[1],1,16);}
            "Loft"=>{integer(ui,locale,"Scale (%)",&mut self.values[0],1,200);integer(ui,locale,"Path Steps",&mut self.values[1],1,32);ui.checkbox(&mut self.flag,locale.text("Cap End"));}
            "Mesher"=>{integer(ui,locale,"Time Offset",&mut self.values[0],-100,100);}
            "BlobMesh"=>{integer(ui,locale,"Size",&mut self.values[0],1,100);integer(ui,locale,"Tension",&mut self.values[1],1,100);}
            "ProCutter"=>{integer(ui,locale,"Offset",&mut self.values[0],-100,100);ui.checkbox(&mut self.flag,locale.text("Keep Cutters"));}
            _=>{}
        }
        ui.horizontal_wrapped(|ui|{
            ui.label(locale.text("Operand Mode"));
            for (i,key) in MODES.iter().enumerate(){ui.radio_value(&mut self.mode,i,locale.text(key));}
        });
    }
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale){
        ui.strong(locale.text(self.key));
        ui.weak(locale.text("Compound base sample — no mesh evaluation"));
        preview(ui,locale,self);
        self.operand_list(ui,locale);
        self.parameters(ui,locale);
        if !self.valid(){ui.weak(locale.text("Select compatible sample operands."));}
    }

    #[cfg(test)]
    pub(crate) fn example()->Self{
        let mut value=Self::new("Boolean");
        value.add(Operand{slot:0,name:"Sample001".into(),category:1});
        value.add(Operand{slot:1,name:"Sample002".into(),category:1});
        value
    }
}

// One creation draft per type. Live candidates are checked again every frame;
// accepted compounds retain only their captured descriptions.
#[derive(Default)]
pub(crate) struct Creation{
    drafts:std::collections::BTreeMap<(usize,&'static str),Compound>,
}
impl Creation{
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale,key:&'static str,view:usize,candidates:&[Operand],enabled:bool)->Option<Compound>{
        let draft=self.drafts.entry((view,key)).or_insert_with(||Compound::new(key));
        draft.operands.retain(|operand|candidates.contains(operand));
        draft.selected=draft.selected.min(draft.operands.len().saturating_sub(1));
        ui.weak(locale.text("Compound creation sample — original operands are preserved."));
        preview(ui,locale,draft);
        let create=ui.add_enabled(enabled&&draft.valid(),egui::Button::new(locale.text("Create Compound Sample"))).clicked();
        draft.operand_list(ui,locale);
        egui::ComboBox::from_id_salt("compound_pick").selected_text(locale.text("Pick Operand")).show_ui(ui,|ui|{
            for operand in candidates{
                let allowed=draft.can_add(operand);
                if ui.add_enabled(allowed,egui::Button::new(&operand.name)).clicked(){
                    draft.add(operand.clone());ui.close_menu();
                }
            }
        });
        if !draft.valid(){ui.weak(locale.text("Select compatible sample operands."));}
        if ui.button(locale.text("Clear Operands")).clicked(){draft.operands.clear();draft.selected=0;}
        draft.parameters(ui,locale);
        // Recheck because editing the list can invalidate a previously valid draft.
        if create&&draft.valid(){Some(draft.clone())}else{None}
    }
}

// Illustrative Boolean cells, evaluated against a fixed rectangle and circle,
// not the actual operand geometry. Other types use bounded illustrative lines.
fn boolean_cell(operation:usize,a:bool,b:bool)->bool{
    match operation{0=>a||b,1=>a&&b,2=>a&&!b,3=>b&&!a,_=>a^b}
}
fn preview(ui:&mut egui::Ui,locale:Locale,value:&Compound){
    ui.weak(locale.text("Illustrative compound preview"));
    let width=ui.available_width().clamp(1.0,theme::MODIFIER_PREVIEW_WIDTH);
    let (area,_)=ui.allocate_exact_size(Vec2::new(width,theme::MODIFIER_PREVIEW_HEIGHT),egui::Sense::hover());
    let painter=ui.painter_at(area);
    painter.rect_filled(area,0.0,theme::VIEW_PERSPECTIVE);
    let point=|x:f32,y:f32|area.min+Vec2::new(x*area.width(),y*area.height());
    let stroke=Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::STYLE_BLUE);
    let mark=Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::SELECTION_PREVIEW_HIGHLIGHT);
    if value.operands.is_empty(){
        painter.line_segment([point(0.35,0.5),point(0.65,0.5)],stroke);
        return;
    }
    match value.key{
        "Boolean"|"ProBoolean"|"ProCutter"|"ShapeMerge"=>{
            let second=value.operands.len()>=2;
            let operation=if value.key=="ProCutter"{4}else if value.key=="ShapeMerge"{if value.flag{3}else{0}}else{value.operation};
            // Cell coverage gives an intentionally coarse, deterministic 2D example.
            for y in 0..28{
                for x in 0..40{
                    let u=(x as f32+0.5)/40.0;let v=(y as f32+0.5)/28.0;
                    let a=(0.16..=0.58).contains(&u)&&(0.20..=0.80).contains(&v);
                    let b=second&&((u-0.64)/0.28).powi(2)+((v-0.5)/0.40).powi(2)<=1.0;
                    let covered=if second{boolean_cell(operation,a,b)}else{a};
                    if covered{
                        painter.rect_filled(Rect::from_min_max(point(x as f32/40.0,y as f32/28.0),point((x+1) as f32/40.0,(y+1) as f32/28.0)),0.0,theme::STYLE_BLUE.gamma_multiply(0.65));
                    }
                }
            }
            painter.rect_stroke(Rect::from_min_max(point(0.16,0.20),point(0.58,0.80)),0.0,stroke,egui::StrokeKind::Inside);
            if second{
                let outline:Vec<Pos2>=(0..=48).map(|i|{let a=i as f32/48.0*std::f32::consts::TAU;point(0.64+0.28*a.cos(),0.5+0.40*a.sin())}).collect();
                painter.add(egui::Shape::line(outline,mark));
            }
        }
        "Scatter"=>{
            let count=value.values[0].clamp(1,32);
            let spacing=value.values[1] as f32/100.0;
            for i in 0..count{
                let x=0.15+((i*37+value.values[2])%71) as f32/100.0;
                let y=0.15+((i*19+value.values[2])%71) as f32/100.0;
                let radius=(1.0+spacing)*theme::TOPOLOGY_VERTEX_RADIUS;
                painter.circle_stroke(point(x,y),radius,stroke);
            }
        }
        "Terrain"|"Conform"=>{
            let count=if value.key=="Terrain"{value.values[1].clamp(1,16)}else{6};
            for row in 0..count{
                let points:Vec<_>=(0..=24).map(|i|{
                    let x=0.08+0.84*i as f32/24.0;
                    let y=0.22+0.56*row as f32/count as f32+(x*12.0).sin()*value.values[0] as f32/500.0;
                    point(x,y.clamp(0.05,0.95))
                }).collect();
                painter.add(egui::Shape::line(points,stroke));
            }
        }
        "Loft"|"Connect"=>{
            let count=if value.key=="Loft"{value.values[1].clamp(2,16)}else{value.values[0].clamp(2,16)};
            let scale=if value.key=="Loft"{value.values[0] as f32/200.0}else{0.5};
            let mut last:Option<[Pos2;4]>=None;
            for i in 0..count{
                let t=i as f32/(count-1) as f32;
                let x=0.18+0.64*t;let y=0.5+0.12*(t*std::f32::consts::TAU).sin();
                let r=0.12+0.08*scale;
                let corners=[point(x-0.06,y-r),point(x+0.06,y-r*0.6),point(x+0.06,y+r),point(x-0.06,y+r*0.6)];
                let mut border=corners.to_vec();border.push(corners[0]);painter.add(egui::Shape::line(border,stroke));
                if let Some(previous)=last{
                    for (a,b) in previous.into_iter().zip(corners){painter.line_segment([a,b],stroke);}
                }
                last=Some(corners);
            }
        }
        "Morph"|"Mesher"|"BlobMesh"=>{
            let count=value.operands.len().clamp(1,MAX_OPERANDS);
            for i in 0..count{
                let t=i as f32/count as f32;
                let radius=if value.key=="BlobMesh"{0.08+value.values[0] as f32/500.0}else{0.18};
                let center=point(0.18+0.64*t,0.5);
                let r=area.height()*radius;
                painter.circle_stroke(center,r,stroke);
            }
            if value.key=="Morph"&&count>=2{
                let weight=value.values[0] as f32/100.0;
                painter.circle_stroke(point(0.18+0.64*weight,0.5),area.height()*0.22,mark);
            }
        }
        _=>{}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn catalog_and_operand_limits(){
        for key in KINDS{assert!(Locale::Es.has_translation(key),"{key}");}
        let mut value=Compound::example();
        assert!(value.valid());
        assert!(value.matches_candidates(&value.operands));
        assert!(!value.matches_candidates(&value.operands[..1]));
        assert!(!value.add(Operand{slot:0,name:"Duplicate".into(),category:1}));
        assert!(value.move_operand(true));
        assert_eq!(value.operands[0].slot,1);
        value.remove_operand();
        assert!(!value.valid());
    }
    #[test]
    fn shape_roles_and_boolean_truth_tables(){
        let mut value=Compound::new("ShapeMerge");
        assert!(!value.add(Operand{slot:0,name:"Shape".into(),category:2}));
        assert!(value.add(Operand{slot:1,name:"Geometry".into(),category:1}));
        assert!(value.add(Operand{slot:0,name:"Shape".into(),category:2}));
        assert!(value.valid());
        assert!(!value.move_operand(true));
        assert!(boolean_cell(0,true,false));
        assert!(!boolean_cell(1,true,false));
        assert!(boolean_cell(2,true,false));
        assert!(boolean_cell(3,false,true));
        assert!(!boolean_cell(4,true,true));
    }
}
