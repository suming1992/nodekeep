use super::*;

const PICKER: &str = "type process host sniff rule chains outbound source port destination addressType geo remote user";
const AVAILABLE: &str = "close host type process rule chains outbound dl ul download upload time source port sniff destination addressType geo remote user";

fn choices(lang:Language, keys:&str, value:&str) -> String {
    keys.split_whitespace().map(|k|if k=="geo" {
        format!(r#"<option value="geo" disabled{}>{}</option>"#,selected(k==value),title(k,lang))
    } else {option(k,title(k,lang),k==value)}).collect()
}

fn section(id:&str, name:&str, close:&str)->String {
    format!(r#"<dialog class="ui-dialog" id="{id}" aria-labelledby="{id}-title"><div class="dialog-head"><strong id="{id}-title">{name}</strong><button data-close-dialog aria-label="{close}">{}</button></div><div class="dialog-body"></div></dialog>"#,icons::X_MARK)
}

impl Page {
    pub(super) fn dialog(&self,id:&str)->Result<HtmlDialogElement> {
        Ok(self.find(&format!("#{id}"))?.unchecked_into())
    }

    pub(super) fn mount_settings(self:&Rc<Self>)->Result {
        let t=|a,b|self.lang.text(a,b);
        let opener=self.find("[data-op=settings]")?;
        opener.set_attribute("data-open-dialog","cn-dialog")?;
        opener.set_attribute("aria-haspopup","dialog")?;
        let mut html=String::new();
        for (id,name) in [("cn-dialog",t("Connection settings","连接设置")),("cn-more",t("More settings","更多设置")),("cn-labels",t("Source IP labels","源IP标签"))] {
            html+=&section(id,name,t("Close","关闭"));
        }
        self.find("#cn-settings")?.set_inner_html(&html);
        for id in ["cn-dialog","cn-more","cn-labels"] {
            let dialog=self.dialog(id)?;
            let weak=Rc::downgrade(self);
            page_listener(self,&dialog,"close",move |_|{
                if let Some(p)=weak.upgrade() && let Ok(d)=p.dialog(id) && !d.open() {
                    p.controls.borrow_mut().dialog_closed(&d);
                    if id=="cn-labels" {let _=p.commit_label();}
                    if id=="cn-more" && let Ok(opener)=p.find("[data-op=settings]") {
                        let _=opener.unchecked_ref::<web_sys::HtmlElement>().focus();
                    }
                }
            })?;
            let weak=Rc::downgrade(self);
            page_listener(self,&self.find(&format!("#{id} .dialog-body"))?.into(),"scroll",move |_|{
                if let Some(p)=weak.upgrade() {let _=p.controls.borrow().reposition();}
            })?;
        }
        Ok(())
    }

    pub(super) fn settings_dialog(&self,more:bool)->Result {
        let t=|a,b|self.lang.text(a,b);
        let doc=self.root.owner_document().ok_or(JsValue::NULL)?;
        let mut s=self.state.borrow_mut();
        let c=&s.cfg;
        let body=self.find(if more {"#cn-more .dialog-body"} else {"#cn-dialog .dialog-body"})?;
        let mut h=String::new();
        if more {
            for (k,label,value,options) in [
                ("mode",t("Connection style","连接样式"),c.mode.as_str(),vec![("auto",t("Auto","自动")),("card",t("Card","卡片")),("table",t("Table","表格"))]),
                ("reverse",t("Proxy chain direction","代理链方向"),if c.reverse {"reverse"} else {"normal"},vec![("normal",t("Normal","正常")),("reverse",t("Reverse","反向"))]),
                ("manual",t("Table width mode","表格宽度模式"),if c.manual {"manual"} else {"auto"},vec![("auto",t("Auto","自动")),("manual",t("Manual","手动"))]),
                ("small",t("Table size","表格尺寸"),if c.small {"small"} else {"large"},vec![("small",t("Small","小")),("large",t("Large","大"))])
            ] {
                let hide=if s.card && matches!(k,"manual"|"small") {" hidden"} else {""};
                let items=options.into_iter().map(|(v,n)|option(v,n,value==v)).collect::<String>();
                h+=&format!(r#"<label data-row="{k}"{hide}>{label}<select id="cn-{k}" data-field="{k}">{items}</select></label>"#);
            }
            let label=t("Source IP labels","源IP标签");
            h+=&format!(r#"<div><span>{label} (<span id="cn-label-count">{}</span>)</span>{}</div>"#,c.source_labels.as_deref().unwrap_or_default().len(),button("labels",label,icons::PENCIL_SQUARE));
        } else {
            if s.card {
                h+=&format!(r#"<label>{}<select id="cn-card-group" data-field="cardGroup">{}{}</select></label>"#,t("Group by","分组方式"),option("",t("None","不分组"),c.card_group.is_empty()),choices(self.lang,PICKER,&c.card_group));
            }
            h+=&format!(r#"<label>{}<input class="ui-input" id="cn-exclude" data-field="exclude" value="{}"></label>"#,t("Hide connection regex","隐藏连接正则"),escape(&c.exclude));
            let tip=t("Use a case-insensitive regular expression to hide unwanted connections","可通过不区分大小写的正则表达式来匹配并隐藏不需要看到的连接");
            h+=&format!(r#"<div class="hide-check"><label for="cn-hide">{}</label><button id="cn-help" aria-label="{tip}" data-tip-right data-tip="{tip}">{}</button><input type="checkbox" class="ui-switch" id="cn-hide" role="switch" data-field="quick"{}></div>"#,t("Hide connection","隐藏连接"),icons::QUESTION_MARK_CIRCLE,checked(c.quick));
            if !s.card {
                h+=&format!(r#"<label>{}<input type="checkbox" class="ui-switch" role="switch" data-field="full"{}></label>"#,t("Show full proxy chain","完整显示代理链"),checked(c.full));
            }
            h+=r#"<div id="cn-fields" class="ui-block"></div>"#;
            h+=&button("more",t("More settings","更多设置"),t("More settings","更多设置"));
        }
        body.set_inner_html(&h);
        let selects=body.query_selector_all("select")?;
        for i in 0..selects.length() {
            let el=selects.item(i).unwrap().unchecked_into::<HtmlSelectElement>();
            let name=el.parent_element().and_then(|v|v.first_child()).and_then(|n|n.text_content()).unwrap_or_default();
            controls::enhance(&doc,&el,&name)?;
        }
        if !more {s.reset_available();self.fields(&s)?}
        Ok(())
    }

    pub(super) fn fields(&self,s:&State)->Result {
        let t=|a,b|self.lang.text(a,b);
        let c=&s.cfg;
        let list=|items:&[String],id:&str|{
            let mut h=format!(r#"<div class="cn-chips" data-sort-list="{id}">"#);
            for (i,k) in items.iter().enumerate() {
                if !KEYS.contains(&k.as_str()) {continue}
                let name=title(k,self.lang);
                let free=id=="available";
                let disabled=if k=="geo" {" disabled"} else {""};
                let op=if free {"add-field"} else {"remove-field"};
                let handle=if free {""} else {icons::BARS2};
                let icon=if free {icons::PLUS} else {icons::X_MARK};
                let action=if free {t("Add","添加")} else {t("Remove","移除")};
                h+=&format!(r#"<button type="button" data-sort-item="{i}" data-key="{k}" data-op="{op}" aria-label="{action} {name}"{disabled}>{handle}<span>{name}</span><i data-no-drag>{icon}</i></button>"#);
            }
            if items.is_empty() && id!="available" {h+=&format!("<small>{}</small>",t("Drag or click to add","拖拽或点击添加"))}
            h+"</div>"
        };
        let mut h=String::new();
        if s.card {
            h+=&format!(r#"<div class="cn-presets"><strong>{}</strong><button data-op="preset" data-key="simple">{}</button><button data-op="preset" data-key="full">{}</button></div>"#,t("Custom card rows","自定义卡片行"),t("Simple","简洁预设"),t("Detailed","详细预设"));
            for (i,line) in c.lines.iter().enumerate() {
                h+=r#"<div class="cn-edit-line">"#;
                if c.lines.len()>1 {h+=&format!(r#"<button data-op="remove-line" data-key="{i}" aria-label="{}">{}</button>"#,t("Remove row","删除行"),icons::TRASH)}
                h+=&list(line,&i.to_string());
                h+="</div>";
            }
            h+=&button("add-line",t("Add row","添加行"),&format!("{} {}",icons::PLUS,t("Add row","添加行")));
        } else {
            h+=&format!(r#"<strong>{}</strong><div class="cn-columns"><div><div class="cn-caption">{}<small>{}</small></div>{}</div>"#,t("Custom table columns","自定义表格列"),t("Enabled","已启用"),c.columns.len(),list(&c.columns,"columns"));
        }
        h+=&format!(r#"<div><div class="cn-caption">{}<small>{}</small></div>{}</div>"#,t("Available","可用"),s.available.len(),list(&s.available,"available"));
        if !s.card {h+="</div>"}
        self.find("#cn-fields")?.set_inner_html(&h);
        Ok(())
    }

    pub(super) fn edit_fields(&self,s:&mut State,op:&str,node:&Element)->Result {
        let k=node.get_attribute("data-key").unwrap_or_default();
        if k=="geo" {return Ok(())}
        match op {
            "add-field"|"remove-field"=>{
                let Some(list)=node.closest("[data-sort-list]")?.and_then(|v|v.get_attribute("data-sort-list")) else {return Ok(())};
                let dest=if op=="remove-field" {"available".into()} else if s.card {s.cfg.lines.len().saturating_sub(1).to_string()} else {"columns".into()};
                let i=node.get_attribute("data-sort-item").and_then(|v|v.parse().ok()).unwrap_or_default();
                s.move_field(&list,i,&dest,usize::MAX);
            }
            "add-line"=>s.cfg.lines.push(vec![]),
            "remove-line" if s.cfg.lines.len()>1=>{
                if let Ok(i)=k.parse::<usize>() && i<s.cfg.lines.len() {
                    let mut line=s.cfg.lines.remove(i);
                    if line.contains(&"geo".to_string()) {
                        line.retain(|k|k!="geo");
                        s.cfg.lines.insert(i,vec!["geo".into()]);
                    }
                    s.available.extend(line);
                }
            }
            "preset"=>{
                let mut lines=Options::default().lines;
                if k=="simple" {lines.remove(1);}
                for (i,line) in s.cfg.lines.iter().enumerate() {
                    for (j,k) in line.iter().enumerate().filter(|(_,k)|*k=="geo") {
                        if i>=lines.len(){lines.resize(i+1,vec![])}
                        let pos=j.min(lines[i].len());
                        lines[i].insert(pos,k.clone());
                    }
                }
                s.cfg.lines=lines;
                s.reset_available();
            }
            _=>{}
        }
        self.fields(s)
    }
}

fn page_listener(page:&Page,target:&web_sys::EventTarget,name:&'static str,f:impl FnMut(Event)+'static)->Result {
    page.listeners.borrow_mut().push(Listener::new(target,name,f)?);
    Ok(())
}

impl State {
    fn reset_available(&mut self) {
        self.available=AVAILABLE.split_whitespace().filter(|&k|{
            if self.card {!self.cfg.lines.iter().flatten().any(|v|v==k)}
            else {!self.cfg.columns.iter().any(|v|v==k)}
        }).map(String::from).collect()
    }

    fn field_list(&mut self,id:&str)->Option<&mut Vec<String>> {
        match id {
            "columns"=>Some(&mut self.cfg.columns),
            "available"=>Some(&mut self.available),
            _=>self.cfg.lines.get_mut(id.parse::<usize>().ok()?),
        }
    }

    pub(super) fn move_field(&mut self,from:&str,i:usize,to:&str,j:usize) {
        if self.field_list(to).is_none(){return}
        let Some(src)=self.field_list(from) else {return};
        if i>=src.len() || src[i]=="geo" {return}
        let key=src.remove(i);
        if let Some(dest)=self.field_list(to) {dest.insert(j.min(dest.len()),key)}
    }
}

use crate::log_settings::Label;

impl Page {
    pub(super) fn open_labels(&self,ip:&str)->Result {
        let session=self.session.borrow();
        let ips=session.data.connections.published().active.values()
            .map(|row|address(&row.source).0).collect::<BTreeSet<_>>();
        let choices=ips.into_iter().map(|ip|option(ip,ip,false)).collect::<String>();
        drop(session);
        let body=self.find("#cn-labels .dialog-body")?;
        let draft=Label {key:ip.into(),label:String::new(),scope:None};
        body.set_inner_html(&format!(r#"<datalist id="cn-ips">{choices}</datalist>{}<div data-sort-list="labels"></div>"#,self.label_row(&draft,None)));
        self.draw_labels()?;
        let dialog=self.dialog("cn-labels")?;
        dialog.show_modal()?;
        Ok(())
    }

    fn label_row(&self,l:&Label,index:Option<usize>)->String {
        let t=|a,b|self.lang.text(a,b);
        let (id,handle,op,name,icon)=match index {
            Some(i)=>(format!(r#"data-sort-item="{i}""#),icons::CHEVRON_UP_DOWN,"delete-label",t("Delete","删除"),icons::TRASH),
            None=>("id=cn-draft".into(),icons::TAG,"add-label",t("Add","添加"),icons::PLUS)
        };
        let mut scope=String::new();
        if self.backends.len()>1 || l.scope.is_some() {
            let lock=if l.scope.as_ref().is_some_and(|ids|!ids.is_empty()){icons::LOCK_CLOSED}else{icons::LOCK_OPEN};
            scope=format!(r#"<details><summary aria-label="{}">{lock}</summary>"#,t("Backend scope","限定后端"));
            for (key,label) in &self.backends {
                let active=l.scope.as_ref().is_some_and(|ids|ids.contains(key));
                scope+=&format!(r#"<label><input type="checkbox" value="{}"{}>{}</label>"#,escape(key),checked(active),escape(label));
            }
            scope+="</details>";
        }
        format!(r#"<div {id} class="cn-label-edit"><i data-sort-handle>{handle}</i><div><input class="ui-input" data-label-key list="cn-ips" placeholder="IP/CIDR | eui64 | /Regex" value="{}"><input class="ui-input" data-label-value placeholder="{}" value="{}"></div>{scope}{}</div>"#,
            escape(&l.key),t("Label","标签"),escape(&l.label),button(op,name,icon))
    }

    fn draw_labels(&self)->Result {
        let s=self.state.borrow();
        let labels=s.cfg.source_labels.as_deref().unwrap_or_default();
        let html=labels.iter().enumerate().map(|(i,l)|self.label_row(l,Some(i))).collect::<String>();
        self.find("#cn-labels [data-sort-list]")?.set_inner_html(&html);
        if let Ok(count)=self.find("#cn-label-count") {count.set_text_content(Some(&labels.len().to_string()))}
        Ok(())
    }

    fn label_value(&self,row:&Element)->Result<Label> {
        let value=|sel:&str|->Result<String>{
            Ok(row.query_selector(sel)?.ok_or(JsValue::NULL)?.unchecked_ref::<HtmlInputElement>().value())
        };
        let checked=row.query_selector_all("input:checked")?;
        let mut ids=(0..checked.length()).filter_map(|i|checked.item(i)).map(|el|el.unchecked_ref::<HtmlInputElement>().value()).collect::<Vec<_>>();
        // Deleted backends have no checkbox. Editing the text must not
        // silently turn their scoped label into a global one.
        if let Some(i) = row.get_attribute("data-sort-item").and_then(|v| v.parse::<usize>().ok()) {
            let state = self.state.borrow();
            let label = state.cfg.source_labels.as_ref().and_then(|labels| labels.get(i)).ok_or(JsValue::NULL)?;
            if let Some(scope) = &label.scope {
                ids.extend(scope.iter().filter(|id| !self.backends.iter().any(|(key, _)| key == *id)).cloned());
            }
        }
        Ok(Label{key:value("[data-label-key]")?,label:value("[data-label-value]")?,scope:(!ids.is_empty()).then_some(ids)})
    }

    fn labels_changed(&self,draw:bool)->Result {
        let mut s=self.state.borrow_mut();
        self.save(&s);
        s.revision=None;
        drop(s);
        if draw {self.draw_labels()?}
        self.refresh()
    }

    fn commit_label(&self)->Result {
        let row=self.find("#cn-draft")?;
        let label=self.label_value(&row)?;
        if label.key.is_empty() || label.label.is_empty() {return Ok(())}
        self.state.borrow_mut().cfg.source_labels.get_or_insert_default().push(label);
        row.query_selector("[data-label-value]")?.unwrap().unchecked_ref::<HtmlInputElement>().set_value("");
        self.labels_changed(true)
    }

    pub(super) fn label_event(&self,target:&Element,e:&Event)->Result<bool> {
        let Some(row)=target.closest(".cn-label-edit")? else {return Ok(false)};
        let index=row.get_attribute("data-sort-item").and_then(|v|v.parse::<usize>().ok());
        if e.type_()=="click" && let Some(btn)=target.closest("[data-op]")? {
            if let Some(i)=index {
                self.state.borrow_mut().cfg.source_labels.get_or_insert_default().remove(i);
                self.labels_changed(true)?;
            } else if btn.get_attribute("data-op").as_deref()==Some("add-label") {self.commit_label()?}
            return Ok(true)
        }
        if e.type_()=="input" {
            let l=self.label_value(&row)?;
            if let Some(lock)=row.query_selector("summary")? {lock.set_inner_html(if l.scope.is_some(){icons::LOCK_CLOSED}else{icons::LOCK_OPEN})}
            if let Some(i)=index {
                self.state.borrow_mut().cfg.source_labels.get_or_insert_default()[i]=l;
                self.labels_changed(false)?;
            }
            return Ok(true)
        }
        Ok(false)
    }
}

impl Page {
    pub(super) fn sort_event(&self,e:&web_sys::PointerEvent)->Result {
        let mut drag=self.drag.borrow_mut();
        let Some(active)=drag.as_mut().filter(|d|d.matches(e)) else {return Ok(())};
        let result=match e.type_().as_str() {
            "pointermove"=>{active.update(e)?;return Ok(())},
            "pointerup"=>active.update(e)?,
            "pointercancel"=>None,
            _=>return Ok(())
        };
        drag.take();
        drop(drag);
        let Some(controls::Move{from_list,from,to_list,to})=result else {return Ok(())};
        let mut s=self.state.borrow_mut();
        if from_list=="labels" && to_list=="labels" {
            let labels=s.cfg.source_labels.get_or_insert_default();
            if from>=labels.len(){return Ok(())}
            let label=labels.remove(from);
            labels.insert(to.min(labels.len()),label);
            drop(s);
            return self.labels_changed(true)
        }
        s.move_field(&from_list,from,&to_list,to);
        self.fields(&s)?;
        s.revision=None;
        self.save(&s);
        drop(s);
        self.refresh()
    }
}
