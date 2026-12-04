//! UI-only helper, space warp and system samples. No physics or skeleton evaluation.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::settings_dialogs::integer;

pub(crate) const HELPERS:[&str;6]=["Dummy","Point","Tape","Grid","Compass","Protractor"];
pub(crate) const FORCES:[&str;6]=["Push","Motor","Vortex","Drag","Gravity","Wind"];
pub(crate) const DEFLECTORS:[&str;3]=["Deflector","SDeflector","UDeflector"];
pub(crate) const DEFORMERS:[&str;4]=["Wave","Ripple","Displace","Bomb"];
pub(crate) const SYSTEMS:[&str;2]=["Bones","Ring Array"];

#[derive(Clone,Copy)]
struct Field{key:&'static str,default:i32,min:i32,max:i32}
struct Form{key:&'static str,category:usize,fields:&'static [Field],flag:&'static str}
const FORMS:&[Form]=&[
    Form { key: "Dummy", category: 5, fields: &[Field { key: "Length", default: 40, min: 1, max: 100 }, Field { key: "Width", default: 30, min: 1, max: 100 }, Field { key: "Height", default: 25, min: 1, max: 100 }], flag: "Box Display" },
    Form { key: "Point", category: 5, fields: &[Field { key: "Size", default: 25, min: 1, max: 100 }], flag: "Cross Display" },
    Form { key: "Tape", category: 5, fields: &[Field { key: "Length", default: 60, min: 1, max: 100 }], flag: "Show Ticks" },
    Form { key: "Grid", category: 5, fields: &[Field { key: "Length", default: 60, min: 1, max: 100 }, Field { key: "Width", default: 60, min: 1, max: 100 }, Field { key: "Grid Spacing", default: 10, min: 1, max: 50 }], flag: "Show Grid Lines" },
    Form { key: "Compass", category: 5, fields: &[Field { key: "Radius", default: 35, min: 1, max: 100 }, Field { key: "North Offset", default: 0, min: -180, max: 180 }], flag: "Show Cardinal Points" },
    Form { key: "Protractor", category: 5, fields: &[Field { key: "Radius", default: 35, min: 1, max: 100 }, Field { key: "Angle", default: 90, min: 0, max: 180 }], flag: "Show Angle" },
    Form { key: "Push", category: 6, fields: &[Field { key: "Strength", default: 25, min: -100, max: 100 }, Field { key: "Decay", default: 10, min: 0, max: 100 }, Field { key: "Range", default: 50, min: 1, max: 100 }], flag: "Unlimited Range" },
    Form { key: "Motor", category: 6, fields: &[Field { key: "Strength", default: 40, min: -100, max: 100 }, Field { key: "Speed", default: 30, min: -180, max: 180 }, Field { key: "Decay", default: 0, min: 0, max: 100 }], flag: "Reverse Direction" },
    Form { key: "Vortex", category: 6, fields: &[Field { key: "Strength", default: 40, min: -100, max: 100 }, Field { key: "Radius", default: 35, min: 1, max: 100 }, Field { key: "Turns", default: 3, min: 1, max: 8 }], flag: "Reverse Direction" },
    Form { key: "Drag", category: 6, fields: &[Field { key: "Strength", default: 25, min: 0, max: 100 }, Field { key: "Range", default: 50, min: 1, max: 100 }, Field { key: "Damping", default: 20, min: 0, max: 100 }], flag: "Unlimited Range" },
    Form { key: "Gravity", category: 6, fields: &[Field { key: "Strength", default: 40, min: -100, max: 100 }, Field { key: "Decay", default: 10, min: 0, max: 100 }, Field { key: "Range", default: 50, min: 1, max: 100 }], flag: "Spherical" },
    Form { key: "Wind", category: 6, fields: &[Field { key: "Strength", default: 40, min: -100, max: 100 }, Field { key: "Turbulence", default: 15, min: 0, max: 100 }, Field { key: "Frequency", default: 4, min: 1, max: 16 }], flag: "Spherical" },
    Form { key: "Deflector", category: 6, fields: &[Field { key: "Width", default: 60, min: 1, max: 100 }, Field { key: "Height", default: 40, min: 1, max: 100 }, Field { key: "Bounce (%)", default: 50, min: 0, max: 100 }], flag: "Show Normal" },
    Form { key: "SDeflector", category: 6, fields: &[Field { key: "Radius", default: 35, min: 1, max: 100 }, Field { key: "Bounce (%)", default: 50, min: 0, max: 100 }, Field { key: "Friction (%)", default: 10, min: 0, max: 100 }], flag: "Show Normal" },
    Form { key: "UDeflector", category: 6, fields: &[Field { key: "Bounce (%)", default: 50, min: 0, max: 100 }, Field { key: "Friction (%)", default: 10, min: 0, max: 100 }, Field { key: "Range", default: 50, min: 1, max: 100 }], flag: "Show Normal" },
    Form { key: "Wave", category: 6, fields: &[Field { key: "Amplitude", default: 20, min: 0, max: 100 }, Field { key: "Wavelength", default: 40, min: 5, max: 100 }, Field { key: "Phase", default: 0, min: -180, max: 180 }], flag: "Show Grid Lines" },
    Form { key: "Ripple", category: 6, fields: &[Field { key: "Amplitude", default: 20, min: 0, max: 100 }, Field { key: "Wavelength", default: 40, min: 5, max: 100 }, Field { key: "Phase", default: 0, min: -180, max: 180 }], flag: "Show Grid Lines" },
    Form { key: "Displace", category: 6, fields: &[Field { key: "Strength", default: 30, min: -100, max: 100 }, Field { key: "Range", default: 50, min: 1, max: 100 }, Field { key: "Decay", default: 10, min: 0, max: 100 }], flag: "Show Grid Lines" },
    Form { key: "Bomb", category: 6, fields: &[Field { key: "Strength", default: 40, min: 0, max: 100 }, Field { key: "Range", default: 50, min: 1, max: 100 }, Field { key: "Seed", default: 1, min: 0, max: 999 }], flag: "Unlimited Range" },
    Form { key: "Bones", category: 7, fields: &[Field { key: "Length", default: 40, min: 1, max: 100 }, Field { key: "Width", default: 15, min: 1, max: 50 }, Field { key: "Bone Count", default: 4, min: 2, max: 12 }], flag: "Show Joints" },
    Form { key: "Ring Array", category: 7, fields: &[Field { key: "Radius", default: 40, min: 1, max: 100 }, Field { key: "Count", default: 8, min: 3, max: 24 }, Field { key: "Rotation", default: 0, min: -180, max: 180 }], flag: "Show Connections" },
];

pub(crate) fn supports(key:&str,category:usize)->bool{
    FORMS.iter().any(|form|form.key==key&&form.category==category+1)
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Utility{
    key:&'static str,values:[i32;3],flag:bool,
    target:Option<crate::sample_compounds::Operand>,
}
impl Utility{
    fn form(&self)->&'static Form{FORMS.iter().find(|f|f.key==self.key).expect("known utility form")}
    fn new(key:&'static str)->Self{
        let form=FORMS.iter().find(|f|f.key==key).expect("known utility form");
        let mut values=[0;3];
        for (value,field) in values.iter_mut().zip(form.fields){*value=field.default;}
        Self{key,values,flag:false,target:None}
    }
    pub(crate) fn key(&self)->&'static str{self.key}
    pub(crate) fn category(&self)->usize{self.form().category}
    fn requires_target(&self)->bool{self.key=="UDeflector"}
    pub(crate) fn valid(&self)->bool{
        (!self.requires_target()||self.target.as_ref().is_some_and(|target|target.category==1))
            && self.values.iter().zip(self.form().fields).all(|(value,field)|(field.min..=field.max).contains(value))
    }
    pub(crate) fn matches_candidates(&self,candidates:&[crate::sample_compounds::Operand])->bool{
        self.valid()&&self.target.as_ref().is_none_or(|target|candidates.contains(target))
    }
    fn parameters(&mut self,ui:&mut egui::Ui,locale:Locale,candidates:&[crate::sample_compounds::Operand]){
        let form=self.form();
        ui.strong(locale.text("Parameters"));
        for (value,field) in self.values.iter_mut().zip(form.fields){integer(ui,locale,field.key,value,field.min,field.max);}
        ui.checkbox(&mut self.flag,locale.text(form.flag));
        if self.requires_target(){
            ui.label(locale.text("Target"));
            let name=self.target.as_ref().map_or_else(||locale.text("None").to_owned(),|target|target.name.clone());
            egui::ComboBox::from_id_salt("utility_target").selected_text(name).show_ui(ui,|ui|{
                if ui.button(locale.text("None")).clicked(){self.target=None;ui.close_menu();}
                for candidate in candidates.iter().filter(|o|o.category==1){
                    if ui.button(&candidate.name).clicked(){self.target=Some(candidate.clone());ui.close_menu();}
                }
            });
            ui.weak(locale.text("Captured sample target; no live scene link."));
        }
        if !self.valid(){ui.weak(locale.text("Select a geometry sample target."));}
    }
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale,candidates:&[crate::sample_compounds::Operand]){
        ui.strong(locale.text(self.key));
        ui.weak(locale.text("Utility sample — no physics or skeleton evaluation"));
        preview(ui,locale,self);
        self.parameters(ui,locale,candidates);
    }
    #[cfg(test)]
    pub(crate) fn example(key:&'static str)->Self{Self::new(key)}
}

#[derive(Default)]
pub(crate) struct Creation{drafts:std::collections::BTreeMap<(usize,&'static str),Utility>}
impl Creation{
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale,key:&'static str,view:usize,candidates:&[crate::sample_compounds::Operand],enabled:bool)->Option<Utility>{
        let draft=self.drafts.entry((view,key)).or_insert_with(||Utility::new(key));
        if draft.target.as_ref().is_some_and(|target|!candidates.contains(target)){draft.target=None;}
        ui.weak(locale.text("Utility sample — no physics or skeleton evaluation"));
        preview(ui,locale,draft);
        let create=ui.add_enabled(enabled&&draft.valid(),egui::Button::new(locale.text("Create Utility Sample"))).clicked();
        draft.parameters(ui,locale,candidates);
        if create&&draft.matches_candidates(candidates){Some(draft.clone())}else{None}
    }
}

fn arrow(painter:&egui::Painter,start:Pos2,end:Pos2,stroke:Stroke){
    let delta=end-start;
    if delta.length_sq()<1.0{return;}
    let direction=delta.normalized();
    let normal=Vec2::new(-direction.y,direction.x);
    let head=delta.length().min(12.0)*0.45;
    painter.line_segment([start,end],stroke);
    painter.line_segment([end,end-direction*head+normal*head*0.5],stroke);
    painter.line_segment([end,end-direction*head-normal*head*0.5],stroke);
}
fn preview(ui:&mut egui::Ui,locale:Locale,value:&Utility){
    ui.weak(locale.text("Illustrative utility preview"));
    let width=ui.available_width().clamp(1.0,theme::MODIFIER_PREVIEW_WIDTH);
    let (area,_)=ui.allocate_exact_size(Vec2::new(width,theme::MODIFIER_PREVIEW_HEIGHT),egui::Sense::hover());
    let painter=ui.painter_at(area);
    painter.rect_filled(area,0.0,theme::VIEW_PERSPECTIVE);
    let p=|x:f32,y:f32|area.min+Vec2::new(x*area.width(),y*area.height());
    let [a,b,c]=value.values.map(|v|v as f32);
    let stroke=Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::STYLE_BLUE);
    let accent=Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::SELECTION_PREVIEW_HIGHLIGHT);
    let size=area.width().min(area.height());
    let center=area.center();
    match value.key{
        "Dummy"=>{
            let rect=Rect::from_center_size(center,Vec2::new(area.width()*b/125.0,area.height()*a/125.0));
            let offset=Vec2::new(c/100.0*size*0.18,-c/100.0*size*0.18);
            painter.rect_stroke(rect,0.0,stroke,egui::StrokeKind::Inside);
            if value.flag{
                painter.rect_stroke(rect.translate(offset),0.0,stroke,egui::StrokeKind::Inside);
                for corner in [rect.left_top(),rect.right_top(),rect.left_bottom(),rect.right_bottom()]{painter.line_segment([corner,corner+offset],stroke);}
            }
        }
        "Point"=>{
            let r=size*a/240.0;
            painter.circle_stroke(center,r,stroke);
            if value.flag{
                painter.line_segment([center-Vec2::new(r,0.0),center+Vec2::new(r,0.0)],accent);
                painter.line_segment([center-Vec2::new(0.0,r),center+Vec2::new(0.0,r)],accent);
            }
        }
        "Tape"=>{
            let span=a/250.0;let start=p(0.5-span,0.5);let end=p(0.5+span,0.5);
            painter.line_segment([start,end],stroke);
            for point in [start,end]{painter.circle_filled(point,theme::TOPOLOGY_VERTEX_RADIUS,accent.color);}
            if value.flag{
                for i in 0..=10{let x=0.5-span+2.0*span*i as f32/10.0;painter.line_segment([p(x,0.45),p(x,0.55)],stroke);}
            }
        }
        "Grid"|"Deflector"=>{
            let x=(if value.key=="Grid"{b}else{a})/250.0;
            let y=(if value.key=="Grid"{a}else{b})/250.0;
            painter.rect_stroke(Rect::from_min_max(p(0.5-x,0.5-y),p(0.5+x,0.5+y)),0.0,stroke,egui::StrokeKind::Inside);
            if value.flag{
                if value.key=="Grid"{
                    let n=(a/c).clamp(1.0,20.0) as usize;
                    for i in 1..n{let t=i as f32/n as f32;painter.line_segment([p(0.5-x+2.0*x*t,0.5-y),p(0.5-x+2.0*x*t,0.5+y)],stroke);painter.line_segment([p(0.5-x,0.5-y+2.0*y*t),p(0.5+x,0.5-y+2.0*y*t)],stroke);}
                }else{arrow(&painter,center,p(0.5,0.08),accent);}
            }
        }
        "Compass"|"Protractor"=>{
            let r=size*a/220.0;let angle=b.to_radians();
            painter.circle_stroke(center,r,stroke);
            let dir=Vec2::new(angle.sin(),-angle.cos());
            arrow(&painter,center,center+dir*r,accent);
            if value.flag{
                let end=if value.key=="Compass"{std::f32::consts::TAU}else{angle};
                let arc:Vec<_>=(0..=40).map(|i|{let t=end*i as f32/40.0;center+Vec2::new(t.sin(),-t.cos())*r*0.7}).collect();
                painter.add(egui::Shape::line(arc,accent));
                painter.line_segment([center,center-Vec2::new(0.0,r)],stroke);
            }
        }
        "Motor"|"Vortex"=>{
            let turns=if value.key=="Vortex"{c}else{(b.abs()/45.0).clamp(1.0,4.0)};
            let radius=if value.key=="Vortex"{b}else{a.abs().max(5.0)};
            let sign=if value.flag{-1.0}else{1.0};
            let points:Vec<_>=(0..=96).map(|i|{let t=i as f32/96.0;let angle=sign*t*turns*std::f32::consts::TAU;center+Vec2::new(angle.cos(),angle.sin())*size*radius/250.0*t}).collect();
            painter.add(egui::Shape::line(points,stroke));
        }
        "Wave"|"Ripple"|"Displace"=>{
            let amplitude=a/300.0;
            let rows=if value.flag{7}else{3};
            for row in 0..rows{
                let points:Vec<_>=(0..=48).map(|i|{
                    let x=0.08+0.84*i as f32/48.0;
                    let phase=if value.key=="Ripple"{(x-0.5).abs()*100.0/b*std::f32::consts::TAU}else{x*100.0/b*std::f32::consts::TAU};
                    let y=0.2+0.6*row as f32/rows as f32+amplitude*(phase+c.to_radians()).sin();
                    p(x,y.clamp(0.05,0.95))
                }).collect();
                painter.add(egui::Shape::line(points,stroke));
            }
        }
        "SDeflector"|"UDeflector"=>{
            let radius=if value.key=="SDeflector"{a}else{c};
            let r=size*radius/220.0;
            painter.circle_stroke(center,r,stroke);
            if value.flag{arrow(&painter,center+Vec2::new(0.0,-r),p(0.5,0.05),accent);}
            if value.key=="UDeflector"&&value.target.is_some(){painter.rect_stroke(Rect::from_center_size(center,Vec2::splat(r)),0.0,accent,egui::StrokeKind::Inside);}
        }
        "Bones"=>{
            let count=c.clamp(2.0,12.0) as usize;
            let span=a/250.0;let w=b/300.0;
            for i in 0..count{
                let x=0.5-span+2.0*span*i as f32/count as f32;
                let next=0.5-span+2.0*span*(i+1) as f32/count as f32;
                let middle=(x+next)*0.5;
                painter.add(egui::Shape::closed_line(vec![p(x,0.5),p(middle,0.5-w),p(next,0.5),p(middle,0.5+w)],stroke));
                if value.flag{painter.circle_filled(p(x,0.5),theme::TOPOLOGY_VERTEX_RADIUS,accent.color);}
            }
        }
        "Ring Array"=>{
            let count=b.clamp(3.0,24.0) as usize;
            let r=size*a/220.0;
            let points:Vec<_>=(0..count).map(|i|{let angle=i as f32/count as f32*std::f32::consts::TAU+c.to_radians();center+Vec2::new(angle.cos(),angle.sin())*r}).collect();
            if value.flag{painter.add(egui::Shape::closed_line(points.clone(),stroke));}
            for point in points{painter.circle_stroke(point,theme::TOPOLOGY_VERTEX_RADIUS,accent);}
        }
        "Bomb"=>{
            let radius=size*b/240.0;let magnitude=a/100.0;
            for i in 0..12{
                let angle=(i as f32/12.0*std::f32::consts::TAU)+c.to_radians();
                let direction=Vec2::new(angle.cos(),angle.sin());
                arrow(&painter,center+direction*radius*0.2,center+direction*radius*(0.5+magnitude*0.5),stroke);
            }
        }
        _=>{
            // Forces show symbolic vectors. Values are not integrated over time.
            let span=a.abs()/250.0;
            for i in 0..5{
                let x=0.18+0.16*i as f32;
                let start=p(x,0.5-span);let end=p(x,0.5+span);
                if value.flag && matches!(value.key,"Gravity"|"Wind"){
                    arrow(&painter,p(x,0.15),center,stroke);
                }else if a<0.0{arrow(&painter,end,start,stroke);}else{arrow(&painter,start,end,stroke);}
            }
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn catalog_and_ranges(){
        assert_eq!(FORMS.len(),21);
        for form in FORMS{
            let value=Utility::new(form.key);
            assert!(supports(form.key,form.category-1));
            assert!(Locale::Es.has_translation(form.key));
            assert!(Locale::Es.has_translation(form.flag));
            for field in form.fields{assert!(Locale::Es.has_translation(field.key));assert!((field.min..=field.max).contains(&field.default));}
            assert_eq!(value.valid(),form.key!="UDeflector");
        }
    }
    #[test]
    fn required_target_and_independent_copy(){
        let mut value=Utility::new("UDeflector");
        assert!(!value.valid());
        let target=crate::sample_compounds::Operand{slot:0,name:"Sample001".into(),category:1};
        value.target=Some(crate::sample_compounds::Operand{category:2,..target.clone()});
        assert!(!value.valid());
        value.target=Some(target.clone());
        assert!(value.matches_candidates(&[target]));
        assert!(!value.matches_candidates(&[]));
        let copy=value.clone();value.values[0]=80;
        assert_ne!(copy,value);
    }
}
