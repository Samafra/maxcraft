//! Original bounded 2D spline playground. All values are session metadata,
//! not scene geometry, and never participate in real viewport hit testing.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::settings_dialogs::integer;

const MAX_KNOTS:usize=32;
const TYPES:[&str;4]=["Corner","Smooth","Bezier","Bezier Corner"];
const LEVELS:[&str;4]=["Object","Vertex","Segment","Spline"];
const RECIPES:[&str;9]=["Refine","Insert","Weld","Break","Connect","Fillet","Chamfer","Outline","Close"];
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) enum Kind{#[default] Line,Rectangle,Circle,Ellipse,Arc,NGon,Star,Helix}
impl Kind{
    pub(crate) fn for_key(key:&str)->Option<Self>{
        Some(match key{
            "Line"=>Self::Line,"Rectangle"=>Self::Rectangle,"Circle"=>Self::Circle,"Ellipse"=>Self::Ellipse,
            "Arc"=>Self::Arc,"NGon"=>Self::NGon,"Star"=>Self::Star,"Helix"=>Self::Helix,_=>return None,
        })
    }
    pub(crate) fn key(self)->&'static str{match self{
        Self::Line=>"Line",Self::Rectangle=>"Rectangle",Self::Circle=>"Circle",Self::Ellipse=>"Ellipse",
        Self::Arc=>"Arc",Self::NGon=>"NGon",Self::Star=>"Star",Self::Helix=>"Helix",
    }}
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Knot{xy:[i32;2],kind:usize,in_handle:[i32;2],out_handle:[i32;2]}
impl Knot{
    fn new(x:i32,y:i32,kind:usize)->Self{Self{xy:[x,y],kind,in_handle:[-100,0],out_handle:[100,0]}}
    fn point(&self)->Vec2{Vec2::new(self.xy[0] as f32,self.xy[1] as f32)/1000.0}
    fn handle(&self,incoming:bool)->Vec2{
        let [x,y]=if incoming{self.in_handle}else{self.out_handle};
        Vec2::new(x as f32,y as f32)/1000.0
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Recipe{tool:&'static str,level:usize,selected:u64,amount:i32}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Spline{
    kind:Kind,initial:[i32;4],knots:Vec<Knot>,closed:bool,level:usize,selected:[u64;4],
    steps:i32,adaptive:bool,optimize:bool,renderable:bool,viewport_renderable:bool,thickness:i32,sides:i32,
    tool:Option<&'static str>,amount:i32,recipe:Option<Recipe>,
}
impl Default for Spline{
    fn default()->Self{Self::from_parameters(Kind::Line,[60,40,6,180])}
}
fn bit(i:usize)->u64{1_u64<<i}
fn mask(n:usize)->u64{bit(n)-1}
impl Spline{
    fn from_parameters(kind:Kind,values:[i32;4])->Self{
        let [a,b,n,angle]=values;
        let mut knots=Vec::new();
        let mut closed=false;
        let rx=(a as f32*4.0).clamp(20.0,420.0);
        let ry=(b as f32*4.0).clamp(20.0,420.0);
        let mut add=|x:f32,y:f32,k:usize|knots.push(Knot::new(x.round() as i32,y.round() as i32,k));
        match kind{
            Kind::Line=>{add(100.0,700.0,0);add(350.0,300.0,0);add(650.0,700.0,0);add(900.0,300.0,0);}
            Kind::Rectangle=>{
                closed=true;
                for (x,y) in [(-rx,-ry),(rx,-ry),(rx,ry),(-rx,ry)]{add(500.0+x,500.0+y,0);}
            }
            Kind::Helix=>{
                // Orthographic spiral projection only, no 3D helix construction.
                let turns=n.clamp(1,4) as f32;
                for i in 0..=24{
                    let t=i as f32/24.0;
                    let phase=t*turns*std::f32::consts::TAU;
                    add(500.0+rx*(0.25+0.75*t)*phase.cos(),500.0+ry*(0.25+0.75*t)*phase.sin(),1);
                }
            }
            _=>{
                closed=kind!=Kind::Arc;
                let count=match kind{Kind::NGon=>n.clamp(3,16),Kind::Star=>2*n.clamp(3,16),Kind::Arc=>8,_=>8};
                let sweep=if kind==Kind::Arc{(angle as f32).to_radians()}else{std::f32::consts::TAU};
                for i in 0..count{
                    let t=i as f32/if closed{count as f32}else{(count-1) as f32};
                    let phase=t*sweep-std::f32::consts::FRAC_PI_2;
                    let radius=if kind==Kind::Star && i%2==1{(b as f32/a.max(1) as f32).clamp(0.1,0.95)}else{1.0};
                    let y_radius=if kind==Kind::Ellipse{ry}else{rx};
                    let k=usize::from(matches!(kind,Kind::Circle|Kind::Ellipse|Kind::Arc));
                    add(500.0+rx*radius*phase.cos(),500.0+y_radius*radius*phase.sin(),k);
                }
            }
        }
        Self{kind,initial:values,knots,closed,level:0,selected:[0;4],steps:6,adaptive:false,optimize:true,
            renderable:false,viewport_renderable:false,thickness:2,sides:12,tool:None,amount:10,recipe:None}
    }
    pub(crate) fn reset(&self)->Self{Self::from_parameters(self.kind,self.initial)}
    fn segments(&self)->usize{self.knots.len().saturating_sub(usize::from(!self.closed))}
    fn count(&self)->usize{match self.level{1=>self.knots.len(),2=>self.segments(),3=>1,_=>0}}
    fn segment(&self,i:usize)->(usize,usize){(i,(i+1)%self.knots.len())}
    fn tangent(&self,i:usize)->Vec2{
        let p=self.knots[i].point();
        let prev=if i>0{self.knots[i-1].point()}else if self.closed{self.knots[self.knots.len()-1].point()}else{p};
        let next=if i+1<self.knots.len(){self.knots[i+1].point()}else if self.closed{self.knots[0].point()}else{p};
        (next-prev)/6.0
    }
    fn controls(&self,i:usize)->[Vec2;4]{
        let (a,b)=self.segment(i);
        let (p,q)=(self.knots[a].point(),self.knots[b].point());
        let outgoing=match self.knots[a].kind{0=>(q-p)/3.0,1=>self.tangent(a),_=>self.knots[a].handle(false)};
        let incoming=match self.knots[b].kind{0=>(p-q)/3.0,1=> -self.tangent(b),_=>self.knots[b].handle(true)};
        [p,p+outgoing,q+incoming,q]
    }
    fn evaluate(&self,i:usize,t:f32)->Vec2{
        let [a,b,c,d]=self.controls(i);let s=1.0-t;
        a*s.powi(3)+b*(3.0*s*s*t)+c*(3.0*s*t*t)+d*t.powi(3)
    }
    fn select(&mut self,i:usize,toggle:bool){
        if i>=self.count(){return;}
        if toggle{self.selected[self.level]^=bit(i);}else{self.selected[self.level]=bit(i);}
    }
    fn grow_shrink(&mut self,grow:bool){
        let count=self.count();if count==0 || self.level==3{return;}
        let current=self.selected[self.level];let mut result=current;
        for i in 0..count{
            let neighbors=[if i>0{Some(i-1)}else if self.closed{Some(count-1)}else{None},
                if i+1<count{Some(i+1)}else if self.closed{Some(0)}else{None}];
            if grow && neighbors.iter().flatten().any(|j|current&bit(*j)!=0){result|=bit(i);}
            if !grow && neighbors.iter().flatten().any(|j|current&bit(*j)==0){result &= !bit(i);}
        }
        self.selected[self.level]=result&mask(count);
    }
    fn reverse(&mut self){
        self.knots.reverse();
        for knot in &mut self.knots{std::mem::swap(&mut knot.in_handle,&mut knot.out_handle);}
        self.selected=[0;4];
        self.recipe=None;
    }
    fn refine(&mut self)->bool{
        if self.level!=2||self.selected[2].count_ones()!=1||self.knots.len()>=MAX_KNOTS{return false;}
        let i=self.selected[2].trailing_zeros() as usize;
        if i>=self.segments(){return false;}
        let p=self.evaluate(i,0.5)*1000.0;
        self.knots.insert(i+1,Knot::new(p.x.round() as i32,p.y.round() as i32,0));
        self.selected=[0;4];self.recipe=None;true
    }
    fn valid_recipe(&self,key:&str)->bool{
        let n=self.selected[self.level].count_ones();
        match key{
            "Refine"|"Insert"=>self.level==2&&n==1,
            "Weld"|"Connect"=>self.level==1&&n>=2,
            "Break"|"Fillet"|"Chamfer"=>self.level==1&&n>=1,
            "Outline"|"Close"=>self.level==3&&n==1,
            _=>false,
        }
    }
    fn interpolation(&mut self,ui:&mut egui::Ui,locale:Locale){
        egui::CollapsingHeader::new(locale.text("Interpolation")).default_open(true).show(ui,|ui|{
            integer(ui,locale,"Steps",&mut self.steps,1,24);
            ui.checkbox(&mut self.adaptive,locale.text("Adaptive"));
            ui.checkbox(&mut self.optimize,locale.text("Optimize"));
        });
    }
    fn rendering(&mut self,ui:&mut egui::Ui,locale:Locale){
        egui::CollapsingHeader::new(locale.text("Rendering")).show(ui,|ui|{
            ui.checkbox(&mut self.renderable,locale.text("Enable In Renderer"));
            ui.checkbox(&mut self.viewport_renderable,locale.text("Enable In Viewport"));
            ui.add_enabled_ui(self.renderable||self.viewport_renderable,|ui|{
                integer(ui,locale,"Thickness",&mut self.thickness,1,30);
                integer(ui,locale,"Sides",&mut self.sides,3,32);
            });
            ui.weak(locale.text("Rendering settings only; no mesh generated."));
        });
    }
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale){
        ui.weak(locale.text("Interactive spline sample — no scene geometry"));
        ui.strong(locale.text(self.kind.key()));
        ui.horizontal_wrapped(|ui|{
            for (i,key) in LEVELS.iter().enumerate(){ui.selectable_value(&mut self.level,i,locale.text(key));}
        });
        diagram(self,ui,true);
        ui.weak(format!("{}: {}/{}",locale.text("Selected Components"),self.selected[self.level].count_ones(),self.count()));
        ui.add_enabled_ui(self.level!=0,|ui|{
            egui::CollapsingHeader::new(locale.text("Selection")).default_open(true).show(ui,|ui|{
                ui.horizontal_wrapped(|ui|{
                    if ui.button(locale.text("Select All")).clicked(){self.selected[self.level]=mask(self.count());}
                    if ui.button(locale.text("Select None")).clicked(){self.selected[self.level]=0;}
                    if ui.button(locale.text("Select Invert")).clicked(){self.selected[self.level] = !self.selected[self.level]&mask(self.count());}
                    if ui.add_enabled(self.level!=3,egui::Button::new(locale.text("Grow"))).clicked(){self.grow_shrink(true);}
                    if ui.add_enabled(self.level!=3,egui::Button::new(locale.text("Shrink"))).clicked(){self.grow_shrink(false);}
                });
            });
        });
        if self.level==1{
            let selected=self.selected[1];
            ui.add_enabled_ui(selected!=0,|ui|{
                ui.label(locale.text("Vertex Type"));
                ui.horizontal_wrapped(|ui|{
                    for (kind,key) in TYPES.iter().enumerate(){
                        let active=selected!=0 && self.knots.iter().enumerate().filter(|(i,_)|selected&bit(*i)!=0).all(|(_,k)|k.kind==kind);
                        if ui.selectable_label(active,locale.text(key)).clicked(){
                            for (i,k) in self.knots.iter_mut().enumerate(){if selected&bit(i)!=0{k.kind=kind;}}
                        }
                    }
                });
                if let Some(k)=self.knots.get_mut(selected.trailing_zeros() as usize).filter(|_|selected.count_ones()==1){
                    integer(ui,locale,"X",&mut k.xy[0],0,1000);integer(ui,locale,"Y",&mut k.xy[1],0,1000);
                    if k.kind>=2{
                        integer(ui,locale,"Incoming X",&mut k.in_handle[0],-400,400);
                        integer(ui,locale,"Incoming Y",&mut k.in_handle[1],-400,400);
                        if k.kind==2{k.out_handle=[-k.in_handle[0],-k.in_handle[1]];}
                        ui.add_enabled_ui(k.kind==3,|ui|{
                            integer(ui,locale,"Outgoing X",&mut k.out_handle[0],-400,400);
                            integer(ui,locale,"Outgoing Y",&mut k.out_handle[1],-400,400);
                        });
                    }
                }
            });
        }
        egui::CollapsingHeader::new(locale.text("Geometry")).default_open(true).show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(self.level==3 && self.selected[3]!=0,egui::Button::new(locale.text("Reverse"))).clicked(){self.reverse();}
                if ui.add_enabled(self.level==3 && self.selected[3]!=0 && self.knots.len()>=3,egui::Button::new(locale.text(if self.closed{"Open Spline"}else{"Close Spline"}))).clicked(){
                    self.closed = !self.closed;self.selected[2]=0;self.recipe=None;
                }
                if ui.add_enabled(self.level==2 && self.selected[2].count_ones()==1 && self.knots.len()<MAX_KNOTS,egui::Button::new(locale.text("Insert Sample Knot"))).clicked(){self.refine();}
            });
            ui.weak(locale.text("Tool settings only; topology is unchanged."));
            ui.horizontal_wrapped(|ui|{
                for key in RECIPES{
                    if ui.add_enabled(self.valid_recipe(key),egui::SelectableLabel::new(self.tool==Some(key),locale.text(key))).clicked() && self.tool!=Some(key){
                        self.tool=Some(key);self.amount=10;
                    }
                }
            });
            if let Some(key)=self.tool{
                ui.label(locale.text(key));
                integer(ui,locale,"Amount",&mut self.amount,0,100);
                if ui.add_enabled(self.valid_recipe(key),egui::Button::new(locale.text("Save Tool Settings"))).clicked(){
                    self.recipe=Some(Recipe{tool:key,level:self.level,selected:self.selected[self.level],amount:self.amount});
                }
                if ui.button(locale.text("Cancel Tool")).clicked(){self.tool=None;}
            }
            if let Some(recipe)=&self.recipe{ui.weak(format!("{}: {} · {} · {}",locale.text("Saved Tool Settings"),locale.text(recipe.tool),locale.text(LEVELS[recipe.level]),recipe.selected.count_ones()));}
            if ui.add_enabled(self.recipe.is_some(),egui::Button::new(locale.text("Clear Tool Settings"))).clicked(){self.recipe=None;}
        });
        self.interpolation(ui,locale);self.rendering(ui,locale);
    }
}
fn screen(area:Rect,p:Vec2)->Pos2{area.min+Vec2::new(p.x*area.width(),p.y*area.height())}
fn segment_distance(p:Pos2,a:Pos2,b:Pos2)->f32{
    let d=b-a;let t=((p-a).dot(d)/d.length_sq().max(0.001)).clamp(0.0,1.0);p.distance(a+d*t)
}
fn pick(spline:&Spline,area:Rect,p:Pos2)->Option<usize>{
    let nearest=|n:usize,distance:&dyn Fn(usize)->f32|{
        (0..n).map(|i|(i,distance(i))).filter(|(_,d)|*d<=theme::TOPOLOGY_HIT_RADIUS).min_by(|a,b|a.1.total_cmp(&b.1)).map(|(i,_)|i)
    };
    match spline.level{
        1=>nearest(spline.knots.len(),&|i|p.distance(screen(area,spline.knots[i].point()))),
        2|3=>{
            let i=nearest(spline.segments(),&|i|(0..24).map(|j|{
                segment_distance(p,screen(area,spline.evaluate(i,j as f32/24.0)),screen(area,spline.evaluate(i,(j+1) as f32/24.0)))
            }).fold(f32::INFINITY,f32::min))?;
            Some(if spline.level==3{0}else{i})
        }
        _=>None,
    }
}
fn diagram(spline:&mut Spline,ui:&mut egui::Ui,interactive:bool){
    let width=ui.available_width().clamp(1.0,theme::MODIFIER_PREVIEW_WIDTH);
    let (area,response)=ui.allocate_exact_size(Vec2::new(width,theme::TOPOLOGY_HEIGHT),if interactive{egui::Sense::click()}else{egui::Sense::hover()});
    let painter=ui.painter_at(area);painter.rect_filled(area,0.0,theme::VIEW_PERSPECTIVE);
    if let Some(p)=response.interact_pointer_pos().filter(|_|interactive&&response.clicked()){
        let toggle=ui.input(|i|i.modifiers.command||i.modifiers.ctrl);
        if let Some(i)=pick(spline,area,p){spline.select(i,toggle);}
        else if !toggle{spline.selected[spline.level]=0;}
    }
    let selected=spline.selected[spline.level];
    let steps=if spline.adaptive{24}else if spline.optimize{spline.steps.max(2)}else{spline.steps};
    for i in 0..spline.segments(){
        let active=(spline.level==2&&selected&bit(i)!=0)||(spline.level==3&&selected!=0);
        let color=if active{theme::SELECTION_PREVIEW_HIGHLIGHT}else{theme::STYLE_BLUE};
        let points=(0..=steps).map(|j|screen(area,spline.evaluate(i,j as f32/steps as f32))).collect();
        let width=if active{theme::TOPOLOGY_SELECTED_STROKE}else if spline.viewport_renderable{(spline.thickness as f32).clamp(1.0,8.0)}else{theme::SELECTION_SAMPLE_STROKE};
        painter.add(egui::Shape::line(points,Stroke::new(width,color)));
    }
    if spline.level==1{
        for (i,k) in spline.knots.iter().enumerate(){
            let p=screen(area,k.point());
            let active=selected&bit(i)!=0;
            if active&&k.kind>=2{
                for incoming in [true,false]{
                    let q=screen(area,k.point()+k.handle(incoming));
                    painter.line_segment([p,q],Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::STYLE_WIRE));
                    painter.circle_filled(q,theme::TOPOLOGY_VERTEX_RADIUS,theme::STYLE_BLUE);
                }
            }
            painter.circle_filled(p,theme::TOPOLOGY_VERTEX_RADIUS,if active{theme::SELECTION_PREVIEW_HIGHLIGHT}else{theme::STYLE_WIRE});
        }
    }
}

