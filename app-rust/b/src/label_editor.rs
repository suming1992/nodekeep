// Both the connection detail action and settings use the same editor.
use super::*;
use crate::{log_settings::Label,connection_fields::{address,Options}};
use web_sys::PointerEvent;
const KEY:&str="source-ip-label-list";
fn invalid(key:&str)->bool{
    key.strip_prefix('/').is_some_and(|re|crate::logs::regex(re,"i").is_none())
}
fn field(row:&Element,selector:&str)->Res<HtmlInputElement>{
    Ok(row.query_selector(selector)?.ok_or("field")?.unchecked_into())
}
impl App{
    fn label_config(&self)->Options{
        self.storage.as_ref().and_then(|s|migration::read(s,migration::C))
            .and_then(|v|serde_json::from_str(&v).ok()).unwrap_or_default()
    }
    fn label_row(&self,label:&Label,i:Option<usize>)->String{
        let t=|a,b|self.prefs.language.text(a,b);
        let (id,handle,name,icon)=if let Some(i)=i{
            (format!("data-sort-item={i}"),icons::CHEVRON_UP_DOWN,t("Delete","删除"),icons::TRASH)
        }else{("id=cn-draft".into(),icons::TAG,t("Add","添加"),icons::PLUS)};
        let allowed=label.scope.as_deref().unwrap_or_default();
        let mut scope=String::new();
        let mut targets=String::new();
        let all=&self.prefs.backends;
        let mut names=Vec::new();
        if all.len()>1||!allowed.is_empty(){
            let pop=format!("label-scope-{}",i.map_or_else(||"new".into(),|n|n.to_string()));
            for backend in all{
                let selected=allowed.contains(&backend.id);
                let display=escape(&backend::name(backend));
                if selected{names.push(display.clone())}
                targets+=&format!("<label><input type=checkbox value='{}' {}>{display}</label>",escape(&backend.id),checked(selected))
            }
            for key in allowed.iter().filter(|k|self.prefs.backend(k).is_none()){
                let deleted=t("Deleted backend","已删除的后端");
                names.push(deleted.into());
                targets+=&format!("<label><input type=checkbox value='{}' checked>{deleted}</label>",escape(key))
            }
            let locked=!allowed.is_empty()&&(allowed.len()!=all.len()||allowed.iter().any(|k|self.prefs.backend(k).is_none()));
            scope=format!("<span data-names>{}</span><button popovertarget='{pop}' aria-label='{}'>{}</button><div popover id='{pop}'>{targets}</div>",names.join(", "),t("Backend scope","限定后端"),if locked{icons::LOCK_CLOSED}else{icons::LOCK_OPEN});
        }
        let err=t("Invalid regular expression","正则写错了");
        let input=i.map_or(0,|i|i+1);
        format!("<div {id} class=cn-label-edit><i data-sort-handle>{handle}</i><input id=cn-ip-{input} class=ui-input data-label-key data-suggest=cn-ips autocomplete=off placeholder='IP/CIDR | eui64 | /Regex' value='{}' aria-invalid='{}'><button data-label-action aria-label='{name}'>{icon}</button><i>{}</i><input class=ui-input data-label-value placeholder='{}' value='{}'>{scope}<small role=alert>{err}</small></div>",escape(&label.key),invalid(&label.key),icons::ARROW_RIGHT_CIRCLE,t("Label","标签"),escape(&label.label))
    }
    fn draw_labels(&self,labels:&[Label])->Res{
        let html=labels.iter().enumerate().map(|(i,l)|self.label_row(l,Some(i))).collect::<String>();
        element(&self.document,"cn-label-list")?.set_inner_html(&html);
        set_text(&self.document,"cn-label-count",&if labels.is_empty(){String::new()}else{format!(" ({})",labels.len())});
        Ok(())
    }
    pub(super) fn show_label_choices(&mut self,input:&Element)->Res{
        let all=self.document.get_element_by_id("cn-tab-all").map_or(self.label_all,|t|t.get_attribute("aria-pressed").as_deref()==Some("true"));
        let cfg=self.label_config();
        let session=self.session.borrow();
        let data=session.data.connections.published();
        let ips=data.active.values().filter(|_|!all||!cfg.closed_only)
            .chain(data.closed.iter().filter(|_|all)).map(|row|address(&row.source).0)
            .filter(|ip|!ip.is_empty()&&!cfg.source_labels.iter().flatten().any(|l|l.key==*ip))
            .map(str::to_owned).collect::<std::collections::BTreeSet<_>>();
        self.st_controls.update_choices(input,&ips.into_iter().collect::<Vec<_>>())
    }
    pub(crate) fn refresh_label_choices(&mut self)->Res{
        if let Some(input)=self.document.active_element()&&input.has_attribute("data-label-key")&&self.st_controls.opened(&input.id()){
            self.show_label_choices(&input)?
        }
        Ok(())
    }
    fn start_labels(&self,ip:&str)->Res{
        let cfg=self.label_config();
        let draft=Label{key:ip.into(),label:String::new(),scope:None,id:None};
        let d=element(&self.document,"cn-labels")?;
        d.query_selector(".dialog-body")?.ok_or("body")?.set_inner_html(&format!("{}<div id=cn-label-list data-sort-list=labels></div>",self.label_row(&draft,None)));
        self.draw_labels(cfg.source_labels.as_deref().unwrap_or_default())?;
        d.unchecked_ref::<HtmlDialogElement>().show_modal()
    }
    fn save_labels(&mut self,labels:&[Label],draw:bool)->Res{
        write(self.storage.as_ref().ok_or("storage")?,Map::from([(KEY.into(),serde_json::to_string(labels).unwrap())])).map_err(|_|JsValue::NULL)?;
        self.reload_logs();
        if let Some(c)=self.page.as_ref().and_then(|p|p.connections.as_ref()){c.sync_settings()?}
        if draw{self.draw_labels(labels)?}
        Ok(())
    }
    pub(super) fn edit_label(&mut self,row:&Element,button:bool)->Res{
        let mut labels=self.label_config().source_labels.unwrap_or_default();
        let key=field(row,"[data-label-key]")?;
        key.set_attribute("aria-invalid",if invalid(&key.value()){"true"}else{"false"})?;
        let label=field(row,"[data-label-value]")?;
        let boxes=row.query_selector_all("input:checked")?;
        let mut ids=vec![];
        let mut names=vec![];
        for i in 0..boxes.length(){
            let el=boxes.item(i).unwrap().unchecked_into::<HtmlInputElement>();
            ids.push(el.value());
            names.push(el.parent_element().and_then(|v|v.text_content()).unwrap_or_default());
        }
        if let Some(lock)=row.query_selector("[popovertarget]")?{
            let closed=!ids.is_empty()&&(ids.len()!=self.prefs.backends.len()||ids.iter().any(|k|self.prefs.backend(k).is_none()));
            lock.set_inner_html(if closed{icons::LOCK_CLOSED}else{icons::LOCK_OPEN});
            row.query_selector("[data-names]")?.unwrap().set_text_content(Some(&names.join(", ")));
        }
        let mut item=Label{key:key.value(),label:label.value(),scope:(!ids.is_empty()).then_some(ids),id:None};
        if let Some(i)=row.get_attribute("data-sort-item").and_then(|v|v.parse::<usize>().ok()){
            if i>=labels.len(){return Ok(())}
            if button{labels.remove(i);}else{item.id=labels[i].id.take();labels[i]=item;}
        }else{
            if !button||item.key.is_empty()||item.label.is_empty(){return Ok(())}
            item.id=Some(serde_json::json!(format!("{}-{}",js_sys::Date::now(),js_sys::Math::random())));
            labels.push(item);
        }
        self.save_labels(&labels,button)?;
        if row.id()=="cn-draft"{key.set_value("");label.set_value("");key.set_attribute("aria-invalid","false")?}
        Ok(())
    }
    fn label_event(&mut self,e:&Event)->Res{
        let kind=e.type_();
        if let Some(p)=e.dyn_ref::<PointerEvent>()&&let Some(drag)=self.label_drag.as_mut().filter(|drag|drag.matches(p)){
            if kind=="pointermove"{drag.update(p)?;return Ok(())}
            if matches!(kind.as_str(),"pointerup"|"pointercancel"){
                let movement=if kind=="pointerup"{drag.update(p)?}else{None};
                self.label_drag.take();
                if let Some(m)=movement{
                    let mut labels=self.label_config().source_labels.unwrap_or_default();
                    if m.from<labels.len(){
                        let label=labels.remove(m.from);
                        labels.insert(m.to.min(labels.len()),label);
                        self.save_labels(&labels,true)?
                    }
                }
                return Ok(())
            }
        }
        let Some(t)=e.target().and_then(|v|v.dyn_into::<Element>().ok())else{return Ok(())};
        if kind=="click"&&t.closest("#source-ip-label-list")?.is_some(){return self.start_labels("")}
        if kind=="close"&&t.id()=="cn-labels"{
            self.label_drag.take();
            if t.is_connected()&&let Some(draft)=t.query_selector("#cn-draft")?{self.edit_label(&draft,true)?}
            return Ok(())
        }
        let Some(row)=t.closest(".cn-label-edit")?else{return Ok(())};
        if kind=="pointerdown"{self.label_drag=controls::SortDrag::start(&t,e.unchecked_ref())?}
        if kind=="click"&&let Some(lock)=t.closest("[popovertarget]")?{
            let rect=lock.get_bounding_client_rect();
            let style=row.query_selector("[popover]")?.ok_or("scope")?.unchecked_into::<HtmlElement>().style();
            style.set_property("left","auto")?;
            style.set_property("position-anchor","none")?;
            style.set_property("right",&format!("calc(100vw - {}px)",rect.right()))?;
            let height=self.window.inner_height()?.as_f64().unwrap_or_default();
            let below=height-rect.bottom()-12.;
            let above=rect.top()-12.;
            let up=below<54. && above>below;
            let available=if up{above}else{below};
            style.set_property("max-height",&format!("{}px",available.min(height*0.4)))?;
            if up{
                style.set_property("top","auto")?;
                style.set_property("bottom",&format!("calc(100dvh - {}px)",rect.top()-4.))?
            }else{
                style.set_property("bottom","auto")?;
                style.set_property("top",&format!("{}px",rect.bottom()+4.))?
            }
        }
        if kind=="input"{return self.edit_label(&row,false)}
        if kind=="click"&&t.closest("[data-label-action]")?.is_some(){return self.edit_label(&row,true)}
        if kind=="keydown"&&e.unchecked_ref::<KeyboardEvent>().key()=="Enter"&&t.tag_name()=="INPUT"&&row.id()=="cn-draft"{
            if self.st_controls.opened(&t.id()){return Ok(())}
            e.prevent_default();return self.edit_label(&row,true)
        }
        Ok(())
    }
    pub(super) fn install_labels(&mut self)->Res{
        for kind in ["pointerdown","pointermove","pointerup","pointercancel","click","input","keydown","close"]{
            self.listeners.push(Listener::capture(&self.document,kind,move|e|{
                APP.with(|slot|{
                    if let Some(app)=slot.borrow().as_ref()&&let Ok(mut a)=app.try_borrow_mut()
                        &&matches!(a.route,Some(Route::Connections|Route::Settings))
                        &&a.label_event(&e).is_err(){ui::notice("labels",a.prefs.language.text("Could not update labels","标签更新失败"),"failure")}
                })
            })?)
        }
        Ok(())
    }
}
pub(crate) fn open(ip:&str)->Res{
    APP.with(|slot|slot.borrow().as_ref().ok_or("app")?.borrow().start_labels(ip))
}
