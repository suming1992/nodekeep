use super::*;
impl View{
    pub(super) fn paint(&mut self,az:f64,tilt:f64,d:f64,stars:bool,dark:bool,now:f64,phase:f64,font:String)->R{
        let ctx=&self.ctx;
        let r=&mut self.routes;
        let n=r.points.length() as usize;
        if r.font!=font||r.rows.len()!=n*6{
            ctx.set_font(&format!("600 10px {font}"));r.font=font;
            r.rows.clear();r.cities.clear();
            for p in r.points.iter(){
                let city=text(&p,"city");
                let width=if city.is_empty(){0.}else{ctx.measure_text(&city)?.width()};
                r.cities.push(city);
                r.rows.extend([number(&p,"lng"),number(&p,"lat"),width,number(&p,"up"),number(&p,"down"),get(&p,"direct").is_truthy() as u8 as f64]);
            }
            r.dots.resize(n*5,0.);r.commands.resize(n*batch::COMMANDS,0.);
        }
        let count=batch::routes(&r.rows,&mut r.dots,&mut r.commands,self.home,self.lat,self.flat,az,tilt,d,self.w,self.h,self.tx,self.ty,self.base,phase);
        r.hits=true;
        let colors=r.colors[stars as usize*2+dark as usize].get_or_insert_with(||colors::palette(stars,dark).into_iter()
            .map(|[r,g,b,a]|format!("rgba({r},{g},{b},{a})")).collect());
        let key=[self.home,self.lat,az,tilt,d,self.w,self.h,self.tx,self.ty,self.base];
        let paths=if self.flat&&let Some(mut paths)=r.flat_paths.take(key){
            for c in r.commands[..count].chunks_exact(3){
                let index=c[0].abs() as usize-1;
                if index!=12&&index!=25{continue}
                let slot=&mut paths[index];
                if slot.is_none(){*slot=Some(Path2d::new()?)}
                let path=slot.as_ref().unwrap();
                if c[0]<0.{path.move_to(c[1],c[2])}else{path.line_to(c[1],c[2])}
            }
            paths
        }else{
            let mut paths:[Option<Path2d>;26]=std::array::from_fn(|_|None);
            for c in r.commands[..count].chunks_exact(3){
                let slot=&mut paths[c[0].abs() as usize-1];
                if slot.is_none(){*slot=Some(Path2d::new()?)}
                let path=slot.as_ref().unwrap();
                if c[0]<0.{path.move_to(c[1],c[2])}else{path.line_to(c[1],c[2])}
            }
            paths
        };
        ctx.set_line_join("round");
        let strokes=|lit:bool,w:f64,opacity:f64,add:bool,offset:usize|->R{
            ctx.set_global_composite_operation(if add{"lighter"}else{"source-over"})?;
            ctx.set_global_alpha(opacity);ctx.set_line_width(w);
            ctx.set_line_cap(if lit{"round"}else if add{"butt"}else{"square"});
            for (i,path) in paths.iter().enumerate(){
                if (i%13==12)==lit&&let Some(p)=path{
                    ctx.set_stroke_style_str(&colors[offset+i]);ctx.stroke_with_path(p);
                }
            }
            Ok(())
        };
        if stars{strokes(false,5.5,1.,true,26)?}
        strokes(false,if stars{1.05}else{1.45},0.96,false,0)?;
        if stars{strokes(true,9.,1.,true,26)?}
        strokes(true,2.6,0.96,stars,0)?;
        if self.flat{r.flat_paths.save(key,paths)}
        ctx.set_global_composite_operation("source-over")?;ctx.set_global_alpha(1.);
        let mut used=0;
        let children=self.names.children();
        for (i,dot) in r.dots.chunks_exact(5).enumerate(){
            let (x,y,size)=(dot[0],dot[1],dot[2]);
            if size==0.{continue}
            let kind=if r.rows[i*6+5]!=0.{2}else{usize::from(i!=0)};
            ctx.set_fill_style_str(&colors[52+kind]);ctx.begin_path();ctx.arc(x,y,size,0.,2.*PI)?;ctx.fill();
            if stars{
                let color=if i==0{0}else{kind};
                let halo=&mut r.halos[color];
                if halo.is_none(){
                    let image=self.doc.create_element("canvas")?.dyn_into::<Canvas>()?;
                    image.set_width(128);image.set_height(128);
                    let c=context(&image)?;let g=c.create_radial_gradient(64.,64.,0.,64.,64.,64.)?;
                    for j in 0..=10{g.add_color_stop(j as f32/10.,&colors[55+color*11+j])?}
                    c.set_fill_style_canvas_gradient(&g);c.fill_rect(0.,0.,128.,128.);*halo=Some(image)
                }
                let radius=size*3.4;
                ctx.set_global_alpha(0.82+0.18*sin(0.0021*now));ctx.set_global_composite_operation("lighter")?;
                ctx.draw_image_with_html_canvas_element_and_dw_and_dh(halo.as_ref().unwrap(),x-radius,y-radius,2.*radius,2.*radius)?;
                ctx.set_global_composite_operation("source-over")?;ctx.set_global_alpha(1.);
            }
            if self.labels&&dot[3].is_finite(){
                let label=if let Some(el)=children.item(used){el}else{
                    let el=self.doc.create_element("span")?;self.names.append_child(&el)?;el
                }.dyn_into::<El>()?;
                if label.text_content().as_ref()!=Some(&r.cities[i]){label.set_text_content(Some(&r.cities[i]))}
                css(&label,"transform",&format!("translate({}px,{}px)",dot[3],dot[4]));used+=1;
            }
        }
        while let Some(child)=children.item(used){child.remove()}
        Ok(())
    }
}
