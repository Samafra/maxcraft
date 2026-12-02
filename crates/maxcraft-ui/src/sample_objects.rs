//! Session-only metadata and hierarchy for the bounded selection playground.
//! Indices stay stable: duplication appends slots; no scene objects are fabricated.
use eframe::egui;
use maxcraft_i18n::Locale;
use crate::viewport_selection::Item;

const LIMIT: usize = crate::viewport_operations::MAX_ITEMS;
const MAX_SETS: usize = 16;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) name: String,
    pub(crate) hidden: bool,
    pub(crate) frozen: bool,
    parent: Option<usize>,
    group: Option<usize>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Group { name: String, open: bool }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Objects {
    pub(crate) nodes: Vec<Node>,
    groups: Vec<Option<Group>>,
    sets: Vec<(String,u64)>,
    isolate: Option<u64>,
}
fn bit(i: usize)->u64 { 1_u64<<i }
fn clean_name(value:&str)->String { value.trim().chars().take(64).collect() }

impl Objects {
    pub(crate) fn sync(&mut self, count:usize) {
        self.nodes.truncate(count);
        while self.nodes.len()<count.min(LIMIT) {
            let i=self.nodes.len();
            let name=(1..=LIMIT*2).map(|n|format!("Sample{n:03}")).find(|name|!self.nodes.iter().any(|node|node.name==*name)).unwrap_or_else(||format!("Sample{:03}",i+1));
            self.nodes.push(Node {name,..Default::default()});
            if let Some(mask)=&mut self.isolate{*mask|=bit(i); }
        }
    }
    pub(crate) fn shown(&self,i:usize)->bool {
        self.nodes.get(i).is_some_and(|n|!n.hidden) && self.isolate.is_none_or(|m|m&bit(i)!=0)
    }
    pub(crate) fn selectable(&self,i:usize)->bool { self.shown(i) && !self.nodes[i].frozen }
    pub(crate) fn visible_mask(&self)->u64{(0..self.nodes.len()).fold(0,|mask,i|if self.shown(i){mask|bit(i)}else{mask})}
    pub(crate) fn allowed(&self,items:&[Item],filter:usize)->u64 {
        items.iter().enumerate().fold(0,|mask,(i,item)|{
            if self.selectable(i) && (filter==0 || filter==item.category) {mask|bit(i)}else{mask}
        })
    }
    pub(crate) fn expand(&self,mask:u64,allowed:u64)->u64 {
        let mut result=mask;
        for (i,node) in self.nodes.iter().enumerate(){
            if mask&bit(i)==0 {continue;}
            if let Some(g)=node.group.filter(|g|self.groups.get(*g).and_then(Option::as_ref).is_some_and(|v|!v.open)){
                for (j,other) in self.nodes.iter().enumerate(){if other.group==Some(g){result|=bit(j);}}
            }
        }
        result&allowed
    }
    fn group_ids(&self,selected:u64)->Vec<usize>{
        let mut ids=Vec::new();
        for (i,node) in self.nodes.iter().enumerate(){
            if selected&bit(i)!=0 {
                if let Some(g)=node.group.filter(|g|!ids.contains(g)){ids.push(g);}
            }
        }
        ids
    }
    fn prune_groups(&mut self){
        for (i,g) in self.groups.iter_mut().enumerate(){
            if !self.nodes.iter().any(|n|n.group==Some(i)){*g=None;}
        }
    }
    fn group(&mut self,selected:u64,name:&str)->bool{
        if selected.count_ones()<2{return false;}
        let name=clean_name(name);
        if name.is_empty() || self.groups.iter().flatten().any(|g|g.name==name){return false;}
        let slot=self.groups.iter().position(Option::is_none).unwrap_or(self.groups.len());
        if slot>=LIMIT{return false;}
        let group=Some(Group{name,open:false});
        if slot==self.groups.len(){self.groups.push(group);}else{self.groups[slot]=group;}
        for (i,node) in self.nodes.iter_mut().enumerate(){if selected&bit(i)!=0{node.group=Some(slot);}}
        self.prune_groups();
        true
    }
    fn link(&mut self,selected:u64,target:usize)->bool{
        if target>=self.nodes.len() || selected&bit(target)!=0 || selected==0{return false;}
        // Reject any target whose ancestor chain reaches a selected node.
        let mut next=Some(target);
        for _ in 0..=self.nodes.len(){
            let Some(i)=next else{break;};
            if selected&bit(i)!=0{return false;}
            next=self.nodes[i].parent;
        }
        if next.is_some(){return false;}
        for (i,node) in self.nodes.iter_mut().enumerate(){if selected&bit(i)!=0{node.parent=Some(target);}}
        true
    }
    pub(crate) fn managed(key:&str)->bool{
        matches!(key,"Group..."|"Ungroup"|"Open"|"Close"|"Attach"|"Detach"|"Explode"|"Link"|"Unlink"|
            "Select By Name"|"Select by Name"|"Object Properties"|"Named Selection Sets"|"Edit Named Selection Sets"|
            "Hide Selection"|"Hide Unselected"|"Unhide All"|"Freeze Selection"|"Freeze Unselected"|"Unfreeze All"|
            "Isolate Selection"|"End Isolate Selection"|"Undo"|"Redo")
    }
    pub(crate) fn dialog(key:&str)->bool{
        matches!(key,"Group..."|"Attach"|"Link"|"Select By Name"|"Select by Name"|"Object Properties"|"Named Selection Sets"|"Edit Named Selection Sets")
    }
    pub(crate) fn enabled(&self,key:&str,selected:u64)->bool{
        match key{
            "Group..."=>selected.count_ones()>=2,
            "Ungroup"|"Open"|"Close"|"Detach"|"Explode"=>!self.group_ids(selected).is_empty(),
            "Attach"=>selected!=0 && self.groups.iter().any(Option::is_some),
            "Link"=>selected!=0 && selected.count_ones()<(self.nodes.len() as u32),
            "Unlink"=>self.nodes.iter().enumerate().any(|(i,n)|selected&bit(i)!=0 && n.parent.is_some()),
            "Hide Selection"|"Freeze Selection"|"Isolate Selection"|"Object Properties"=>selected!=0,
            "Hide Unselected"|"Freeze Unselected"=>selected!=0 && selected.count_ones()<(self.nodes.len() as u32),
            "End Isolate Selection"=>self.isolate.is_some(),
            "Unhide All"=>self.nodes.iter().any(|n|n.hidden),
            "Unfreeze All"=>self.nodes.iter().any(|n|n.frozen),
            _=>true,
        }
    }
    pub(crate) fn immediate(&mut self,key:&str,selected:u64){
        let groups=self.group_ids(selected);
        match key{
            "Ungroup"|"Explode"=>{
                for n in &mut self.nodes{if n.group.is_some_and(|g|groups.contains(&g)){n.group=None;}}
                self.prune_groups();
            }
            "Open"|"Close"=>{for g in groups{if let Some(group)=&mut self.groups[g]{group.open=key=="Open";}}}
            "Detach"=>{for (i,n) in self.nodes.iter_mut().enumerate(){if selected&bit(i)!=0{n.group=None;}}self.prune_groups();}
            "Unlink"=>{for (i,n) in self.nodes.iter_mut().enumerate(){if selected&bit(i)!=0{n.parent=None;}}}
            "Hide Selection"|"Hide Unselected"|"Freeze Selection"|"Freeze Unselected"=>{
                let unselected=key.ends_with("Unselected");
                for (i,n) in self.nodes.iter_mut().enumerate(){
                    if (selected&bit(i)!=0)!=unselected{
                        if key.starts_with("Hide"){n.hidden=true;}else{n.frozen=true;}
                    }
                }
            }
            "Unhide All"=>{for n in &mut self.nodes{n.hidden=false;}}
            "Unfreeze All"=>{for n in &mut self.nodes{n.frozen=false;}}
            "Isolate Selection"=>self.isolate=Some(selected),
            "End Isolate Selection"=>self.isolate=None,
            _=>{}
        }
    }
    pub(crate) fn selection_summary(&self,ui:&mut egui::Ui,locale:Locale,selected:u64){
        for (i,node) in self.nodes.iter().enumerate().filter(|(i,_)|selected&bit(*i)!=0){
            ui.strong(&node.name);
            let parent=node.parent.and_then(|p|self.nodes.get(p)).map_or("—",|p|p.name.as_str());
            ui.label(format!("{}: {parent}",locale.text("Parent")));
            if let Some(group)=self.nodes[i].group.and_then(|g|self.groups[g].as_ref()){
                ui.label(format!("{}: {}",locale.text("Group"),group.name));
            }
        }
    }
    // Render a bounded list in hierarchy order. Parent depth is capped by the
    // slot count, and links are checked for cycles before they are accepted.
    fn hierarchy(&self)->Vec<(usize,usize)>{
        fn visit(objects:&Objects,parent:Option<usize>,depth:usize,out:&mut Vec<(usize,usize)>){
            if depth>=LIMIT{return;}
            for (i,n) in objects.nodes.iter().enumerate(){
                if n.parent==parent{out.push((i,depth));visit(objects,Some(i),depth+1,out);}
            }
        }
        let mut out=Vec::new();visit(self,None,0,&mut out);out
    }
    pub(crate) fn row_ui(&mut self,ui:&mut egui::Ui,locale:Locale,items:&[Item],selected:&mut u64,options:(&str,bool,[bool;5],usize)){
        let (search,by_layer,filters,filter)=options;
        let query=search.to_lowercase();
        let mut order=self.hierarchy();
        if by_layer{order.sort_by_key(|(i,_)|(items[*i].category,*i));}
        let mut previous_group=None;
        for (i,depth) in order{
            let node=&self.nodes[i];
            if !node.name.to_lowercase().contains(&query){continue;}
            let category=items[i].category.saturating_sub(1);
            if filters.iter().any(|x|*x) && !filters.get(category).copied().unwrap_or(false){continue;}
            if node.group!=previous_group{
                if let Some(g)=node.group.and_then(|g|self.groups[g].as_ref()){ui.strong(format!("{} {}{}",locale.text("Group"),g.name,if g.open{" (–)"}else{" (+)"}));}
                previous_group=node.group;
            }
            let name=node.name.clone();
            let allowed=self.allowed(items,filter);
            let mut hidden=node.hidden;
            let mut frozen=node.frozen;
            ui.push_id(i,|ui|{
                ui.horizontal_wrapped(|ui|{
                    if !by_layer{ui.add_space((depth.min(4) as f32)*maxcraft_theme::SAMPLE_HIERARCHY_INDENT);}
                    let response=ui.add_enabled(allowed&bit(i)!=0,egui::SelectableLabel::new(*selected&bit(i)!=0,name.as_str()));
                    if response.clicked(){
                        let group=self.expand(bit(i),allowed);
                        if ui.input(|input|input.modifiers.command||input.modifiers.ctrl){*selected^=group;}else{*selected=group;}
                    }
                    ui.checkbox(&mut hidden,locale.text("Hidden"));
                    ui.checkbox(&mut frozen,locale.text("Frozen"));
                });
            });
            self.nodes[i].hidden=hidden;
            self.nodes[i].frozen=frozen;
        }
        *selected = self.expand(*selected,self.allowed(items,filter));
        ui.weak(format!("{}: {}",locale.text("Selected Samples"),selected.count_ones()));
    }
}
pub(crate) struct Draft{
    pub(crate) key:&'static str,
    pub(crate) index:usize,
    name:String,
    target:usize,
    selected:u64,
    objects:Objects,
}
impl Draft{
    pub(crate) fn new(key:&'static str,index:usize,objects:Objects,selected:u64,name:String)->Self{
        let first=selected.trailing_zeros() as usize;
        let name=if key=="Object Properties"{objects.nodes.get(first).map_or(String::new(),|n|n.name.clone())}
            else if key=="Group..."{(1..=LIMIT).map(|i|format!("Group{i:03}")).find(|name|!objects.groups.iter().flatten().any(|g|g.name==*name)).unwrap_or_default()}
            else{name};
        let target=if key=="Attach"{objects.groups.iter().position(Option::is_some).unwrap_or(0)}
            else{(0..objects.nodes.len()).find(|i|selected&bit(*i)==0).unwrap_or(0)};
        Self{key,index,name,target,selected,objects}
    }
    pub(crate) fn show(&mut self,ctx:&egui::Context,locale:Locale,items:&[Item],filter:usize)->Option<bool>{
        if ctx.input(|i|i.key_pressed(egui::Key::Escape)){return Some(false);}
        let mut open=true;let mut result=None;
        egui::Window::new(locale.text(self.key)).id(egui::Id::new("sample_object_dialog")).open(&mut open)
            .collapsible(false).constrain(true).default_width(maxcraft_theme::DIALOG_WIDTH).show(ctx,|ui|{
                ui.weak(locale.text("Sample operations only; no scene objects."));
                let mut valid=true;
                match self.key{
                    "Group..."|"Object Properties"=>{
                        ui.label(locale.text("Name"));
                        ui.text_edit_singleline(&mut self.name);
                        valid = !clean_name(&self.name).is_empty();
                        if self.key=="Object Properties"{
                            let i=self.selected.trailing_zeros() as usize;
                            valid &= !self.objects.nodes.iter().enumerate().any(|(j,n)|j!=i && n.name==clean_name(&self.name));
                            if let Some(n)=self.objects.nodes.get_mut(i){
                                ui.checkbox(&mut n.hidden,locale.text("Hidden"));ui.checkbox(&mut n.frozen,locale.text("Frozen"));
                                let item=items[i];
                                ui.label(format!("X: {:.2}   Y: {:.2}   Z: —",item.center.x*100.0,item.center.y*100.0));
                                ui.label(format!("{}: {:.2}°",locale.text("Rotation"),item.angle.to_degrees()));
                            }else{valid=false;}
                        }else{valid &= !self.objects.groups.iter().flatten().any(|g|g.name==clean_name(&self.name));}
                    }
                    "Link"|"Attach"=>{
                        let attach=self.key=="Attach";
                        let choices:Vec<(usize,String)>=if attach{self.objects.groups.iter().enumerate().filter_map(|(i,g)|g.as_ref().map(|g|(i,g.name.clone()))).collect()}
                            else{self.objects.nodes.iter().enumerate().filter(|(i,_)|self.selected&bit(*i)==0).map(|(i,n)|(i,n.name.clone())).collect()};
                        egui::ComboBox::from_id_salt("object_target").selected_text(choices.iter().find(|(i,_)|*i==self.target).map_or("",|(_,n)|n.as_str())).show_ui(ui,|ui|{
                            for (i,name) in &choices{ui.selectable_value(&mut self.target,*i,name);}
                        });
                        valid=choices.iter().any(|(i,_)|*i==self.target);
                        if !attach{valid &= self.objects.clone().link(self.selected,self.target);}
                        if !valid{ui.label(locale.text("Invalid hierarchy target"));}
                    }
                    "Select By Name"|"Select by Name"=>{
                        ui.text_edit_singleline(&mut self.name);
                        egui::ScrollArea::vertical().max_height(maxcraft_theme::OPERATIONS_SCROLL_HEIGHT).show(ui,|ui|{
                            self.objects.row_ui(ui,locale,items,&mut self.selected,(&self.name,false,[false;5],filter));
                        });
                    }
                    _=>{
                        ui.label(locale.text("Named Selection Sets"));
                        ui.text_edit_singleline(&mut self.name);
                        let mut remove=None;
                        for (i,(name,mask)) in self.objects.sets.iter().enumerate(){
                            ui.horizontal(|ui|{
                                if ui.button(name).clicked(){self.selected = *mask;self.name=name.clone();}
                                if ui.button(locale.text("Delete")).clicked(){remove=Some(i);}
                            });
                        }
                        if let Some(i)=remove{self.objects.sets.remove(i);}
                        let name=clean_name(&self.name);
                        if ui.add_enabled(!name.is_empty() && self.selected!=0 && (self.objects.sets.len()<MAX_SETS || self.objects.sets.iter().any(|(n,_)|*n==name)),egui::Button::new(locale.text("Save Selection Set"))).clicked(){
                            if let Some((_,mask))=self.objects.sets.iter_mut().find(|(n,_)|*n==name){*mask=self.selected;}else{self.objects.sets.push((name,self.selected));}
                        }
                    }
                }
                ui.separator();
                ui.horizontal(|ui|{
                    if ui.add_enabled(valid,egui::Button::new(locale.text("OK"))).clicked(){result=Some(true);}
                    if ui.button(locale.text("Cancel")).clicked(){result=Some(false);}
                });
            });
        if !open{Some(false)}else{result}
    }
    pub(crate) fn finish(mut self)->(Objects,u64){
        match self.key{
            "Group..."=>{self.objects.group(self.selected,&self.name);}
            "Link"=>{self.objects.link(self.selected,self.target);}
            "Attach"=>{for (i,n) in self.objects.nodes.iter_mut().enumerate(){if self.selected&bit(i)!=0{n.group=Some(self.target);}}self.objects.prune_groups();}
            "Object Properties"=>{if let Some(n)=self.objects.nodes.get_mut(self.selected.trailing_zeros() as usize){n.name=clean_name(&self.name);}}
            _=>{}
        }
        (self.objects,self.selected)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn groups_and_cycles(){
        let mut objects=Objects::default();objects.sync(3);
        assert!(objects.group(3,"Group001"));
        assert_eq!(objects.expand(1,7),3);
        objects.immediate("Open",1);
        assert_eq!(objects.expand(1,7),1);
        assert!(objects.link(1,2));
        assert!(!objects.link(4,0));
        objects.immediate("Ungroup",1);
        assert!(objects.nodes.iter().all(|n|n.group.is_none()));
    }
    #[test]
    fn visibility_and_isolation(){
        let mut objects=Objects::default();objects.sync(3);
        objects.immediate("Hide Selection",1);
        assert!(!objects.shown(0));
        objects.immediate("Unhide All",0);
        objects.immediate("Freeze Selection",2);
        assert!(objects.shown(1)&&!objects.selectable(1));
        objects.immediate("Isolate Selection",4);
        assert!(!objects.shown(0)&&objects.shown(2));
        objects.immediate("End Isolate Selection",0);
        assert!(objects.shown(0));
    }
}
