//! Fixed, original topology playground for Edit Poly / Edit Mesh.
//! Selection is real within this bounded diagram; tool recipes are UI metadata,
//! not geometry operations. No scene topology or viewport hit testing is changed.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::settings_dialogs::integer;

const VERTICES:usize=20;
const GRID_EDGES:usize=24;
const EDGES:usize=28;
const FACES:usize=10;
const LEVELS:[&str;6]=["Object","Vertex","Edge","Border","Polygon","Element"];

fn bit(i:usize)->u64{1_u64<<i}
fn mask(n:usize)->u64{bit(n)-1}
fn edge(i:usize)->[usize;2]{
    match i{
        0..=11=>{let v=i/3*4+i%3;[v,v+1]}
        12..=23=>{let v=i-12;[v,v+4]}
        _=>{let v=i-GRID_EDGES;[16+v,16+(v+1)%4]}
    }
}
fn face(i:usize)->[usize;4]{
    if i==9{[16,17,18,19]}else{let v=i/3*4+i%3;[v,v+1,v+5,v+4]}
}
fn border_edge(i:usize)->bool{
    matches!(i,0..=2|9..=12|15|16|19|20|23..=27)
}
fn element(vertex:usize)->usize{usize::from(vertex>=16)}
fn vertices(level:usize,i:usize)->u64{
    match level{
        1=>bit(i),
        2=>edge(i).into_iter().fold(0,|m,v|m|bit(v)),
        3=>if i==0{(0..16).filter(|v|v/4==0||v/4==3||v%4==0||v%4==3).fold(0,|m,v|m|bit(v))}else{mask(20)^mask(16)},
        4=>face(i).into_iter().fold(0,|m,v|m|bit(v)),
        5=>if i==0{mask(16)}else{mask(20)^mask(16)},
        _=>mask(VERTICES),
    }
}
fn count(level:usize)->usize{match level{1=>VERTICES,2=>EDGES,3|5=>2,4=>FACES,_=>0}}
fn adjacent(level:usize,a:usize,b:usize)->bool{
    if a==b{return false;}
    match level{
        1=>(0..EDGES).any(|i|{let e=edge(i);e.contains(&a)&&e.contains(&b)}),
        2=>(vertices(level,a)&vertices(level,b))!=0,
        4=>(vertices(level,a)&vertices(level,b)).count_ones()>=2,
        _=>false,
    }
}
fn grow(level:usize,selected:u64,allowed:u64)->u64{
    let mut result=selected;
    for i in 0..count(level){
        if allowed&bit(i)!=0 && (0..count(level)).any(|j|selected&bit(j)!=0&&adjacent(level,i,j)){result|=bit(i);}
    }
    result&allowed
}
fn shrink(level:usize,selected:u64,allowed:u64)->u64{
    let mut result=selected;
    for i in 0..count(level){
        if selected&bit(i)!=0 && (0..count(level)).any(|j|allowed&bit(j)!=0&&selected&bit(j)==0&&adjacent(level,i,j)){result &= !bit(i);}
    }
    result&allowed
}
// Grid edge loops extend along a row/column; rings cross parallel rows/columns.
// The isolated quadrilateral supports a pair of opposite edges for Ring.
fn sequence(selected:u64,ring:bool)->u64{
    let mut result=selected;
    for i in 0..EDGES{
        if selected&bit(i)==0{continue;}
        for j in 0..EDGES{
            let matches=if i<12&&j<12{if ring{i%3==j%3}else{i/3==j/3}}
                else if (12..24).contains(&i)&&(12..24).contains(&j){if ring{(i-12)/4==(j-12)/4}else{(i-12)%4==(j-12)%4}}
                else if i>=24&&j>=24{ring&&(i-24)%2==(j-24)%2}else{false};
            if matches{result|=bit(j);}
        }
    }
    result
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Tool{Extrude,Bevel,Inset,Outline,Chamfer,Weld,TargetWeld,Connect,Bridge,Cut,Slice}
const TOOLS:[Tool;11]=[Tool::Extrude,Tool::Bevel,Tool::Inset,Tool::Outline,Tool::Chamfer,Tool::Weld,Tool::TargetWeld,Tool::Connect,Tool::Bridge,Tool::Cut,Tool::Slice];
impl Tool{
    fn key(self)->&'static str{match self{
        Self::Extrude=>"Extrude",Self::Bevel=>"Bevel",Self::Inset=>"Inset",Self::Outline=>"Outline",Self::Chamfer=>"Chamfer",Self::Weld=>"Weld",
        Self::TargetWeld=>"Target Weld",Self::Connect=>"Connect",Self::Bridge=>"Bridge",Self::Cut=>"Cut",Self::Slice=>"Slice",
    }}
    fn available(self,level:usize,poly:bool)->bool{
        match self{
            Self::Extrude=>matches!(level,2|4),
            Self::Bevel|Self::Inset|Self::Outline=>poly&&level==4,
            Self::Chamfer|Self::Connect=>matches!(level,1|2),
            Self::Weld|Self::TargetWeld=>level==1,
            Self::Bridge=>poly&&(2..=4).contains(&level),
            Self::Cut|Self::Slice=>matches!(level,1|2|4),
        }
    }
    fn minimum(self)->u32{if matches!(self,Self::Weld|Self::TargetWeld|Self::Connect|Self::Bridge){2}else{1}}
    fn defaults(self)->[i32;3]{match self{Self::Bevel=>[10,5,0],Self::Connect|Self::Bridge=>[1,0,0],Self::Weld|Self::TargetWeld=>[5,0,0],_=>[10,1,0]}}
    fn parameters(self,ui:&mut egui::Ui,locale:Locale,values:&mut [i32;3]){
        match self{
            Self::Extrude=>integer(ui,locale,"Height",&mut values[0],-100,100),
            Self::Bevel=>{integer(ui,locale,"Height",&mut values[0],-100,100);integer(ui,locale,"Outline Amount",&mut values[1],-100,100);}
            Self::Inset|Self::Outline=>integer(ui,locale,"Amount",&mut values[0],if self==Self::Inset{0}else{-100},100),
            Self::Chamfer=>{integer(ui,locale,"Amount",&mut values[0],0,100);integer(ui,locale,"Segments",&mut values[1],1,16);}
            Self::Weld|Self::TargetWeld=>integer(ui,locale,"Threshold",&mut values[0],0,100),
            Self::Connect|Self::Bridge=>{integer(ui,locale,"Segments",&mut values[0],1,16);integer(ui,locale,"Pinch",&mut values[1],-100,100);integer(ui,locale,"Slide",&mut values[2],-100,100);}
            Self::Cut|Self::Slice=>{integer(ui,locale,"Angle",&mut values[0],-180,180);integer(ui,locale,"Offset",&mut values[1],-100,100);}
        }
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Recipe{tool:Tool,level:usize,selection:u64,values:[i32;3]}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Topology{
    selected:[u64;6],
    ignore_back:bool,
    soft:bool,
    falloff:i32,
    pinch:i32,
    bubble:i32,
    tool:Option<Tool>,
    values:[i32;3],
    recipe:Option<Recipe>,
}
impl Default for Topology{
    fn default()->Self{Self{selected:[0;6],ignore_back:false,soft:false,falloff:40,pinch:0,bubble:0,tool:None,values:[0;3],recipe:None}}
}
impl Topology{
    #[cfg(test)]
    pub(crate) fn example()->Self{
        let mut state=Self{soft:true,tool:Some(Tool::TargetWeld),values:[5,0,0],..Default::default()};
        state.select(1,5,false);state.select(1,6,true);
        state.recipe=Some(Recipe{tool:Tool::TargetWeld,level:1,selection:state.selected[1],values:state.values});
        state
    }
    fn allowed(&self,level:usize)->u64{
        let full=mask(count(level));
        if !self.ignore_back{return full;}
        // The separate quad is marked back-facing for this demonstration.
        match level{1=>mask(16),2=>mask(24),3|5=>1,4=>mask(9),_=>0}
    }
    fn select(&mut self,level:usize,i:usize,toggle:bool){
        if i>=count(level)||self.allowed(level)&bit(i)==0{return;}
        if toggle{self.selected[level]^=bit(i);}else{self.selected[level]=bit(i);}
    }
    fn selected_vertices(&self,level:usize)->u64{
        (0..count(level)).filter(|i|self.selected[level]&bit(*i)!=0).fold(0,|m,i|m|vertices(level,i))
    }
    fn weight(&self,level:usize,vertex:usize)->f32{
        let selected=self.selected_vertices(level);
        if selected&bit(vertex)!=0{return 1.0;}
        if !self.soft || selected==0 || (self.ignore_back&&vertex>=16){return 0.0;}
        let p=position(vertex);
        let distance: f32 = (0..VERTICES).filter(|i|selected&bit(*i)!=0).map(|i|(p-position(i)).length()).fold(f32::INFINITY,f32::min);
        let t = (1.0_f32-distance/(self.falloff as f32/100.0)).clamp(0.0,1.0);
        if t==0.0{return 0.0;}
        (t.powf(2_f32.powf(self.pinch as f32/100.0))+(self.bubble as f32/100.0)*t*(1.0-t)).clamp(0.0,1.0)
    }
    fn valid_recipe(&self,level:usize,poly:bool)->bool{
        self.tool.is_some_and(|tool|tool.available(level,poly)&&self.selected[level].count_ones()>=tool.minimum()
            && (tool!=Tool::TargetWeld||self.selected[level].count_ones()==2))
    }
    // Shared ribbon operations act on the same draft topology.
    pub(crate) fn ribbon_enabled(&self,key:&str,level:usize,poly:bool)->bool {
        if level==0 || level>=LEVELS.len(){return false;}
        match key {
            "Select All"|"Select None"|"Select Invert"|"Ignore Backfacing"|"Use Soft Selection"=>true,
            "Grow"|"Shrink"=>matches!(level,1|2|4),
            "Ring"|"Loop"=>level==2,
            "Save Tool Settings"=>self.valid_recipe(level,poly),
            "Cancel Tool"=>self.tool.is_some_and(|tool|tool.available(level,poly)),
            "Clear Tool Settings"=>self.recipe.is_some(),
            _=>TOOLS.iter().any(|tool|tool.key()==key && tool.available(level,poly)),
        }
    }

    pub(crate) fn ribbon_active(&self,key:&str,level:usize,poly:bool)->bool {
        match key {
            "Ignore Backfacing"=>self.ignore_back,
            "Use Soft Selection"=>self.soft,
            _=>self.tool.is_some_and(|tool|tool.key()==key && tool.available(level,poly)),
        }
    }

    pub(crate) fn ribbon_action(&mut self,key:&str,level:usize,poly:bool)->bool {
        if !self.ribbon_enabled(key,level,poly){return false;}
        let allowed=self.allowed(level);
        match key {
            "Select All"=>self.selected[level]=allowed,
            "Select None"=>self.selected[level]=0,
            "Select Invert"=>self.selected[level] = !self.selected[level]&allowed,
            "Grow"=>self.selected[level]=grow(level,self.selected[level],allowed),
            "Shrink"=>self.selected[level]=shrink(level,self.selected[level],allowed),
            "Ring"=>self.selected[level]=sequence(self.selected[level],true)&allowed,
            "Loop"=>self.selected[level]=sequence(self.selected[level],false)&allowed,
            "Ignore Backfacing"=>{
                self.ignore_back = !self.ignore_back;
                for i in 1..LEVELS.len(){self.selected[i]&=self.allowed(i);}
            }
            "Use Soft Selection"=>self.soft = !self.soft,
            "Save Tool Settings"=>{
                if let Some(tool)=self.tool{
                    self.recipe=Some(Recipe{tool,level,selection:self.selected[level],values:self.values});
                }
            }
            "Cancel Tool"=>{self.tool=None;self.values=[0;3];}
            "Clear Tool Settings"=>self.recipe=None,
            _=>{
                if let Some(tool)=TOOLS.iter().copied().find(|tool|tool.key()==key){
                    if self.tool!=Some(tool){self.tool=Some(tool);self.values=tool.defaults();}
                }
            }
        }
        true
    }

    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale,level:usize,poly:bool){
        ui.weak(locale.text("Interactive topology sample — no mesh evaluation"));
        if level==0{ui.weak(locale.text("Choose a sub-object level"));return;}
        let allowed=self.allowed(level);
        self.selected[level]&=allowed;
        diagram(self,ui,locale,level);
        ui.weak(format!("{}: {}/{}",locale.text("Selected Components"),self.selected[level].count_ones(),count(level)));
        egui::CollapsingHeader::new(locale.text("Selection")).default_open(true).show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                if ui.button(locale.text("Select All")).clicked(){self.selected[level]=allowed;}
                if ui.button(locale.text("Select None")).clicked(){self.selected[level]=0;}
                if ui.button(locale.text("Select Invert")).clicked(){self.selected[level] = !self.selected[level]&allowed;}
            });
            ui.horizontal_wrapped(|ui|{
                let neighbors=matches!(level,1|2|4);
                if ui.add_enabled(neighbors,egui::Button::new(locale.text("Grow"))).clicked(){self.selected[level]=grow(level,self.selected[level],allowed);}
                if ui.add_enabled(neighbors,egui::Button::new(locale.text("Shrink"))).clicked(){self.selected[level]=shrink(level,self.selected[level],allowed);}
                if ui.add_enabled(level==2,egui::Button::new(locale.text("Ring"))).clicked(){self.selected[level]=sequence(self.selected[level],true)&allowed;}
                if ui.add_enabled(level==2,egui::Button::new(locale.text("Loop"))).clicked(){self.selected[level]=sequence(self.selected[level],false)&allowed;}
            });
            if ui.checkbox(&mut self.ignore_back,locale.text("Ignore Backfacing")).changed(){
                for i in 1..LEVELS.len(){self.selected[i]&=self.allowed(i);}
            }
        });
        egui::CollapsingHeader::new(locale.text("Soft Selection")).default_open(true).show(ui,|ui|{
            ui.checkbox(&mut self.soft,locale.text("Use Soft Selection"));
            ui.add_enabled_ui(self.soft,|ui|{
                integer(ui,locale,"Falloff",&mut self.falloff,1,100);
                integer(ui,locale,"Pinch",&mut self.pinch,-100,100);
                integer(ui,locale,"Bubble",&mut self.bubble,-100,100);
            });
        });
        let title=match level{1=>"Edit Vertices",2=>"Edit Edges",3=>"Edit Borders",4=>"Edit Polygons",_=>"Edit Elements"};
        egui::CollapsingHeader::new(locale.text(title)).default_open(true).show(ui,|ui|{
            ui.weak(locale.text("Tool settings only; topology is unchanged."));
            ui.horizontal_wrapped(|ui|{
                for tool in TOOLS{
                    if ui.add_enabled(tool.available(level,poly),egui::SelectableLabel::new(self.tool==Some(tool),locale.text(tool.key()))).clicked(){
                        self.tool=Some(tool);self.values=tool.defaults();
                    }
                }
            });
            if let Some(tool)=self.tool.filter(|tool|tool.available(level,poly)){
                ui.strong(locale.text(tool.key()));
                tool.parameters(ui,locale,&mut self.values);
                if ui.add_enabled(self.valid_recipe(level,poly),egui::Button::new(locale.text("Save Tool Settings"))).clicked(){
                    self.recipe=Some(Recipe{tool,level,selection:self.selected[level],values:self.values});
                }
                if ui.button(locale.text("Cancel Tool")).clicked(){self.tool=None;self.values=[0;3];}
                if !self.valid_recipe(level,poly){ui.weak(locale.text("Select required components first"));}
            }
            if let Some(recipe)=&self.recipe{
                ui.weak(format!("{}: {} · {} · {}",locale.text("Saved Tool Settings"),locale.text(recipe.tool.key()),locale.text(LEVELS[recipe.level]),recipe.selection.count_ones()));
            }
            if ui.add_enabled(self.recipe.is_some(),egui::Button::new(locale.text("Clear Tool Settings"))).clicked(){self.recipe=None;}
        });
    }
}
fn position(i:usize)->Vec2{
    if i<16{Vec2::new(0.08+(i%4) as f32*0.18,0.12+(i/4) as f32*0.25)}
    else{[Vec2::new(0.76,0.32),Vec2::new(0.94,0.32),Vec2::new(0.94,0.64),Vec2::new(0.76,0.64)][i-16]}
}
fn point(area:Rect,i:usize)->Pos2{let p=position(i);area.min+Vec2::new(p.x*area.width(),p.y*area.height())}
fn segment_distance(p:Pos2,a:Pos2,b:Pos2)->f32{
    let d=b-a;let t=((p-a).dot(d)/d.length_sq().max(0.001)).clamp(0.0,1.0);p.distance(a+d*t)
}
fn pick(area:Rect,p:Pos2,level:usize,allowed:u64)->Option<usize>{
    let hit=theme::TOPOLOGY_HIT_RADIUS;
    let nearest=|n:usize,distance:&dyn Fn(usize)->f32,valid:&dyn Fn(usize)->bool|{
        (0..n).filter(|i|valid(*i)).map(|i|(i,distance(i))).filter(|(_,d)|*d<=hit).min_by(|a,b|a.1.total_cmp(&b.1)).map(|(i,_)|i)
    };
    match level{
        1=>nearest(VERTICES,&|i|p.distance(point(area,i)),&|i|allowed&bit(i)!=0),
        2|3=>{
            let candidate=nearest(EDGES,&|i|{let [a,b]=edge(i);segment_distance(p,point(area,a),point(area,b))},&|i|{
                if level==2{allowed&bit(i)!=0}else{border_edge(i)&&allowed&bit(element(edge(i)[0]))!=0}
            })?;
            Some(if level==2{candidate}else{element(edge(candidate)[0])})
        }
        4|5=>(0..FACES).find_map(|i|{
            let f=face(i);let target=if level==4{i}else{element(f[0])};
            (allowed&bit(target)!=0&&Rect::from_two_pos(point(area,f[0]),point(area,f[2])).contains(p)).then_some(target)
        }),
        _=>None,
    }
}
fn diagram(state:&mut Topology,ui:&mut egui::Ui,locale:Locale,level:usize){
    let width=ui.available_width().clamp(1.0,theme::MODIFIER_PREVIEW_WIDTH);
    let (area,response)=ui.allocate_exact_size(Vec2::new(width,theme::TOPOLOGY_HEIGHT),egui::Sense::click());
    let painter=ui.painter_at(area);
    painter.rect_filled(area,0.0,theme::VIEW_PERSPECTIVE);
    if let Some(p)=response.interact_pointer_pos().filter(|_|response.clicked()){
        let toggle=ui.input(|i|i.modifiers.command||i.modifiers.ctrl);
        if let Some(i)=pick(area,p,level,state.allowed(level)){state.select(level,i,toggle);}
        else if !toggle{state.selected[level]=0;}
    }
    let selected=state.selected[level];
    for i in 0..FACES{
        let f=face(i);
        let active=match level{4=>selected&bit(i)!=0,5=>selected&bit(element(f[0]))!=0,_=>false};
        let fill=if active{theme::SELECTION_PREVIEW_HIGHLIGHT.gamma_multiply(0.55)}else{theme::STYLE_BLUE.gamma_multiply(if i==9&&state.ignore_back{0.12}else{0.32})};
        painter.add(egui::Shape::convex_polygon(f.map(|v|point(area,v)).to_vec(),fill,Stroke::NONE));
    }
    for i in 0..EDGES{
        let [a,b]=edge(i);
        let active=match level{2=>selected&bit(i)!=0,3=>border_edge(i)&&selected&bit(element(a))!=0,_=>false};
        let color=if active{theme::SELECTION_PREVIEW_HIGHLIGHT}else{theme::STYLE_WIRE};
        let stroke=if active{theme::TOPOLOGY_SELECTED_STROKE}else{theme::SELECTION_SAMPLE_STROKE};
        painter.line_segment([point(area,a),point(area,b)],Stroke::new(stroke,color));
    }
    for i in 0..VERTICES{
        let w=state.weight(level,i);
        let color=if w>=1.0{theme::SELECTION_PREVIEW_HIGHLIGHT}else if w>0.0{
            let [r,g,b,_]=theme::TOPOLOGY_SOFT_NEAR.to_array();let [x,y,z,_]=theme::TOPOLOGY_SOFT_FAR.to_array();
            let blend=|a:u8,b:u8|(a as f32*w+b as f32*(1.0-w)) as u8;
            egui::Color32::from_rgb(blend(r,x),blend(g,y),blend(b,z))
        }else{theme::STYLE_WIRE};
        if level==1||state.soft{painter.circle_filled(point(area,i),theme::TOPOLOGY_VERTEX_RADIUS,color);}
    }
    ui.weak(locale.text("Right quad: back-facing sample"));
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn topology_counts_and_borders(){
        assert_eq!((0..EDGES).filter(|i|border_edge(*i)).count(),16);
        assert!(adjacent(1,0,1));assert!(!adjacent(1,0,16));
        assert!(adjacent(4,0,1));assert!(!adjacent(4,0,4));
        assert_eq!(vertices(3,0).count_ones(),12);
        assert_eq!(vertices(5,1).count_ones(),4);
    }
    #[test]
    fn selection_neighbors_and_sequences(){
        assert_eq!(grow(1,bit(5),mask(VERTICES)).count_ones(),5);
        assert_eq!(shrink(1,mask(16)^bit(0),mask(VERTICES)).count_ones(),13);
        assert_eq!(sequence(bit(0),false).count_ones(),3);
        assert_eq!(sequence(bit(0),true).count_ones(),4);
        assert_eq!(sequence(bit(24),true),bit(24)|bit(26));
    }
    #[test]
    fn masks_weights_and_tool_requirements(){
        let mut t=Topology{soft:true,ignore_back:true,..Default::default()};
        t.select(1,5,false);t.select(1,16,true);
        assert_eq!(t.selected[1],bit(5));
        assert_eq!(t.weight(1,5),1.0);
        assert!(t.weight(1,6)>0.0&&t.weight(1,6)<1.0);
        assert_eq!(t.weight(1,16),0.0);
        t.tool=Some(Tool::TargetWeld);
        assert!(!t.valid_recipe(1,true));
        t.select(1,6,true);assert!(t.valid_recipe(1,true));
        assert!(!t.valid_recipe(4,true));
    }
    #[test]
    fn pick_components_on_fixed_diagram(){
        let area=Rect::from_min_size(Pos2::ZERO,Vec2::new(240.0,160.0));
        assert_eq!(pick(area,point(area,5),1,mask(VERTICES)),Some(5));
        assert_eq!(pick(area,point(area,16),1,mask(16)),None);
        let center=point(area,0)+(point(area,5)-point(area,0))*0.5;
        assert_eq!(pick(area,center,4,mask(FACES)),Some(0));
        assert_eq!(pick(area,center,5,3),Some(0));
    }
    #[test]
    fn ribbon_routes_selection_and_tool_settings(){
        let mut state=Topology::default();
        assert!(!state.ribbon_action("Ring",1,true));
        assert!(state.ribbon_action("Select All",1,true));
        assert_eq!(state.selected[1].count_ones(),20);
        assert!(state.ribbon_action("Ignore Backfacing",1,true));
        assert_eq!(state.selected[1].count_ones(),16);
        assert!(state.ribbon_active("Ignore Backfacing",1,true));
        assert!(state.ribbon_action("Extrude",4,true));
        assert!(!state.ribbon_enabled("Save Tool Settings",4,true));
        state.ribbon_action("Select All",4,true);
        state.values[0]=23;
        state.ribbon_action("Extrude",4,true);
        assert_eq!(state.values[0],23);
        assert!(state.ribbon_action("Save Tool Settings",4,true));
        assert_eq!(state.recipe.as_ref().unwrap().values[0],23);
        assert!(!state.ribbon_enabled("Bevel",4,false));
    }
    #[test]
    fn tool_catalog_localized(){
        for tool in TOOLS{assert!(Locale::Es.has_translation(tool.key()),"{}",tool.key());}
    }
}
