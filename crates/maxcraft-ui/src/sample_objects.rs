//! Session-only metadata and hierarchy for the bounded selection playground.
//! Indices stay stable: duplication appends slots; no scene objects are fabricated.
use eframe::egui;
use maxcraft_i18n::Locale;
use crate::viewport_selection::Item;
use crate::scene_explorer::Columns;

const LIMIT: usize = crate::viewport_operations::MAX_ITEMS;
const MAX_SETS: usize = 16;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) name: String,
    pub(crate) hidden: bool,
    pub(crate) frozen: bool,
    parent: Option<usize>,
    group: Option<usize>,
    pub(crate) layer: usize,
    pub(crate) modifiers: crate::sample_modifiers::Stack,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Group { name: String, open: bool }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Objects {
    pub(crate) nodes: Vec<Node>,
    pub(crate) layers: crate::sample_layers::Layers,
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
            self.nodes.push(Node {name,layer:self.layers.current,..Default::default()});
            if let Some(mask)=&mut self.isolate{*mask|=bit(i); }
        }
    }
    pub(crate) fn shown(&self,i:usize)->bool {
        self.nodes.get(i).is_some_and(|n|!n.hidden && !self.layers.effective(n.layer).0) && self.isolate.is_none_or(|m|m&bit(i)!=0)
    }
    pub(crate) fn selectable(&self,i:usize)->bool { self.shown(i) && !self.nodes[i].frozen && !self.layers.effective(self.nodes[i].layer).1 }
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
            "Isolate Selection"|"End Isolate Selection"|"Undo"|"Redo"|"Manage Layers")
    }
    pub(crate) fn dialog(key:&str)->bool{
        matches!(key,"Group..."|"Attach"|"Link"|"Select By Name"|"Select by Name"|"Object Properties"|"Named Selection Sets"|"Edit Named Selection Sets"|"Manage Layers")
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
            ui.label(format!("{}: {}",locale.text("Layer"),self.layers.name(node.layer,locale)));
            if let Some(group)=self.nodes[i].group.and_then(|g|self.groups[g].as_ref()){
                ui.label(format!("{}: {}",locale.text("Group"),group.name));
            }
        }
    }
    pub(crate) fn layer_color(&self,i:usize)->Option<egui::Color32>{
        self.nodes.get(i).and_then(|n|self.layers.color(n.layer))
    }

    pub(crate) fn layer_accepts_copies(&self)->bool{
        self.layers.effective(self.layers.current)==(false,false)
    }

    fn layer_mask(&self,id:usize)->u64{
        self.nodes.iter().enumerate().fold(0,|mask,(i,n)|if n.layer==id{mask|bit(i)}else{mask})
    }

    pub(crate) fn assign_layer(&mut self,id:usize,selected:u64){
        if self.layers.get(id).is_none(){return;}
        for (i,node) in self.nodes.iter_mut().enumerate(){
            if selected&bit(i)!=0{node.layer=id;}
        }
    }

    fn category_match(item:Item,filters:[bool;7])->bool{
        !filters.iter().any(|x|*x) || filters.get(item.category.saturating_sub(1)).copied().unwrap_or(false)
    }

    fn sort_members(&self, members: &mut [usize], items: &[Item], locale: Locale, columns: &Columns) {
        let key = |i: usize| {
            let node = &self.nodes[i];
            match columns.sort {
                1 => items[i].category.checked_sub(1).and_then(|n| crate::menus::CATEGORIES.get(n)).map_or(String::new(), |key| locale.text(key).to_lowercase()),
                2 => self.layers.name(node.layer, locale).to_lowercase(),
                3 => node.hidden.to_string(),
                4 => node.frozen.to_string(),
                _ => node.name.to_lowercase(),
            }
        };
        members.sort_by(|&a, &b| {
            let order = key(a).cmp(&key(b));
            (if columns.descending { order.reverse() } else { order }).then(a.cmp(&b))
        });
    }

    fn sorted_hierarchy(&self, items: &[Item], locale: Locale, columns: &Columns) -> Vec<(usize, usize)> {
        fn visit(objects: &Objects, items: &[Item], locale: Locale, columns: &Columns,
            parent: Option<usize>, depth: usize, out: &mut Vec<(usize, usize)>) {
            if depth >= LIMIT { return; }
            let mut members: Vec<_> = objects.nodes.iter().enumerate()
                .filter(|(_, node)| node.parent == parent).map(|(i, _)| i).collect();
            objects.sort_members(&mut members, items, locale, columns);
            for i in members {
                out.push((i, depth));
                if columns.collapsed & bit(i) == 0 {
                    visit(objects, items, locale, columns, Some(i), depth + 1, out);
                }
            }
        }
        let mut out = Vec::new();
        visit(self, items, locale, columns, None, 0, &mut out);
        out
    }

    fn object_matches(&self, i: usize, item: Item, locale: Locale, query: &str, columns: &Columns) -> bool {
        let node = &self.nodes[i];
        node.name.to_lowercase().contains(query) || (columns.search_properties &&
            (self.layers.name(node.layer, locale).to_lowercase().contains(query) ||
            item.category.checked_sub(1).and_then(|n| crate::menus::CATEGORIES.get(n))
                .is_some_and(|key| locale.text(key).to_lowercase().contains(query))))
    }

    fn object_row(&mut self,ui:&mut egui::Ui,locale:Locale,items:&[Item],selected:&mut u64,options:(usize,usize,usize), columns: &mut Columns){
        let (i,depth,filter)=options;
        let node=&self.nodes[i];
        let name=node.name.clone();
        let allowed=self.allowed(items,filter);
        let mut hidden=node.hidden;
        let mut frozen=node.frozen;
        let (layer_hidden,layer_frozen)=self.layers.effective(node.layer);
        ui.push_id(i,|ui|{
            let category = items[i].category.checked_sub(1).and_then(|index| crate::menus::CATEGORIES.get(index));
            for (column, rect) in columns.allocate_row(ui).into_iter().enumerate() {
                let Some(rect) = rect else { continue; };
                let inner = rect.shrink2(egui::vec2(maxcraft_theme::EXPLORER_CELL_PADDING, 0.0));
                let mut cell = ui.new_child(egui::UiBuilder::new().id_salt(column).max_rect(inner)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)));
                cell.set_clip_rect(ui.clip_rect().intersect(rect));
                let ui = &mut cell;
                match column {
                            0 => {
                                ui.add_space(depth.min(4) as f32 * maxcraft_theme::SAMPLE_HIERARCHY_INDENT);
                                if self.nodes.iter().any(|node| node.parent == Some(i)) {
                                    let collapsed = columns.collapsed & bit(i) != 0;
                                    if ui.small_button(if collapsed { "+" } else { "-" }).clicked() {
                                        columns.collapsed ^= bit(i);
                                    }
                                }
                                if let Some(key) = category {
                                    let size = maxcraft_theme::MENU_ICON_SIZE;
                                    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
                                    crate::icons::paint(ui, key, rect, maxcraft_theme::icon_state_color_for(ui.visuals().dark_mode, true, false), size);
                                }
                                let response = ui.add_enabled(!columns.locked && allowed & bit(i) != 0,
                                    egui::SelectableLabel::new(*selected & bit(i) != 0, name.as_str()));
                                if response.clicked() {
                                    let group = self.expand(bit(i), allowed);
                                    if ui.input(|input| input.modifiers.command || input.modifiers.ctrl) { *selected ^= group; }
                                    else { *selected = group; }
                                }
                                response.context_menu(|ui| {
                                    ui.checkbox(&mut hidden, locale.text("Hidden"));
                                    ui.checkbox(&mut frozen, locale.text("Frozen"));
                                    if layer_hidden { ui.weak(locale.text("Hidden by layer")); }
                                    if layer_frozen { ui.weak(locale.text("Frozen by layer")); }
                                });
                            }
                            1 => { if let Some(key) = category { ui.label(locale.text(key)); } }
                            2 => { ui.label(self.layers.name(node.layer, locale)); }
                            3 => { ui.checkbox(&mut hidden, "").on_hover_text(locale.text(if layer_hidden { "Hidden by layer" } else { "Hidden" })); }
                            _ => { ui.checkbox(&mut frozen, "").on_hover_text(locale.text(if layer_frozen { "Frozen by layer" } else { "Frozen" })); }
                }
            }
        });
        self.nodes[i].hidden=hidden;
        self.nodes[i].frozen=frozen;
    }

    fn layer_matches(&self,id:usize,locale:Locale,items:&[Item],query:&str,filters:[bool;7])->bool{
        query.is_empty() || self.layers.name(id,locale).to_lowercase().contains(query)
            || self.nodes.iter().enumerate().any(|(i,n)|n.layer==id && n.name.to_lowercase().contains(query) && Self::category_match(items[i],filters))
            || self.layers.children(Some(id)).into_iter().any(|child|self.layer_matches(child,locale,items,query,filters))
    }

    fn layer_branch(&mut self,ui:&mut egui::Ui,locale:Locale,items:&[Item],selected:&mut u64,options:(&str,[bool;7],usize),branch:(usize,bool,&mut Columns)){
        let (query,filters,filter)=options;
        let (id,ancestor_match,columns)=branch;
        if !ancestor_match && !self.layer_matches(id,locale,items,query,filters){return;}
        let name=self.layers.name(id,locale);
        let matched=ancestor_match || name.to_lowercase().contains(query);
        let mut layer=self.layers.get(id).unwrap().clone();
        // Use a localized marker instead of a check-mark glyph: the bundled
        // font may not contain that character.
        let count = self.layer_mask(id).count_ones();
        let title = if self.layers.current == id {
            format!("{name} ({count}) - {}", locale.text("Current Layer"))
        } else {
            format!("{name} ({count})")
        };
        egui::CollapsingHeader::new(title).id_salt(("sample_layer",id)).default_open(true).show_unindented(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(self.layers.current!=id,egui::Button::new(locale.text("Set Current Layer"))).clicked(){self.layers.current=id;}
                if let Some(color) = self.layers.color(id) {
                    // Draw the actual swatch instead of relying on a square glyph.
                    let (rect, response) = ui.allocate_exact_size(
                        egui::Vec2::splat(maxcraft_theme::MENU_ICON_SIZE), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 0.0, color);
                    ui.painter().rect_stroke(rect, 0.0, ui.visuals().widgets.noninteractive.bg_stroke,
                        egui::StrokeKind::Inside);
                    response.on_hover_text(locale.text("Color"));
                }
                ui.checkbox(&mut layer.hidden,locale.text("Hidden"));
                ui.checkbox(&mut layer.frozen,locale.text("Frozen"));
            });
            self.layers.set_flags(id,layer.hidden,layer.frozen);
            let allowed=self.allowed(items,filter);
            *selected &= allowed;
            let (hidden,frozen)=self.layers.effective(id);
            if hidden && !layer.hidden{ui.weak(locale.text("Hidden by parent layer"));}
            if frozen && !layer.frozen{ui.weak(locale.text("Frozen by parent layer"));}
            ui.horizontal_wrapped(|ui|{
                let mask=self.layer_mask(id)&allowed;
                if ui.add_enabled(!columns.locked && mask!=0,egui::Button::new(locale.text("Select Layer Objects"))).clicked(){*selected=self.expand(mask,allowed);}
                if ui.add_enabled(*selected!=0,egui::Button::new(locale.text("Add Selected Objects"))).clicked(){self.assign_layer(id,*selected);}
            });
            let mut members:Vec<usize>=self.nodes.iter().enumerate().filter(|(i,n)|n.layer==id && (matched||self.object_matches(*i,items[*i],locale,query,columns)) && Self::category_match(items[*i],filters)).map(|(i,_)|i).collect();
            self.sort_members(&mut members,items,locale,columns);
            for i in members{self.object_row(ui,locale,items,selected,(i,0,filter),columns);}
            for child in self.layers.children(Some(id)){self.layer_branch(ui,locale,items,selected,options,(child,matched,&mut *columns));}
        });
    }

    pub(crate) fn row_ui(&mut self,ui:&mut egui::Ui,locale:Locale,items:&[Item],selected:&mut u64,options:(&str,bool,[bool;7],usize), columns: &mut Columns){
        let (search,by_layer,filters,filter)=options;
        let query=search.trim().to_lowercase();
        if by_layer{
            ui.weak(format!("{}: {}",locale.text("Current Layer"),self.layers.name(self.layers.current,locale)));
            for root in self.layers.children(None){self.layer_branch(ui,locale,items,selected,(&query,filters,filter),(root,false,&mut *columns));}
        }else{
            let mut previous_group=None;
            for (i,depth) in self.sorted_hierarchy(items,locale,columns){
                let node=&self.nodes[i];
                if !self.object_matches(i,items[i],locale,&query,columns) || !Self::category_match(items[i],filters){continue;}
                if node.group!=previous_group{
                    if let Some(g)=node.group.and_then(|g|self.groups[g].as_ref()){ui.strong(format!("{} {}{}",locale.text("Group"),g.name,if g.open{" (–)"}else{" (+)"}));}
                    previous_group=node.group;
                }
                self.object_row(ui,locale,items,selected,(i,depth,filter),columns);
            }
        }
        *selected = self.expand(*selected,self.allowed(items,filter));
        ui.weak(format!("{}: {}",locale.text("Selected Samples"),selected.count_ones()));
    }

    // Manage Layers works on the object dialog's cloned snapshot. A single OK
    // records the entire transaction; Cancel discards all the intermediate edits.
    fn manage_layers_ui(&mut self,ui:&mut egui::Ui,locale:Locale,items:&[Item],selected:&mut u64,filter:usize,editor:(&mut usize,&mut String)){
        let (target,name)=editor;
        ui.label(format!("{}: {}",locale.text("Current Layer"),self.layers.name(self.layers.current,locale)));
        ui.label(locale.text("Layer Properties"));
        egui::ComboBox::from_id_salt("sample_layer_target").selected_text(self.layers.name(*target,locale)).show_ui(ui,|ui|{
            for id in self.layers.ids(){ui.selectable_value(target,id,self.layers.name(id,locale));}
        });
        ui.horizontal_wrapped(|ui|{
            if ui.button(locale.text("Set Current Layer")).clicked(){self.layers.current = *target;}
            if ui.add_enabled(self.layers.can_delete(*target,self.layer_mask(*target)!=0),egui::Button::new(locale.text("Delete Layer"))).clicked(){
                self.layers.delete(*target,false);
                *target=self.layers.current;
            }
        });
        if *target==0{ui.weak(locale.text("Default layer cannot be renamed, deleted or reparented."));}
        else if !self.layers.can_delete(*target,self.layer_mask(*target)!=0){ui.weak(locale.text("Only empty layers without child layers can be deleted."));}
        ui.label(locale.text("Layer Name"));
        ui.text_edit_singleline(name);
        ui.horizontal_wrapped(|ui|{
            let create=ui.add_enabled(self.layers.available()&&self.layers.valid_name(name,None),egui::Button::new(locale.text("Create Layer"))).clicked();
            if let Some(id)=create.then(||self.layers.create(name)).flatten(){
                *target=id;
                *name=self.layers.suggested_name();
            }
            if ui.add_enabled(*target!=0&&self.layers.valid_name(name,Some(*target)),egui::Button::new(locale.text("Rename Layer"))).clicked(){
                self.layers.rename(*target,name);
                *name=self.layers.suggested_name();
            }
        });
        if !self.layers.available(){ui.weak(locale.text("Layer limit reached (16)"));}
        self.layers.properties_ui(ui,locale,*target);
        let allowed=self.allowed(items,filter);
        *selected &= allowed;
        let members=self.layer_mask(*target)&allowed;
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(*selected!=0,egui::Button::new(locale.text("Add Selected Objects"))).clicked(){self.assign_layer(*target,*selected);}
            if ui.add_enabled(members!=0,egui::Button::new(locale.text("Select Layer Objects"))).clicked(){*selected=self.expand(members,allowed);}
        });
        *selected=self.expand(*selected,self.allowed(items,filter));
        ui.weak(format!("{}: {}",locale.text("Sample Count"),self.layer_mask(*target).count_ones()));
    }

}
pub(crate) struct Draft{
    pub(crate) key:&'static str,
    pub(crate) index:usize,
    name:String,
    target:usize,
    selected:u64,
    objects:Objects,
    // Dialog presentation is independent of the docked explorer.
    columns: Columns,
}
impl Draft{
    pub(crate) fn new(key:&'static str,index:usize,objects:Objects,selected:u64,name:String)->Self{
        let first=selected.trailing_zeros() as usize;
        let name=if key=="Object Properties"{objects.nodes.get(first).map_or(String::new(),|n|n.name.clone())}
            else if key=="Group..."{(1..=LIMIT).map(|i|format!("Group{i:03}")).find(|name|!objects.groups.iter().flatten().any(|g|g.name==*name)).unwrap_or_default()}
            else if key=="Manage Layers"{objects.layers.suggested_name()}
            else{name};
        let target=if key=="Manage Layers"{objects.layers.current}
            else if key=="Attach"{objects.groups.iter().position(Option::is_some).unwrap_or(0)}
            else{(0..objects.nodes.len()).find(|i|selected&bit(*i)==0).unwrap_or(0)};
        Self{key,index,name,target,selected,objects,columns:Columns::default()}
    }
    pub(crate) fn show(&mut self,ctx:&egui::Context,locale:Locale,items:&[Item],filter:usize)->Option<bool>{
        if ctx.input(|i|i.key_pressed(egui::Key::Escape)){return Some(false);}
        let mut open=true;let mut result=None;
        egui::Window::new(locale.text(self.key)).id(egui::Id::new("sample_object_dialog")).open(&mut open)
            .collapsible(false).constrain(true).default_width(maxcraft_theme::DIALOG_WIDTH).show(ctx,|ui|{
                ui.weak(locale.text("Sample operations only; no scene objects."));
                let mut valid=true;
                match self.key{
                    "Manage Layers"=>{
                        egui::ScrollArea::vertical().max_height(maxcraft_theme::OPERATIONS_SCROLL_HEIGHT).show(ui,|ui|{
                            self.objects.manage_layers_ui(ui,locale,items,&mut self.selected,filter,(&mut self.target,&mut self.name));
                        });
                    }
                    "Group..."|"Object Properties"=>{
                        ui.label(locale.text("Name"));
                        ui.text_edit_singleline(&mut self.name);
                        valid = !clean_name(&self.name).is_empty();
                        if self.key=="Object Properties"{
                            let i=self.selected.trailing_zeros() as usize;
                            valid &= !self.objects.nodes.iter().enumerate().any(|(j,n)|j!=i && n.name==clean_name(&self.name));
                            if let Some(n)=self.objects.nodes.get_mut(i){
                                ui.checkbox(&mut n.hidden,locale.text("Hidden"));ui.checkbox(&mut n.frozen,locale.text("Frozen"));
                                ui.label(format!("{}: {}",locale.text("Layer"),self.objects.layers.name(n.layer,locale)));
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
                        egui::ScrollArea::both().max_height(maxcraft_theme::OPERATIONS_SCROLL_HEIGHT).show(ui,|ui|{
                            self.columns.header(ui, locale);
                            self.objects.row_ui(ui,locale,items,&mut self.selected,(&self.name,false,[false;7],filter),&mut self.columns);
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
    fn layer_membership_and_individual_flags_are_independent(){
        let mut objects=Objects::default();objects.sync(3);
        let parent=objects.layers.create("Parent").unwrap();
        let child=objects.layers.create("Child").unwrap();
        assert!(objects.layers.set_parent(child,Some(parent)));
        objects.assign_layer(child,1);
        objects.immediate("Hide Selection",1);
        objects.layers.set_flags(parent,true,true);
        assert!(!objects.shown(0));
        assert!(objects.shown(1));
        objects.layers.set_flags(parent,false,false);
        assert!(!objects.shown(0));
        objects.immediate("Unhide All",0);
        assert!(objects.selectable(0));
        objects.layers.set_flags(child,false,true);
        assert!(objects.shown(0)&&!objects.selectable(0));
        objects.sync(4);
        assert_eq!(objects.nodes[3].layer,child);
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
    #[test]
    fn sorted_hierarchy_preserves_parent_and_collapse() {
        let mut objects = Objects::default();
        objects.sync(3);
        objects.nodes[0].name = "Zulu".into();
        objects.nodes[1].name = "Alpha".into();
        objects.nodes[2].name = "Beta".into();
        assert!(objects.link(bit(1), 0));
        let item = Item { center: egui::Vec2::ZERO, angle: 0.0, scale: egui::Vec2::splat(1.0), category: 1, clone_kind: Default::default() };
        let items = [item; 3];
        let locale = Locale::default();
        let mut columns = Columns::default();
        assert_eq!(objects.sorted_hierarchy(&items, locale, &columns), vec![(2, 0), (0, 0), (1, 1)]);
        columns.descending = true;
        assert_eq!(objects.sorted_hierarchy(&items, locale, &columns), vec![(0, 0), (1, 1), (2, 0)]);
        columns.collapsed = bit(0);
        assert_eq!(objects.sorted_hierarchy(&items, locale, &columns), vec![(0, 0), (2, 0)]);
    }

    #[test]
    fn explorer_filters_cover_all_seven_categories(){
        for category in 1..=7{
            let item=Item{center:eframe::egui::Vec2::ZERO,angle:0.0,scale:eframe::egui::Vec2::splat(1.0),category,clone_kind:Default::default()};
            assert!(Objects::category_match(item,[false;7]));
            for filter in 1..=7{
                let mut filters=[false;7];filters[filter-1]=true;
                assert_eq!(Objects::category_match(item,filters),category==filter);
            }
        }
    }


}
