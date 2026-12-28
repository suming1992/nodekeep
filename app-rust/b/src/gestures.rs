use super::*;
use web_sys::{PointerEvent,TouchEvent};
type Res=Result<(),JsValue>;
#[derive(Default)]
pub(super) struct Gestures{
    pan:Option<Pan>,
    swipe:Option<Swipe>,
    suppress_until:f64,
    token:u32,
}
struct Pan{id:i32,x:i32,y:i32,top:i32,left:i32,active:bool}
struct Swipe{x:f64,y:f64,samples:Vec<(f64,f64)>,active:bool}
impl App{
    pub(super) fn install_gestures(&mut self)->Res{
        for kind in ["pointerdown","pointermove","pointerup","pointercancel","click","touchstart","touchmove","touchend","touchcancel","blur"]{
            self.listeners.push(Listener::capture(&self.window,kind,move|e|{
                APP.with(|slot|{
                    if let Some(app)=slot.borrow().as_ref()&&let Ok(mut a)=app.try_borrow_mut(){
                        if kind=="blur"{if e.target().is_some_and(|t|t.is_instance_of::<web_sys::Window>()){a.stop_gestures()}return}
                        if let Some(event)=e.dyn_ref::<TouchEvent>(){let _=a.swipe(event);}
                        else if a.route==Some(Route::Connections){let _=a.table_drag(&e);}
                    }
                })
            })?)
        }
        Ok(())
    }
    pub(super) fn stop_gestures(&mut self){
        self.gestures.pan=None;
        self.gestures.swipe=None;
        self.gestures.token+=1;
        let _=self.root.style().remove_property("translate");
        let _=self.root.remove_attribute("data-sliding");
        if let Some(el)=self.document.get_element_by_id("cn-scroll"){let _=el.remove_attribute("data-panning");}
    }
    fn table_drag(&mut self,e:&Event)->Res{
        let kind=e.type_();
        if kind=="click"{
            if monotonic_ms()<self.gestures.suppress_until
                &&let Some(t)=e.target().and_then(|v|v.dyn_into::<Element>().ok())&&t.closest("#cn-scroll")?.is_some(){
                e.prevent_default();e.stop_immediate_propagation();
            }
            return Ok(())
        }
        let Some(p)=e.dyn_ref::<PointerEvent>()else{return Ok(())};
        if p.pointer_type()!="mouse"{return Ok(())}
        if kind=="pointerdown"{
            self.gestures.suppress_until=0.;
            let Some(t)=p.target().and_then(|v|v.dyn_into::<Element>().ok())else{return Ok(())};
            if p.button()!=0||t.closest("#cn-list table")?.is_none()||t.closest("button,input,a,[data-resize],[data-op=close]")?.is_some(){return Ok(())}
            let area=element(&self.document,"cn-scroll")?;
            self.gestures.pan=Some(Pan{id:p.pointer_id(),x:p.client_x(),y:p.client_y(),top:area.scroll_top(),left:area.scroll_left(),active:false});
            return Ok(())
        }
        let Some(pan)=self.gestures.pan.as_mut().filter(|v|v.id==p.pointer_id())else{return Ok(())};
        let area=element(&self.document,"cn-scroll")?;
        let (x,y)=(p.client_x()-pan.x,p.client_y()-pan.y);
        if kind=="pointermove"&&p.buttons()&1==1{
            if !pan.active{
                if x*x+y*y<=16{return Ok(())}
                area.set_pointer_capture(pan.id)?;
                pan.active=true;
                area.set_attribute("data-panning","")?;
                if let Some(c)=self.page.as_ref().and_then(|p|p.connections.as_ref()){c.cancel_press()}
            }
            area.set_scroll_top(pan.top-y);area.set_scroll_left(pan.left-x);
            e.prevent_default();
        }else{
            if pan.active{self.gestures.suppress_until=monotonic_ms()+100.;area.remove_attribute("data-panning")?}
            self.gestures.pan=None;
        }
        Ok(())
    }
    fn swipe(&mut self,e:&TouchEvent)->Res{
        if e.type_()=="touchcancel"||e.touches().length()>1{self.stop_gestures();return Ok(())}
        let width=self.window.inner_width()?.as_f64().unwrap_or_default();
        if e.type_()=="touchstart"{
            if width>768.||self.route==Some(Route::Setup)||!self.flag("swipe-in-pages",true)
                ||self.document.query_selector("dialog[open],input:focus:not([type=checkbox]),textarea:focus,[contenteditable]:focus,.ui-menu:popover-open")?.is_some(){return Ok(())}
            let Some(mut t)=e.target().and_then(|v|v.dyn_into::<Element>().ok())else{return Ok(())};
            if t.closest("#page")?.is_none()||t.closest("input,textarea,select,canvas,[data-page-swipe-ignore],[data-select],[data-sort-handle],#px-folders,.px-bar,.px-dots,.px-delay,[data-op=close],[data-op=batch]")?.is_some(){return Ok(())}
            if self.window.get_selection()?.is_some_and(|s|!s.is_collapsed()){return Ok(())}
            while t.id()!="page"{
                if t.scroll_width()>t.client_width()+1&&self.window.get_computed_style(&t)?.is_some_and(|s|matches!(s.get_property_value("overflow-x").as_deref(),Ok("auto"|"scroll"))){return Ok(())}
                let Some(parent)=t.parent_element()else{return Ok(())};t=parent;
            }
            let Some(p)=e.touches().item(0)else{return Ok(())};
            let x=p.client_x() as f64;
            self.gestures.swipe=Some(Swipe{x,y:p.client_y() as f64,samples:vec![(monotonic_ms(),x)],active:false});
            return Ok(())
        }
        let Some(s)=self.gestures.swipe.as_mut()else{return Ok(())};
        let Some(p)=e.changed_touches().item(0)else{return Ok(())};
        let x=p.client_x() as f64;
        let dx=x-s.x;
        let dy=p.client_y() as f64-s.y;
        let now=monotonic_ms();
        let inside=self.route==Some(Route::Settings)&&self.document.get_element_by_id("st-section").is_some();
        if e.type_()=="touchmove"{
            if !s.active{
                if dx.abs().max(dy.abs())<=10.{return Ok(())}
                if dx.abs()<=1.2*dy.abs(){self.gestures.swipe=None;return Ok(())}
                s.active=true;
            }
            s.samples.retain(|v|now-v.0<=100.);
            s.samples.push((now,x));
            let offset=if inside&&dx<0.{dx/4.}else{dx};
            self.root.style().set_property("translate",&format!("{offset}px"))?;
            return Ok(())
        }
        let s=self.gestures.swipe.take().unwrap();
        if !s.active{return Ok(())}
        let fast=s.samples.iter().find(|v|now-v.0<=100.&&now>v.0)
            .is_some_and(|v|(x-v.1)*dx.signum()/(now-v.0)>=0.4);
        let change=(!inside||dx>0.)&&(dx.abs()>=width*0.35||fast);
        let direction=dx.signum();
        let animate=!crate::ui::reduced_motion();
        if animate{self.root.set_attribute("data-sliding","")?}
        self.root.style().set_property("translate",&format!("{}px",if change{direction*width}else{0.}))?;
        self.gestures.token+=1;
        let token=self.gestures.token;
        let finish=Closure::once_into_js(move||APP.with(|slot|{
            if let Some(app)=slot.borrow().as_ref()&&let Ok(mut a)=app.try_borrow_mut()&&a.gestures.token==token{
                a.stop_gestures();
                if change{let _=a.swipe_page(dx<0.,inside);}
            }
        }));
        self.window.set_timeout_with_callback_and_timeout_and_arguments_0(finish.unchecked_ref(),if animate{350}else{0})?;
        Ok(())
    }
    fn swipe_page(&mut self,forward:bool,inside:bool)->Res{
        if inside{
            let history=self.window.history()?;
            if history.state()?.as_string().as_deref()==Some("settings-list"){return history.back()}
            history.replace_state_with_url(&JsValue::NULL,"",Some("#/settings"))?;
            self.root.set_scroll_top(0);
            return self.render_settings()
        }
        let mut pages=vec![];
        for (route,_) in view::NAV{
            if route==Route::Overview&&!self.flag("split-overview-page",false){continue}
            pages.push((route,false));
            if route==Route::Connections&&self.flag("swipe-in-tabs",false){pages.push((route,true))}
        }
        let current=self.route.ok_or("route")?;
        let all=current==Route::Connections&&self.flag("swipe-in-tabs",false)&&self.session.borrow().connection_filters.all;
        let Some(i)=pages.iter().position(|v|*v==(current,all))else{return Ok(())};
        let (route,tab)=pages[(i+if forward{1}else{pages.len()-1})%pages.len()];
        if route==Route::Connections&&self.flag("swipe-in-tabs",false){
            if current==route{
                if let Some(el)=self.root.query_selector(if tab{"[data-op=all]"}else{"[data-op=active]"})?{
                    el.unchecked_ref::<HtmlElement>().click();
                    self.root.set_attribute("data-arrival",if forward{"next"}else{"prev"})?;
                    self.root.toggle_attribute("data-tab-slide")?;
                }
                return Ok(())
            }
            self.session.borrow_mut().connection_filters.all=tab;
        }
        self.root.set_attribute("data-swipe",if forward{"next"}else{"prev"})?;
        self.window.location().set_hash(route.path())
    }
}
