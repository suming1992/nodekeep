use std::{cell::{Cell,RefCell},collections::HashMap,rc::Rc};
use crate::{browser::Listener,connection_fields::{escape as esc,bytes},controls::{self,Controls,Action},session::{Phase,Session},settings::Language,proxies::{self,Snapshot,Test,setting},wire::Group,icons,ui,color_icon::icon,logs::words};
use web_sys::{Document,Element,Event,HtmlInputElement,HtmlSelectElement,HtmlDialogElement,HtmlElement};
use wasm_bindgen::{JsCast,JsValue};
use wasm_bindgen_futures::spawn_local;
type Result<T=()>=std::result::Result<T,JsValue>;
type Map<T>=HashMap<String,T>;
thread_local!{
    static NAMES:js_sys::Function=js_sys::Intl::Collator::new(&js_sys::Array::new(),&js_sys::Object::new()).compare();
    static SEARCH:RefCell<String>=RefCell::default();
}
fn read(k:&str,d:&str)->String{setting(k).unwrap_or_else(||d.into())}
fn flag(k:&str,d:bool)->bool{setting(k).map_or(d,|s|s=="true")}
fn save(k:&str,v:&str){
    if let Ok(Some(storage))=web_sys::window().unwrap().local_storage(){let _=crate::migration::write(&storage,&format!("nodekeep-rust-b/proxies-v1/{k}"),v);}
}
fn store<T:serde::Serialize>(k:&str,v:&T){if let Ok(s)=serde_json::to_string(v){save(k,&s)}}
fn saved<T:serde::de::DeserializeOwned+Default>(k:&str)->T{
    setting(k).and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn number(k:&str,d:u32)->u32{setting(k).and_then(|v|v.parse().ok()).unwrap_or(d)}
fn input(el:&Element)->&HtmlInputElement{el.unchecked_ref()}
fn attr(el:&Element,k:&str)->String{el.get_attribute(k).unwrap_or_default()}
fn btn(op:&str,label:&str,svg:&str)->String{format!(r#"<button data-p="{op}" aria-label="{label}">{svg}</button>"#)}
fn small()->bool{web_sys::window().unwrap().inner_width().unwrap().as_f64().unwrap_or(1024.)<=768.}
fn open(id:&str,title:&str,body:&str)->String{
    format!(r#"<dialog class="ui-dialog" id="{id}" aria-labelledby="{id}-title"><div class="dialog-head"><strong id="{id}-title">{title}</strong><button data-close-dialog aria-label="Close / 关闭">{}</button></div><div class="dialog-body">{body}</div></dialog>"#,icons::X_MARK)
}
struct Options {
    expanded:Map<bool>,hidden:Map<bool>,filters:Map<String>,two:bool,manage:bool,compact:bool,
    global:bool,hide:bool,final_node:bool,truncate:bool,sort:String,preview:String,min:u32,
    low:i32,medium:i32,size:u32,gap:u32,
}
impl Options {
    fn load()->Self{
        let compact=read("proxy-card-size","large")=="small";
        let mut filters:Map<String>=saved("cache/proxy-group-filter-map");
        filters.retain(|_,value|!value.trim().is_empty());
        Self{expanded:saved("cache/collapse-group-map"),hidden:saved("hidden-group-map"),filters,
            two:flag("two-columns",true),manage:flag("manage-hidden-group-mode",false),compact,
            global:read("proxy-search-mode","group")=="global",hide:flag("hide-unavailable-proxies",false),
            final_node:flag("show-selected-for-now-node",false),truncate:flag("truncate-proxy-name",true),
            sort:read("proxy-sort-type","defaultsort"),preview:read("proxy-preview-type","auto"),
            min:number("min-proxy-card-width",if compact{130}else{145}).clamp(80,1000),
            low:number("low-latency",400) as i32,medium:number("medium-latency",800) as i32,
            size:number("proxy-group-icon-size",24),gap:number("proxy-group-icon-margin",6)}
    }
    fn tone(&self,d:i32)->usize{if d<=0{3}else if d<self.low{0}else if d<self.medium{1}else{2}}
    fn nodes<'a>(&self,g:&'a Group,map:&Snapshot,query:&str)->Vec<&'a str>{
        let mut tests=words(self.filters.get(&g.tag).map(String::as_str).unwrap_or(""),"i");
        if self.global{tests.extend(words(query,"i"));}
        let group=|n:&str|map.group(n).is_some() || map.items.get(n).is_some_and(|i|matches!(i.kind.to_ascii_lowercase().as_str(),"direct"|"reject"|"rejectdrop"|"block"|"compatible"|"pass"|"passrule"|"rematch"|"dns"|"relay"|"selector"|"fallback"|"urltest"|"loadbalance"));
        let mut nodes:Vec<_>=g.items.iter().map(|i|i.tag.as_str()).filter(|n|(!self.hide || group(n)||map.delay(n)>0)&&tests.iter().all(|r|r.test(n))).collect();
        if self.sort!="defaultsort" {
            let latency=|n:&str|match map.delay(n){0=>i32::MAX,d=>d};
            nodes.sort_by(|a,b|{
                if group(a)||group(b){return group(b).cmp(&group(a))}
                let order=if self.sort.starts_with("latency"){latency(a).cmp(&latency(b))}
                    else{NAMES.with(|compare|compare.call2(&JsValue::UNDEFINED,&(*a).into(),&(*b).into())
                        .ok().and_then(|v|v.as_f64()).and_then(|v|v.partial_cmp(&0.)).unwrap_or_else(||a.cmp(b)))};
                if self.sort.ends_with("desc"){order.reverse()}else{order}
            });
        }
        nodes
    }
}
#[path="proxy_folders.rs"] mod folders;
pub struct Page{
    folders:RefCell<folders::Folders>,drag:RefCell<Option<controls::SortDrag>>,
    root:Element,session:Rc<RefCell<Session>>,lang:Language,controls:RefCell<Controls>,cfg:RefCell<Options>,
    listeners:RefCell<Vec<Listener>>,seen:Cell<Option<(u64,u64,u64,Phase,i32,i32)>>,held:RefCell<Option<ui::Press>>,painting:Cell<bool>,
    query:RefCell<String>,shown:RefCell<Vec<String>>,chain:RefCell<(String,String)>,mobile:RefCell<String>,
    wheel:RefCell<Option<(Element,Listener)>>,panel:bool,scroll:RefCell<Map<i32>>,restore:Cell<bool>,
}
impl Page {
    fn find(&self,selector:&str)->Result<Element>{self.root.query_selector(selector)?.ok_or_else(||selector.into())}
    pub fn mount(doc:&Document,session:Rc<RefCell<Session>>,lang:Language)->Result<Rc<Self>>{
        let root=doc.get_element_by_id("proxies").ok_or("no proxy root")?;
        let t=|a,b|lang.text(a,b);
        root.set_inner_html(&format!(r#"<aside id="px-side"></aside><div id="px-main"><div id="px-scroll"><div id="px-top"><div id="px-back"></div><div id="px-tools"><div id="px-search"><button data-p="mode" aria-label="{}"></button><input class="ui-input" id="px-q"><button data-p="clear" aria-label="{}">{}</button></div><button data-open-dialog="px-settings" aria-label="{}">{}</button><button data-p="toggle"></button><button data-p="all" aria-label="{}">{}</button></div></div><div id="px-folders"></div><div id="px-list"></div></div></div><dialog id="px-mobile" aria-modal="true" role="dialog"></dialog>{}<div id="px-dialogs"></div>"#,
            t("Search mode","搜索方式"),t("Clear","清空"),icons::X_MARK,t("Proxy settings","代理设置"),icons::WRENCH_SCREWDRIVER,t("Test all","全部测速"),icons::BOLT,open("px-chain","","<div class=px-path-panel></div>")));
        let page=Self::attach(root,session,lang,false)?;
        input(&page.find("#px-q")?).set_value(&page.query.borrow());
        page.settings()?;
        page.folder_setup()?;
        page.listeners.borrow_mut().push(Listener::new(page.find("#px-mobile")?.as_ref(),"cancel",|event|{
            event.prevent_default();
            if let Some(target)=event.current_target(){ui::dismiss_panel(target.unchecked_ref());}
        })?);
        let weak=Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::capture(&page.root,"close",move|e|{
            if let Some(page)=weak.upgrade() && let Some(target)=e.target().and_then(|n|n.dyn_into::<Element>().ok())
                && let Ok(mut controls)=page.controls.try_borrow_mut(){
                controls.dialog_closed(&target);
            }
        })?);
        let weak=Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(&page.find("#px-manager")?.as_ref(),"close",move |_|if let Some(p)=weak.upgrade(){p.manager_close();})?);
        Ok(page)
    }
    pub fn attach(root:Element,session:Rc<RefCell<Session>>,lang:Language,panel:bool)->Result<Rc<Self>>{
        let page=Rc::new(Self{folders:RefCell::new(if panel{Default::default()}else{folders::Folders::load()}),drag:Default::default(),root,session,lang,panel,wheel:Default::default(),cfg:RefCell::new(Options::load()),controls:Default::default(),listeners:Default::default(),seen:Cell::new(None),held:RefCell::new(None),painting:Cell::new(false),query:RefCell::new(if panel{String::new()}else{SEARCH.with(|q|q.borrow().clone())}),shown:Default::default(),chain:Default::default(),mobile:Default::default(),scroll:Default::default(),restore:Cell::new(!panel)});
        for event in ["click","input","change","focusout","focusin","mouseover","mouseout","contextmenu","touchstart","touchmove","touchend","touchcancel","mousedown","keydown","pointerdown","pointermove"] {
            let weak=Rc::downgrade(&page);
            page.listeners.borrow_mut().push(Listener::new(&page.root,event,move|e|if let Some(p)=weak.upgrade(){let _=p.event(e);})?);
        }
        for event in ["pointermove","pointerup","pointercancel","blur","resize","keydown"]{
            let weak=Rc::downgrade(&page);
            page.listeners.borrow_mut().push(Listener::new(&web_sys::window().unwrap(),event,move|e|if let Some(p)=weak.upgrade(){
                if event=="pointermove"{let _=p.dragging(&e);return}
                if event=="keydown"{
                    let k=e.unchecked_ref::<web_sys::KeyboardEvent>();
                    if !panel && k.key().eq_ignore_ascii_case("h") && !k.ctrl_key() && !k.meta_key() && !k.alt_key() && p.find("input:focus,dialog[open]").is_err(){
                        save("manage-hidden-group-mode",if p.cfg.borrow().manage{"false"}else{"true"});
                        p.cfg.replace(Options::load());let _=p.settings();let _=p.refresh(true);
                    }
                }else if event=="pointerup"{
                    let _=p.dragging(&e);
                    p.release(&e);
                }else if event=="resize"{
                    let _=p.refresh(true);
                }else{
                    p.cancel_press();
                    let _=p.dragging(&e);
                }
            })?);
        }
        if !panel{
            let weak=Rc::downgrade(&page);
            page.listeners.borrow_mut().push(Listener::capture(&page.root,"scroll",move|e|if let Some(p)=weak.upgrade()
                && let Some(el)=e.target().and_then(|v|v.dyn_into::<Element>().ok()){
                    if el.id()=="px-scroll"{
                        if let Ok(bar)=p.find("#px-folders"){let _=bar.toggle_attribute_with_force("data-stuck",el.scroll_top()>12);}
                        let _=p.save_anchor(&el);
                        let _=p.refresh(false);
                    }else if el.class_name()=="px-body" && let Ok(Some(card))=el.closest("[data-group]"){
                        let top=el.scroll_top();
                        let prev=p.scroll.borrow_mut().insert(attr(&card,"data-group"),top).unwrap_or(0);
                        Self::fade(&el);
                        if prev/56!=top/56 {let _=p.refresh(true);}
                    }
                })?);
        }
        Ok(page)
    }
    pub fn sync_settings(&self)->Result{
        self.cfg.replace(Options::load());
        self.refresh(true)
    }
    pub fn path(&self,start:String){self.chain.replace((start.clone(),start));self.seen.set(None);}
    fn save_anchor(&self,root:&Element)->Result{
        let Some(store)=web_sys::window().unwrap().session_storage()? else{return Ok(())};
        let top=root.get_bounding_client_rect().top();
        let cards=root.query_selector_all("#px-list [data-group]")?;
        let mut first=f64::INFINITY;
        let mut name=String::new();
        for i in 0..cards.length(){
            let node=cards.item(i).unwrap().unchecked_into::<Element>();
            let r=node.get_bounding_client_rect();
            if r.bottom()>top&&r.top()<first{first=r.top();name=attr(&node,"data-group");}
        }
        let value=serde_json::json!({"item":name,"offset":first-top,"scrollTop":root.scroll_top()});
        store.set_item("nodekeep-rust-b/px-scroll",&value.to_string())
    }
    pub(super) fn fade(el:&Element){
        let max=if small(){12}else{16};
        let fade=(el.scroll_height()-el.client_height()-el.scroll_top()).clamp(0,24)*max/24;
        if let Some(body)=el.dyn_ref::<HtmlElement>(){
            let _=body.style().set_property("mask-image",&format!("linear-gradient(black calc(100% - {fade}px),transparent)"));
        }
    }
    pub fn scroll_selected(&self)->Result{
        let parent=if self.panel{self.root.clone()}else{self.find(".px-path-panel")?};
        if let Some(n)=parent.query_selector("[aria-checked=true]")?{
            let r=n.get_bounding_client_rect();let p=parent.get_bounding_client_rect();
            if r.bottom()>p.bottom()||r.top()<p.top(){
                parent.set_scroll_top(parent.scroll_top()+(r.top()-p.top()) as i32-parent.client_height()/2);
            }
        }
        Ok(())
    }
    fn bind_wheel(&self,host:&Element)->Result{
        let Some(path)=host.query_selector(".px-path")? else{return Ok(())};
        if self.wheel.borrow().as_ref().is_some_and(|(el,_)|el==&path){return Ok(())}
        let listener=Listener::new(&path,"wheel",|e|{
            let Some(target)=e.current_target() else{return};
            let path=target.unchecked_ref::<Element>();
            let wheel=e.unchecked_ref::<web_sys::WheelEvent>();
            if path.scroll_width()>path.client_width() && wheel.delta_y().abs()>wheel.delta_x().abs(){
                path.set_scroll_left(path.scroll_left()+wheel.delta_y() as i32);
                e.prevent_default();
            }
        })?;
        self.wheel.replace(Some((path,listener)));
        Ok(())
    }
    fn cancel_press(&self){
        self.held.take();
    }
    fn release(self:&Rc<Self>,event:&Event){
        let id=event.unchecked_ref::<web_sys::PointerEvent>().pointer_id();
        let Some(start)=self.held.borrow().as_ref().filter(|p|p.id==id).map(|p|p.started) else{return};
        let weak=Rc::downgrade(self);
        let done=wasm_bindgen::closure::Closure::once_into_js(move ||{
            if let Some(page)=weak.upgrade(){
                let pending=page.held.borrow().as_ref().is_some_and(|p|p.started==start && p.id==id);
                if pending{page.cancel_press();let _=page.refresh(false);}
            }
        });
        let _=web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(done.unchecked_ref(),ui::CLICK_FALLBACK_MS);
    }
    fn event(self:&Rc<Self>,e:Event)->Result{
        let Some(el)=e.target().and_then(|v|v.dyn_into::<Element>().ok()) else{return Ok(())};
        let kind=e.type_();
        // Removing the active input fires synchronous change/focusout events.
        // Its input events have already committed the draft. Do not re-enter
        // settings or folder mutation while the renderer is borrowing them.
        if self.painting.get() && matches!(kind.as_str(),"focusout"|"change"){return Ok(())}
        let key=e.dyn_ref::<web_sys::KeyboardEvent>().map(|k|k.key()).unwrap_or_default();
        // A label forwards another click to its input without a new press.
        // Only live targets and request actions need a matching press.
        let guarded=matches!(kind.as_str(),"pointerdown"|"click"|"contextmenu")
            && !el.has_attribute("data-filter")
            && el.closest("[data-group],[data-tab],[data-folder],[data-p=path],[data-p=all]")?.is_some();
        if kind=="pointerdown"{
            let pointer=e.unchecked_ref::<web_sys::PointerEvent>();
            if guarded && pointer.is_primary() && matches!(pointer.button(),0|2){
                self.held.replace(Some(ui::Press::start(&el,pointer,&self.session.borrow())?));
            }else{self.cancel_press();}
        }
        if matches!(kind.as_str(),"click"|"contextmenu"){
            let press=self.held.take();
            if guarded {
                let s=self.session.borrow();
                if self.seen.get().is_some_and(|r|r.0!=s.generation) ||
                    !ui::Press::accepts(press.as_ref(),&el,&e,&s)?{
                    e.prevent_default();
                    return Ok(())
                }
            }
        }
        if kind=="mouseover" && el.closest(".px-name,.px-meta,.px-pill")?.is_some(){
            if let Some(label)=el.closest(".px-name,.px-meta")? && label.scroll_width()<=label.client_width(){return Ok(())}
            if web_sys::window().unwrap().match_media("(hover:none)")?.is_some_and(|m|m.matches()){return Ok(())}
        }
        if el.closest("#px-mobile[data-leaving]")?.is_some(){e.prevent_default();return Ok(())}
        // Browser close requests can emit a non-cancelable cancel event.
        // Keep Escape on the filter local, and intercept dialog Escape earlier.
        if kind=="keydown" && key=="Escape" && !el.has_attribute("data-filter")
            && let Some(dialog)=el.closest("#px-mobile[open]")?{
            e.prevent_default();
            ui::dismiss_panel(dialog.unchecked_ref());
            return Ok(())
        }
        if kind=="click" && el.closest("#px-mobile")?.is_some() && el.id()!="px-mobile"
            && el.closest("[data-node],[data-p]:not([data-p=stay]),.px-filter")?.is_none(){
            ui::dismiss_panel(self.find("#px-mobile")?.unchecked_ref());
            return Ok(())
        }
        if kind=="click" && el.closest("[data-open-dialog=px-more]")?.is_some(){
            self.find("#px-settings")?.unchecked_ref::<HtmlDialogElement>().close();
            self.find("[data-open-dialog=px-settings]")?.unchecked_ref::<HtmlElement>().focus()?;
            let more=self.find("#px-more")?.unchecked_into::<HtmlDialogElement>();
            more.show_modal()?;
            more.focus()?;
            return Ok(())
        }
        if kind=="click" && Controls::activate_trigger(&el)?{return Ok(())}
        let target=el.closest("button[data-select],[data-tip]")?.unwrap_or_else(||el.clone());
        let action={let Ok(mut c)=self.controls.try_borrow_mut() else{return Ok(())};c.event(&target,&e)?};
        match action {
            Action::Handled=>return Ok(()),
            Action::Select(id,v)=>{if id.starts_with("pf-"){self.folder_option(&id,&v)?;}else{self.option(&id,&v)?;}return Ok(())},
            _=>{}
        }
        if target.has_attribute("data-select") && (kind=="click"||kind=="keydown"&&matches!(key.as_str(),"ArrowUp"|"ArrowDown"|"Enter"|" ")) {
            e.prevent_default();
            let mut c=self.controls.borrow_mut();
            if c.opened(&target.id()){c.dismiss()}else{c.open(&target,None,"")?}
            return Ok(())
        }
        if !self.panel&&self.folder_event(&el,&e,&key)?{return Ok(())}
        if self.settings_event(&el,&kind)?{return Ok(())}
        let card=el.closest("[data-group]")?;
        let group=card.as_ref().map(|c|attr(c,"data-group")).unwrap_or_default();
        let node=el.closest("[data-node]")?.map(|n|attr(&n,"data-node"));
        if kind=="input" && el.id()=="px-q"{self.query.replace(input(&el).value());}
        else if el.has_attribute("data-filter") {
            if kind=="input"||key=="Escape"||kind=="focusout"&&input(&el).value().trim().is_empty(){
                if key=="Escape"{input(&el).set_value("");e.prevent_default();}
                self.filter(&group,&input(&el).value(),kind=="input");
            }else{return Ok(())}
        }else if kind=="contextmenu" && card.is_some(){
            e.prevent_default();
            self.test(if let Some(n)=node{Test::Node(group,n)}else{Test::Group(group)});
            return Ok(())
        }else if kind=="click" || kind=="keydown"&&key=="Enter"&&el.has_attribute("data-node"){
            let Some(button)=el.closest("[data-p]")? else{return Ok(())};
            let op=attr(&button,"data-p");
            let motion=if matches!(op.as_str(),"fold"|"toggle"){
                Some(ui::Expansion::capture(&self.root,"#px-list .px-card")?)
            }else{None};
            match op.as_str(){
                "mode"=>save("proxy-search-mode",if self.cfg.borrow().global{"group"}else{"global"}),
                "clear"=>{self.query.replace(String::new());input(&self.find("#px-q")?).set_value("");}
                "toggle"=>{let mut cfg=self.cfg.borrow_mut();let list=self.shown.borrow();
                    self.scroll.borrow_mut().clear();let expand=!list.iter().any(|n|cfg.expanded.get(n)==Some(&true));
                    cfg.expanded=list.iter().map(|n|(n.clone(),expand)).collect();store("cache/collapse-group-map",&cfg.expanded);}
                "all"=>{
                    // measure registers progress in the next microtask.
                    if !button.has_attribute("disabled"){
                        button.set_attribute("disabled","")?;
                        self.test(Test::All);
                    }
                    return Ok(())
                }
                "test"=>self.test(Test::Group(group)),
                "single"=>if let Some(n)=node{self.test(Test::Node(group,n))},
                "choose"=>if let Some(n)=node{self.select(group,n)},
                "filter"=>{self.filter(&group,"",true);self.refresh(true)?;
                    if let Some(field)=card.and_then(|c|c.query_selector("[data-filter]").ok().flatten()){input(&field).focus()?}
                    return Ok(())}
                "reset"=>self.filter(&group,"",false),
                "hide"=>{let mut c=self.cfg.borrow_mut();let h=c.hidden.entry(group).or_default();*h=!*h;store("hidden-group-map",&c.hidden);}
                "fold"=>{let mut c=self.cfg.borrow_mut();let val=c.expanded.entry(group.clone()).or_default();*val=!*val;store("cache/collapse-group-map",&c.expanded);
                    self.scroll.borrow_mut().remove(&group);}
                "mobile"=>{if let Some(c)=card{self.reveal(&group,&c)?;self.refresh(true)?;
                    if let Ok(body)=self.find("#px-mobile .px-body"){
                        body.set_scroll_top(0);
                        if let Some(n)=body.query_selector("[aria-checked=true]")?{
                            let dy=(n.get_bounding_client_rect().top()-body.get_bounding_client_rect().top()) as i32;
                            if dy+n.client_height()>body.client_height(){body.set_scroll_top(dy+(n.client_height()-body.client_height())/2);}
                        }
                        Self::fade(&body);
                    }
                    return Ok(())}}
                "path"=>{self.chain.borrow_mut().1=attr(&button,"data-link");}
                "chain"=>{
                    let next=attr(&button,"data-link");
                    if self.panel||button.closest("#px-chain")?.is_some(){self.chain.borrow_mut().1=next;}
                    else{self.find("#px-chain-title")?.set_text_content(Some(&group));self.chain.replace((group,next));let dialog=self.find("#px-chain")?.unchecked_into::<HtmlDialogElement>();dialog.show_modal()?;dialog.focus()?;}
                }
                _=>return Ok(())
            }
            if let Some(motion)=motion{self.refresh(true)?;return motion.play()}
            if matches!(op.as_str(),"chain"|"path"){self.refresh(true)?;return self.scroll_selected()}
            if op=="mode"{self.cfg.replace(Options::load());}
        }else{return Ok(())}
        if !self.panel{SEARCH.with(|q|q.replace(self.query.borrow().clone()));}
        self.refresh(true)
    }
    fn filter(&self,group:&str,v:&str,open:bool){
        let mut c=self.cfg.borrow_mut();
        if open{c.filters.insert(group.into(),v.into());}else{c.filters.remove(group);}
        store("cache/proxy-group-filter-map",&c.filters);
    }
    fn select(self:&Rc<Self>,group:String,name:String){
        let generation=self.session.borrow().proxy_epoch;
        let h=self.session.clone();let lang=self.lang;
        let weak=Rc::downgrade(self);
        spawn_local(async move{
            let result=proxies::select(h.clone(),generation,group.clone(),name.clone()).await;
            if h.borrow().proxy_epoch!=generation{return}
            if let Err(error)=result{
                let reason=if error.is_empty(){lang.text("Selection not confirmed","后端未确认切换")}else{&error};
                ui::notice("selection",&format!("{} {group} → {name}\nSelectOutbound: {reason}",lang.text("Selection failed:","切换失败：")),"failure");
            }
            if let Some(p)=weak.upgrade(){let _=p.refresh(true);}
        });
    }
    fn test(self:&Rc<Self>,key:Test){
        let generation=self.session.borrow().proxy_epoch;
        let h=self.session.clone();let l=self.lang;
        let weak=Rc::downgrade(self);
        spawn_local(async move{
            let name=match &key{Test::All=>l.text("All","全部"),Test::Group(n)|Test::Node(_,n)=>n};
            let id=format!("{key:?}");
            let result=proxies::measure(h.clone(),generation,key.clone()).await;
            if h.borrow().proxy_epoch!=generation{return}
            match result{
                Err(())=>ui::notice(&id,&format!("{name}\n{}",if matches!(key,Test::Node(..)){l.text("Test timed out","测速超时")}else{l.text("Test failed","测试失败")}),"failure"),
                Ok(Some(p)) if !matches!(key,Test::Node(..))=>{
                    let (ok,bad)=(p.total-p.failed,p.failed);
                    let msg=if l==Language::Chinese{format!("{name}\n测试完成: {ok} 成功，{bad} 超时")}else{format!("{name}\nTest complete: {ok} succeeded, {bad} failed")};
                    ui::notice(&id,&msg,if bad==0{"ok"}else{"warn"});
                }
                _=>{}
            }
            if let Some(p)=weak.upgrade(){let _=p.refresh(true);}
        });
    }
}

#[path="proxy_settings.rs"]
mod settings;
#[path="proxy_render.rs"]
mod render;
