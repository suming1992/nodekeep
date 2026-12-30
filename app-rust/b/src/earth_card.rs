// The application passes snapshots. No observer, timer or promise borrows App.
use super::*;
use crate::earth_status::{self,Status};
use js_sys::{Array,Function,JSON,Promise,Reflect};
use wasm_bindgen_futures::{JsFuture,spawn_local};
use web_sys::{MutationObserver,MutationObserverInit,TouchEvent};
type J=JsValue;
thread_local! {static CURRENT:RefCell<Option<Rc<Card>>>=const{RefCell::new(None)};}
fn get(v:&J,k:&str)->J{Reflect::get(v,&k.into()).unwrap_or_default()}
fn set(v:&J,k:&str,x:J){let _=Reflect::set(v,&k.into(),&x);}
fn call(v:&J,k:&str,args:&[J])->Result<J>{
    let f=get(v,k).dyn_into::<Function>()?;
    f.apply(v,&args.iter().collect::<Array>())
}
async fn run(v:&J,k:&str,args:&[J])->Result<J>{
    JsFuture::from(Promise::resolve(&call(v,k,args)?)).await
}
fn global()->J{js_sys::global().into()}
fn bridge()->J{get(&global(),"nkEarth")}
fn key()->J{get(&bridge(),"cityKey")}
fn query(el:&Element,k:&str)->Option<Element>{el.query_selector(k).ok().flatten()}
fn hidden(el:&Element,b:bool){let _=el.toggle_attribute_with_force("hidden",b);}
fn free(v:&J){if v.is_truthy(){let _=call(v,"free",&[]);}}
fn message(e:&J)->String{get(e,"message").as_string().or_else(||e.as_string()).unwrap_or_default()}
fn later(c:&Rc<Card>,ms:i32,f:impl Fn(&Rc<Card>)+'static){
    let weak=Rc::downgrade(c);
    let cb=Closure::<dyn FnMut()>::new(move ||if let Some(c)=weak.upgrade().filter(|c|c.live()){f(&c)}).into_js_value();
    if let Some(w)=web_sys::window(){let _=w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(),ms);}
}
#[derive(Default)]
struct State{
    renderer:J,db:J,reading:J,rows:Option<Array>,again:bool,failed:bool,starting:bool,
    stage:J,cancelled:bool,losses:u32,flat:bool,space:bool,sky:&'static str,
    sky_id:u32,mask_id:u32,dist:f64,
}
struct Card{
    root:Element,center:Element,retry:Element,flags:Element,lang:Language,
    state:RefCell<State>,closed:Cell<bool>,listeners:RefCell<Vec<Listener>>,
    observer:RefCell<Option<MutationObserver>>,loss:RefCell<Option<Listener>>,
}
pub(super) fn refresh(root:Element,payload:&str,flat:bool,space:bool,lang:Language)->Result{
    let old=CURRENT.with_borrow_mut(Option::take);
    let c=match old{
        Some(c) if c.root==root=>c,
        other=>{
            if let Some(c)=other{c.close()}
            let find=|id|query(&root,id).ok_or(J::NULL);
            let c=Rc::new(Card{center:find("#earth-center")?,retry:find("#ov-earth-retry")?,flags:find("#earth-flags")?,root,lang,
                state:Default::default(),closed:Cell::new(false),listeners:Default::default(),observer:Default::default(),loss:Default::default()});
            c.install()?;
            later(&c,400,Card::start);
            c
        }
    };
    CURRENT.with_borrow_mut(|slot|*slot=Some(c.clone()));
    let mut s=c.state.borrow_mut();
    let changed=s.flat!=flat||s.space!=space;
    s.flat=flat;s.space=space;
    if !payload.is_empty(){
        let rows=JSON::parse(payload)?.dyn_into::<Array>()?;
        hidden(&c.retry,(rows.get(3).is_truthy()||rows.get(1).is_truthy())&&!c.retry.has_attribute("data-failed"));
        s.rows=Some(rows)
    }
    drop(s);
    if !payload.is_empty(){c.locate()}
    c.view(J::NULL);
    if changed{c.texture(true)}
    Ok(())
}
impl Card{
    fn t(&self,a:&'static str,b:&'static str)->&'static str{self.lang.text(a,b)}
    fn live(&self)->bool{!self.closed.get()&&self.root.is_connected()}
    fn install(self:&Rc<Self>)->Result{
        let mut listeners=self.listeners.borrow_mut();
        for name in ["touchstart","touchmove","touchend","touchcancel","gesturestart","gesturechange","click"]{
            let weak=Rc::downgrade(self);
            let handle=move|e:Event|if let Some(c)=weak.upgrade(){c.event(e)};
            listeners.push(if name=="click"{Listener::new(&self.root,name,handle)?}else{Listener::capture(&self.root,name,handle)?});
        }
        let doc=self.root.owner_document().ok_or(J::NULL)?;
        let weak=Rc::downgrade(self);
        listeners.push(Listener::new(&doc,"keydown",move|e|{
            if get(&e,"key")=="Escape"&&let Some(c)=weak.upgrade()&&let Ok(Some(card))=c.root.closest(".earth-card[data-full]")&&let Some(b)=query(&card,"#ov-earth-full"){
                let _=call(&b,"click",&[]);
            }
        })?);
        let weak=Rc::downgrade(self);
        if get(&global(),"MutationObserver").is_function(){
            let cb=Closure::<dyn FnMut()>::new(move||if let Some(c)=weak.upgrade().filter(|c|!c.live()){
                c.close();
                CURRENT.with_borrow_mut(|slot|if slot.as_ref().is_some_and(|x|Rc::ptr_eq(x,&c)){*slot=None});
            }).into_js_value();
            let opts=MutationObserverInit::new();opts.set_child_list(true);opts.set_subtree(true);
            let obs=MutationObserver::new(cb.unchecked_ref())?;
            obs.observe_with_options(&doc,&opts)?;
            self.observer.replace(Some(obs));
        }else{Self::check_root(self)}
        Ok(())
    }
    fn check_root(c:&Rc<Self>){
        let weak=Rc::downgrade(c);
        let cb=Closure::<dyn FnMut()>::new(move||if let Some(c)=weak.upgrade(){
            if c.live(){Self::check_root(&c)}else if !c.closed.get(){c.close();CURRENT.with_borrow_mut(|s|*s=None)}
        }).into_js_value();
        if let Some(w)=web_sys::window(){let _=w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(),500);}
    }
    fn event(self:&Rc<Self>,e:Event){
        if e.type_()=="click"{
            let Some(target)=e.target().and_then(|v|v.dyn_into::<Element>().ok())else{return};
            let op=target.closest("[data-city]").ok().flatten().and_then(|b|b.get_attribute("data-city"));
            match op.as_deref(){
                Some("download")=>self.download(),
                Some("cancel")=>self.cancel(),
                Some("program")=>self.start(),
                Some("mask")=>self.texture(false),
                Some("sky")=>{self.state.borrow_mut().sky="";self.texture(true)},
                _ if self.retry.has_attribute("data-failed")&&self.retry.contains(Some(&target))=>self.download(),
                _=>()
            }
        }else if let Some(t)=e.dyn_ref::<TouchEvent>(){
            let touches=t.touches();
            if touches.length()!=2{self.state.borrow_mut().dist=0.;return}
            e.prevent_default();
            let (Some(a),Some(b))=(touches.item(0),touches.item(1))else{return};
            if a.target()==b.target()&&a.target()==query(&self.root,".earth-overlay").map(Into::into){return}
            let next=(a.client_x() as f64-b.client_x() as f64).hypot(a.client_y() as f64-b.client_y() as f64);
            let prev=std::mem::replace(&mut self.state.borrow_mut().dist,next);
            if prev>0.&&next>0.&&e.type_()=="touchmove"{let _=call(&self.renderer(),"zoom",&[((prev/next).ln()*2600.).into()]);}
        }else{e.prevent_default()}
    }
    fn renderer(&self)->J{self.state.borrow().renderer.clone()}
    fn cancel(&self){
        let abort={let mut s=self.state.borrow_mut();s.cancelled=true;s.stage.clone()};
        let _=call(&abort,"abort",&["cancel".into()]);
    }
    fn abort_assets(&self,all:bool){
        let pending=get(&bridge(),"assetsPending");
        let files=Array::from(&get(&bridge(),"skyFiles"));
        if all{files.push(&"land.webp".into());}
        for file in files.iter(){
            if let Ok(task)=call(&pending,"get",&[file]){let _=call(&get(&task,"controller"),"abort",&[]);}
        }
    }
    fn close(&self){
        if self.closed.replace(true){return}
        if let Some(obs)=self.observer.take(){obs.disconnect()}
        self.listeners.borrow_mut().clear();self.loss.take();
        self.cancel();
        let s=self.state.take();
        if s.reading.is_truthy(){let _=call(&s.reading,"stop",&[]);}
        if s.db!=s.reading{free(&s.db)}
        let _=call(&s.renderer,"close",&[]);
        self.abort_assets(true)
    }
    fn view(&self,points:J){
        let renderer=self.renderer();
        if !renderer.is_truthy(){return}
        let v:J=js_sys::Object::new().into();
        let s=self.state.borrow();
        set(&v,"flat",s.flat.into());set(&v,"space",s.space.into());set(&v,"points",points);
        for (key,id) in [("rotate","#ov-earth-spin"),("labels","#ov-earth-labels")]{
            set(&v,key,self.root.parent_element().and_then(|el|query(&el,id)).is_some_and(|b|!b.has_attribute("data-off")).into());
        }
        drop(s);let _=call(&renderer,"update",&[v]);
    }
    fn show(&self,html:&str){self.center.set_inner_html(html);hidden(&self.center,html.is_empty())}
    fn retry_text(&self)->&'static str{self.t("Retry","重试")}
    fn error(&self,op:&str,text:&str){
        self.show(&format!("<span class=error>{text}</span> <button data-city={op}>{}</button>",self.retry_text()))
    }
    fn flag(&self,key:&str,text:&str,action:&str){
        if let Some(el)=query(&self.flags,&format!("[data-flag={key}]")){el.remove()}
        if text.is_empty(){return}
        let mut html=format!("<div data-flag={key} role=status>");
        match action{
            ""=>html+="<i class=ui-spin></i>",
            "update"=>(),
            _=>html+=&icons::EXCLAMATION_TRIANGLE.replacen("<svg ","<svg class=bad ",1)
        }
        html+=text;
        if action=="update"{html+=&format!("<button data-city=download>{}</button>",self.t("Update","更新"))}
        else if !action.is_empty(){
            let label=self.retry_text();
            html+=&format!("<button data-city={action} class=again title='{label}' aria-label='{label}'>{}</button>",self.retry.inner_html())
        }
        let _=self.flags.insert_adjacent_html("beforeend",&(html+"</div>"));
    }
    fn consent(&self,bad:bool){
        let t=|a,b|self.t(a,b);
        self.show(&format!("<strong>{}</strong><p>{}</p>{}<button data-city=download>{}</button> <a href='https://db-ip.com/db/lite.php' target=_blank rel=noreferrer>{}</a>",
            t("Download the local city database?","下载本地城市数据库？"),
            t("All connection endpoints are looked up in this browser. DB-IP City Lite requires a 61.7 MB download and 130.2 MB of storage (260.4 MB during updates).","所有连接端点都只在此浏览器中查询。DB-IP City Lite 下载约需 61.7 MB，解压后约占 130.2 MB 本地存储空间，更新时两份约占 260.4 MB。"),
            if bad{format!("<p class=warn>{}</p>",t("Damaged cache. Download a fresh copy.","城市数据库缓存损坏，请下载完整副本以恢复定位。"))}else{String::new()},
            t("Download database","下载数据库"),t("About DB-IP City Lite","了解 DB-IP City Lite")))
    }
    fn replace(self:&Rc<Self>,reader:J){
        if !self.live(){free(&reader);return}
        let mut s=self.state.borrow_mut();
        let old=std::mem::replace(&mut s.db,reader);
        let release=old!=s.reading;
        drop(s);
        if release{free(&old)}
        self.flag("db","","");self.locate()
    }
    fn locate(self:&Rc<Self>){
        let mut s=self.state.borrow_mut();
        let Some(rows)=s.rows.clone()else{return};
        if !s.db.is_truthy()||!self.live(){return}
        if s.reading.is_truthy(){s.again=true;return}
        s.again=false;
        let origin=rows.get(1).is_truthy();
        let busy=rows.get(3).is_truthy();
        hidden(&self.retry,busy||origin);
        let reader=s.db.clone();
        s.reading=reader.clone();
        drop(s);
        let c=self.clone();
        spawn_local(async move{
            let result=if origin{
                let input=JSON::stringify(&rows.slice(0,3)).unwrap_or_default();
                run(&reader,"locate",&[input.into()]).await.and_then(|v|JSON::parse(&v.as_string().unwrap_or_default())).and_then(|v|v.dyn_into::<Array>())
            }else{Ok(Array::new())};
            let (stale,again)={let mut s=c.state.borrow_mut();s.reading=J::NULL;(s.db!=reader,s.again)};
            if stale{free(&reader);c.locate();return}
            if !c.live(){return}
            if again{c.locate()}
            let Ok(points)=result else{c.flag("db",c.t("The city database could not be loaded.","无法加载城市数据库。"),"download");return};
            let n=points.length();
            c.view(points.into());
            if c.state.borrow().failed{return}
            let (status,hide)=earth_status::status(busy,origin,rows.get(4).is_truthy(),get(&rows.get(2),"length").as_f64().unwrap_or(0.) as u32,n);
            hidden(&c.retry,hide);
            c.show(match status{
                Status::Busy|Status::Ready=>"",
                Status::Disabled=>c.t("Automatic IP checks are off. Use the button at top left to check your IP.","自动检查 IP 已关闭，点左上角的按钮查询本机 IP"),
                Status::Missing=>c.t("The local public IP could not be detected. Retry to locate connections.","无法探测本机公网 IP，请重试后再定位连接。"),
                Status::Empty=>c.t("No active connections","暂无活跃连接"),
                Status::Unlocated=>c.t("No active connection endpoints could be located","无法定位当前活跃连接的端点")
            });
            let _=c.root.set_attribute("data-endpoints",&n.to_string());
        })
    }
    async fn cached(self:&Rc<Self>)->Result{
        let file=run(&global(),"nkGeoSource",&[key(),false.into()]).await?;
        if !self.live()||self.state.borrow().failed{return Ok(())}
        if !file.is_truthy(){self.consent(false);return Ok(())}
        self.show(&format!("<i class=ui-spin></i>{}",self.t("Loading the cached city database…","正在加载缓存的城市数据库…")));
        let reader=run(&bridge(),"cityReader",std::slice::from_ref(&file)).await?;
        self.replace(reader);
        if !self.live(){return Ok(())}
        let prior=get(&file,"prior");
        if prior.is_truthy(){spawn_local(async move{
            if let Ok(db)=run(&bridge(),"database",&[]).await{let _=call(&bridge(),"retireCity",&[db,prior]);}
        })}
        if get(&file,"updated").as_f64().is_some_and(|v|js_sys::Date::now()-v>=2592000000.){
            self.flag("db",self.t("City database update (61.7 MB)","城市库有更新（61.7 MB）"),"update")
        }
        Ok(())
    }
    fn label(&self,failed:bool){
        let text=if failed{self.retry_text()}else{self.t("Check local IP","查询本机 IP")};
        for k in ["title","aria-label"]{let _=self.retry.set_attribute(k,text);}
        let _=if failed{self.retry.set_attribute("data-failed","1")}else{self.retry.remove_attribute("data-failed")};
    }
    fn progress(&self,n:u32){
        if !self.live(){return}
        let size=earth_status::progress(n);
        if self.state.borrow().db.is_truthy(){
            if query(&self.flags,"[data-flag=db] [data-size]").is_none(){
                self.flag("db",self.t("Updating city database ","正在更新城市库 "),"");
                if let Some(el)=query(&self.flags,"[data-flag=db]"){let _=el.insert_adjacent_html("beforeend","<span data-size></span>");}
            }
            if let Some(el)=query(&self.flags,"[data-flag=db] [data-size]"){el.set_text_content(Some(&size))}
        }else{
            if query(&self.center,"progress").is_none(){
                self.show(&format!("<strong>{}</strong> <small></small><progress max=61700000></progress><button data-city=cancel>{}</button>",self.t("Downloading city database","正在下载城市数据库"),self.t("Cancel","取消")))
            }
            if let Some(el)=query(&self.center,"small"){el.set_text_content(Some(&size))}
            if let Some(el)=query(&self.center,"progress"){set(&el,"value",n.into())}
        }
    }
    fn download(self:&Rc<Self>){
        if !self.live()||self.state.borrow().stage.is_truthy(){return}
        self.label(false);
        if self.state.borrow().rows.as_ref().is_some_and(|r|r.get(1).is_truthy()){hidden(&self.retry,true)}
        if !get(&global(),"AbortController").is_function(){self.download_error("unsupported");return}
        let Ok(controller)=web_sys::AbortController::new()else{self.download_error("unsupported");return};
        let abort:J=controller.into();
        {let mut s=self.state.borrow_mut();s.stage=abort.clone();s.cancelled=false;}
        self.progress(0);
        let c=self.clone();
        spawn_local(async move{
            let mut staged=J::NULL;
            let mut reader=J::NULL;
            let mut kind="network";
            let active=||if get(&get(&abort,"signal"),"aborted").is_truthy(){Err(J::NULL)}else{Ok(())};
            let result:Result=async{
                if !get(&global(),"DecompressionStream").is_function(){return Err("unsupported".into())}
                let storage=get(&get(&global(),"navigator"),"storage");
                if get(&storage,"estimate").is_function(){
                    let q=run(&storage,"estimate",&[]).await?;
                    if let (Some(total),Some(used))=(get(&q,"quota").as_f64(),get(&q,"usage").as_f64())&&total-used<146200000.{return Err("space".into())}
                }
                active()?;
                let weak=Rc::downgrade(&c);
                let progress=Closure::<dyn FnMut(u32)>::new(move|n|if let Some(c)=weak.upgrade(){c.progress(n)});
                let opts:J=js_sys::Object::new().into();
                set(&opts,"abort",abort.clone());set(&opts,"progress",progress.into_js_value());
                staged=run(&bridge(),"download",&[key(),opts]).await?;
                active()?;
                kind="invalid";reader=run(&bridge(),"cityReader",&[staged.clone(),true.into()]).await?;
                active()?;
                kind="storage";
                let other=run(&global(),"nkGeoCommit",&[key(),staged.clone(),true.into()]).await?;
                staged=J::NULL;
                if other.is_truthy(){free(&reader);reader=J::NULL;reader=run(&bridge(),"cityReader",&[other]).await?}
                Ok(())
            }.await;
            if let Err(err)=result{
                if staged.is_truthy(){let _=run(&global(),"nkGeoCommit",&[key(),staged,false.into()]).await;}
                free(&reader);
                if c.live(){
                    if c.state.borrow().cancelled{c.consent(false)}
                    else{
                        let msg=message(&err);
                        c.download_error(match msg.as_str(){
                            "space"|"network"|"invalid"|"decompress"|"storage"|"unsupported"|"unknown"=>&msg,
                            _ if get(&err,"name")=="QuotaExceededError"=>"storage",
                            _=>kind
                        })
                    }
                }
            }else{c.replace(reader)}
            c.state.borrow_mut().stage=J::NULL;
        })
    }
    fn download_error(&self,kind:&str){
        if self.state.borrow().db.is_truthy(){self.flag("db",self.t("Couldn't update city database","城市库更新失败"),"download");return}
        self.label(true);hidden(&self.retry,false);
        self.error("download",match kind{
            "space"=>self.t("There is not enough browser storage for the city database.","浏览器可用存储空间不足，无法保存城市数据库。"),
            "network"=>self.t("The city database could not be downloaded.","城市数据库下载失败。"),
            "invalid"=>self.t("The downloaded city database is invalid.","下载的城市数据库无效。"),
            "decompress"=>self.t("The city database could not be decompressed.","城市数据库解压失败。"),
            "storage"=>self.t("The city database could not be saved in browser storage.","无法将城市数据库保存到浏览器存储。"),
            "unsupported"=>self.t("This browser cannot decompress the city database.","当前浏览器无法解压城市数据库。"),
            _=>self.t("The city database could not be loaded.","无法加载城市数据库。")
        })
    }
    fn texture(self:&Rc<Self>,sky:bool){
        let renderer=self.renderer();
        if !renderer.is_truthy(){return}
        let (name,waiting,error)=if sky{
            ("sky",self.t("Loading space textures…","正在加载星空贴图…"),self.t("Couldn't load space textures","星空贴图加载失败"))
        }else{
            ("mask",self.t("Loading map outline…","正在加载地图轮廓…"),self.t("Couldn't load map outline","地图轮廓加载失败"))
        };
        let mut s=self.state.borrow_mut();
        if sky{
            if s.sky=="ready"{return}
            if !s.space{
                if s.sky=="loading"{s.sky_id+=1;self.abort_assets(false)}
                s.sky="";self.flag(name,"","");return
            }
            if s.flat{self.flag(name,"","");return}
            if s.sky=="error"{self.flag(name,error,name);return}
            if s.sky=="loading"{self.flag(name,waiting,"");return}
            s.sky="loading";
        }
        let id=if sky{&mut s.sky_id}else{&mut s.mask_id};
        *id+=1;
        let id=*id;
        drop(s);
        let current=move|c:&Card|{
            let s=c.state.borrow();
            c.live()&&if sky{s.sky_id==id&&!s.flat}else{s.mask_id==id}
        };
        self.flag(name,"","");
        later(self,300,move|c|if current(c){c.flag(name,waiting,"")});
        let c=self.clone();
        spawn_local(async move{
            let result:Result=async{
                let data=if sky{
                    let tasks=Array::new();
                    for file in Array::from(&get(&bridge(),"skyFiles")).iter(){tasks.push(&call(&global(),"nkAsset",&[file])?);}
                    JsFuture::from(Promise::all(&tasks)).await?
                }else{run(&global(),"nkAsset",&["land.webp".into()]).await?};
                if !c.live()||c.renderer()!=renderer||sky&&c.state.borrow().sky_id!=id{return Ok(())}
                run(&renderer,name,&[data]).await?;
                Ok(())
            }.await;
            if !c.live()||c.renderer()!=renderer{return}
            let mut s=c.state.borrow_mut();
            if sky{
                if s.sky_id!=id{return}
                s.sky_id+=1;s.sky=if result.is_ok(){"ready"}else{"error"};
                if s.flat{return}
            }else{
                if s.mask_id!=id{return}
                s.mask_id+=1;
            }
            drop(s);
            c.flag(name,if result.is_err(){error}else{""},name);
        })
    }
    fn failed(&self,webgl:bool){
        self.state.borrow_mut().failed=true;
        self.error("program",if webgl{self.t("3D rendering is unavailable in this browser.","当前浏览器无法使用 3D 渲染。")}else{self.t("Could not load globe","地球程序加载失败")})
    }
    fn start(self:&Rc<Self>){
        let mut s=self.state.borrow_mut();
        if !self.live()||s.starting||s.renderer.is_truthy(){return}
        s.starting=true;s.failed=false;
        if !s.db.is_truthy(){self.show(&format!("<i class=ui-spin></i>{}",self.t("Checking the local city database…","正在检查本地城市数据库…")))}
        drop(s);
        let c=self.clone();
        spawn_local(async move{
            let result=c.mount().await;
            if !c.current_mount(){return}
            c.state.borrow_mut().starting=false;
            if let Err(e)=result{c.failed(message(&e)=="WebGL");return}
            c.view(J::NULL);c.texture(false);c.texture(true);
            if c.state.borrow().db.is_truthy(){c.locate()}
            else if c.cached().await.is_err()&&c.live(){c.consent(true)}
        })
    }
    // start serializes attempts on a card. A replacement has a different Rc.
    fn current_mount(self:&Rc<Self>)->bool{
        self.live()&&self.state.borrow().starting&&CURRENT.with_borrow(|slot|
            slot.as_ref().is_some_and(|card|Rc::ptr_eq(card,self)))
    }
    async fn mount(self:&Rc<Self>)->Result{
        for api in ["ResizeObserver","IntersectionObserver","MutationObserver","AbortController","Path2D","matchMedia"]{
            if !get(&global(),api).is_function(){return Err(J::NULL)}
        }
        let modules=run(&bridge(),"loadGlobe",&[]).await?;
        if !self.current_mount(){return Ok(())}
        let module=get(&modules,"0");
        let compiled=get(&modules,"1").dyn_into::<js_sys::WebAssembly::Module>()?;
        let opts:J=js_sys::Object::new().into();
        if !Reflect::set(&opts,&"module_or_path".into(),&compiled)?{return Err(J::NULL)}
        run(&module,"default",&[opts]).await?;
        if !self.current_mount(){return Ok(())}
        let canvas=query(&self.root,".earth-gl").ok_or(J::NULL)?;
        let weak=Rc::downgrade(self);
        let lost=Listener::new(&canvas,"webglcontextlost",move|e|{
            let Some(c)=weak.upgrade().filter(|c|c.live())else{return};
            let mut s=c.state.borrow_mut();
            let renderer=std::mem::take(&mut s.renderer);
            s.sky_id+=1;s.mask_id+=1;s.sky="";s.losses+=1;
            let retry=s.losses<=3;
            drop(s);
            let _=call(&renderer,"close",&[]);
            if let Some(el)=query(&c.root,".earth-names"){el.remove()}
            if let Some(el)=e.target().and_then(|v|v.dyn_into::<Element>().ok())&&let Ok(new)=el.clone_node(){let _=el.replace_with_with_node_1(&new);}
            if retry{later(&c,1000,Card::start)}else{c.failed(false)}
        })?;
        let renderer=call(&module,"mount",&[self.root.clone().into()])?;
        if !self.current_mount(){let _=call(&renderer,"close",&[]);return Ok(())}
        self.loss.replace(Some(lost));
        self.state.borrow_mut().renderer=renderer;
        Ok(())
    }
}
