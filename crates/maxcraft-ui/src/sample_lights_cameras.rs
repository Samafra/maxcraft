//! UI-only light and camera parameters, with bounded original illustrations.
//! No light transport, camera projection into the scene, or live target links.
use eframe::egui::{self,Color32,Stroke,Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::settings_dialogs::integer;

pub(crate) const PHOTOMETRIC:[&str;2]=["Target Light","Free Light"];
pub(crate) const LIGHTS:[&str;6]=["Target Spot","Free Spot","Target Direct","Free Direct","Omni","Skylight"];
pub(crate) const CAMERAS:[&str;3]=["Physical Camera","Target Camera","Free Camera"];
const UNITS:[&str;3]=["Lumens","Candela","Lux"];
const SHADOW_TYPES:[&str;2]=["Shadow Map","Ray Traced Shadows"];

pub(crate) fn supports(key:&str,category:usize)->bool{
    match category{2=>PHOTOMETRIC.contains(&key)||LIGHTS.contains(&key),3=>CAMERAS.contains(&key),_=>false}
}

#[derive(Clone,Debug,PartialEq,Eq)]
struct Light{
    on:bool,shadows:bool,shadow_type:usize,color:[u8;3],temperature_on:bool,temperature:i32,
    multiplier:i32,intensity:i32,units:usize,hotspot:i32,falloff:i32,
    attenuation:bool,near:i32,far:i32,
}
impl Default for Light{
    fn default()->Self{Self{on:true,shadows:false,shadow_type:0,color:[255;3],temperature_on:false,temperature:6500,
        multiplier:100,intensity:1500,units:0,hotspot:30,falloff:45,attenuation:false,near:10,far:100}}
}

#[derive(Clone,Debug,PartialEq,Eq)]
struct Camera{
    focal:i32,film:i32,near:i32,far:i32,clip:bool,dof:bool,focus:i32,aperture:i32,exposure:i32,iso:i32,shutter:i32,
}
impl Default for Camera{
    fn default()->Self{Self{focal:50,film:36,near:1,far:1000,clip:false,dof:false,focus:100,aperture:28,exposure:0,iso:100,shutter:125}}
}
impl Camera{
    fn fov(&self)->f32{2.0*(self.film as f32/(2.0*self.focal as f32)).atan().to_degrees()}
}
#[derive(Clone,Debug,PartialEq,Eq)]
enum Settings{Light(Light),Camera(Camera)}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Device{
    key:&'static str,settings:Settings,targeted:bool,target_distance:i32,
    target:Option<crate::sample_compounds::Operand>,
}
impl Device{
    fn new(key:&'static str)->Self{
        let settings=if CAMERAS.contains(&key){Settings::Camera(Camera::default())}else{Settings::Light(Light::default())};
        Self{key,settings,targeted:key.starts_with("Target")||key=="Physical Camera",target_distance:100,target:None}
    }
    pub(crate) fn key(&self)->&'static str{self.key}
    pub(crate) fn category(&self)->usize{if CAMERAS.contains(&self.key){4}else{3}}
    pub(crate) fn valid(&self)->bool{
        match &self.settings{
            Settings::Light(v)=>v.hotspot<=v.falloff&&(!v.attenuation||v.near<v.far),
            Settings::Camera(v)=>v.focal>0&&v.film>0&&(!v.clip||v.near<v.far),
        }
    }
    pub(crate) fn matches_candidates(&self,candidates:&[crate::sample_compounds::Operand])->bool{
        self.valid()&&self.target.as_ref().is_none_or(|target|candidates.contains(target))
    }
    fn target_ui(&mut self,ui:&mut egui::Ui,locale:Locale,candidates:&[crate::sample_compounds::Operand]){
        if self.key=="Physical Camera" && ui.checkbox(&mut self.targeted,locale.text("Targeted")).changed() && !self.targeted{
            self.target=None;
        }
        if !self.targeted{return;}
        egui::CollapsingHeader::new(locale.text("Target")).default_open(true).show(ui,|ui|{
            integer(ui,locale,"Target Distance",&mut self.target_distance,1,1000);
            let name=self.target.as_ref().map_or_else(||locale.text("None").to_owned(),|target|target.name.clone());
            egui::ComboBox::from_id_salt("device_target").selected_text(name).show_ui(ui,|ui|{
                if ui.button(locale.text("None")).clicked(){self.target=None;ui.close_menu();}
                for candidate in candidates{
                    if ui.button(&candidate.name).clicked(){self.target=Some(candidate.clone());ui.close_menu();}
                }
            });
            ui.weak(locale.text("Captured sample target; no live scene link."));
        });
    }
    fn parameters(&mut self,ui:&mut egui::Ui,locale:Locale,candidates:&[crate::sample_compounds::Operand]){
        let key=self.key;
        match &mut self.settings{
            Settings::Light(v)=>{
                egui::CollapsingHeader::new(locale.text("General Parameters")).default_open(true).show(ui,|ui|{
                    ui.checkbox(&mut v.on,locale.text("On"));
                    integer(ui,locale,"Multiplier (%)",&mut v.multiplier,0,500);
                    ui.horizontal_wrapped(|ui|{ui.label(locale.text("Color"));ui.color_edit_button_srgb(&mut v.color);});
                    ui.checkbox(&mut v.temperature_on,locale.text("Use Color Temperature"));
                    ui.add_enabled_ui(v.temperature_on,|ui|integer(ui,locale,"Temperature (K)",&mut v.temperature,1000,12000));
                    ui.checkbox(&mut v.shadows,locale.text("Shadows"));
                    ui.add_enabled_ui(v.shadows,|ui|{
                        ui.label(locale.text("Shadow Type"));
                        for (i,name) in SHADOW_TYPES.iter().enumerate(){ui.radio_value(&mut v.shadow_type,i,locale.text(name));}
                    });
                });
                if PHOTOMETRIC.contains(&key){
                    egui::CollapsingHeader::new(locale.text("Photometric Parameters")).default_open(true).show(ui,|ui|{
                        integer(ui,locale,"Intensity",&mut v.intensity,0,100000);
                        ui.horizontal_wrapped(|ui|{
                            for (i,name) in UNITS.iter().enumerate(){ui.radio_value(&mut v.units,i,locale.text(name));}
                        });
                    });
                }
                if key.ends_with("Spot")||PHOTOMETRIC.contains(&key){
                    egui::CollapsingHeader::new(locale.text("Spotlight Parameters")).default_open(true).show(ui,|ui|{
                        integer(ui,locale,"Hotspot",&mut v.hotspot,1,110);
                        v.falloff=v.falloff.max(v.hotspot);
                        integer(ui,locale,"Falloff",&mut v.falloff,1,110);
                        v.hotspot=v.hotspot.min(v.falloff);
                    });
                }
                egui::CollapsingHeader::new(locale.text("Attenuation")).show(ui,|ui|{
                    ui.checkbox(&mut v.attenuation,locale.text("Use Attenuation"));
                    ui.add_enabled_ui(v.attenuation,|ui|{
                        integer(ui,locale,"Near Attenuation",&mut v.near,0,999);
                        integer(ui,locale,"Far Attenuation",&mut v.far,1,1000);
                    });
                });
            }
            Settings::Camera(v)=>{
                egui::CollapsingHeader::new(locale.text("Lens")).default_open(true).show(ui,|ui|{
                    integer(ui,locale,"Focal Length (mm)",&mut v.focal,10,300);
                    integer(ui,locale,"Film Width (mm)",&mut v.film,10,70);
                    ui.label(format!("{}: {:.1}°",locale.text("Field of View"),v.fov()));
                });
                egui::CollapsingHeader::new(locale.text("Clipping Planes")).show(ui,|ui|{
                    ui.checkbox(&mut v.clip,locale.text("Enable Clipping"));
                    ui.add_enabled_ui(v.clip,|ui|{
                        integer(ui,locale,"Near Clip",&mut v.near,1,999);
                        integer(ui,locale,"Far Clip",&mut v.far,2,10000);
                    });
                });
                egui::CollapsingHeader::new(locale.text("Depth of Field")).show(ui,|ui|{
                    ui.checkbox(&mut v.dof,locale.text("Depth of Field"));
                    ui.add_enabled_ui(v.dof,|ui|{
                        integer(ui,locale,"Focus Distance",&mut v.focus,1,1000);
                        integer(ui,locale,"Aperture (f × 10)",&mut v.aperture,10,220);
                    });
                });
                egui::CollapsingHeader::new(locale.text("Exposure")).show(ui,|ui|{
                    integer(ui,locale,"Exposure (EV × 10)",&mut v.exposure,-100,100);
                    integer(ui,locale,"ISO",&mut v.iso,50,6400);
                    integer(ui,locale,"Shutter (1/s)",&mut v.shutter,1,8000);
                });
            }
        }
        self.target_ui(ui,locale,candidates);
        if !self.valid(){ui.weak(locale.text("Near distance must be smaller than far distance."));}
    }
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale,candidates:&[crate::sample_compounds::Operand]){
        ui.strong(locale.text(self.key));
        ui.weak(locale.text("Light and camera sample — no scene lighting or rendering"));
        preview(ui,locale,self);
        self.parameters(ui,locale,candidates);
    }
    #[cfg(test)]
    pub(crate) fn example(key:&'static str)->Self{Self::new(key)}
}

#[derive(Default)]
pub(crate) struct Creation{drafts:std::collections::BTreeMap<(usize,&'static str),Device>}
impl Creation{
    pub(crate) fn show(&mut self,ui:&mut egui::Ui,locale:Locale,key:&'static str,view:usize,candidates:&[crate::sample_compounds::Operand],enabled:bool)->Option<Device>{
        let draft=self.drafts.entry((view,key)).or_insert_with(||Device::new(key));
        if draft.target.as_ref().is_some_and(|target|!candidates.contains(target)){draft.target=None;}
        ui.weak(locale.text("Light and camera sample — no scene lighting or rendering"));
        preview(ui,locale,draft);
        let create=ui.add_enabled(enabled&&draft.valid(),egui::Button::new(locale.text("Create Light or Camera Sample"))).clicked();
        draft.parameters(ui,locale,candidates);
        if create&&draft.matches_candidates(candidates){Some(draft.clone())}else{None}
    }
}

// Temperature tint is a bounded visual approximation, not a spectral model.
fn light_color(v:&Light,photometric:bool)->Color32{
    if !v.on{return theme::STYLE_WIRE.gamma_multiply(0.35);}
    let [r,g,b]=v.color;
    let tint=if !v.temperature_on{[1.0;3]}else if v.temperature<6500{
        let t=v.temperature as f32/6500.0;[1.0,0.5+0.5*t,0.2+0.8*t]
    }else{let t=6500.0/v.temperature as f32;[0.65+0.35*t,0.8+0.2*t,1.0]};
    // Saturation is intentional: this is a tint illustration, not photometry.
    let intensity=if photometric{(v.intensity as f32/1500.0).clamp(0.0,2.0)}else{1.0};
    let strength=(v.multiplier as f32/100.0*intensity).clamp(0.0,1.0);
    Color32::from_rgb((r as f32*tint[0]*strength) as u8,(g as f32*tint[1]*strength) as u8,(b as f32*tint[2]*strength) as u8)
}
fn preview(ui:&mut egui::Ui,locale:Locale,device:&Device){
    ui.weak(locale.text("Illustrative light or camera preview"));
    let width=ui.available_width().clamp(1.0,theme::MODIFIER_PREVIEW_WIDTH);
    let (area,_)=ui.allocate_exact_size(Vec2::new(width,theme::MODIFIER_PREVIEW_HEIGHT),egui::Sense::hover());
    let painter=ui.painter_at(area);
    painter.rect_filled(area,0.0,theme::VIEW_PERSPECTIVE);
    let point=|x:f32,y:f32|area.min+Vec2::new(x*area.width(),y*area.height());
    let stroke=Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::STYLE_BLUE);
    let target=Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::SELECTION_PREVIEW_HIGHLIGHT);
    match &device.settings{
        Settings::Light(v)=>{
            let color=light_color(v,PHOTOMETRIC.contains(&device.key));
            let beam=Stroke::new(theme::SELECTION_SAMPLE_STROKE,color);
            let origin=point(0.5,0.16);
            let distance=(0.45+device.target_distance as f32/2500.0).min(0.92);
            if device.key=="Omni"||device.key=="Skylight"{
                let center=point(0.5,0.5);
                let radius=area.height()*0.22;
                painter.circle_stroke(center,radius,beam);
                for i in 0..12{let a=i as f32/12.0*std::f32::consts::TAU;let dir=Vec2::new(a.cos(),a.sin());painter.line_segment([center+dir*radius,center+dir*radius*1.6],beam);}
            }else if device.key.ends_with("Direct"){
                for x in [0.35,0.5,0.65]{painter.line_segment([point(x,0.16),point(x,distance)],beam);}
            }else{
                for (angle,alpha) in [(v.falloff,0.20),(v.hotspot,0.38)]{
                    let span=((angle as f32/2.0).to_radians().tan()*0.32).clamp(0.01,0.45);
                    let corners=vec![origin,point(0.5-span,distance),point(0.5+span,distance)];
                    painter.add(egui::Shape::convex_polygon(corners,color.gamma_multiply(alpha),beam));
                }
            }
            painter.circle_filled(origin,theme::TOPOLOGY_VERTEX_RADIUS,color);
            if device.targeted{painter.line_segment([origin,point(0.5,distance)],stroke);painter.circle_stroke(point(0.5,distance),theme::TOPOLOGY_VERTEX_RADIUS,target);}
        }
        Settings::Camera(v)=>{
            let origin=point(0.12,0.5);
            let end=(0.55+device.target_distance as f32/3000.0).min(0.92);
            let span=((v.fov()/2.0).to_radians().tan()*0.35).clamp(0.02,0.44);
            painter.add(egui::Shape::convex_polygon(vec![origin,point(end,0.5-span),point(end,0.5+span)],theme::STYLE_BLUE.gamma_multiply(0.20),stroke));
            painter.line_segment([origin,point(end,0.5)],stroke);
            if v.clip{
                let far=v.far.max(v.near+1) as f32;
                for d in [v.near as f32/far,1.0]{
                    let t=d.clamp(0.05,1.0);
                    let x=0.12+(end-0.12)*t;
                    painter.line_segment([point(x,0.5-span*t),point(x,0.5+span*t)],target);
                }
            }
            if v.dof{
                let x=0.12+(end-0.12)*(v.focus as f32/1000.0).clamp(0.05,1.0);
                painter.line_segment([point(x,0.27),point(x,0.73)],stroke);
            }
            if device.targeted{painter.circle_stroke(point(end,0.5),theme::TOPOLOGY_VERTEX_RADIUS,target);}
            painter.circle_filled(origin,theme::TOPOLOGY_VERTEX_RADIUS,theme::STYLE_WIRE);
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn catalog_and_defaults(){
        for key in PHOTOMETRIC.into_iter().chain(LIGHTS).chain(CAMERAS){
            let d=Device::new(key);
            assert!(d.valid());
            assert!(Locale::Es.has_translation(key),"{key}");
            assert!(supports(key,d.category()-1));
        }
    }
    #[test]
    fn camera_fov_and_clip_validation(){
        let mut d=Device::new("Physical Camera");
        if let Settings::Camera(v)=&mut d.settings{
            assert!((v.fov()-39.5978).abs()<0.01);
            let old=v.fov();v.focal=100;assert!(v.fov()<old);
            v.clip=true;v.near=200;v.far=100;
        }
        assert!(!d.valid());
    }
    #[test]
    fn light_preview_tint_and_intensity(){
        let mut light=Light{multiplier:50,..Default::default()};
        let dim=light_color(&light,false);
        light.multiplier=100;
        assert!(light_color(&light,false).r()>dim.r());
        light.intensity=0;
        assert_eq!(light_color(&light,true),Color32::BLACK);
        light.temperature_on=true;light.temperature=2000;
        let warm=light_color(&light,false);
        assert!(warm.r()>warm.b());
    }

    #[test]
    fn captured_targets_and_attenuation(){
        let mut d=Device::new("Target Spot");
        let target=crate::sample_compounds::Operand{slot:0,name:"Sample001".into(),category:1};
        d.target=Some(target.clone());
        assert!(d.matches_candidates(&[target]));
        assert!(!d.matches_candidates(&[]));
        if let Settings::Light(v)=&mut d.settings{v.attenuation=true;v.near=100;v.far=10;}
        assert!(!d.valid());
    }
}
