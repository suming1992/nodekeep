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
    while let Some(node)=old {old=node.next_sibling();parent.remove_child(&node)?;}
    Ok(())
}
pub fn notice(id:&str,text:&str,kind:&str){
    let Some(doc)=web_sys::window().and_then(|w|w.document()) else{return};
    let Some(host)=doc.get_element_by_id("ui-messages") else{return};
    let mut current=host.first_element_child();
    while let Some(el)=current {
        if el.get_attribute("data-key").as_deref()==Some(id){
            if el.class_name()==kind && kind=="info" {
                if let Ok(Some(label))=el.query_selector("span"){label.set_text_content(Some(text));}
                return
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
    el.set_inner_html(&format!(r#"<i>{icon}</i><span>{}</span><button aria-label="关闭 / Close">{}</button>"#,escape(text),icons::X_MARK));
    let _=host.insert_before(&el,host.first_child().as_ref());
    if kind!="info" && reduced_motion() && let Some(w)=web_sys::window(){
        let done=wasm_bindgen::closure::Closure::once_into_js(move ||el.remove());
        let _=w.set_timeout_with_callback_and_timeout_and_arguments_0(done.unchecked_ref(),3000);
    }
    let _=host.unchecked_ref::<web_sys::HtmlElement>().show_popover();
}
pub fn reduced_motion()->bool{
    web_sys::window().and_then(|w|w.match_media("(prefers-reduced-motion: reduce)").ok().flatten()).is_some_and(|m|m.matches())
}
pub fn confirmation(id:&str,title:&str,cancel:&str,ok:&str)->String{
    format!(r#"<dialog id="{id}" class="ui-dialog ui-confirm"><div class="dialog-body"><p>{}</p><div class="ui-confirm-actions"><button autofocus data-close-dialog>{cancel}</button><button data-confirm>{ok}</button></div></div></dialog>"#,escape(title))
}

// Keep layout work outside the animation. The browser interpolates the visual
// position of the unaffected siblings after the final heights are known.
pub struct Expansion(Vec<(Element,f64,f64)>);
impl Expansion {
    pub fn capture(root:&Element,selector:&str)->Result<Self>{
        let mut rows=Vec::new();
        if !web_sys::window().unwrap().match_media("(prefers-reduced-motion: reduce)")?.is_some_and(|m|m.matches()){
            let nodes=root.query_selector_all(selector)?;
            for i in 0..nodes.length(){
                let el=nodes.item(i).unwrap().unchecked_into::<Element>();
                let r=el.get_bounding_client_rect();
                if r.bottom()>0. && r.top()<root.client_height() as f64+512.{rows.push((el,r.top(),r.height()));}
            }
        }
        Ok(Self(rows))
    }
    pub fn play(self)->Result{
        let opts=js_sys::Object::new();
        js_sys::Reflect::set(&opts,&"duration".into(),&260.into())?;
        js_sys::Reflect::set(&opts,&"easing".into(),&"cubic-bezier(.34,.1,.2,1)".into())?;
        for (el,top,height) in self.0{
            if !el.is_connected(){continue}
            let rect=el.get_bounding_client_rect();
            let dy=top-rect.top();
            let dh=rect.height()-height;
            if dy.abs()<1.&&dh.abs()<1.{continue}
            let frames=js_sys::Object::new();
            let pair=|key:&str,a:&str,b:&str|js_sys::Reflect::set(&frames,&key.into(),&js_sys::Array::of2(&a.into(),&b.into()));
            if dy.abs()>=1.{pair("transform",&format!("translateY({dy}px)"),"translateY(0)")?;}
            if dh>0.{pair("clipPath",&format!("inset(0 0 {dh}px 0 round 12px)"),"inset(0 0 0 0 round 12px)")?;}
            if let Ok(animate)=js_sys::Reflect::get(&el,&"animate".into())?.dyn_into::<js_sys::Function>(){
                let _=animate.call2(&el,&frames,&opts);
            }
        }
        Ok(())
    }
}
