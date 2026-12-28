use super::*;
fn dropdown(k:&str,title:&str,options:&[(&str,&str)])->String{
    let value=read(k,options[0].0);
    let mut h=format!(r#"<label>{title}<span><select id="px-{k}" data-label="{title}">"#);
    for (v,name) in options{h+=&format!("<option value='{v}' {}>{name}</option>",if *v==value{"selected"}else{""});}
    h+"</select></span></label>"
}
fn toggle(k:&str,title:&str,d:bool)->String{
    let checked=if k=="automatic-disconnection"{proxies::automatic()}else{flag(k,d)};
    format!(r#"<label>{title}<input class="ui-switch" type="checkbox" data-opt="{k}" {}></label>"#,if checked{"checked"}else{""})
}
impl Page {
    pub(super) fn settings(&self)->Result{
        let t=|a,b|self.lang.text(a,b);
        let mut quick=dropdown("proxy-sort-type",t("Sort by","排序方式"),&[
            ("defaultsort",t("Configuration","按配置排序")),("nameasc",t("Name ascending","按名称升序")),
            ("namedesc",t("Name descending","按名称降序")),("latencyasc",t("Latency ascending","按延迟升序")),("latencydesc",t("Latency descending","按延迟降序"))]);
        for (k,label,d) in [
            ("hide-unavailable-proxies",t("Hide unavailable","隐藏不可用节点"),false),
            ("manage-hidden-group-mode",t("Manage hidden groups","管理隐藏代理组"),false),
            ("automatic-disconnection",t("Disconnect on selection","切换节点时自动断开连接"),true),
            ("show-selected-for-now-node",t("Show final outbound","显示最终出口节点"),false),
            ("disable-proxies-page-text-select",t("Disable text selection","禁用代理页文字选中"),true)]{
            quick+=&toggle(k,label,d);
        }
        quick+=&format!(r#"<label>{}<span><input class="ui-input" type="number" min="80" max="1000" data-opt="min-proxy-card-width" value="{}"><button id="px-reset">{}</button></span></label><button data-open-dialog="px-more">{}</button>"#,t("Minimum card width","节点卡片最小宽度"),self.cfg.borrow().min,t("Reset","重置"),t("More settings","更多设置"));
        let mut more=dropdown("proxy-folder-mode-setting",t("Folders","文件夹模式"),&[("auto",t("Auto","自动")),("on",t("On","开启")),("off",t("Off","关闭"))]);
        more+=&toggle("two-columns",t("Show groups in two columns","双列显示代理组"),true);
        more+=&toggle("truncate-proxy-name",t("Truncate node names","截断节点名称"),true);
        more+=&dropdown("proxy-preview-type",t("Preview","节点预览类型"),&[("auto",t("Auto","自动")),("dots",t("Dots","点")),("bar",t("Bar","条"))]);
        more+=&dropdown("proxy-card-size",t("Card size","节点卡片尺寸"),&[("large",t("Large","大")),("small",t("Small","小"))]);
        for (k,label,d) in [("low-latency",t("Yellow threshold","黄色的阈值"),400),("medium-latency",t("Red threshold","红色的阈值"),800)]{
            more+=&format!(r#"<label>{label}<span><input class="ui-input" type="number" data-opt="{k}" value="{}"> ms</span></label>"#,number(k,d));
        }
        let area=self.find("#px-dialogs")?;
        area.set_inner_html(&(open("px-settings",t("Proxy settings","代理设置"),&quick)+&open("px-more",t("More settings","更多设置"),&more)));
        let items=area.query_selector_all("select")?;
        for i in 0..items.length(){
            let el=items.item(i).unwrap().unchecked_into::<HtmlSelectElement>();
            controls::enhance(&area.owner_document().unwrap(),&el,&attr(&el,"data-label"))?;
        }
        Ok(())
    }
    pub(super) fn option(&self,id:&str,value:&str)->Result{
        let sel=self.find(&format!("#{id}"))?.unchecked_into::<HtmlSelectElement>();
        sel.set_value(value);controls::sync(&sel)?;
        let k=id.strip_prefix("px-").ok_or("invalid option")?;
        save(k,value);
        if k=="proxy-card-size"{self.width(if value=="small"{"130"}else{"145"})?;}
        self.cfg.replace(Options::load());self.refresh(true)
    }
    fn width(&self,v:&str)->Result{
        save("min-proxy-card-width",v);
        input(&self.find("[data-opt=min-proxy-card-width]")?).set_value(v);Ok(())
    }
    pub(super) fn settings_event(&self,el:&Element,kind:&str)->Result<bool>{
        if el.id()=="px-reset" && kind=="click" {self.width(if self.cfg.borrow().compact{"130"}else{"145"})?;}
        else if el.has_attribute("data-opt") && matches!(kind,"input"|"change"|"focusout"){
            let k=attr(el,"data-opt");let field=input(el);
            if k=="automatic-disconnection"{proxies::set_automatic(field.checked());}
            else if field.type_()=="checkbox"{save(&k,if field.checked(){"true"}else{"false"});}
            else if k=="min-proxy-card-width"{
                let default=if self.cfg.borrow().compact{130}else{145};
                let v=field.value().parse::<i32>().unwrap_or(default).clamp(80,1000).to_string();
                save(&k,&v);if kind=="focusout"{field.set_value(&v)}
            }else if let Ok(n)=field.value().parse::<u32>(){save(&k,&n.to_string());}
        }else{return Ok(false)}
        self.cfg.replace(Options::load());self.refresh(true)?;Ok(true)
    }
}
