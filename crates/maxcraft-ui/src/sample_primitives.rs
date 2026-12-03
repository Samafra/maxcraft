//! Original bounded wire illustrations for primitive parameter drafts.
//! These are not mesh generators and never feed viewport geometry or snapping.
use eframe::egui::{self, Pos2, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::create_panel::Primitive;
use std::f32::consts::TAU;

type Lines=Vec<Vec<Vec2>>;
fn ring(x:f32,y:f32,rx:f32,ry:f32,n:usize)->Vec<Vec2>{
    (0..=n).map(|i|{
        let a=i as f32/n as f32*TAU;
        Vec2::new(x+rx*a.cos(),y+ry*a.sin())
    }).collect()
}
fn line(lines:&mut Lines,a:Vec2,b:Vec2){lines.push(vec![a,b]);}
fn profile(lines:&mut Lines,rings:&[(f32,f32)],sides:usize){
    // Each tuple is (vertical center, radius); projected rings have a fixed
    // flattening factor. Connect corresponding ring samples for wire details.
    let rows:Vec<_>=rings.iter().map(|(y,r)|ring(0.0,*y,*r,*r*0.30,sides)).collect();
    for row in &rows{lines.push(row.clone());}
    for pair in rows.windows(2){
        for (&a, &b) in pair[0].iter().zip(&pair[1]).take(sides) {
            line(lines, a, b);
        }
    }
}
fn box_outline(lines:&mut Lines,polygon:&[Vec2],height:f32){
    let delta=Vec2::new(height*0.28,-height*0.64);
    let mut bottom=polygon.to_vec();
    if let Some(first)=bottom.first().copied(){bottom.push(first);}
    lines.push(bottom.clone());
    lines.push(bottom.iter().map(|p|*p+delta).collect());
    for p in polygon{line(lines,*p,*p+delta);}
}
fn illustration(p:&Primitive)->Lines{
    let mut lines=Lines::new();
    let dim=|key,fallback|p.number(key,fallback).abs().clamp(0.0,100.0)/100.0;
    let radius=dim("Radius",p.number("Radius 1",35.0));
    let height=dim("Height",40.0);
    let length=dim("Length",p.number("Depth",40.0));
    let width=if matches!(p.method(),"Cube"|"Square"){length}else{dim("Width",40.0)};
    let height=if p.method()=="Cube"{length}else{height};
    let sides=p.number("Sides",p.number("Segments",16.0)).clamp(3.0,32.0) as usize;
    match p.key(){
        "Box"|"Chamfer Box"|"Plane"|"L-Ext"|"C-Ext"=>{
            let x=width*0.7;let y=length*0.4;
            let t=dim("Thickness",10.0).min(width.min(length)*0.8)*0.4;
            let f=dim("Fillet",0.0).min(x.min(y)*0.9);
            let poly=match p.key(){
                "L-Ext"=>vec![Vec2::new(-x,-y),Vec2::new(-x+t,-y),Vec2::new(-x+t,y-t),Vec2::new(x,y-t),Vec2::new(x,y),Vec2::new(-x,y)],
                "C-Ext"=>vec![Vec2::new(-x,-y),Vec2::new(x,-y),Vec2::new(x,-y+t),Vec2::new(-x+t,-y+t),Vec2::new(-x+t,y-t),Vec2::new(x,y-t),Vec2::new(x,y),Vec2::new(-x,y)],
                "Chamfer Box"=>vec![Vec2::new(-x+f,-y),Vec2::new(x-f,-y),Vec2::new(x,-y+f),Vec2::new(x,y-f),Vec2::new(x-f,y),Vec2::new(-x+f,y),Vec2::new(-x,y-f),Vec2::new(-x,-y+f)],
                _=>vec![Vec2::new(-x,-y),Vec2::new(x,-y),Vec2::new(x,y),Vec2::new(-x,y)],
            };
            if p.key()=="Plane"{
                let mut border=poly.clone();border.push(poly[0]);lines.push(border);
            }else{box_outline(&mut lines,&poly,height);}
            if matches!(p.key(),"Box"|"Plane"){
                let nx=p.number("Width Segs",1.0).clamp(1.0,16.0) as usize;
                let ny=p.number("Length Segs",1.0).clamp(1.0,16.0) as usize;
                let shift=if p.key()=="Plane"{Vec2::ZERO}else{Vec2::new(height*0.28,-height*0.64)};
                for i in 1..nx{let v= -x+2.0*x*i as f32/nx as f32;line(&mut lines,Vec2::new(v,-y)+shift,Vec2::new(v,y)+shift);}
                for i in 1..ny{let v= -y+2.0*y*i as f32/ny as f32;line(&mut lines,Vec2::new(-x,v)+shift,Vec2::new(x,v)+shift);}
            }
        }
        "Sphere"|"GeoSphere"|"Hedra"=>{
            let n=if p.key()=="Hedra"{6}else if p.key()=="GeoSphere"{8}else{sides};
            let rows=if p.key()=="Sphere"{p.number("Segments",8.0).clamp(4.0,16.0) as usize/2}else{4};
            let rings:Vec<_>=(0..=rows).map(|i|{
                let a=std::f32::consts::PI*i as f32/rows as f32;
                (radius*a.cos(),radius*a.sin())
            }).collect();
            profile(&mut lines,&rings,n);
            if p.key()!="Sphere"{
                for i in 0..n{
                    let a=i as f32/n as f32*TAU;
                    let b=(i+1) as f32/n as f32*TAU;
                    line(&mut lines,Vec2::new(radius*a.cos(),radius*a.sin()*0.3),Vec2::new(radius*b.cos()*0.65,-radius*0.65+radius*b.sin()*0.2));
                }
            }
        }
        "Cylinder"|"Cone"|"Tube"|"Chamfer Cylinder"|"Capsule"|"Oil Tank"|"Spindle"|"Gengon"=>{
            let r=if matches!(p.key(),"Cone"|"Tube"){dim("Radius 1",35.0)}else{radius};
            let top=if p.key()=="Cone"{dim("Radius 2",0.0)}else{r};
            let h=height*0.75;
            let cap=dim("Cap Height",p.number("Fillet",15.0)).min(h*0.7).min(r);
            let rings=match p.key(){
                "Capsule"=>vec![(h,0.0),(h-cap,r),(0.0,r),(-h+cap,r),(-h,0.0)],
                "Oil Tank"=>vec![(h,r*0.55),(h-cap,r),(-h+cap,r),(-h,r*0.55)],
                "Spindle"=>vec![(h,0.0),(h-cap,r),(-h+cap,r),(-h,0.0)],
                "Chamfer Cylinder"=>vec![(h,r*0.8),(h-cap,r),(-h+cap,r),(-h,r*0.8)],
                _=>{
                    let n=p.number("Height Segments",1.0).clamp(1.0,12.0) as usize;
                    (0..=n).map(|i|{let t=i as f32/n as f32;(h-2.0*h*t,r+(top-r)*t)}).collect()
                }
            };
            profile(&mut lines,&rings,sides);
            if p.key()=="Tube"{let inner=dim("Radius 2",12.0);profile(&mut lines,&[(h,inner),(-h,inner)],sides);}
        }
        "Pyramid"=>{
            let x=width*0.7;let y=length*0.4;
            let base=[Vec2::new(-x,y),Vec2::new(x,y),Vec2::new(x,0.0),Vec2::new(-x,0.0)];
            let peak=Vec2::new(0.0,-height);
            let mut border=base.to_vec();border.push(base[0]);lines.push(border);
            for point in base{line(&mut lines,point,peak);}
        }
        "Prism"=>{
            let a=dim("Side 1",40.0);let b=dim("Side 2",40.0);let c=dim("Side 3",40.0);
            let x=if a>0.0{(a*a+c*c-b*b)/(2.0*a)}else{0.0};
            let y=(c*c-x*x).max(0.0).sqrt();
            box_outline(&mut lines,&[Vec2::new(-a/2.0,0.0),Vec2::new(a/2.0,0.0),Vec2::new(x-a/2.0,y*0.65)],height);
        }
        "Torus"|"RingWave"=>{
            let outer=dim("Radius",p.number("Radius 1",35.0));let inner=dim("Radius 2",12.0);
            let n=p.number("Segments",32.0).clamp(8.0,64.0) as usize;
            if p.key()=="RingWave"{
                let waves=p.number("Waves",6.0);
                let amplitude=dim("Amplitude",5.0).min(outer*0.5);
                for r in [outer,inner]{lines.push((0..=n).map(|i|{let a=i as f32/n as f32*TAU;let v=r+amplitude*(waves*a).sin();Vec2::new(v*a.cos(),v*a.sin()*0.6)}).collect());}
            }else{
                for (r,y) in [(outer+inner,0.0),(outer,inner*0.55),(outer, -inner*0.55),((outer-inner).max(0.0),0.0)]{lines.push(ring(0.0,y,r,r*0.55,n));}
            }
        }
        "Torus Knot"|"Hose"=>{
            let n=p.number("Segments",48.0).clamp(8.0,96.0) as usize;
            let secondary=dim("Radius 2",8.0);
            let cycles=p.number("Cycles",5.0);
            let a=p.number("P",2.0);let b=p.number("Q",3.0);
            for offset in [-1.0,0.0,1.0]{
                lines.push((0..=n).map(|i|{
                    let t=i as f32/n as f32;let angle=t*TAU;
                    if p.key()=="Hose"{Vec2::new(radius*(cycles*angle).cos()+offset*secondary*0.3,(t-0.5)*height*1.6)}
                    else{let r=radius+secondary*(b*angle).cos()+offset*secondary*0.25;Vec2::new(r*(a*angle).cos(),r*(a*angle).sin()*0.65+secondary*(b*angle).sin())}
                }).collect());
            }
        }
        "Teapot"=>{
            if p.flag("Body"){profile(&mut lines,&[(radius*0.5,radius*0.65),(0.0,radius),(-radius*0.55,radius*0.65)],sides);}
            if p.flag("Lid"){lines.push(ring(0.0,-radius*0.58,radius*0.65,radius*0.18,sides));lines.push(ring(0.0,-radius*0.76,radius*0.14,radius*0.08,sides));}
            if p.flag("Handle"){lines.push(ring(-radius,0.0,radius*0.44,radius*0.55,sides));}
            if p.flag("Spout"){lines.push(vec![Vec2::new(radius*0.8,0.1*radius),Vec2::new(radius*1.5,-radius*0.55),Vec2::new(radius*1.5,-radius*0.7),Vec2::new(radius*0.7,-radius*0.2)]);}
        }
        _=>{}
    }
    lines
}

pub(crate) fn preview(ui:&mut egui::Ui,locale:Locale,p:&Primitive){
    ui.weak(locale.text("Illustrative primitive preview"));
    let width=ui.available_width().clamp(1.0,theme::MODIFIER_PREVIEW_WIDTH);
    let (area,_)=ui.allocate_exact_size(Vec2::new(width,theme::MODIFIER_PREVIEW_HEIGHT),egui::Sense::hover());
    let painter=ui.painter_at(area);
    painter.rect_filled(area,0.0,theme::VIEW_PERSPECTIVE);
    let factor=area.width().min(area.height())*0.36;
    for points in illustration(p){
        let projected:Vec<Pos2>=points.into_iter().map(|v|area.center()+v*factor).collect();
        if projected.len()>=2{painter.add(egui::Shape::line(projected,Stroke::new(theme::SELECTION_SAMPLE_STROKE,theme::STYLE_BLUE)));}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn preview_is_finite_and_bounded(){
        for primitive in Primitive::all_examples(){
            let lines=illustration(&primitive);
            assert!(!lines.is_empty(),"{}",primitive.key());
            assert!(lines.len()<1024,"{}",primitive.key());
            assert!(lines.iter().flatten().all(|v|v.x.is_finite()&&v.y.is_finite()),"{}",primitive.key());
        }
    }
}
