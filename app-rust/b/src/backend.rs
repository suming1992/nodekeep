use super::*;
use crate::{controls::SortDrag, icons, settings::Backend, transport, ui, connection_fields::escape};
use wasm_bindgen_futures::spawn_local;
use web_sys::{AbortController,HtmlInputElement,HtmlDialogElement,PointerEvent,Url};
type Res<T=()> = Result<T,JsValue>;

#[derive(Clone,Copy,Default,PartialEq)]
enum Wait { #[default] No, Auto, Sent }
#[derive(Default)]
pub(super) struct Manager {
    wait:Wait,
    serial:u64,
    network_epoch:u64,
    pending:Option<AbortController>,
    checks:Vec<AbortController>,
    edit:Option<Backend>,
    drag:Option<SortDrag>,
    pub(super) connected:bool,
    initial:bool,
    switching:bool,
    race:u64,
}
struct Fields {
    protocol:String,host:String,port:String,path:String,label:String,password:String
}
impl Fields {
    fn new(b:Option<&Backend>)->Self{
        let u=b.and_then(|b|Url::new(&b.endpoint).ok()).unwrap_or_else(||Url::new("http://127.0.0.1:9090").unwrap());
        let protocol=u.protocol().trim_end_matches(':').to_owned();
        let mut port=u.port();
        if port.is_empty(){port=if protocol=="https"{"443"}else{"80"}.into()}
        Self{protocol,port,host:u.hostname(),path:u.pathname().trim_end_matches('/').into(),
            label:b.and_then(|b|b.label.clone()).unwrap_or_default(),password:b.map(|b|b.password.clone()).unwrap_or_default()}
    }
}
fn run(f:impl FnOnce(&mut App)->Res){
    APP.with(|v|if let Some(app)=v.borrow().as_ref(){guarded(app,f)})
}
#[wasm_bindgen]
pub fn connect_setup(query:web_sys::UrlSearchParams){
    run(|a|{
        let loc=a.window.location();
        let (protocol,host,port,local)=crate::display_math::endpoint(
            |key|query.get(key),loc.protocol()?.trim_end_matches(':'),loc.hostname()?,loc.port()?);
        a.fill(&Fields{protocol,host,port,path:query.get("secondaryPath").unwrap_or_default(),
            password:query.get("secret").unwrap_or_default(),label:query.get("label").unwrap_or_default()})?;
        a.check_form(Check::Login(local))
    })
}
pub(crate) fn name(b:&Backend)->String{
    b.label.clone().filter(|s|!s.is_empty()).unwrap_or_else(||{
        let f=Fields::new(Some(b));format!("{}:{}",f.host,f.port)
    })
}
fn switch_notice(b:&Backend,status:&str,kind:&str,title:&str,latency:Option<String>,version:Option<String>){
    let address=b.label.as_deref().filter(|v|!v.is_empty()).map(|_|b.endpoint.as_str());
    ui::switch_notice(&ui::Switched{title,name:&name(b),address,latency,version},status,kind)
}
fn field(doc:&Document,id:&str)->Res<HtmlInputElement>{
    element(doc,id)?.dyn_into().map_err(Into::into)
}
#[derive(Clone,Copy,PartialEq)]
enum Check { Preview,Retry,Save,Login(bool) }
impl App{
    fn dialog(&self,id:&str)->Res<HtmlDialogElement>{Ok(element(&self.document,id)?.dyn_into()?)}
    fn cancel_probe(&mut self){
        for check in self.manager.checks.drain(..){check.abort()}
        self.manager.serial+=1;
        self.manager.wait=Wait::No;
        if let Some(c)=self.manager.pending.take(){c.abort()}
    }
    pub(super) fn reset_manager(&mut self){
        if let Some(menu)=self.document.get_element_by_id("backend-menu"){
            if menu.matches(":popover-open").unwrap_or(false){let _=menu.unchecked_ref::<HtmlElement>().hide_popover();}
            menu.set_text_content(None);
        }
        self.cancel_probe();
        self.manager.edit=None;
        self.manager.race+=1;
        self.manager.drag=None;
        for id in ["be-manager","be-failure"]{
            if let Ok(d)=self.dialog(id){d.close();d.set_text_content(None)}
        }
    }
    fn fill(&self,f:&Fields)->Res{
        element(&self.document,"be-protocol")?.unchecked_into::<HtmlSelectElement>().set_value(&f.protocol);
        crate::controls::sync(element(&self.document,"be-protocol")?.unchecked_ref())?;
        for (id,v) in [("be-host",&f.host),("be-port",&f.port),("be-path",&f.path),("be-label",&f.label),("token",&f.password)]{
            field(&self.document,id)?.set_value(v)
        }
        Ok(())
    }
    pub(super) fn reload_language(&mut self)->Res{
        if self.route!=Some(Route::Setup){return self.reload_preferences(false)}
        let doc=&self.document;
        let value=|id|field(doc,id).map(|v|v.value());
        let f=Fields{protocol:element(doc,"be-protocol")?.unchecked_into::<HtmlSelectElement>().value(),
            host:value("be-host")?,port:value("be-port")?,path:value("be-path")?,label:value("be-label")?,password:value("token")?};
        self.reload_preferences(false)?;
        self.fill(&f)?;
        self.schedule()
    }
    fn values(&self,report:bool)->Res<Option<Backend>>{
        let doc=&self.document;
        let value=|id|field(doc,id).map(|v|v.value());
        let protocol=element(doc,"be-protocol")?.unchecked_into::<HtmlSelectElement>().value();
        let host=value("be-host")?;let port=value("be-port")?;
        let path=value("be-path")?;let password=value("token")?;let label=value("be-label")?;
        let t=|e,c|self.prefs.language.text(e,c);
        let host_error=if host.is_empty(){t("Enter a host","请填写主机")}
            else if host.contains("://"){t("Select the protocol separately","主机里不要写 http:// 或 https://，协议在左边选")}
            else if host.contains('@'){t("Do not include credentials","主机里不能有用户名或密码，密码请填在“密码”里")}
            else if host.contains(['/', '?','#']){t("Enter the path separately","主机里不要写路径，路径请填在“二级路径”里")}
            else if host.matches(':').count()==1&&host.rsplit(':').next().is_some_and(|v|v.parse::<u32>().is_ok()){t("Enter the port separately","主机里不要写端口，端口请填在右边")}
            else if settings::endpoint_parts(&protocol,&host,None,"").is_none(){t("Invalid host","主机格式不对，请填域名或 IP 地址，例如 192.168.1.1")}else{""};
        let port_error=if port.is_empty(){t("Enter a port","请填写端口")}
            else if !port.bytes().all(|v|v.is_ascii_digit()){t("Numbers only","端口只能是数字")}
            else if port.parse::<u16>().unwrap_or_default()==0{t("Use a port from 1 to 65535","端口要在 1 到 65535 之间")}else{""};
        let path_error=if !path.is_empty()&&!path.starts_with('/'){t("Start with /","二级路径要以 / 开头，例如 /api")}
            else if path.contains(['?','#','\\'])||path.chars().any(char::is_control){t("Invalid path","二级路径里不能有 ?、# 或反斜杠")}else{""};
        let mut ok=true;
        for (id,error) in [("be-host",host_error),("be-port",port_error),("be-path",path_error),("token",if settings::valid_password(&password){""}else{t("Invalid password","密码里有看不见的字符，请重新输入")})]{
            ok&=error.is_empty();
            if report||error.is_empty(){
                set_text(doc,&format!("{id}-error"),error);
                element(doc,id)?.toggle_attribute_with_force("data-invalid",!error.is_empty())?;
            }
        }
        let endpoint=settings::endpoint_parts(&protocol,&host,Some(&port),&path);
        element(doc,"be-save")?.toggle_attribute_with_force("disabled",!ok||endpoint.is_none())?;
        Ok(endpoint.filter(|_|ok).map(|endpoint|Backend{id:self.manager.edit.as_ref().map(|v|v.id.clone()).unwrap_or_default(),endpoint,password,label:(!label.is_empty()).then_some(label)}))
    }
    fn show_form(&mut self,b:Option<Backend>,setup:bool)->Res{
        self.cancel_probe();
        let t=|e,c|self.prefs.language.text(e,c);
        let target=if setup{element(&self.document,"be-setup")?}else{element(&self.document,"be-manager")?};
        let title=if setup{t("Setup","配置")}else if b.is_some(){t("Edit backend","修改后端配置")}else{t("Add backend","添加后端")};
        let close=if setup{String::new()}else{format!("<button data-action=be-close aria-label='{}'>{}</button>",t("Close","关闭"),icons::X_MARK)};
        let mut html=format!("<header class=dialog-head>{title}{close}</header><form id=backend-form autocomplete=off><div>sing-box gRPC<small>{}</small></div><div class=be-address><label>{}<select id=be-protocol><option value=http>HTTP</option><option value=https>HTTPS</option></select></label>",t("Native gRPC-Web with optional path and password","适用于 sing-box 原生 gRPC-Web 接口（支持可选路径与密钥）"),t("Protocol","协议"));
        for (id,label,hint) in [("be-host",t("Host","主机"),"127.0.0.1"),("be-port",t("Port","端口"),"9090"),("be-path",t("Secondary path (optional)","二级路径 (可选)"),""),("be-label",t("Label","标签"),""),("token",t("Password","密码"),"")]{
            let kind=if id=="token"{"password"}else{"text"};
            let tip=if id=="be-path"{format!(" <span tabindex=0 data-tip='{}'>{}</span>",t("Optional reverse proxy path","反向代理使用的路径，没有则留空"),icons::QUESTION_MARK_CIRCLE)}else{String::new()};
            html.push_str(&format!("<label><span>{label}{tip}</span><input type={kind} id={id} autocomplete=off placeholder='{hint}' aria-describedby={id}-error></label>"));
            if id=="be-port"{html.push_str("</div><small id=be-host-error></small>")}
            if id!="be-host"{html.push_str(&format!("<small id={id}-error></small>"))}
        }
        html.push_str(&format!("<div role=status><span id=be-state></span> <button type=button data-action=be-retry hidden>{}</button></div><footer>",t("Retry","重试")));
        if !setup{html.push_str(&format!("<button type=button data-action=be-list>{}</button>",t("Cancel","取消")))}
        html.push_str(&format!("<button class=be-primary id=be-save type=submit>{}</button></footer></form>",if setup{t("Submit","提交")}else{t("Save","保存")}));
        if setup&&!self.prefs.backends.is_empty(){html.push_str(&format!("<button data-action=be-list>{}</button>",t("Manage backends","管理后端")))}
        if setup{html.push_str(&format!("<label class=be-language><span>{}</span><select id=language><option value=en-US>English</option><option value=zh-CN>简体中文</option></select></label>",t("Panel language","面板语言")))}
        target.set_inner_html(&html);
        if setup{
            let lang=element(&self.document,"language")?.unchecked_into::<HtmlSelectElement>();
            lang.set_value(self.prefs.language.code());
            crate::controls::enhance(&self.document,&lang,t("Panel language","面板语言"))?;
        }
        crate::controls::enhance(&self.document,element(&self.document,"be-protocol")?.unchecked_ref(),t("Protocol","协议"))?;
        self.fill(&Fields::new(b.as_ref()))?;
        self.manager.edit=b;
        if !setup{self.schedule()?}
        Ok(())
    }
    pub(super) fn setup(&mut self)->Res{
        self.show_form(None,true)?;
        if !self.manager.initial&&self.prefs.backends.is_empty()&&!element(&self.document,"app")?.has_attribute("data-login")
            &&!crate::migration::unsafe_storage()&&!self.legacy_blocked(){
            self.manager.initial=true;
            self.check_form(Check::Login(false))?
        }
        Ok(())
    }
    fn legacy_blocked(&self)->bool{
        self.storage.as_ref().is_some_and(|s|s.get_item("setup/api-list").ok().flatten().is_some_and(|v|v!="[]")&&self.prefs.backends.is_empty())
    }
    fn waiting(&mut self,w:Wait)->Res{
        self.manager.wait=w;
        let save=element(&self.document,"be-save")?;
        if w==Wait::Sent{save.set_attribute("aria-disabled","true")}else{save.remove_attribute("aria-disabled")}
    }
    fn probe_error(&self,badge:&str,detail:&str,password:bool)->Res{
        let state=element(&self.document,"be-state")?;
        state.set_attribute("data-phase",if password{"password"}else{"failed"})?;
        state.set_attribute("data-badge",badge)?;
        state.set_text_content(Some(detail));
        state.insert_adjacent_html("afterbegin",&format!("<b>{}{}</b>",icons::EXCLAMATION_TRIANGLE,escape(badge)))
    }
    fn edited(&mut self,id:&str)->Res{
        if self.manager.wait==Wait::No{
            if id=="be-label"{return Ok(())}
            if id=="token"{
                let phase=element(&self.document,"be-state")?.get_attribute("data-phase");
                let refused=phase.as_deref()==Some("failed")&&element(&self.document,"token")?.has_attribute("data-invalid");
                if refused||phase.as_deref()==Some("password"){
                    self.values(false)?;
                    if refused{
                        let l=self.prefs.language;
                        self.probe_error(l.text("Password","需要密码"),l.text("Password required. Save or retry to authenticate.","需要密码，请保存或立即重试以验证"),true)?;
                    }
                    return Ok(())
                }
            }
        }
        self.schedule()
    }
    pub(super) fn schedule(&mut self)->Res{
        self.cancel_probe();
        let serial=self.manager.serial;
        let ready=self.values(false)?.is_some();
        let state=element(&self.document,"be-state")?;
        state.remove_attribute("data-badge")?;
        state.remove_attribute("data-phase")?;
        state.set_text_content(Some(if ready{self.prefs.language.text("Checking…","检查中...")}else{""}));
        self.waiting(if ready{Wait::Auto}else{Wait::No})?;
        let cb=Closure::once_into_js(move||run(|a|{
            if a.manager.serial==serial{a.check_form(Check::Preview)?}
            Ok(())
        }));
        self.window.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(),400)?;
        Ok(())
    }
    fn check_form(&mut self,mode:Check)->Res{
        if self.manager.wait==Wait::Sent&&matches!(mode,Check::Save|Check::Retry){return Ok(())}
        self.cancel_probe();
        let Some(b)=self.values(true)?else{return self.waiting(Wait::No)};
        let serial=self.manager.serial;
        let epoch=self.manager.network_epoch;
        let ctrl=AbortController::new()?;
        self.manager.pending=Some(ctrl.clone());
        let w=self.window.clone();
        set_text(&self.document,"be-state",self.prefs.language.text("Checking…","检查中..."));
        element(&self.document,"be-state")?.remove_attribute("data-phase")?;
        self.waiting(if mode==Check::Save{Wait::Sent}else{Wait::Auto})?;
        let start=monotonic_ms();
        spawn_local(async move{
            let password=(mode!=Check::Preview).then_some(b.password.as_str());
            let result=transport::check_version(&w,&b.endpoint,password,ctrl).await;
            run(move|a|{
                if a.manager.serial!=serial{return Ok(())}
                a.manager.pending=None;
                let lang=a.prefs.language;
                let t=|e,c|lang.text(e,c);
                if a.values(true)?.as_ref()!=Some(&b){return a.schedule()}
                a.waiting(Wait::No)?;
                let doc=&a.document;
                let state=element(doc,"be-state")?;
                let retry=element(doc,"backend-form")?.query_selector("[data-action=be-retry]")?.ok_or("Missing retry")?;
                let save=element(doc,"be-save")?;
                if result.is_ok()&&doc.active_element().is_some_and(|v|v==retry){
                    save.unchecked_ref::<HtmlElement>().focus()?
                }
                retry.toggle_attribute_with_force("hidden",result.is_ok())?;
                match result{
                    Ok(_)=>{
                        state.remove_attribute("data-badge")?;
                        if epoch!=a.manager.network_epoch {
                            state.set_text_content(None);
                            if matches!(mode,Check::Save|Check::Login(_)){a.save_backend(b)?}
                            return Ok(())
                        }
                        state.set_attribute("data-phase","online")?;
                        set_text(doc,"be-state",&format!("{} ",t("Connected","连接正常")));
                        state.insert_adjacent_html("afterbegin",icons::CHECK_CIRCLE)?;
                        state.insert_adjacent_html("beforeend",&format!("<small class=be-latency>· {:.0} ms</small>",monotonic_ms()-start))?;
                        if matches!(mode,Check::Save|Check::Login(_)){a.save_backend(b)?}
                    }
                    Err(err)=>{
                        if mode==Check::Login(true)&&!a.legacy_blocked(){
                            a.fill(&Fields::new(None))?;
                            return a.check_form(Check::Login(false))
                        }
                        let auth=matches!(err.as_str(),"GetVersion HTTP status 401"|"GetVersion HTTP status 403"|"GetVersion gRPC status 16"|"GetVersion gRPC status 7");
                        let late=monotonic_ms()-start>=7900.;
                        let wrong=err.contains("404")||err.ends_with("status 12")||err=="invalid GetVersion response";
                        let (badge,text)=if auth&&mode==Check::Preview{
                            (t("Password","需要密码"),t("Password required. Save or retry to authenticate.","需要密码，请保存或立即重试以验证").to_owned())
                        }else if auth{
                            (t("Auth failed","认证失败"),t("Wrong password: the backend rejected the credentials.","密码不对，后端拒绝了这次请求").to_owned())
                        }else if !w.navigator().on_line(){
                            (t("Unreachable","无法连接"),t("The browser is offline; check your network connection.","浏览器当前处于离线状态，请检查网络连接").to_owned())
                        }else if late{
                            (t("Timed out","连接超时"),t("The backend did not respond in time.","后端没有在规定时间内响应").to_owned())
                        }else if wrong{
                            let raw=err.replace("GetVersion HTTP status","HTTP").replace("GetVersion gRPC status","gRPC");
                            (t("Protocol mismatch","协议或路径不符"),format!("{raw} — {}",t("the address is reachable but is not this API, or the path is wrong.","地址能连上，但对面不是这个 API，或者路径写错了")))
                        }else{
                            (t("Unreachable","无法连接"),t("The backend is unreachable; check that the address and port are correct and that the core is running.","后端连不上，请检查地址与端口是否正确、内核是否在运行").to_owned())
                        };
                        a.probe_error(badge,&text,auth&&mode==Check::Preview)?;
                        if !auth&&doc.active_element().is_some_and(|v|v==save){
                            retry.unchecked_ref::<HtmlElement>().focus()?
                        }
                        save.toggle_attribute_with_force("disabled",!auth)?;
                        if auth&&mode!=Check::Preview{element(doc,"token")?.set_attribute("data-invalid","")?}
                    }
                }
                Ok(())
            })
        });
        Ok(())
    }
    fn save_failed(&self)->bool{
        let message=self.prefs.language.text("Save failed","保存失败");
        if let Some(state)=self.document.get_element_by_id("be-state"){
            let _=state.set_attribute("data-phase","failed");
            state.set_text_content(Some(message));
        }else{ui::notice("backend",message,"failure")}
        false
    }
    fn store_backends(&mut self,mut next:Preferences)->Res<bool>{
        let Some(s)=self.storage.as_ref()else{return Ok(self.save_failed())};
        let current=Preferences::load(&self.window,Some(s));
        if current.backends!=self.prefs.backends||current.active_id!=self.prefs.active_id{
            self.reload_preferences(false)?;
            return Ok(false)
        }
        next.language=current.language;
        next.theme=current.theme;
        for old in &current.backends{
            if next.backend(&old.id).is_none_or(|b|b.password!=old.password)&&crate::migration::erase_legacy_password(s,&old.id).is_err(){
                return Ok(self.save_failed())
            }
        }
        if next.save(Some(s)).is_err(){return Ok(self.save_failed())}
        let changed=next.active_backend()!=self.prefs.active_backend();
        self.adopt_preferences(next);
        if changed{
            self.manager.connected=false;
            self.navigate(true)?;
        }
        Ok(true)
    }
    fn save_backend(&mut self,mut b:Backend)->Res{
        let mut next=self.prefs.clone();
        let setup=self.route==Some(Route::Setup)&&!self.dialog("be-manager")?.open();
        let edited=!b.id.is_empty();
        if let Some(old)=self.manager.edit.as_ref(){
            if next.backend(&old.id)!=Some(old){return Ok(())}
            *next.backends.iter_mut().find(|v|v.id==old.id).unwrap()=b;
        }else{
            let id=if let Some(v)=next.backends.iter().find(|v|v.endpoint==b.endpoint&&v.password==b.password&&v.label==b.label){v.id.clone()}
                else{b.id=next.add_backend(b.endpoint.clone(),b.password.clone());next.backends.last_mut().unwrap().label=b.label;b.id};
            next.active_id=Some(id)
        }
        if self.store_backends(next)?{
            if setup&&self.session.borrow().profile.is_none(){self.change_connection(self.prefs.active_backend().cloned())}
            if edited{
                self.list(true)?;
                ui::notice("backend",self.prefs.language.text("Backend configuration saved successfully","后端配置保存成功"),"ok")
            }
            else{
                self.dialog("be-manager")?.close();
                if setup||self.route==Some(Route::Setup){self.window.location().set_hash("/proxies")?;}
            }
        }
        Ok(())
    }
    fn switch_to(&mut self,id:&str)->Res{
        if self.prefs.backend(id).is_none(){return Ok(())}
        let mut next=self.prefs.clone();next.active_id=Some(id.into());
        if self.store_backends(next)?{
            self.manager.race+=1;
            self.dialog("be-manager")?.close();
            self.dialog("be-failure")?.close();
            if self.route==Some(Route::Setup){self.window.location().set_hash("/proxies")?}
            self.manager.switching=true;
            self.phase=None;
            if let Some(target)=self.prefs.active_backend(){switch_notice(target,self.prefs.language.text("Connecting","正在连接"),"info",self.prefs.language.text("Backend switched","已切换后端"),None,None)}
        }
        Ok(())
    }
    fn delete(&mut self,index:usize)->Res{
        let Some(b)=self.prefs.backends.get(index).cloned()else{return Ok(())};
        let mut next=self.prefs.clone();
        next.remove_backend(&b.id);
        let t=|e,c|self.prefs.language.text(e,c);
        let f=Fields::new(Some(&b));
        let mut msg=format!("{} “{}” ({}:{}){}\n{}",t("Delete backend","确定删除后端"),name(&b),f.host,f.port,t("?","？"),t("The saved address and password will be removed permanently.","保存的地址和密码会一起删除，不能撤销。"));
        if self.prefs.active_backend()==Some(&b){
            msg.push_str(&next.active_backend().map(|v|format!("\n{} “{}”",t("Switch to","将切换到"),name(v))).unwrap_or_else(||t("\nThis is the last backend. You will return to setup.","\n这是最后一个后端，删除后会回到首次连接页。").into()));
        }
        let original=self.prefs.clone();
        spawn_local(async move{
            if ui::ask_delete(&msg).await{run(|a|{
                if a.dialog("be-manager")?.open()&&a.prefs.backends==original.backends&&a.prefs.active_id==original.active_id&&a.store_backends(next)?{
                    if a.prefs.backends.is_empty(){a.dialog("be-manager")?.close();a.window.location().set_hash("/setup")?}else{a.list(true)?}
                }
                Ok(())
            })}
        });
        Ok(())
    }
    pub(super) fn invalidate_reachability(&mut self)->Res {
        self.manager.network_epoch += 1;
        for probe in self.manager.checks.drain(..) { probe.abort(); }
        let offline = self.session.borrow().network == Network::Offline;
        if self.manager.wait != Wait::Sent
            && let Some(state)=self.document.query_selector("#be-manager[open] #be-state")?
            && (!offline || state.get_attribute("data-phase").as_deref()==Some("online")) {
            self.check_form(Check::Preview)?;
        }
        if let Some(ok)=self.document.query_selector("#ui-messages .ok[data-key=switch]")? { ok.remove(); }
        let rows=self.document.query_selector_all(".be-row")?;
        for i in 0..rows.length() {
            let row=rows.item(i).unwrap().unchecked_into::<Element>();
            row.set_attribute("data-phase","unknown")?;
            if let Some(ms)=row.query_selector("button>small")? { ms.set_text_content(None); }
        }
        if !offline {
            for selector in ["#be-manager[open]", "#backend-menu:popover-open"] {
                if let Ok(Some(root))=self.document.query_selector(selector) {
                    self.check_rows(&root)?;
                }
            }
        }
        Ok(())
    }
    fn list(&mut self,manage:bool)->Res{
        self.cancel_probe();
        self.manager.edit=None;
        self.manager.race+=1;
        let t=|e,c|self.prefs.language.text(e,c);
        let mut html=String::new();
        if manage{
            if let Some(setup)=self.document.get_element_by_id("be-setup"){setup.set_text_content(None)}
            self.dialog("be-failure")?.close();
            html=format!("<header class=dialog-head>{}<button data-action=be-close aria-label='{}'>{}</button></header><div class=dialog-body data-sort-list=backends data-sort-axis=y>",t("Backends","后端"),t("Close","关闭"),icons::X_MARK);
        }
        for (i,b) in self.prefs.backends.iter().enumerate(){
            let key=escape(&b.id);
            let current=self.prefs.active_id.as_ref()==Some(&b.id);
            let f=Fields::new(Some(b));
            let address=if manage&&b.label.is_some(){format!("<small>{}:{}</small>",escape(&f.host),f.port)}else{String::new()};
            html.push_str(&format!("<section class=be-row data-sort-item='{i}' aria-current='{current}'>"));
            if manage{html.push_str(&format!("<button data-sort-handle aria-label='{}'>{}</button>",t("Drag","拖动"),icons::CHEVRON_UP_DOWN))}
            html.push_str(&format!("<button data-backend='{key}' data-action='be-switch-{i}'><i class=be-dot></i><span>{} <em>sing-box gRPC</em>{address}</span><small></small></button>",escape(&name(b))));
            if manage{
                for (op,title,icon) in [("edit",t("Edit","修改"),icons::PENCIL_SQUARE),("delete",t("Delete","删除"),icons::TRASH)]{
                    html.push_str(&format!("<button data-backend='{key}' data-action='be-{op}-{i}' aria-label='{title}'>{icon}</button>"))
                }
            }
            html.push_str("</section>");
        }
        let root=if manage{
            if self.prefs.backends.is_empty(){html.push_str(t("No backends","还没有后端"))}
            html.push_str(&format!("</div><button class=be-primary data-action=be-add>{} {}</button>",icons::PLUS,t("Add backend","添加后端")));
            let d=self.dialog("be-manager")?;
            d.set_inner_html(&html);
            if !d.open(){d.show_modal()?}
            d.unchecked_into::<Element>()
        }else{
            let menu=element(&self.document,"backend-menu")?;
            html.push_str(&format!("<button data-action=be-list>{} {}</button>",icons::COG6_TOOTH,t("Manage backends","管理后端")));
            menu.set_inner_html(&html);
            let style=menu.unchecked_ref::<HtmlElement>().style();
            style.remove_property("max-height")?;
            let top=menu.get_bounding_client_rect().top();
            let height=self.window.inner_height()?.as_f64().unwrap_or(360.);
            style.set_property("max-height",&format!("{}px",(height-top-8.).max(48.)))?;
            menu
        };
        self.check_rows(&root)
    }
    fn check_rows(&mut self,root:&Element)->Res {
        let network=self.session.borrow().network;
        for (i,b) in self.prefs.backends.iter().enumerate(){
            let Some(row)=root.query_selector(&format!(".be-row[data-sort-item='{i}']"))? else{continue};
            if self.prefs.active_backend()==Some(b){
                if network!=Network::Ready {row.set_attribute("data-phase","unknown")?;continue}
                let phase=self.session.borrow().phase;
                row.set_attribute("data-phase",match phase{Phase::Online=>"online",Phase::Connecting=>"connecting",_=>"failed"})?;
                if phase==Phase::Online&&let Some(ms)=row.query_selector("button>small")?{ms.set_text_content(Some(&format!("{:.0} ms",self.session.borrow().data.probe_ms)))}
            }else{
                row.set_attribute("data-phase","connecting")?;let b=b.clone();let w=self.window.clone();
                let c=AbortController::new()?;
                let epoch=self.manager.network_epoch;
                self.manager.checks.push(c.clone());
                spawn_local(async move{
                    let start=monotonic_ms();
                    let ok=transport::probe(&w,&b.endpoint,&b.password,c).await.is_ok();
                    if !row.is_connected() || APP.with(|slot|slot.borrow().as_ref().is_none_or(|a|a.borrow().manager.network_epoch!=epoch)){return}
                    let _=row.set_attribute("data-phase",if ok{"online"}else if network==Network::Offline{"unknown"}else{"failed"});
                    if ok&&let Ok(Some(ms))=row.query_selector("button>small"){ms.set_text_content(Some(&format!("{:.0} ms",monotonic_ms()-start)))}
                });
            }
        }
        Ok(())
    }
    fn race(&mut self){
        self.manager.race+=1;
        let serial=self.manager.race;
        let others=self.prefs.backends.iter().filter(|b|self.prefs.active_backend()!=Some(b)).cloned().collect::<Vec<_>>();
        let left=Rc::new(Cell::new(others.len()));
        for b in others{
            let w=self.window.clone();let left=left.clone();
            spawn_local(async move{
                let Ok(c)=AbortController::new()else{return};
                let ok=transport::probe(&w,&b.endpoint,&b.password,c).await.is_ok();
                run(|a|{
                    if serial!=a.manager.race||!a.dialog("be-failure")?.open(){return Ok(())}
                    if ok{return a.switch_to(&b.id)}
                    left.set(left.get()-1);
                    if left.get()==0{ui::notice("race",a.prefs.language.text("No available backends","其他后端也都连不上"),"failure")}
                    Ok(())
                })
            });
        }
    }
    pub(super) fn backend_action(&mut self,action:&str)->Res{
        if let Some(menu)=self.document.get_element_by_id("backend-menu")&&menu.matches(":popover-open")?{
            menu.unchecked_into::<HtmlElement>().hide_popover()?;
        }
        match action{
            "be-list"=>self.list(true),
            "be-add"=>self.show_form(None,false),
            "be-close"=>{self.dialog("be-manager")?.close();Ok(())},
            "be-retry"=>self.check_form(Check::Retry),
            "be-submit"|"be-enter"=>self.check_form(Check::Save),
            "be-try"=>{self.change_connection(self.prefs.active_backend().cloned());self.refresh()},
            "be-race"=>{self.race();Ok(())},
            _=>{
                let Some((op,id))=action.split_once(':')else{return Ok(())};
                let Some(i)=self.prefs.backends.iter().position(|b|b.id==id)else{return Ok(())};
                let Some(b)=self.prefs.backends.get(i).cloned()else{return Ok(())};
                match op{
                    "be-edit"=>{
                        if let Some(setup)=self.document.get_element_by_id("be-setup"){setup.set_text_content(None)}
                        self.dialog("be-failure")?.close();
                        let d=self.dialog("be-manager")?;
                        self.show_form(Some(b),false)?;
                        if !d.open(){d.show_modal()?}
                        Ok(())
                    },
                    "be-delete"=>self.delete(i),
                    "be-switch"=>self.switch_to(&b.id),
                    _=>Ok(())
                }
            }
        }
    }
    pub(super) fn phase_changed(&mut self,phase:Phase)->Res{
        let fail=self.dialog("be-failure")?;
        if phase==Phase::Online{self.manager.connected=true;}
        if self.manager.switching&&phase!=Phase::Connecting&&let Some(b)=self.prefs.active_backend(){
            self.manager.switching=false;
            let l=self.prefs.language;
            let (msg,kind,latency,version)=if phase==Phase::Online{
                let session=self.session.borrow();
                (l.text("Connected","连接正常"),"ok",Some(format!("{:.0} ms",session.data.probe_ms)),session.data.version.as_ref().map(|v|v.version.clone()))
            }else{(l.text("Unavailable","无法连接"),"failure",None,None)};
            if phase!=Phase::Online || self.session.borrow().network==Network::Ready {
                switch_notice(b,msg,kind,l.text("Backend switched","已切换后端"),latency,version);
            } else {ui::notice("switch","","")}
        }
        if let Some(b)=self.prefs.active_backend(){
            set_text(&self.document,"be-current",&name(b));
            if let Some(v)=self.document.get_element_by_id("be-version"){
                let session=self.session.borrow();
                v.set_text_content(session.data.version.as_ref().filter(|_|phase==Phase::Online).map(|v|v.version.as_str()))
            }
        }
        if self.manager.connected||self.route==Some(Route::Setup)||matches!(phase,Phase::Online|Phase::Idle){
            fail.close();return Ok(())
        }
        if self.dialog("be-manager")?.open()||phase==Phase::Connecting&&!fail.open(){return Ok(())}
        let Some(b)=self.prefs.active_backend()else{return Ok(())};
        let t=|e,c|self.prefs.language.text(e,c);
        let i=self.prefs.backends.iter().position(|v|v==b).unwrap();
        let key=escape(&b.id);
        let mut html=format!("<header>{} {}</header><div>{}</div><small>{}</small><p>{}</p><footer><button class=be-primary data-action=be-try>{}</button><button data-backend='{key}' data-action=be-edit-{i}>{}</button></footer>",
            icons::EXCLAMATION_TRIANGLE,t("Connection failed","连接失败"),escape(&name(b)),escape(&b.endpoint),
            if phase==Phase::Rejected{t("Authentication failed","认证失败")}else if self.session.borrow().network==Network::Offline{t("The browser is offline; check your network connection.","浏览器当前处于离线状态，请检查网络连接")}else{t("Check host, port and running core.","后端连不上，请检查地址与端口是否正确、内核是否在运行")},
            if phase==Phase::Connecting{t("Connecting…","正在连接...")}else{t("Retry","重试")},t("Edit backend","修改后端配置"));
        if self.prefs.backends.len()>1{
            html.push_str(&format!("<h4>{}</h4>",t("Switch backend","切换到其他后端")));
            for (j,other) in self.prefs.backends.iter().enumerate(){
                if i!=j{html.push_str(&format!("<button data-backend='{}' data-action=be-switch-{j}>{}<span>{}</span>{}</button>",escape(&other.id),icons::SERVER,escape(&name(other)),icons::CHEVRON_RIGHT))}
            }
            html.push_str(&format!("<button data-action=be-race>{}</button>",t("First available backend","切换到第一个可用的后端")))
        }
        html.push_str(&format!("<button data-action=be-list>{}</button>",t("Manage backends","管理后端")));
        fail.set_inner_html(&html);
        if !fail.open(){fail.show_modal()?;fail.focus()?}
        Ok(())
    }
    pub(super) fn install(&mut self,host:&HtmlElement)->Res{
        let dialog=self.dialog("be-manager")?;
        self.listeners.push(Listener::capture(&self.window,"keydown",|e|{
            if e.unchecked_ref::<web_sys::KeyboardEvent>().key()=="Escape"&&e.target().is_some_and(|v|v.dyn_ref::<Element>().is_some_and(|el|el.closest("#be-failure").ok().flatten().is_some())){e.prevent_default();e.stop_propagation()}
        })?);
        self.listeners.push(Listener::new(self.dialog("be-failure")?.as_ref(),"cancel",|e|e.prevent_default())?);
        self.listeners.push(Listener::new(&dialog,"close",|_|{
            run(|a|{
                if a.dialog("be-manager")?.open(){return Ok(())}
                a.cancel_probe();
                a.manager.edit=None;
                a.dialog("be-manager")?.set_text_content(None);
                if a.route==Some(Route::Setup)&&a.document.get_element_by_id("backend-form").is_none(){a.show_form(None,true)?}
                a.phase=None;Ok(())
            });
            spawn_local(async{
                let Some(doc)=web_sys::window().and_then(|w|w.document())else{return};
                if doc.active_element().is_none_or(|e|e.tag_name()=="BODY")
                    &&let Some(b)=doc.query_selector("#px-back button").ok().flatten(){
                    let _=b.unchecked_into::<web_sys::HtmlElement>().focus();
                }
            });
        })?);
        self.listeners.push(Listener::new(element(&self.document,"backend-menu")?.as_ref(),"toggle",|e|{
            if e.target().is_some_and(|t|t.unchecked_into::<Element>().matches(":popover-open").unwrap_or(false)){run(|a|a.list(false))}
        })?);
        self.listeners.push(Listener::new(host,"input",|e|{
            if let Some(t)=e.target().and_then(|v|v.dyn_into::<Element>().ok())&&t.closest("#backend-form").ok().flatten().is_some(){run(|a|a.edited(&t.id()))}
        })?);
        self.listeners.push(Listener::new(host,"keydown",|e|{
            let k=e.unchecked_ref::<web_sys::KeyboardEvent>();
            if k.key()!="Enter"{return}
            if k.repeat()&&e.target().is_some_and(|t|t.unchecked_into::<Element>().closest("#backend-form button").ok().flatten().is_some()){e.prevent_default();return}
            if e.target().is_some_and(|t|{let t=t.unchecked_into::<Element>();t.tag_name()=="INPUT"&&t.closest("#be-start #backend-form").ok().flatten().is_some()}){
                e.prevent_default(); // 不走浏览器自带的提交，不然分不清是格子里的回车还是点按钮
                if k.is_composing()||k.key_code()==229||k.repeat(){return}
                run(|a|a.backend_action("be-enter"))
            }
        })?);
        self.listeners.push(Listener::new(&dialog,"keydown",|e|{
            let key=e.unchecked_ref::<web_sys::KeyboardEvent>();
            if key.key()=="Tab"&&!key.shift_key()
                &&let Some(save)=e.target().and_then(|v|v.dyn_into::<Element>().ok())
                &&save.id()=="be-save"&&save.has_attribute("aria-disabled")
                &&let Ok(Some(close))=save.owner_document().unwrap().query_selector("#be-manager [data-action=be-close]"){
                e.prevent_default();
                let _=close.unchecked_ref::<HtmlElement>().focus();
            }
            if key.key()=="Enter"&&e.target().is_some_and(|t|t.unchecked_into::<Element>().tag_name()=="INPUT"){e.prevent_default()}
        })?);
        for kind in ["pointerdown","pointermove","pointerup","pointercancel"]{
            self.listeners.push(Listener::new(&dialog,kind,move|e|run(|a|{
                let p=e.unchecked_ref::<PointerEvent>();
                if kind=="pointerdown"{
                    if let Some(el)=e.target(){a.manager.drag=SortDrag::start(el.unchecked_ref(),p)?}
                }else if let Some(drag)=a.manager.drag.as_mut().filter(|d|d.matches(p)){
                    let mv=if kind=="pointercancel"{None}else{drag.update(p)?};
                    if kind!="pointermove"{
                        a.manager.drag=None;
                        if let Some(m)=mv&&m.from!=m.to&&m.from<a.prefs.backends.len()&&m.to<a.prefs.backends.len(){
                            let mut next=a.prefs.clone();
                            let item=next.backends.remove(m.from);next.backends.insert(m.to,item);
                            if a.store_backends(next)?{a.list(true)?}
                        }
                    }
                }
                Ok(())
            }))?);
        }
        Ok(())
    }
}
