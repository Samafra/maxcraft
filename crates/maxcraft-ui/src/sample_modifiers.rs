//! UI-only modifier stack state. Entries are independent of scene geometry.
//! Accepted edits are stored on the sample node and included in its undo snapshot.
use eframe::egui::{self, Pos2, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::settings_dialogs::integer;

pub(crate) const MAX_MODIFIERS: usize = 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { Bend, Taper, Twist, TurboSmooth, Extrude, Shell, Noise, Smooth, Normal, EditMesh, EditPoly, EditSpline }
const KINDS: [Kind;12] = [Kind::Bend,Kind::Taper,Kind::Twist,Kind::TurboSmooth,Kind::Extrude,Kind::Shell,Kind::Noise,Kind::Smooth,Kind::Normal,Kind::EditMesh,Kind::EditPoly,Kind::EditSpline];
impl Kind {
    fn key(self)->&'static str {
        match self { Self::Bend=>"Bend",Self::Taper=>"Taper",Self::Twist=>"Twist",Self::TurboSmooth=>"TurboSmooth",
            Self::Extrude=>"Extrude",Self::Shell=>"Shell",Self::Noise=>"Noise",Self::Smooth=>"Smooth",Self::Normal=>"Normal",
            Self::EditMesh=>"Edit Mesh",Self::EditPoly=>"Edit Poly",Self::EditSpline=>"Edit Spline" }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Modifier {
    kind:Kind,
    // Empty custom name uses the localized catalogue name.
    name:String,
    enabled:bool,
    values:[i32;3],
    axis:usize,
    flag:bool,
    level:usize,
    topology:crate::sample_topology::Topology,
    spline:Option<crate::sample_splines::Spline>,
}
impl Modifier {
    fn new(kind:Kind)->Self {
        let values=match kind {
            Kind::TurboSmooth=>[1,0,0],Kind::Extrude=>[10,1,0],Kind::Shell=>[0,10,1],
            Kind::Noise=>[10,20,0],Kind::Smooth=>[30,0,0],_=>[0;3],
        };
        Self {kind,name:String::new(),enabled:true,values,axis:2,flag:false,level:0,topology:Default::default(),spline:(kind==Kind::EditSpline).then(crate::sample_splines::Spline::default)}
    }
    fn label(&self,locale:Locale)->String {
        if self.name.is_empty(){locale.text(self.kind.key()).to_owned()}else{self.name.clone()}
    }
    fn parameters(&mut self,ui:&mut egui::Ui,locale:Locale){
        match self.kind {
            Kind::Bend|Kind::Twist=>{
                integer(ui,locale,"Angle",&mut self.values[0],-360,360);
                integer(ui,locale,"Direction",&mut self.values[1],-360,360);
                self.axis_ui(ui,locale);
                ui.checkbox(&mut self.flag,locale.text("Limit Effect"));
                if self.flag{integer(ui,locale,"Effect Limit (%)",&mut self.values[2],0,100);}
            }
            Kind::Taper=>{
                integer(ui,locale,"Amount (%)",&mut self.values[0],-90,200);
                integer(ui,locale,"Curve (%)",&mut self.values[1],-100,100);
                self.axis_ui(ui,locale);
                ui.checkbox(&mut self.flag,locale.text("Symmetry"));
            }
            Kind::TurboSmooth=>{
                integer(ui,locale,"Iterations",&mut self.values[0],0,4);
                ui.checkbox(&mut self.flag,locale.text("Isoline Display"));
            }
            Kind::Extrude=>{
                integer(ui,locale,"Amount",&mut self.values[0],-100,100);
                integer(ui,locale,"Segments",&mut self.values[1],1,32);
                ui.checkbox(&mut self.flag,locale.text("Cap End"));
            }
            Kind::Shell=>{
                integer(ui,locale,"Inner Amount",&mut self.values[0],0,100);
                integer(ui,locale,"Outer Amount",&mut self.values[1],0,100);
                integer(ui,locale,"Segments",&mut self.values[2],1,32);
            }
            Kind::Noise=>{
                integer(ui,locale,"Strength",&mut self.values[0],0,100);
                integer(ui,locale,"Scale",&mut self.values[1],1,100);
                integer(ui,locale,"Seed",&mut self.values[2],0,999);
                ui.checkbox(&mut self.flag,locale.text("Fractal"));
            }
            Kind::Smooth=>{
                integer(ui,locale,"Threshold",&mut self.values[0],0,180);
                ui.checkbox(&mut self.flag,locale.text("Auto Smooth"));
            }
            Kind::Normal=>{ui.checkbox(&mut self.flag,locale.text("Flip Normals"));}
            Kind::EditSpline=>{
                if let Some(spline)=&mut self.spline{spline.show(ui,locale);}
            }
            Kind::EditMesh|Kind::EditPoly=>{
                ui.label(locale.text("Sub-Object Levels"));
                ui.horizontal_wrapped(|ui|{
                    for (i,key) in ["Object","Vertex","Edge","Border","Polygon","Element"].iter().enumerate(){
                        ui.add_enabled_ui(self.kind!=Kind::EditMesh || i!=3,|ui|{
                            ui.selectable_value(&mut self.level,i,locale.text(key));
                        });
                    }
                });
                self.topology.show(ui,locale,self.level,self.kind==Kind::EditPoly);
            }
        }
    }
    fn axis_ui(&mut self,ui:&mut egui::Ui,locale:Locale){
        ui.horizontal_wrapped(|ui|{
            ui.label(locale.text("Axis"));
            for (i,key) in ["X","Y","Z"].iter().enumerate(){ui.radio_value(&mut self.axis,i,locale.text(key));}
        });
    }
}
/// Stored in node metadata, never serialized as real scene geometry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stack { entries:Vec<Modifier>, primitive:Option<crate::create_panel::Primitive>, compound:Option<crate::sample_compounds::Compound>, device:Option<crate::sample_lights_cameras::Device>, utility:Option<crate::sample_utilities::Utility> }
impl Stack {
    fn add(&mut self,entry:Modifier)->bool{
        if self.entries.len()>=MAX_MODIFIERS{return false;}
        self.entries.push(entry);true
    }
    fn len(&self)->usize{self.entries.len()}
    // Created spline samples start with an editable spline entry, not a real base object.
    pub(crate) fn from_spline(spline:crate::sample_splines::Spline)->Self{
        let mut modifier=Modifier::new(Kind::EditSpline);
        modifier.spline=Some(spline);
        Self{entries:vec![modifier],primitive:None,compound:None,device:None,utility:None}
    }
    pub(crate) fn from_primitive(primitive:crate::create_panel::Primitive)->Self{
        Self{entries:Vec::new(),primitive:Some(primitive),compound:None,device:None,utility:None}
    }
    pub(crate) fn from_compound(compound:crate::sample_compounds::Compound)->Self{
        Self{entries:Vec::new(),primitive:None,compound:Some(compound),device:None,utility:None}
    }
    pub(crate) fn from_device(device:crate::sample_lights_cameras::Device)->Self{
        Self{entries:Vec::new(),primitive:None,compound:None,device:Some(device),utility:None}
    }
    pub(crate) fn from_utility(utility:crate::sample_utilities::Utility)->Self{
        Self{entries:Vec::new(),primitive:None,compound:None,device:None,utility:Some(utility)}
    }
    fn base_key(&self)->&'static str{
        self.primitive.as_ref().map(crate::create_panel::Primitive::key)
            .or_else(||self.compound.as_ref().map(crate::sample_compounds::Compound::key))
            .or_else(||self.device.as_ref().map(crate::sample_lights_cameras::Device::key))
            .or_else(||self.utility.as_ref().map(crate::sample_utilities::Utility::key)).unwrap_or("Base Sample")
    }
    fn valid(&self)->bool{
        self.primitive.as_ref().is_none_or(crate::create_panel::Primitive::valid)
            && self.compound.as_ref().is_none_or(crate::sample_compounds::Compound::valid)
            && self.device.as_ref().is_none_or(crate::sample_lights_cameras::Device::valid)
            && self.utility.as_ref().is_none_or(crate::sample_utilities::Utility::valid)
    }
    #[cfg(test)]
    pub(crate) fn example()->Self{
        let mut stack=Self::default();
        stack.add(Modifier::new(Kind::Bend));
        stack
    }
    fn move_entry(&mut self,index:usize,up:bool)->Option<usize>{
        let target=if up {index.checked_add(1)?}else{index.checked_sub(1)?};
        if index>=self.len() || target>=self.len(){return None;}
        self.entries.swap(index,target);Some(target)
    }
}
#[derive(Clone)]
struct Draft {
    target:usize,
    baseline:Stack,
    stack:Stack,
    baseline_kind:crate::viewport_operations::CloneKind,
    unique:bool,
}
pub(crate) struct Change {
    pub(crate) target:usize,
    pub(crate) stack:Stack,
    pub(crate) unique:bool,
}
#[derive(Default)]
pub(crate) struct Editor {
    pinned:Option<usize>,
    draft:Option<Draft>,
    selected:Option<usize>,
    search:String,
    clipboard:Option<Modifier>,
    favorites:u16,
    end_result:bool,
    show_sets:bool,
    favorites_only: bool,
}
impl Editor {
    pub(crate) fn target(&mut self,selection:Option<usize>,count:usize)->Option<usize>{
        if self.pinned.is_some_and(|id|id>=count){self.pinned=None;}
        self.pinned.or(selection)
    }
    pub(crate) fn clear_target(&mut self){
        self.pinned=None;self.draft=None;self.selected=None;
    }
    // Resolve the shared draft even when Modify is hidden or the ribbon is minimized.
    pub(crate) fn prepare(&mut self,target:usize,node:&crate::sample_objects::Node,kind:crate::viewport_operations::CloneKind){
        // Selection changes or undo/redo invalidate stale drafts. No implicit commit.
        let replace=self.draft.as_ref().is_none_or(|d|d.target!=target || d.baseline!=node.modifiers || d.baseline_kind!=kind);
        if replace{
            self.draft=Some(Draft{target,baseline:node.modifiers.clone(),stack:node.modifiers.clone(),baseline_kind:kind,unique:false});
            self.selected=None;self.end_result=true;
        }
    }

    fn edit_level(key:&str)->Option<usize>{
        ["Object","Vertex","Edge","Border","Polygon","Element"].iter().position(|name|*name==key)
    }

    fn selected_edit(&self)->Option<&Modifier>{
        self.draft.as_ref()?.stack.entries.get(self.selected?).filter(|m|matches!(m.kind,Kind::EditMesh|Kind::EditPoly))
    }

    pub(crate) fn ribbon_context(&self,target:usize,editable:bool)->crate::ribbon::Context{
        let mut context=crate::ribbon::Context{present:true,..Default::default()};
        if !editable{return context;}
        let Some(draft)=self.draft.as_ref() else{return context;};
        context.enabled.extend(["Pin Stack","Show End Result"]);
        if self.pinned==Some(target){context.active.push("Pin Stack");}
        if self.end_result{context.active.push("Show End Result");}
        if draft.stack.len()<MAX_MODIFIERS{context.enabled.push("Apply Edit Poly Mod");}
        if draft.stack.entries.iter().any(|m|matches!(m.kind,Kind::EditMesh|Kind::EditPoly)){context.enabled.push("Select Edit Modifier");}
        if let Some(m)=self.selected_edit(){
            let poly=m.kind==Kind::EditPoly;
            for key in ["Object","Vertex","Edge","Border","Polygon","Element"]{
                let level=Self::edit_level(key).unwrap_or(0);
                if poly || level!=3{context.enabled.push(key);}
                if level==m.level{context.active.push(key);}
            }
            for &key in crate::ribbon::TOPOLOGY_TOOLS{
                if m.topology.ribbon_enabled(key,m.level,poly){context.enabled.push(key);}
                if m.topology.ribbon_active(key,m.level,poly){context.active.push(key);}
            }
        }
        context
    }

    pub(crate) fn ribbon_action(&mut self,key:&str,target:usize,editable:bool)->bool{
        if !self.ribbon_context(target,editable).enabled.contains(&key){return false;}
        let Some(draft)=self.draft.as_mut() else{return false;};
        match key {
            "Pin Stack"=>self.pinned=if self.pinned==Some(target){None}else{Some(target)},
            "Show End Result"=>self.end_result = !self.end_result,
            "Apply Edit Poly Mod"=>{
                draft.stack.add(Modifier::new(Kind::EditPoly));
                self.selected=Some(draft.stack.len()-1);
            }
            "Select Edit Modifier"=>self.selected=draft.stack.entries.iter().rposition(|m|matches!(m.kind,Kind::EditMesh|Kind::EditPoly)),
            _=>{
                let Some(m)=self.selected.and_then(|i|draft.stack.entries.get_mut(i)) else{return false;};
                if let Some(level)=Self::edit_level(key){m.level=level;}
                else{return m.topology.ribbon_action(key,m.level,m.kind==Kind::EditPoly);}
            }
        }
        true
    }

    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale,target:usize,context:(&crate::sample_objects::Node,&[crate::sample_compounds::Operand]),kind:crate::viewport_operations::CloneKind,editable:bool)->Option<Change>{
        let (node,candidates)=context;
        self.prepare(target,node,kind);
        let draft=self.draft.as_mut()?;
        ui.strong(&node.name);
        ui.weak(locale.text("Sample modifier stack — no mesh evaluation"));
        ui.horizontal_wrapped(|ui|{
            let mut pin=self.pinned==Some(target);
            if ui.checkbox(&mut pin,locale.text("Pin Stack")).changed(){self.pinned=pin.then_some(target);}
            ui.checkbox(&mut self.end_result,locale.text("Show End Result"));
        });
        if !editable{ui.weak(locale.text("Object is hidden or frozen"));}
        egui::ScrollArea::vertical().id_salt("sample_modifier_scroll").max_height(theme::MODIFIER_SCROLL_HEIGHT).show(ui,|ui|{
            ui.add_enabled_ui(editable,|ui|{
                ui.label(locale.text("Modifier List"));
                ui.checkbox(&mut self.favorites_only, locale.text("Favorite Modifiers Only"));
                ui.label(format!("{}: {} / {MAX_MODIFIERS}", locale.text("Modifier Stack"), draft.stack.len()));
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(locale.text("Search Modifiers")).desired_width(ui.available_width()));
                let search=self.search.to_lowercase();
                egui::ComboBox::from_id_salt("modifier_catalog").selected_text(locale.text("Add Modifier")).width(ui.available_width().min(theme::GEOMETRY_SELECTOR_WIDTH)).show_ui(ui,|ui|{
                    for (index, modifier) in KINDS.into_iter().enumerate(){
                        if self.favorites_only && self.favorites & (1_u16 << index) == 0 { continue; }
                        let label=locale.text(modifier.key());
                        if !label.to_lowercase().contains(&search)&&!modifier.key().to_lowercase().contains(&search){continue;}
                        if ui.add_enabled(draft.stack.len()<MAX_MODIFIERS,egui::Button::new(label)).clicked(){
                            draft.stack.add(Modifier::new(modifier));self.selected=Some(draft.stack.len()-1);ui.close_menu();
                        }
                    }
                });
                if ui.button(locale.text("Configure Modifier Sets")).clicked(){self.show_sets = !self.show_sets;}
                if self.show_sets{
                    ui.weak(locale.text("Favorite Modifiers"));
                    for (i,modifier) in KINDS.iter().enumerate(){
                        let bit=1_u16<<i;let mut on=self.favorites&bit!=0;
                        if ui.checkbox(&mut on,locale.text(modifier.key())).changed(){
                            if on{self.favorites|=bit;}else{self.favorites&=!bit;}
                        }
                    }
                }
                ui.horizontal_wrapped(|ui|{
                    for (i,modifier) in KINDS.iter().enumerate(){
                        if self.favorites&(1_u16<<i)!=0 && ui.add_enabled(draft.stack.len()<MAX_MODIFIERS,egui::Button::new(locale.text(modifier.key()))).clicked(){
                            draft.stack.add(Modifier::new(*modifier));self.selected=Some(draft.stack.len()-1);
                        }
                    }
                });
                if draft.stack.len()==MAX_MODIFIERS{ui.weak(locale.text("Modifier limit reached (16)"));}
                ui.separator();ui.strong(locale.text("Modifier Stack"));
                // Display the top of the stack first; evaluation order is bottom to top.
                for (i,modifier) in draft.stack.entries.iter_mut().enumerate().rev(){
                    ui.push_id(i,|ui|{
                        ui.horizontal_wrapped(|ui|{
                            ui.checkbox(&mut modifier.enabled,"").on_hover_text(locale.text("Enable Modifier"));
                            if ui.selectable_label(self.selected==Some(i),modifier.label(locale)).clicked(){self.selected=Some(i);}
                        });
                    });
                }
                let base_key=draft.stack.base_key();
                if ui.selectable_label(self.selected.is_none(),locale.text(base_key)).clicked(){self.selected=None;}
                ui.horizontal_wrapped(|ui|{
                    if let Some(i)=self.selected.filter(|i|*i<draft.stack.len()){
                        if ui.add_enabled(i+1<draft.stack.len(),egui::Button::new(locale.text("Move Up"))).clicked(){self.selected=draft.stack.move_entry(i,true);}
                        else if ui.add_enabled(i>0,egui::Button::new(locale.text("Move Down"))).clicked(){self.selected=draft.stack.move_entry(i,false);}
                        else if ui.button(locale.text("Copy Modifier")).clicked(){self.clipboard=Some(draft.stack.entries[i].clone());}
                        else if ui.button(locale.text("Remove Modifier")).clicked(){
                            draft.stack.entries.remove(i);self.selected=None;
                        }
                    }
                    let paste=ui.add_enabled(self.clipboard.is_some() && draft.stack.len()<MAX_MODIFIERS,egui::Button::new(locale.text("Paste Modifier"))).clicked();
                    if let Some(entry)=self.clipboard.clone().filter(|_|paste){draft.stack.add(entry);self.selected=Some(draft.stack.len()-1);}
                    if ui.add_enabled(kind!=crate::viewport_operations::CloneKind::Copy && !draft.unique,egui::Button::new(locale.text("Make Unique"))).clicked(){draft.unique=true;}
                });
                if let Some(primitive)=draft.stack.primitive.as_mut().filter(|_|self.selected.is_none()){
                    ui.separator();ui.strong(locale.text("Parameters"));
                    ui.push_id("primitive_base",|ui|primitive.show(ui,locale));
                }
                if let Some(compound)=draft.stack.compound.as_mut().filter(|_|self.selected.is_none()){
                    ui.separator();
                    ui.push_id("compound_base",|ui|compound.show(ui,locale));
                }
                if let Some(device)=draft.stack.device.as_mut().filter(|_|self.selected.is_none()){
                    ui.separator();
                    ui.push_id("device_base",|ui|device.show(ui,locale,candidates));
                }
                if let Some(utility)=draft.stack.utility.as_mut().filter(|_|self.selected.is_none()){
                    ui.separator();
                    ui.push_id("utility_base",|ui|utility.show(ui,locale,candidates));
                }
                if let Some((i,modifier))=self.selected.and_then(|i|draft.stack.entries.get_mut(i).map(|modifier|(i,modifier))){
                    ui.push_id(("modifier_parameters",i),|ui|{
                        ui.separator();ui.strong(format!("{} — {}",locale.text("Parameters"),locale.text(modifier.kind.key())));
                        ui.label(locale.text("Rename Modifier"));
                        ui.add(egui::TextEdit::singleline(&mut modifier.name).char_limit(64).hint_text(locale.text(modifier.kind.key())));
                        modifier.parameters(ui,locale);
                        if ui.button(locale.text("Reset")).clicked(){
                            let name=modifier.name.clone();let enabled=modifier.enabled;
                            let spline=modifier.spline.as_ref().map(crate::sample_splines::Spline::reset);
                            *modifier=Modifier::new(modifier.kind);modifier.name=name;modifier.enabled=enabled;
                            if spline.is_some(){modifier.spline=spline;}
                        }
                    });
                }
            });
            ui.separator();
            // Spline entries provide their own interactive diagram in Parameters.
            if !(self.selected.is_none() && (draft.stack.primitive.is_some() || draft.stack.compound.is_some() || draft.stack.device.is_some() || draft.stack.utility.is_some())) && self.selected.and_then(|i|draft.stack.entries.get(i)).is_none_or(|m|m.kind!=Kind::EditSpline){
                preview(ui,locale,&draft.stack,if self.end_result{draft.stack.len()}else{self.selected.map_or(0,|i|i+1)});
            }
        });
        let changed=draft.stack!=draft.baseline || draft.unique;
        let (accept,cancel)=ui.horizontal_wrapped(|ui|{
            let accept=ui.add_enabled(editable && changed && draft.stack.valid(),egui::Button::new(locale.text("Apply"))).clicked();
            let cancel=ui.add_enabled(changed,egui::Button::new(locale.text("Cancel"))).clicked();
            (accept,cancel)
        }).inner;
        if cancel {
            draft.stack=draft.baseline.clone();
            draft.unique=false;
            self.selected=self.selected.filter(|i|*i<draft.stack.len());
            return None;
        }
        if accept{
            let change=Change{target,stack:draft.stack.clone(),unique:draft.unique};
            draft.baseline=draft.stack.clone();
            if draft.unique{draft.baseline_kind=crate::viewport_operations::CloneKind::Copy;}
            draft.unique=false;
            return Some(change);
        }
        None
    }
}

