use super::*;
use js_sys::{Array, Date, Function, Object, Promise, Reflect};
use wasm_bindgen::{prelude::*,JsCast};
use wasm_bindgen_futures::{JsFuture,future_to_promise};
use web_sys::{CanvasRenderingContext2d as Ctx,HtmlCanvasElement as Canvas,HtmlElement as El,
    WebGl2RenderingContext as Gl, WebGlUniformLocation as Location,WebGlTexture,
    Event, EventTarget, ImageBitmap, Path2d, Window, Document};
use std::{cell::RefCell,rc::Rc};
#[path="paint.rs"] mod paint;
#[path="input.rs"] mod input;
type J=JsValue;
type R<T=()>=Result<T,J>;
type Handle=Rc<RefCell<View>>;
fn get(o:&J,k:&str)->J{Reflect::get(o,&k.into()).unwrap_or_default()}
fn call(o:&J,k:&str,args:&[J])->R<J>{get(o,k).dyn_into::<Function>()?.apply(o,&args.iter().collect::<Array>())}
fn number(o:&J,k:&str)->f64{get(o,k).as_f64().unwrap_or_default()}
fn text(o:&J,k:&str)->String{get(o,k).as_string().unwrap_or_default()}
fn query<T:JsCast>(el:&El,q:&str)->R<T>{Ok(el.query_selector(q)?.ok_or(J::NULL)?.dyn_into().map_err(|_|J::NULL)?)}
fn context(c:&Canvas)->R<Ctx>{Ok(c.get_context("2d")?.ok_or(J::NULL)?.dyn_into()?)}
fn css(el:&El,key:&str,value:&str){let _=el.style().set_property(key,value);}
struct Gpu{
    gl:Gl,u:Vec<Option<Location>>,textures:Vec<WebGlTexture>,sharp:Option<Object>,
}
impl Gpu{
    fn new(canvas:&Canvas)->R<Self>{
        let opts=Object::new();
        for k in ["alpha","antialias"]{Reflect::set(&opts,&k.into(),&J::TRUE)?;}
        let gl=canvas.get_context_with_context_options("webgl2",&opts)?.ok_or_else(||js_sys::Error::new("WebGL"))?.dyn_into::<Gl>()?;
        let p=gl.create_program().ok_or(J::NULL)?;
        for (kind,src) in [(Gl::VERTEX_SHADER,include_str!("earth.vert")),(Gl::FRAGMENT_SHADER,include_str!("earth.frag"))]{
            let s=gl.create_shader(kind).ok_or(J::NULL)?;
            gl.shader_source(&s,src);gl.compile_shader(&s);
            if !gl.get_shader_parameter(&s,Gl::COMPILE_STATUS).is_truthy(){return Err(J::NULL)}
            gl.attach_shader(&p,&s);gl.delete_shader(Some(&s));
        }
        gl.link_program(&p);
        if !gl.get_program_parameter(&p,Gl::LINK_STATUS).is_truthy(){return Err(J::NULL)}
        gl.use_program(Some(&p));
        let u=["scene","camera","pan","radius","dark","sun","space"].map(|k|gl.get_uniform_location(&p,k)).to_vec();
        let sharp=gl.get_extension("EXT_texture_filter_anisotropic")?;
        let mut gpu=Self{gl,u,textures:vec![],sharp};
        for (i,k) in ["outline","surface","dayMap","nightMap"].iter().enumerate(){
            gpu.gl.uniform1i(gpu.gl.get_uniform_location(&p,k).as_ref(),i as i32);
            gpu.textures.push(gpu.gl.create_texture().ok_or(J::NULL)?);
            gpu.texture(i,None)?;
        }
        Ok(gpu)
    }
    fn texture(&self,i:usize,image:Option<&ImageBitmap>)->R{
        let gl=&self.gl;let target=Gl::TEXTURE_2D;
        gl.active_texture(Gl::TEXTURE0+i as u32);gl.bind_texture(target,Some(&self.textures[i]));
        gl.tex_parameteri(target,Gl::TEXTURE_WRAP_T,Gl::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(target,Gl::TEXTURE_MIN_FILTER,Gl::LINEAR_MIPMAP_LINEAR as i32);
        if let Some(ext)=&self.sharp{gl.tex_parameteri(target,number(ext,"TEXTURE_MAX_ANISOTROPY_EXT") as u32,8)}
        if let Some(img)=image{
            gl.tex_image_2d_with_u32_and_u32_and_image_bitmap(target,0,Gl::RGBA as i32,Gl::RGBA,Gl::UNSIGNED_BYTE,img)?;
        }else{
            gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(target,0,Gl::R8 as i32,1,1,0,Gl::RED,Gl::UNSIGNED_BYTE,Some(&[0]))?;
        }
        gl.generate_mipmap(target);Ok(())
    }
    fn paint(&self,v:&View,az:f64,tilt:f64,d:f64,k:f64,stars:bool,dark:bool){
        let g=&self.gl;let u=|i:usize|self.u[i].as_ref();
        g.clear(Gl::COLOR_BUFFER_BIT|Gl::DEPTH_BUFFER_BIT);
        g.uniform4f(u(1),az as _,tilt as _,d as _,k as _);
        g.uniform2f(u(2),v.tx as _,v.ty as _);
        g.uniform1i(u(4),dark as _);g.uniform1i(u(6),stars as _);
        if stars{
            let now=Date::new_0();
            let day=(now.get_time()-(Date::utc(now.get_utc_full_year() as f64,0.)-86400000.))/86400000.;
            let [x,y,z]=batch::sun(day,(now.get_utc_hours()*60+now.get_utc_minutes()) as f64,v.home,az,tilt);
            g.uniform3f(u(5),x as _,y as _,z as _);
        }
        g.enable(Gl::DEPTH_TEST);g.enable(Gl::CULL_FACE);g.cull_face(Gl::BACK);
        g.uniform1f(u(3),1.);
        let draw=||g.draw_arrays(Gl::TRIANGLES,0,384*192*6);
        for &side in if k==1.{&[0.,-1.,1.][..]}else{&[0.][..]}{
            g.uniform4f(u(0),(v.w/v.h) as _,v.home as _,0.,side);draw()
        }
        if stars{
            g.cull_face(Gl::FRONT);g.enable(Gl::BLEND);g.blend_func(Gl::ONE,Gl::ONE_MINUS_SRC_ALPHA);
            g.uniform1f(u(3),1.045);draw();g.disable(Gl::BLEND);
        }
    }
}
#[derive(Default)]
struct Routes{
    flat_paths:batch::FlatPaths<Path2d>,
    points:Array,rows:Vec<f64>,cities:Vec<String>,dots:Vec<f64>,commands:Vec<f64>,
    font:String,colors:[Option<Vec<String>>;4],halos:[Option<Canvas>;3],hits:bool,
}
struct View{
    win:Window,doc:Document,root:El,canvas:Canvas,overlay:Canvas,ctx:Ctx,gpu:Gpu,names:El,tip:El,
    raf:i32,frame:Function,visible:bool,dead:bool,reduced:Option<web_sys::MediaQueryList>,
    w:f64,h:f64,base:f64,map:f64,dist:f64,tx:f64,ty:f64,yaw:f64,pitch:f64,target:[f64;2],
    old:f64,updated:f64,home:f64,lat:f64,have_home:bool,rotation:f64,mix:f64,
    flat:bool,space:bool,rotate:bool,labels:bool,sky:String,routes:Routes,input:input::Input,zh:bool,
}
impl View{
    fn request(&mut self){
        if self.raf==0&&!self.dead&&self.visible&&!self.doc.hidden(){
            self.raf=self.win.request_animation_frame(&self.frame).unwrap_or_default();
        }
    }
    fn resize(&mut self){
        if self.flat{self.routes.flat_paths.clear()}
        let (w,h)=(self.root.client_width() as f64,self.root.client_height() as f64);
        if w==0.||h==0.{return}
        let scale=self.win.device_pixel_ratio().min(2.);
        self.w=w;self.h=h;
        for c in [&self.canvas,&self.overlay]{c.set_width((w*scale).round() as u32);c.set_height((h*scale).round() as u32)}
        let _=self.ctx.set_transform(scale,0.,0.,scale,0.,0.);
        self.gpu.gl.viewport(0,0,self.canvas.width() as _,self.canvas.height() as _);
        let base=distance(w,h);
        self.map=base*if self.base!=0.{self.map/self.base}else{1./1.2};self.base=base;
        self.request()
    }
    fn draw(&mut self,now:f64)->R{
        self.raf=0;
        if self.w==0.||self.dead||!self.visible||self.doc.hidden()||!self.root.is_connected(){return Ok(())}
        let dt=if self.old!=0.{((now-self.old)/1000.).min(0.05)}else{0.};self.old=now;
        let reduced=self.reduced.as_ref().is_some_and(|m|m.matches());
        if self.rotate&&!self.flat&&!reduced{self.rotation=step(self.rotation,dt)}
        let goal=self.flat as u8 as f64;let delta=goal-self.mix;
        self.mix+=delta.signum()*delta.abs().min(if reduced{1.}else{dt/0.8});
        let k=ease(self.mix);
        let drag=(self.target[0]-self.yaw).abs()+(self.target[1]-self.pitch).abs()>0.00001;
        let rate=if drag&&!reduced{0.05}else{1.};
        self.yaw+=(self.target[0]-self.yaw)*rate;self.pitch+=(self.target[1]-self.pitch)*rate;
        let az=(self.yaw+self.rotation)*(1.-k);let tilt=self.pitch*(1.-k);let d=self.dist*(1.-k)+self.map*k;
        let style=self.win.get_computed_style(&self.root)?.ok_or(J::NULL)?;
        let dark=style.get_property_value("color-scheme")?=="dark";
        let stars=self.space&&!self.sky.is_empty()&&k==0.&&!self.flat;
        self.root.toggle_attribute_with_force("data-sky",stars)?;
        let canvas=&self.canvas;
        if stars{
            let f=self.h/0.498656;
            css(canvas,"background",&format!("linear-gradient(#f8f8f8,#f8f8f8),url({})",self.sky));
            css(canvas,"background-size",&format!("{}px {}px",2.*PI*f,PI*f));
            css(canvas,"background-position",&format!("{}px {}px",self.w/2.+self.yaw*f,self.h/2.-(PI/2.+self.pitch)*f));
        }else{css(canvas,"background","")}
        css(canvas,"background-blend-mode","color-burn,normal");
        self.gpu.paint(self,az,tilt,d,k,stars,dark);
        self.ctx.clear_rect(0.,0.,self.w,self.h);
        let phase=(now-self.updated)/850.;
        let n=self.routes.points.length();
        let hidden=(k>0.&&k<1.)||n<2;
        self.names.set_hidden(hidden);
        if hidden{self.routes.hits=false;self.tip.set_hidden(true);self.input.pin=false}
        else{self.paint(az,tilt,d,stars,dark,now,if reduced{-1.}else{phase},style.get_property_value("font-family")?)?}
        if drag||self.mix!=goal||!reduced&&(self.rotate&&!self.flat||stars||n>0&&phase<1.){self.request()}
        Ok(())
    }
}

#[wasm_bindgen]
pub struct Renderer(Handle);
#[wasm_bindgen]
pub fn mount(root:El)->R<Renderer>{
    let win=web_sys::window().ok_or(J::NULL)?;
    let doc=root.owner_document().ok_or(J::NULL)?;
    let canvas=query::<Canvas>(&root,".earth-gl")?;
    let overlay=query::<Canvas>(&root,".earth-overlay")?;
    let ctx=context(&overlay)?;
    let gpu=Gpu::new(&canvas)?;
    let names=doc.create_element("div")?.dyn_into::<El>()?;
    names.set_class_name("earth-names");
    let tip=query(&root,"#earth-tip")?;
    let flat=root.get_attribute("data-map").as_deref()==Some("2d");
    let zh=doc.document_element().is_some_and(|e|text(&e,"lang").starts_with("zh"));
    if let Ok(wheel)=query::<El>(&root,".earth-wheel"){
        let key=if text(&win.navigator(),"platform").contains("Mac"){"⌘"}else{"Ctrl"};
        wheel.set_text_content(Some(&if zh{format!("按住 {key} 并滚动以缩放地图")}else{format!("Hold {key} and scroll to zoom the map")}));
    }
    let reduced=win.match_media("(prefers-reduced-motion:reduce)").ok().flatten();
    let view=Rc::new_cyclic(|weak:&std::rc::Weak<RefCell<View>>|{
        let weak=weak.clone();
        let frame=Closure::<dyn FnMut(f64)>::new(move|now|{
            if let Some(v)=weak.upgrade()&&let Ok(mut v)=v.try_borrow_mut(){let _=v.draw(now);}
        }).into_js_value().unchecked_into();
        RefCell::new(View{win,doc,root,canvas,overlay,ctx,gpu,names,tip,zh,reduced,frame,visible:false,dead:false,raf:0,
            w:0.,h:0.,base:0.,map:0.,dist:5.1315,tx:0.,ty:0.,yaw:0.713,pitch:0.307,target:[0.713,0.307],
            old:0.,updated:0.,home:0.,lat:0.,have_home:false,rotation:0.,mix:flat as u8 as f64,
            flat,space:false,rotate:false,labels:true,sky:String::new(),routes:Routes::default(),input:Default::default()})
    });
    input::install(&view)?;
    {let mut v=view.borrow_mut();v.overlay.after_with_node_1(&v.names)?;v.resize()}
    Ok(Renderer(view))
}
fn blob(data:J,mime:&str)->R<web_sys::Blob>{
    let opts=web_sys::BlobPropertyBag::new();opts.set_type(mime);
    web_sys::Blob::new_with_buffer_source_sequence_and_options(&Array::of1(&data),&opts)
}
fn image(data:J)->R<Promise>{
    let win=web_sys::window().ok_or(J::NULL)?;
    call(&win,"createImageBitmap",&[blob(data,"image/webp")?.into()])?.dyn_into()
}
#[wasm_bindgen]
impl Renderer{
    pub fn update(&self,data:J){
        let mut v=self.0.borrow_mut();
        let flat=get(&data,"flat").is_truthy();
        if v.flat!=flat{v.routes.flat_paths.clear()}
        v.flat=flat;v.space=get(&data,"space").is_truthy();
        v.rotate=get(&data,"rotate").is_truthy();v.labels=get(&data,"labels").is_truthy();
        if let Ok(points)=get(&data,"points").dyn_into::<Array>(){
            // Even a same-length update may change endpoints or direct grouping.
            if v.flat{v.routes.flat_paths.clear()}
            v.updated=v.win.performance().map_or_else(Date::now,|p|p.now());
            if points.length()>0{
                let pt=points.get(0);
                let lng=number(&pt,"lng")*(PI/180.);let lat=number(&pt,"lat")*(PI/180.);
                if !v.have_home||lng!=v.home||lat!=v.lat{
                    v.home=lng;v.lat=lat;v.have_home=true;v.rotation=0.;v.yaw=0.;
                    v.pitch=lat.clamp(-PI/12.,PI/12.);v.target=[0.,v.pitch];
                }
            }
            v.routes.points=points;v.routes.rows.clear();v.routes.hits=false;
        }
        v.request()
    }
    pub fn mask(&self,data:J)->Promise{
        let weak=Rc::downgrade(&self.0);
        future_to_promise(async move{
            let img=JsFuture::from(image(data)?).await?.dyn_into::<ImageBitmap>()?;
            if let Some(v)=weak.upgrade(){
                let mut v=v.borrow_mut();let result=v.gpu.texture(0,Some(&img));img.close();result?;v.request()
            }else{img.close()}
            Ok(J::UNDEFINED)
        })
    }
    pub fn sky(&self,data:Array)->Promise{
        let weak=Rc::downgrade(&self.0);
        future_to_promise(async move{
            let images=Array::new();
            for i in 0..3{images.push(&image(data.get(i))?.into());}
            let loaded=JsFuture::from(Promise::all(&images)).await?.dyn_into::<Array>()?;
            let mut result=Ok(());
            for (i,img) in loaded.iter().enumerate(){
                let img=img.dyn_into::<ImageBitmap>()?;
                if let Some(v)=weak.upgrade()&&result.is_ok(){result=v.borrow().gpu.texture(i+1,Some(&img))}
                img.close()
            }
            result?;
            if let Some(v)=weak.upgrade(){
                let mut v=v.borrow_mut();
                let url=web_sys::Url::create_object_url_with_blob(&blob(data.get(3),"image/jpeg")?)?;
                if !v.sky.is_empty(){let _=web_sys::Url::revoke_object_url(&v.sky);}
                v.sky=url;v.request()
            }
            Ok(J::UNDEFINED)
        })
    }
    pub fn zoom(&self,delta:f64){self.0.borrow_mut().zoom(delta)}
    pub fn close(self){drop(self)}
}
impl Drop for View{
    fn drop(&mut self){
        self.dead=true;self.input.disconnect(&self.win);
        let _=self.win.cancel_animation_frame(self.raf);
        if !self.sky.is_empty(){let _=web_sys::Url::revoke_object_url(&self.sky);}
        if let Ok(Some(ext))=self.gpu.gl.get_extension("WEBGL_lose_context"){let _=call(&ext,"loseContext",&[]);}
    }
}