// One creation draft per primitive. Creation is explicitly confined to sample mode.
#[derive(Default)]
pub(crate) struct Creation{values:std::collections::BTreeMap<&'static str,[i32;4]>}
impl Creation{
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale,kind:Kind,enabled:bool)->Option<Spline>{
        let values=self.values.entry(kind.key()).or_insert([60,40,6,180]);
        ui.weak(locale.text("Spline creation sample — no scene geometry"));
        egui::CollapsingHeader::new(locale.text("Parameters")).default_open(true).show(ui,|ui|{
            match kind{
                Kind::Line=>{ui.weak(locale.text("Fixed four-knot line sample"));}
                Kind::Rectangle|Kind::Ellipse=>{integer(ui,locale,"Width",&mut values[0],5,100);integer(ui,locale,"Length",&mut values[1],5,100);}
                _=>{
                    integer(ui,locale,"Radius",&mut values[0],5,100);
                    match kind{
                        Kind::NGon=>integer(ui,locale,"Sides",&mut values[2],3,16),
                        Kind::Star=>{integer(ui,locale,"Radius 2",&mut values[1],5,100);integer(ui,locale,"Points",&mut values[2],3,16);}
                        Kind::Arc=>integer(ui,locale,"Angle",&mut values[3],15,345),
                        Kind::Helix=>{integer(ui,locale,"Height",&mut values[1],5,100);integer(ui,locale,"Turns",&mut values[2],1,4);}
                        _=>{}
                    }
                }
            }
        });
        let mut spline=Spline::from_parameters(kind,*values);
        diagram(&mut spline,ui,false);
        if ui.add_enabled(enabled,egui::Button::new(locale.text("Create Spline Sample"))).clicked(){Some(spline)}else{None}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn primitive_counts_and_open_curves(){
        for key in ["Line","Rectangle","Circle","Ellipse","Arc","NGon","Star","Helix"]{
            let s=Spline::from_parameters(Kind::for_key(key).unwrap(),[60,40,6,180]);
            assert!(s.knots.len()<=MAX_KNOTS);
            assert_eq!(s.segments(),s.knots.len()-usize::from(!s.closed));
            assert!((s.evaluate(0,0.0)-s.knots[0].point()).length()<0.0001);
        }
    }
    #[test]
    fn selection_reverse_and_insertion(){
        let mut s=Spline{level:1,..Default::default()};
        s.select(1,false);s.grow_shrink(true);
        assert_eq!(s.selected[1].count_ones(),3);
        s.level=2;s.select(0,false);
        assert!(s.refine());assert_eq!(s.knots.len(),5);
        let last=s.knots.last().unwrap().clone();s.reverse();
        assert_eq!(s.knots[0].xy,last.xy);
    }
    #[test]
    fn reset_preserves_creation_parameters(){
        let mut s=Spline::from_parameters(Kind::Star,[75,25,7,180]);
        let original=s.clone();
        s.reverse();
        assert_eq!(s.reset(),original);
        assert_eq!(s.knots.len(),14);
    }
    #[test]
    fn recipe_requires_level_and_selection(){
        let mut s=Spline{level:1,..Default::default()};
        s.select(0,false);assert!(!s.valid_recipe("Weld"));
        s.select(1,true);assert!(s.valid_recipe("Weld"));
        assert!(!s.valid_recipe("Outline"));
    }
}