// Bounded, explicitly schematic 2D lattice. It is not a modifier evaluator
// and is never used for viewport hit tests, snapping or object transforms.
fn schematic(mut p:Vec2,stack:&Stack,count:usize)->Vec2{
    for m in stack.entries.iter().take(count).filter(|m|m.enabled){
        let a=m.values[0] as f32;
        let b=m.values[1] as f32;
        let mut q=if m.axis==0{Vec2::new(p.y,p.x)}else{p};
        match m.kind{
            Kind::Bend=>{
                let t=if m.flag{(m.values[2] as f32/100.0).max(0.01)}else{1.0};
                q.x+=a/360.0*q.y.clamp(-t,t).powi(2)*(1.0+b/720.0);
            }
            Kind::Taper=>{q.x*=1.0+(a/200.0)*if m.flag{q.y.abs()}else{q.y}+b/200.0*q.y.powi(2);}
            Kind::Twist=>{q.x*=(a.to_radians()*q.y*0.5).cos();q.x+=b/720.0*q.y;}
            Kind::Noise=>{q.x+=a/500.0*(q.y*(2.0+b/10.0)+m.values[2] as f32).sin();}
            Kind::Extrude=>{q.y*=1.0+a/200.0;}
            Kind::Shell=>{q*=1.0+(b-a)/300.0;}
            _=>{}
        }
        p=if m.axis==0{Vec2::new(q.y,q.x)}else{q};
        p.x=p.x.clamp(-2.0,2.0);p.y=p.y.clamp(-2.0,2.0);
    }
    p
}
fn preview(ui:&mut egui::Ui,locale:Locale,stack:&Stack,count:usize){
    ui.weak(locale.text("Illustrative modifier preview"));
    let width=ui.available_width().clamp(1.0,theme::MODIFIER_PREVIEW_WIDTH);
    let (area,_)=ui.allocate_exact_size(Vec2::new(width,theme::MODIFIER_PREVIEW_HEIGHT),egui::Sense::hover());
    let painter=ui.painter_at(area);
    painter.rect_filled(area,0.0,theme::VIEW_PERSPECTIVE);
    let subdivisions=stack.entries.iter().take(count).filter(|m|m.enabled && m.kind==Kind::TurboSmooth).map(|m|m.values[0] as usize).max().unwrap_or(0);
    let n=4+subdivisions*2;
    let point=|x:f32,y:f32|->Pos2{
        let p=schematic(Vec2::new(x,y),stack,count);
        area.center()+p*(area.width().min(area.height())*0.21)
    };
    for i in 0..=n{
        let t = -1.0+2.0*i as f32/n as f32;
        let horizontal=(0..=n*2).map(|j|point(-1.0+2.0*j as f32/(n*2) as f32,t)).collect();
        let vertical=(0..=n*2).map(|j|point(t,-1.0+2.0*j as f32/(n*2) as f32)).collect();
        painter.add(egui::Shape::line(horizontal,Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::STYLE_BLUE)));
        painter.add(egui::Shape::line(vertical,Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::STYLE_BLUE)));
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn bounded_stack_order_and_independent_copy(){
        let mut stack=Stack::default();
        assert!(stack.add(Modifier::new(Kind::Bend)));
        assert!(stack.add(Modifier::new(Kind::Taper)));
        assert_eq!(stack.move_entry(0,true),Some(1));
        assert_eq!(stack.entries[0].kind,Kind::Taper);
        let mut other=stack.clone();other.entries[0].enabled=false;
        assert!(stack.entries[0].enabled);
        for _ in 2..MAX_MODIFIERS{assert!(stack.add(Modifier::new(Kind::Normal)));}
        assert!(!stack.add(Modifier::new(Kind::Normal)));
    }
    #[test]
    fn schematic_is_bounded_and_respects_disabled_and_partial_stack(){
        let mut stack=Stack::default();
        let mut bend=Modifier::new(Kind::Bend);bend.values[0]=90;
        stack.add(bend);
        let p=Vec2::new(0.5,0.5);
        assert_eq!(schematic(p,&stack,0),p);
        assert_ne!(schematic(p,&stack,1),p);
        stack.entries[0].enabled=false;
        assert_eq!(schematic(p,&stack,1),p);
    }
    #[test]
    fn copied_edit_modifier_retains_independent_topology_state(){
        let mut original=Modifier::new(Kind::EditPoly);
        original.topology=crate::sample_topology::Topology::example();
        original.level=1;
        let mut copy=original.clone();
        assert_eq!(copy,original);
        copy.topology=Default::default();
        assert_ne!(copy,original);
        assert_eq!(original.topology,crate::sample_topology::Topology::example());
    }
    #[test]
    fn ribbon_shares_editor_draft_and_context(){
        let node=crate::sample_objects::Node::default();
        let mut editor=Editor::default();
        editor.prepare(0,&node,crate::viewport_operations::CloneKind::Copy);
        assert!(!editor.ribbon_action("Vertex",0,true));
        assert!(editor.ribbon_action("Apply Edit Poly Mod",0,true));
        assert!(editor.ribbon_action("Vertex",0,true));
        assert!(editor.ribbon_action("Select All",0,true));
        assert!(editor.ribbon_context(0,true).active.contains(&"Vertex"));
        assert!(!editor.ribbon_action("Extrude",0,true));
        assert!(!editor.ribbon_action("Polygon",0,false));
        editor.prepare(0,&node,crate::viewport_operations::CloneKind::Copy);
        assert!(editor.ribbon_context(0,true).active.contains(&"Vertex"));
        assert_eq!(editor.draft.as_ref().unwrap().stack.len(),1);
        assert!(editor.ribbon_action("Pin Stack",0,true));
        assert_eq!(editor.target(Some(1),2),Some(0));
    }
    #[test]
    fn modifier_catalog_is_localized(){
        for kind in KINDS{assert!(Locale::Es.has_translation(kind.key()),"{}",kind.key());}
    }
}
