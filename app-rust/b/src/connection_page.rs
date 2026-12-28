use crate::{browser::Listener, connection_fields::*, icons, logs::words, session::Session, settings::Language, wire::ConnectionRow as Row};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use wasm_bindgen::{JsCast,JsValue};
use web_sys::{Document,Element,HtmlInputElement,Storage,Event};
type Result<T=()> = std::result::Result<T,JsValue>;
const KEY:&str="nodekeep-rust-b/connections-v1";
#[derive(Default)]
struct State {
 cfg:Options, all:bool, search:String, sources:Option<BTreeSet<String>>,
 revision:Option<(u64,u64,bool)>,card:bool, rows:Vec<(Rc<Row>,bool)>,backend:String,
}
pub struct Page{
 root:Element,session:Rc<RefCell<Session>>,lang:Language,storage:Option<Storage>,
 state:RefCell<State>,listeners:RefCell<Vec<Listener>>,
}
fn selected(b:bool)->&'static str{if b{" selected"}else{""}}
fn checked(b:bool)->&'static str{if b{" checked"}else{""}}
fn option(k:&str,v:&str,c:bool)->String{format!(r#"<option value="{}"{}>{}</option>"#,escape(k),selected(c),escape(v))}
fn button(id:&str,name:&str,icon:&str)->String{format!(r#"<button type="button" data-op="{id}" aria-label="{name}" title="{name}">{icon}</button>"#)}
impl Page{
 pub fn mount(doc:&Document,session:Rc<RefCell<Session>>,lang:Language,storage:Option<Storage>)->Result<Rc<Self>>{
 let root=doc.get_element_by_id("connections").ok_or(JsValue::NULL)?;
 let cfg=storage.as_ref().and_then(|s|s.get_item(KEY).ok().flatten()).and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
 let page=Rc::new(Self{root,session,lang,storage,state:RefCell::new(State{cfg,..Default::default()}),listeners:RefCell::new(vec![])});
 let t=|a,b|lang.text(a,b);
 page.root.set_inner_html(&format!(r#"<div class="cn-tools"><div class="cn-tabs"><button data-op="active"></button><button data-op="all"></button></div>
 <input id="cn-search" type="search" list="cn-history" autocomplete="off" placeholder="{}"><datalist id="cn-history"></datalist>
 <div class="cn-actions">{}{}{}{}{}</div></div>
 <div id="cn-settings" hidden></div><div id="cn-message" role="status"></div>
 <div id="cn-scroll"><div id="cn-list"></div></div><div id="cn-detail"></div>"#,
 t("Search","搜索"),button("sources",t("Source IP","来源 IP"),icons::SERVER),button("quick",t("Quick filter","快速过滤"),icons::LINK),
 button("pause",t("Pause","暂停"),icons::PAUSE),button("settings",t("Settings","设置"),icons::WRENCH_SCREWDRIVER),button("batch",t("Close connections","断开连接"),icons::LINK_SLASH)));
 for name in ["click","input","change","contextmenu","keydown"]{
 let weak=Rc::downgrade(&page);
 page.listeners.borrow_mut().push(Listener::new(&page.root,name,move|e|{if let Some(p)=weak.upgrade(){let _=p.event(e);}})?);
 }
 page.history()?;
 Ok(page)
 }
 fn find(&self,sel:&str)->Result<Element>{self.root.query_selector(sel)?.ok_or(JsValue::NULL)}
 fn save(&self,s:&State){
 if let Some(store)=&self.storage && let Ok(json)=serde_json::to_string(&s.cfg){let _=store.set_item(KEY,&json);}
 }
 fn history(&self)->Result{
 self.find("#cn-history")?.set_inner_html(&self.state.borrow().cfg.history.iter().map(|v|option(v,v,false)).collect::<String>());Ok(())
 }
 fn panel(&self,op:&str)->Result{
 let panel=self.find("#cn-settings")?;
 if panel.get_attribute("data-panel").as_deref()==Some(op)&&!panel.has_attribute("hidden"){panel.set_attribute("hidden","")?;return Ok(())}
 let s=self.state.borrow(); let c=&s.cfg;let t=|a,b|self.lang.text(a,b);
 let mut html=String::new();
 if op=="sources"{
 let session=self.session.borrow();let data=session.data.connections.published();
 html+=&button("any",t("Any","不限"),t("Any","不限"));html+=&button("none",t("None","清空"),t("None","清空"));
 for ip in data.active.values().chain(data.closed.iter()).map(|r|address(&r.source).0).collect::<BTreeSet<_>>(){
 html+=&format!(r#"<label><input type="checkbox" data-field="ip" value="{}"{}>{} ({})</label>"#,escape(ip),checked(s.sources.as_ref().is_none_or(|a|a.contains(ip))),escape(&c.label(ip,&s.backend)),escape(ip));
 }
 }else{
 html+=&format!(r#"<label>{}<select data-field="mode">{}{}{}</select></label>"#,t("Layout","布局"),option("auto",t("Auto","自动"),c.mode=="auto"),option("table",t("Table","表格"),c.mode=="table"),option("card",t("Card","卡片"),c.mode=="card"));
 for (id,name,v) in [("hidden",t("Search hidden columns","搜索隐藏列"),c.hidden),("full",t("Full chain","完整代理链"),c.full),("reverse",t("Reverse chain","反转代理链"),c.reverse),("closed",t("Closed only","只看已关闭"),c.closed_only)]{
 html+=&format!(r#"<label><input data-field="{id}" type="checkbox"{}>{name}</label>"#,checked(v));
 }
 html+=&format!(r#"<label>{}<input data-field="exclude" value="{}"></label><label>{}<textarea data-field="labels" placeholder="IP=label">{}</textarea></label>"#,t("Quick filter","快速过滤"),escape(&c.exclude),t("Source labels · one per line","来源标签 · 每行一项"),escape(c.labels.get(&s.backend).map(String::as_str).unwrap_or("")));
 html+=&self.layout_settings(&s);
 }
 panel.set_inner_html(&html);panel.set_attribute("data-panel",op)?;panel.remove_attribute("hidden")?;Ok(())
 }
 fn event(self:&Rc<Self>,e:Event)->Result{
 let Some(target)=e.target().and_then(|v|v.dyn_into::<Element>().ok()) else{return Ok(())};
 let mut s=self.state.borrow_mut();
 if target.id()=="cn-search" {
 let value=target.unchecked_ref::<HtmlInputElement>().value();
 match e.type_().as_str(){
 "input"=>s.search=value,
 "change" if !value.is_empty()=>{s.cfg.history.retain(|v|v!=&value);s.cfg.history.insert(0,value);s.cfg.history.truncate(30);self.save(&s);drop(s);return self.history()},
 _=>return Ok(())
 }
 }else if e.type_()=="change"{
 let Some(key)=target.get_attribute("data-field")else{return Ok(())};
 let input=target.dyn_ref::<HtmlInputElement>();let on=input.is_some_and(|i|i.checked());
 let value=js_sys::Reflect::get(&target,&"value".into())?.as_string().unwrap_or_default();
 match key.as_str(){
 "mode"=>s.cfg.mode=value,"hidden"=>s.cfg.hidden=on,"full"=>s.cfg.full=on,"reverse"=>s.cfg.reverse=on,"closed"=>s.cfg.closed_only=on,"exclude"=>s.cfg.exclude=value,
 "labels"=>{let id=s.backend.clone();s.cfg.labels.insert(id,value);},
 "ip"=>{let session=self.session.borrow();let data=session.data.connections.published();
 let set=s.sources.get_or_insert_with(||data.active.values().chain(data.closed.iter()).map(|r|address(&r.source).0.to_string()).collect());
 if on{set.insert(value);}else{set.remove(&value);}},
 _=>self.change_layout(&mut s,&key,&value,on)
 }
 }else if e.type_()=="click"{
 let Some(node)=target.closest("[data-op]")? else{return Ok(())};
 let op=node.get_attribute("data-op").unwrap_or_default();
 match op.as_str(){
 "active"=>s.all=false,"all"=>{if s.all{s.cfg.closed_only=!s.cfg.closed_only;}s.all=true;},
 "pause"=>self.session.borrow_mut().data.connections.toggle(),
 "quick"=>s.cfg.quick=!s.cfg.quick,
 "settings"|"sources"=>{drop(s);return self.panel(&op)},
 "any"|"none"=>{s.sources=if op=="any"{None}else{Some(BTreeSet::new())};self.find("#cn-settings")?.set_attribute("hidden","")?;},
 _=>{drop(s);return self.action(&op,node,e)}
 }
 }else{return Ok(())}
 s.revision=None;self.save(&s);drop(s);
 self.find("#cn-scroll")?.set_scroll_top(0);self.refresh()
 }
 pub fn refresh(&self)->Result{
 let session=self.session.borrow();let c=&session.data.connections;
 let mut s=self.state.borrow_mut();
 let card=s.cfg.mode=="card"||(s.cfg.mode=="auto"&&web_sys::window().unwrap().inner_width()?.as_f64().unwrap_or(1024.)<=768.);
 let rev=(session.generation,session.data.revisions[2],card);
 if s.revision==Some(rev){return Ok(())}
 let backend=session.profile.as_ref().map(|b|b.id.as_str()).unwrap_or("");
 if s.backend!=backend{s.sources=None;s.backend=backend.into();self.find("#cn-settings")?.set_attribute("hidden","")?;self.find("#cn-detail")?.set_text_content(None);}
 s.card=card;s.revision=Some(rev);
 let data=c.published();let cfg=&s.cfg;
 let display=Display{cfg,card,backend,lang:self.lang};
 let search=words(&s.search,"i");let exclude=if cfg.quick{words(&cfg.exclude,"i")}else{vec![]};
 let visible=if card{cfg.lines.iter().flatten().collect::<Vec<_>>()}else{cfg.columns.iter().collect()};
 let mut rows=vec![];let mut counts=[0,0];
 for (closed,items) in [(false,data.active.values().collect::<Vec<_>>()),(true,data.closed.iter().collect())]{
 for r in items{
 if s.sources.as_ref().is_some_and(|v|!v.contains(address(&r.source).0)){continue}
 let matches=|words:&[js_sys::RegExp],all:bool|words.iter().all(|re|KEYS[1..].iter().any(|k|(all||visible.iter().any(|x|x.as_str()==*k))&&re.test(&display.value(r,closed,k))));
 if !exclude.is_empty()&&matches(&exclude,true)||!matches(&search,cfg.hidden){continue}
 counts[closed as usize]+=1;
 if if closed{s.all}else{!s.all||!cfg.closed_only}{rows.push((r.clone(),closed))}
 }}
 let t=|a,b|self.lang.text(a,b);
 let count=|n:usize,total:usize|if n==total{n.to_string()}else{format!("{n}/{total}")};
 for (key,label,n,active) in [("active",t("Active","进行中"),count(counts[0],data.active.len()),!s.all),("all",if cfg.closed_only{t("Closed","已关闭")}else{t("All","全部")},if cfg.closed_only{count(counts[1],data.closed.len())}else{count(counts[0]+counts[1],data.active.len()+data.closed.len())},s.all)]{
 let el=self.find(&format!("[data-op={key}]"))?;el.set_text_content(Some(&format!("{label} {n}")));el.set_attribute("aria-pressed",if active{"true"}else{"false"})?;
 }
 self.find("[data-op=quick]")?.set_attribute("aria-pressed",if cfg.quick{"true"}else{"false"})?;
 let pause=self.find("[data-op=pause]")?;pause.set_inner_html(if c.paused(){icons::PLAY}else{icons::PAUSE});
 let label=if c.paused(){t("Resume","恢复")}else{t("Pause","暂停")};pause.set_attribute("title",label)?;pause.set_attribute("aria-label",label)?;
 s.rows=rows;self.render(&mut s)
 }
 fn layout_settings(&self,_:&State)->String{String::new()}
 fn change_layout(&self,_:&mut State,_:&str,_:&str,_:bool){}
 fn action(self:&Rc<Self>,_:&str,_:Element,_:Event)->Result{Ok(())}
 fn render(&self,s:&mut State)->Result{
 self.find("#cn-list")?.set_text_content(Some(&s.rows.iter().take(100).map(|(r,_)|r.domain.as_str()).collect::<Vec<_>>().join(" ")));Ok(())
 }
}
