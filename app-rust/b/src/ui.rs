// Shared state-preserving updates. Do not replace an input, pointer target or scroller
// just because the latest traffic sample changed.
use crate::{connection_fields::escape, icons};
use wasm_bindgen::{JsCast,JsValue};
use web_sys::{Element,Node};
type Result<T=()>=std::result::Result<T,JsValue>;
pub fn patch(parent:&Element,html:&str)->Result {
    // Template contents are inert, so comparison never starts an image request.
    let stage=parent.owner_document().ok_or("detached")?.create_element("template")?
        .unchecked_into::<web_sys::HtmlTemplateElement>();
    stage.set_inner_html(html);
    children(parent,stage.content().as_ref())
}
fn children(parent:&Element, stage:&Node)->Result {
    let mut old=parent.first_child();
    while let Some(new)=stage.first_child(){
        if let Some(node)=old.as_ref() {
            let next=node.next_sibling();
            if node.node_type()==Node::TEXT_NODE && new.node_type()==Node::TEXT_NODE {
                if node.node_value()!=new.node_value(){node.set_node_value(new.node_value().as_deref());}
            } else if let (Some(a),Some(b))=(node.dyn_ref::<Element>(),new.dyn_ref::<Element>())
                && a.tag_name()==b.tag_name() && a.get_attribute("data-id")==b.get_attribute("data-id") {
                if !a.is_equal_node(Some(b)){
                    for k in a.get_attribute_names().iter().filter_map(|k|k.as_string()){
                        if !b.has_attribute(&k) && k!="data-broken" {a.remove_attribute(&k)?;}
                    }
                    for k in b.get_attribute_names().iter().filter_map(|k|k.as_string()){
                        if let Some(v)=b.get_attribute(&k) && a.get_attribute(&k).as_ref()!=Some(&v){
                            if k=="src"{a.remove_attribute("data-broken")?;}
                            a.set_attribute(&k,&v)?;
                        }
                    }
                    children(a,b)?;
                }
            }else{parent.replace_child(&new,node)?;}
            old=next;
            if new.parent_node().as_ref()==Some(stage){stage.remove_child(&new)?;}
        }else{parent.append_child(&new)?;}
    }
    while let Some(node)=old {
        old=node.next_sibling();
        if !node.dyn_ref::<Element>().is_some_and(|e|e.has_attribute("data-retiring")){
            parent.remove_child(&node)?;
        }
    }
    Ok(())
}
pub fn notice(id:&str,text:&str,kind:&str){
    render_notice(id,text,kind,None)
}
pub fn save_failed(){
    let chinese = web_sys::window().and_then(|w|w.document()).and_then(|d|d.document_element())
        .and_then(|e|e.get_attribute("lang")).is_some_and(|v|v.starts_with("zh"));
    notice(crate::save_notice::ID, crate::save_notice::message(chinese), "failure");
}
pub struct Switched<'a>{pub title:&'a str,pub name:&'a str,pub address:Option<&'a str>,pub latency:Option<String>,pub version:Option<String>}
pub fn switch_notice(s:&Switched,status:&str,kind:&str){
    render_notice("switch",status,kind,Some(s))
}
fn render_notice(id:&str,text:&str,kind:&str,switch:Option<&Switched>){
    let Some(doc)=web_sys::window().and_then(|w|w.document()) else{return};
    let Some(host)=doc.get_element_by_id("ui-messages") else{return};
    let mut current=host.first_element_child();
    while let Some(el)=current {
        if el.get_attribute("data-key").as_deref()==Some(id){
            if switch.is_none() && !text.is_empty() && el.class_name()==kind {
                let existing = if kind=="info" || kind=="failure" {
                    el.query_selector("span").ok().flatten().and_then(|label|label.text_content())
                } else { None };
                match crate::notice_rule::action(kind,text,existing.as_deref()) {
                    crate::notice_rule::NoticeAction::UpdateText => {
                        if let Ok(Some(label))=el.query_selector("span"){label.set_text_content(Some(text));}
                        return
                    }
                    crate::notice_rule::NoticeAction::Keep => return,
                    crate::notice_rule::NoticeAction::Replace => {}
                }
            }
            el.remove();break
        }
        current=el.next_element_sibling();
    }
    if text.is_empty(){return}
    let Ok(el)=doc.create_element("div") else{return};
    el.set_class_name(kind);
    let _=el.set_attribute("data-key",id);
    let _=el.set_attribute("role",if kind=="failure"{"alert"}else{"status"});
    let icon=match kind{"ok"=>icons::CHECK,"info"=>icons::INFORMATION_CIRCLE,_=>icons::EXCLAMATION_TRIANGLE};
    el.set_inner_html(&format!(r#"<i>{icon}</i><span></span><button aria-label="关闭 / Close">{}</button>"#,icons::X_MARK));
    let Ok(Some(label))=el.query_selector("span") else{return};
if let Some(s)=switch{
    let busy=kind=="info";
    let mark=match kind{"info"=>"<span class=ui-spin></span>","ok"=>icons::CHECK_CIRCLE,_=>icons::EXCLAMATION_TRIANGLE};
    let dots=if busy{"<span class=switch-dots>...</span>"}else{""}; // 桌面是“正在连接...”，手机不带点
    let address=s.address.map(|v|format!("<span class=switch-address><b> · </b>{}</span>",escape(v))).unwrap_or_default();
    let latency=s.latency.as_ref().filter(|_|!busy).map(|v|format!("<small><b> · </b>{v}</small>")).unwrap_or_default();
    let version=s.version.as_ref().filter(|_|!busy).map(|v|format!("<span class=switch-version>sing-box {}</span>",escape(v))).unwrap_or_default();
    label.set_inner_html(&format!("<span class=switch-title>{}{}</span><span class=switch-name>{}</span>{address}<span class=switch-state>{mark}<b> · </b><span>{}{dots}</span>{latency}{version}</span>",
        icons::ARROWS_RIGHT_LEFT,escape(s.title),escape(s.name),escape(text)));
}else{label.set_text_content(Some(text))}
    let _=host.insert_before(&el,host.first_child().as_ref());
    if kind!="info" && reduced_motion() && let Some(w)=web_sys::window(){
        let done=wasm_bindgen::closure::Closure::once_into_js(move ||el.remove());
        let _=w.set_timeout_with_callback_and_timeout_and_arguments_0(done.unchecked_ref(),3000);
    }
    raise_notice_layer(&host);
}
fn raise_notice_layer(host:&Element){
    let popover=host.unchecked_ref::<web_sys::HtmlElement>();
    let open=host.matches(":popover-open").unwrap_or(false);
    let dialog_open=host.owner_document().and_then(|d|d.query_selector("dialog[open]").ok().flatten()).is_some();
    if crate::notice_rule::reshow_notice_layer(open,dialog_open){
        let _=popover.hide_popover();
    }
    let _=popover.show_popover();
}
pub fn reduced_motion()->bool{
    web_sys::window().and_then(|w|w.match_media("(prefers-reduced-motion: reduce)").ok().flatten()).is_some_and(|m|m.matches())
}
pub fn confirmation(id:&str,title:&str,cancel:&str,ok:&str)->String{
    format!(r#"<dialog id="{id}" class="ui-dialog ui-confirm"><div class="dialog-body"><p>{}</p><div class="ui-confirm-actions"><button autofocus data-close-dialog>{cancel}</button><button data-confirm>{ok}</button></div></div></dialog>"#,escape(title))
}

// Keep the modal inert to new actions through its exit. Only visual
// dismissal waits for this timer. No backend work is attached to it.
pub fn dismiss_panel(dialog:&web_sys::HtmlDialogElement){
    if reduced_motion(){dialog.close();return}
    if dialog.has_attribute("data-leaving"){return}
    let _=dialog.set_attribute("data-leaving","");
    let d=dialog.clone();
    let finish=wasm_bindgen::closure::Closure::once_into_js(move ||{
        if d.has_attribute("data-leaving"){
            d.close();
            let _=d.remove_attribute("data-leaving");
        }
    });
    let _=web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(finish.unchecked_ref(),260);
}

struct Row{el:Element,height:f64,body:Option<Element>}
pub struct Expansion(Vec<Row>);
impl Expansion {
    pub fn capture(root:&Element,selector:&str)->Result<Self>{
        let mut rows=Vec::new();
        let nodes=root.query_selector_all(selector)?;
        let animate=!reduced_motion();
        let bottom=root.client_height() as f64+512.;
        for i in 0..nodes.length(){
            let el=nodes.item(i).unwrap().unchecked_into::<Element>();
            let r=el.get_bounding_client_rect();
            if animate && r.bottom()>0. && r.top()<bottom {
                rows.push(Row{height:r.height(),body:el.query_selector(":scope > .px-body")?,el:el.clone()});
            }
        }
        // Sample the current interpolated height first, then cancel before
        // laying out the next state. A reversal starts at that exact height.
        for row in &rows{
            if let Some(old)=row.el.query_selector("[data-retiring]")?{old.remove();}
            if let Ok(get)=js_sys::Reflect::get(&row.el,&"getAnimations".into())?.dyn_into::<js_sys::Function>(){
                for animation in js_sys::Array::from(&get.call0(&row.el)?).iter(){
                    if let Ok(cancel)=js_sys::Reflect::get(&animation,&"cancel".into())?.dyn_into::<js_sys::Function>(){
                        cancel.call0(&animation)?;
                    }
                }
            }
        }
        Ok(Self(rows))
    }
    pub fn play(self)->Result{
        let opts=js_sys::Object::new();
        js_sys::Reflect::set(&opts,&"duration".into(),&260.into())?;
        js_sys::Reflect::set(&opts,&"easing".into(),&"cubic-bezier(.34,.1,.2,1)".into())?;
        let sizes:Vec<_>=self.0.iter().map(|r|r.el.get_bounding_client_rect().height()).collect();
        for (Row{el,height,body},end) in self.0.into_iter().zip(sizes){
            if !el.is_connected() || (height-end).abs()<1.{continue}
            if height>end && let Some(old)=body && !old.is_connected(){
                // The retired grid is visual only. Keep its images and scroll
                // position instead of cloning or requesting them again.
                old.set_attribute("inert","")?;
                old.set_attribute("data-retiring","")?;
                old.set_class_name("ui-retiring");
                el.append_child(&old)?;
                let finish=wasm_bindgen::closure::Closure::once_into_js(move ||old.remove());
                web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(finish.unchecked_ref(),260)?;
            }
            let frames=js_sys::Object::new();
            let values=js_sys::Array::of2(&format!("{height}px").into(),&format!("{end}px").into());
            js_sys::Reflect::set(&frames,&"height".into(),&values)?;
            if let Ok(animate)=js_sys::Reflect::get(&el,&"animate".into())?.dyn_into::<js_sys::Function>(){
                let _=animate.call2(&el,&frames,&opts);
            }
        }
        Ok(())
    }
}

// Keep only business identifiers, never the live DOM tree. A reused element
// can represent another row, action, group or folder before click arrives.
pub struct Press {
    pub id:i32,
    pub started:f64,
    pub secondary:bool,
    pub generation:u64,
    pub epoch:u64,
    target:Vec<Option<String>>,
}
impl Press {
    fn target(el:&Element)->Result<Vec<Option<String>>>{
        ["data-p","data-group","data-node","data-link","data-tab","data-folder",
         "data-edit","data-rule","data-confirm","data-op","data-id","data-key"]
            .iter().map(|name|Ok(el.closest(&format!("[{name}]"))?
                .and_then(|e|e.get_attribute(name)))).collect()
    }
    pub fn start(el:&Element,p:&web_sys::PointerEvent,s:&crate::session::Session)->Result<Self>{
        Ok(Self{id:p.pointer_id(),started:p.time_stamp(),secondary:p.button()==2,generation:s.generation,
            epoch:s.proxy_epoch,target:Self::target(el)?})
    }
    pub fn accepts(press:Option<&Self>,el:&Element,event:&web_sys::Event,s:&crate::session::Session)->Result<bool>{
        let pointer=event.dyn_ref::<web_sys::PointerEvent>();
        // Keyboard activation and accessibility clicks have no pointer sequence.
        let physical=event.dyn_ref::<web_sys::MouseEvent>().is_some_and(|e|e.detail()>0)
            || pointer.is_some_and(|p|!p.pointer_type().is_empty());
        let Some(origin)=press else{return Ok(!physical)};
        Ok((!origin.secondary || event.type_()=="contextmenu") && origin.generation==s.generation && origin.epoch==s.proxy_epoch
            // Synthesized clicks may omit or remap the release pointer ID.
            && origin.target==Self::target(el)?)
    }
}
// The browser can synthesize click several tasks after touchend. A click
// consumes the press synchronously. This deadline only handles missing clicks.
pub const CLICK_FALLBACK_MS:i32=500;

// Keep cancellation local to this dialog. A page change never counts as consent.
pub async fn ask(message:&str)->bool{
    confirm_settings(message,"",None).await.0
}
pub async fn ask_delete(message:&str)->bool{confirm_settings(message,"delete",None).await.0}
pub async fn confirm_settings(message:&str,action:&str,skip:Option<bool>)->(bool,bool){
    async fn show(message:&str,action:&str,skip:Option<bool>)->Result<(bool,bool)>{

        let doc=web_sys::window().and_then(|w|w.document()).ok_or("document")?;
        let body=doc.body().ok_or("body")?;
        if doc.get_element_by_id("shared-confirm").is_some(){return Ok((false,false))}
        let zh=doc.document_element().and_then(|e|e.get_attribute("lang")).is_some_and(|v|v.starts_with("zh"));
        let delete=action=="delete";
        let html=confirmation("shared-confirm",message,if zh{"取消"}else{"Cancel"},if delete{if zh{"删除"}else{"Delete"}}else if zh{"确定"}else{"Confirm"});
        body.insert_adjacent_html("beforeend",&html)?;
        let dialog=doc.get_element_by_id("shared-confirm").unwrap().unchecked_into::<web_sys::HtmlDialogElement>();
        let title=match action{
            "history"=>if zh{"清空连接历史"}else{"Clear connection history"},
            "delete"=>if zh{"删除后端"}else{"Delete backend"},
            "reset"=>if zh{"恢复默认设置"}else{"Reset settings"},
            "export"=>if zh{"导出设置"}else{"Export settings"},
            "import"=>if zh{"导入设置"}else{"Import settings"},
            _=>""
        };
        if !title.is_empty(){dialog.query_selector("p")?.ok_or("body")?.insert_adjacent_html("beforebegin",&format!("<strong>{title}</strong>"))?}
        if action=="import"{dialog.set_attribute("data-import","")?}
        if let Some(on)=skip{

            dialog.query_selector("p")?.unwrap().insert_adjacent_html("afterend",&format!("<label><input id=confirm-auto type=checkbox {}>{}</label>",if on{"checked"}else{""},if zh{"不再提示，以后自动应用"}else{"Apply automatically without asking again"}))?;
        }
        let close=js_sys::Promise::new(&mut |resolve,_|{dialog.set_onclose(Some(&resolve));});
        let d=dialog.clone();
        let _click=crate::browser::Listener::new(&dialog,"click",move|e|{
            if let Some(el)=e.target().and_then(|t|t.dyn_into::<Element>().ok()){
                if el.has_attribute("data-confirm"){d.close_with_return_value("ok")}
                else if el.has_attribute("data-close-dialog")||el.id()=="shared-confirm"{d.close()}
                // Background tabs can defer the native close event until visible.
                if !d.open()&&let Some(resolve)=d.onclose(){let _=resolve.call0(&JsValue::NULL);}
            }
        })?;
        if dialog.show_modal().is_err(){dialog.remove();return Ok((false,false))}
        let _=wasm_bindgen_futures::JsFuture::from(close).await;
        let on=dialog.query_selector("#confirm-auto:checked")?.is_some();
        dialog.remove();
        Ok((dialog.return_value()=="ok",on))
    }
    show(message,action,skip).await.unwrap_or_default()
}
