use super::*;

impl Page {
    pub(super) fn select(&self, id: &str) -> Result<HtmlSelectElement> {
        Ok(self.find(&format!("#{id}"))?.unchecked_into())
    }

    pub(super) fn mount_controls(self: &Rc<Self>, doc: &Document) -> Result {
        let t = |en, zh| self.lang.text(en, zh);
        let sort = self.select("cn-sort")?;
        let mut html = String::new();
        for (name, keys) in [
            (t("Basic", "基本"), "host type rule chains time"),
            (t("Traffic", "流量"), "dl ul download upload"),
            (t("Source and destination", "来源与目的"), "source user geo"),
        ] {
            html += &format!(r#"<optgroup label="{name}">"#);
            for k in keys.split_whitespace() {html += &option(k, title(k,self.lang),false)}
            html += "</optgroup>";
        }
        sort.set_inner_html(&html);
        controls::enhance(doc,&sort,t("Sort by","排序方式"))?;
        controls::enhance(doc,&self.select("cn-source")?,t("Source IP","源IP"))?;
        self.select("cn-closed")?.set_inner_html(&(option("all",t("All","全部"),true)
            + &option("closed",t("Closed","已关闭"),false)));
        self.find("[data-op=scope]")?.set_id("cn-scope");
        self.find("[data-op=quick]")?.set_id("cn-quick");
        self.find("#cn-search")?.set_attribute("aria-label",t("Search","搜索"))?;
        let weak = Rc::downgrade(self);
        self.listeners.borrow_mut().push(Listener::new(doc,"pointerdown",move |e|{
            if let Some(p) = weak.upgrade() && let Some(el) = e.target().and_then(|v|v.dyn_into::<Element>().ok())
                && el.closest(".ui-menu,.ui-select,#cn-search,.ui-tip,#cn-tab-all,[data-tip]").ok().flatten().is_none() {
                p.controls.borrow_mut().dismiss();
            }
        })?);
        Ok(())
    }

    // Keep a representative address in session memory. Resolve its label again
    // after a backend change or a label edit, including when the address is idle.
    pub(super) fn source_choices(&self,s:&State,data:&crate::connections::Snapshot) -> Result<Option<String>> {
        let label = |ip:&str| s.cfg.label(ip,&s.backend);
        let selected_ip = match &s.source {
            SourceFilter::Address(ip) => Some(ip.as_str()),
            _ => None,
        };
        let selected = selected_ip.map(label);
        let mut ips = data.active.values().filter(|_|!s.all || !s.cfg.closed_only)
            .chain(data.closed.iter().filter(|_|s.all)).map(|r|address(&r.source).0).collect::<Vec<_>>();
        ips.sort_by_cached_key(|ip| (ip.parse::<std::net::IpAddr>().ok(),*ip));
        ips.dedup();
        let mut seen = BTreeSet::new();
        let mut options = String::new();
        for ip in ips {
            let name = label(ip);
            if seen.insert(name.clone()) {
                let current = selected.as_ref()==Some(&name);
                let key = if current {selected_ip.unwrap_or(ip)} else {ip};
                options += &option(&format!("ip:{key}"),&name,current);
            }
        }
        if let (Some(ip), Some(name)) = (selected_ip, &selected) && !seen.contains(name) {
            options = option(&format!("ip:{ip}"),name,true)+&options;
        } else if matches!(s.source, SourceFilter::Invalid) {
            options.insert_str(0, r#"<option value="" disabled selected>—</option>"#);
        }
        let select = self.select("cn-source")?;
        select.set_inner_html(&(option("all",self.lang.text("All","全部"),matches!(s.source, SourceFilter::All))+&options));
        controls::sync(&select)?;
        Ok(selected)
    }

    fn open_control(&self, target:&Element) -> Result {
        let state=self.state.borrow();
        let history=(target.id()=="cn-search").then(||state.cfg.history.as_deref().unwrap_or_default());
        self.controls.borrow_mut().open(target,history,self.lang.text("Delete","删除"))
    }

    fn commit_search(&self, value:&str) {
        if let Ok(mut s)=self.state.try_borrow_mut() && self.history.commit(value,&mut s.cfg.history) {
            self.save(&s);
        }
    }

    pub(super) fn control_event(&self,target:&Element,e:&Event) -> Result<bool> {
        let kind=e.type_();
        if kind=="click" && Controls::activate_trigger(target)? {return Ok(true)}
        let trigger=if kind=="click" {target.closest("button[data-select]")?} else {None};
        let target=trigger.as_ref().unwrap_or(target);
        let id=target.id();
        if kind=="keydown" && e.unchecked_ref::<web_sys::KeyboardEvent>().key()=="Escape" && self.controls.borrow().opened(&id) {
            e.prevent_default();
            e.stop_propagation();
            self.controls.borrow_mut().dismiss();
            return Ok(true)
        }
        let search=id=="cn-search";
        if search && kind=="compositionstart" {self.history.composing.set(true)}
        if search && kind=="compositionend" {self.history.composing.set(false)}
        if kind=="keydown" && self.history.composing.get() {return Ok(true)}
        let action={
            let Ok(mut controls)=self.controls.try_borrow_mut() else {return Ok(true)};
            controls.event(target,e)?
        };
        match action {
            Action::Handled=>return Ok(true),
            Action::Select(id,value)=>{
                // The open menu owns a snapshot. Live updates can remove its
                // option from the hidden select before the click arrives.
                if id == "cn-source" || id == "cn-closed" {
                    let mut s = self.state.borrow_mut();
                    if id == "cn-source" {
                        s.source = SourceFilter::decode(&value);
                    } else {
                        s.cfg.closed_only = value != "all";
                    }
                    self.apply_filters(s)?;
                    return Ok(true)
                }
                let select=self.select(&id)?;
                if select.value()!=value {
                    select.set_value(&value);
                    if select.value()!=value {return Ok(true)}
                    controls::sync(&select)?;
                    let event=web_sys::EventInit::new();
                    event.set_bubbles(true);
                    select.dispatch_event(&Event::new_with_event_init_dict("change",&event)?)?;
                }
                return Ok(true)
            }
            Action::History(value)=>{
                let input=self.find("#cn-search")?.unchecked_into::<HtmlInputElement>();
                input.set_value(&value);
                let init=web_sys::EventInit::new();
                init.set_bubbles(true);
                input.dispatch_event(&Event::new_with_event_init_dict("input",&init)?)?;
                self.commit_search(&value);
                return Ok(true)
            }
            Action::Delete(value,index)=>{
                let input=self.find("#cn-search")?;
                if input.unchecked_ref::<HtmlInputElement>().value().trim()==value {self.history.pending(false)}
                let mut s=self.state.borrow_mut();
                s.cfg.history.get_or_insert_default().retain(|v|v!=&value);
                self.save(&s);
                drop(s);
                self.open_control(&input)?;
                self.controls.borrow_mut().clamp_active(index)?;
                return Ok(true)
            }
            Action::Pass=>{}
        }
        if target.has_attribute("data-select") || search {
            let key=e.dyn_ref::<web_sys::KeyboardEvent>().map(|k|k.key()).unwrap_or_default();
            if kind=="click" || (kind=="keydown" && (matches!(key.as_str(),"ArrowUp"|"ArrowDown") ||
                (!search && matches!(key.as_str(),"Enter"|" ")))) {
                if kind=="keydown" {e.prevent_default()}
                if self.controls.borrow().opened(&id) {self.controls.borrow_mut().dismiss()}
                else {self.open_control(target)?}
                return Ok(true)
            }
            if search && (kind=="focusout" || kind=="keydown" && key=="Enter") {
                self.commit_search(&target.unchecked_ref::<HtmlInputElement>().value());
            }
            if kind=="focusout" && let Ok(mut c)=self.controls.try_borrow_mut() {c.dismiss()}
        }
        Ok(false)
    }
}
