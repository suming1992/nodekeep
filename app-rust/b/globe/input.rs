use super::*;
use web_sys::{PointerEvent,WheelEvent,MutationObserver,MutationObserverInit,ResizeObserver,IntersectionObserver};
#[derive(Default)]
pub(super) struct Input{
    pub pin:bool,down:Option<(f64,f64)>,fingers:Vec<(i32,f64,f64)>,timer:i32,
    listeners:Vec<(EventTarget,&'static str,Function,bool)>,
    io:Option<IntersectionObserver>,ro:Option<ResizeObserver>,theme:Option<MutationObserver>,
}
impl Input{
    fn span(&self)->f64{
        match self.fingers.as_slice(){[(_,x,y),(_,u,v),..]=>(x-u).hypot(y-v),_=>0.}
    }
    pub fn disconnect(&mut self,w:&Window){
        w.clear_timeout_with_handle(self.timer);
        for (target,name,f,capture) in self.listeners.drain(..){
            let _=target.remove_event_listener_with_callback_and_bool(name,&f,capture);
        }
        if let Some(io)=self.io.take(){io.disconnect()}
        if let Some(ro)=self.ro.take(){ro.disconnect()}
        if let Some(m)=self.theme.take(){m.disconnect()}
    }
}
pub(super) fn install(rc:&Handle)->R{
    let callback=|f:fn(&mut View,J)|->Function{
        let weak=Rc::downgrade(rc);
        Closure::<dyn FnMut(J)>::new(move|arg|{
            if let Some(rc)=weak.upgrade()&&let Ok(mut v)=rc.try_borrow_mut(){f(&mut v,arg)}
        }).into_js_value().unchecked_into()
    };
    let mut v=rc.borrow_mut();
    for name in ["pointerdown","pointermove","pointerleave","pointerup","wheel","pointercancel","lostpointercapture","scroll","visibilitychange"]{
        let doc=matches!(name,"scroll"|"visibilitychange");
        let target:EventTarget=if doc{v.doc.clone().into()}else{v.overlay.clone().into()};
        let f=callback(|v,e|v.event(e.unchecked_into()));
        target.add_event_listener_with_callback_and_bool(name,&f,doc)?;
        v.input.listeners.push((target,name,f,doc));
    }
    let io=IntersectionObserver::new(&callback(|v,e|{
        v.visible=get(&get(&e,"0"),"isIntersecting").is_truthy();v.old=0.;v.request()
    }))?;
    io.observe(&v.root);v.input.io=Some(io);
    let ro=ResizeObserver::new(&callback(|v,_|v.resize()))?;
    ro.observe(&v.root);v.input.ro=Some(ro);
    let theme=MutationObserver::new(&callback(|v,_|v.request()))?;
    let opts=MutationObserverInit::new();opts.set_attributes(true);
    opts.set_attribute_filter(&Array::of2(&"data-theme".into(),&"style".into()));
    theme.observe_with_options(&v.doc.document_element().ok_or(J::NULL)?.into(),&opts)?;
    v.input.theme=Some(theme);
    Ok(())
}
impl View{
    pub(super) fn zoom(&mut self,delta:f64){
        if self.mix!=self.flat as u8 as f64{return}
        if self.flat{self.map=zoom(self.map,delta,self.base)}else{self.dist=zoom(self.dist,delta,0.)}
        self.request()
    }
    fn event(&mut self,e:Event){
        let kind=e.type_();
        match kind.as_str(){
            "visibilitychange"=>{self.old=0.;self.request();return}
            "scroll"=>{self.input.pin=false;self.tip.set_hidden(true);return}
            "wheel"=>{
                e.prevent_default();let e=e.unchecked_into::<WheelEvent>();
                self.win.clear_timeout_with_handle(self.input.timer);
                if e.ctrl_key()||e.meta_key()||self.root.parent_element().is_some_and(|p|p.has_attribute("data-full")){
                    let _=self.root.remove_attribute("data-hint");
                    self.zoom(e.delta_y()*if e.ctrl_key()&&e.delta_y().abs()<20.{10.}else{1.})
                }else{
                    let root=self.root.clone();let _=root.set_attribute("data-hint","");
                    let f=Closure::<dyn FnMut()>::new(move||{let _=root.remove_attribute("data-hint");}).into_js_value();
                    self.input.timer=self.win.set_timeout_with_callback_and_timeout_and_arguments_0(f.unchecked_ref(),1200).unwrap_or_default();
                }
                return
            }
            _=>()
        }
        let e=e.unchecked_into::<PointerEvent>();
        let id=e.pointer_id();let x=number(&e,"clientX");let y=number(&e,"clientY");
        match kind.as_str(){
            "pointerdown"=>{
                self.input.down=Some((x,y));let _=self.overlay.set_pointer_capture(id);
                self.input.fingers.push((id,x,y))
            }
            "pointermove"=>{
                if !self.input.pin&&self.input.fingers.is_empty(){let _=self.details(&e);}
                if self.mix!=self.flat as u8 as f64{return}
                let prev=self.input.span();
                let Some(last)=self.input.fingers.iter_mut().find(|p|p.0==id)else{return};
                let dx=x-last.1;let dy=y-last.2;*last=(id,x,y);
                let next=self.input.span();
                if prev>0.&&next>0.{self.zoom(js_sys::Math::log(prev/next)*2600.)}
                if self.flat{self.tx+=dx*0.498656*self.map/self.h;self.ty-=dy*0.498656*self.map/self.h}
                else{
                    self.target[0]+=dx*2.*PI*0.55/self.h;
                    self.target[1]=(self.target[1]+dy*2.*PI*0.55/self.h).clamp(-PI/2.,PI/2.);
                }
                self.request()
            }
            "pointerleave"=>if !self.input.pin{self.tip.set_hidden(true)},
            _=>{
                if kind=="pointerup"&&self.input.down.is_some_and(|(u,v)|(x-u).hypot(y-v)<5.){
                    let _=self.details(&e);self.input.pin=!self.tip.hidden()
                }
                self.input.fingers.retain(|p|p.0!=id);
            }
        }
    }
    fn details(&self,e:&PointerEvent)->R{
        let t=|en,zh|if self.zh{zh}else{en};
        let r=&self.routes;
        let hit=r.dots.chunks_exact(5).position(|p|r.hits&&p[2]>0.&&(number(e,"offsetX")-p[0]).hypot(number(e,"offsetY")-p[1])<=p[2].max(6.));
        css(&self.overlay,"cursor",if hit.is_some(){"pointer"}else{""});
        self.tip.set_hidden(hit.is_none());
        let Some(i)=hit else{return Ok(())};
        let pt=r.points.get(i as u32);
        let add=|parent:&El,k:&str,s:&str|->R<El>{
            let el=self.doc.create_element(k)?.dyn_into::<El>()?;
            el.set_text_content(Some(s));parent.append_child(&el)?;Ok(el)
        };
        self.tip.set_text_content(None);
        let title=[text(&pt,"city"),text(&pt,"country")].into_iter().filter(|s|!s.is_empty()).collect::<Vec<_>>().join(", ");
        add(&self.tip,"strong",if title.is_empty(){t("Unknown","未知")}else{&title})?;
        let role=if i>0{t("Destination","目的地")}else{t("Local device","本机")};
        add(&self.tip,"p",&format!("{}{role}\n{}{}",t("Role: ","角色: "),t("Connection count: ","连接数: "),number(&pt,"count")))?;
        if i>0&&let Ok(hosts)=get(&pt,"hosts").dyn_into::<Array>()&&hosts.length()>0{
            let list=add(&self.tip,"div","")?;
            add(&list,"small",t("Top 5 hosts by download","下载量 Top 5 Host"))?;
            for row in hosts.iter(){
                let line=add(&list,"div","")?;
                add(&line,"code",&text(&row,"0"))?;
                let mut n=number(&row,"1");let mut unit=0;
                while n>=1000.&&unit<6{n/=1000.;unit+=1}
                let value=js_sys::Number::from(n).to_precision(3).ok().and_then(|s|String::from(s).parse::<f64>().ok()).unwrap_or(n);
                add(&line,"small",&format!("{} {}",value,["B","kB","MB","GB","TB","PB","EB"][unit]))?;
            }
        }
        if get(&self.tip,"showPopover").is_function(){
            Reflect::set(&self.tip,&"popover".into(),&"manual".into())?;
            if !self.tip.matches(":popover-open").unwrap_or(false){let _=call(&self.tip,"showPopover",&[]);}
        }
        let place=|x:f64,n:i32,w:f64|8f64.max((w-n as f64-8.).min(if x+n as f64+20.>w{x-n as f64-12.}else{x+12.}));
        css(&self.tip,"left",&format!("{}px",place(number(e,"clientX"),self.tip.offset_width(),number(&self.win,"innerWidth"))));
        css(&self.tip,"top",&format!("{}px",place(number(e,"clientY"),self.tip.offset_height(),number(&self.win,"innerHeight"))));
        Ok(())
    }
}
