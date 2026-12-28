use super::*;
use serde::{Serialize,Deserialize};
use std::{fmt::Write,collections::HashSet};

const ALL:&str="__all__";
const OTHER:&str="__uncat__";
const KEY:&str="proxy-folders";
const OPEN:&str="nodekeep-rust-b/px-manager";

#[derive(Default,Serialize,Deserialize)]
#[serde(default,rename_all="camelCase")]
struct Rule {
    #[serde(rename="type")] kind:String,
    #[serde(skip_serializing_if="String::is_empty")] pattern:String,
    #[serde(skip_serializing_if="String::is_empty")] value:String,
}
#[derive(Default,Serialize,Deserialize)]
#[serde(default,rename_all="camelCase")]
struct Folder {
    id:String,name:String,order:usize,rules:Vec<Rule>,manual_includes:Vec<String>,
}
impl Folder {
    fn label(&self,l:Language)->&str{
        match self.name.as_str(){
            "folder_builtin_strategy"=>l.text("Strategies","策略组"),
            "folder_builtin_nodes"=>l.text("Nodes","节点组"),
            _=>&self.name,
        }
    }
    fn matches<'a>(&self,map:&'a Snapshot)->HashSet<&'a str>{
        let tests:Vec<_>=self.rules.iter().filter_map(|r|{
            if r.kind=="auto"{Some((r,None))}
            else if !r.pattern.is_empty(){crate::logs::regex(&r.pattern,"").map(|re|(r,Some(re)))}
            else{None}
        }).collect();
        map.order.iter().map(String::as_str).filter(|n|{
            let mut yes=false;
            for (r,re) in &tests{
                if let Some(re)=re{
                    if !re.test(n){continue}
                    if r.kind=="excludeRegex"{return false}
                    yes|=r.kind=="regex";
                }else{
                    let nested=map.group(n).is_some_and(|g|g.items.iter().any(|i|map.order.contains(&i.tag)));
                    yes|=r.value==if nested{"hasGroup"}else{"nodeOnly"};
                }
            }
            yes
        }).collect()
    }
}
#[derive(Default,Serialize,Deserialize)]
#[serde(default,rename_all="camelCase")]
pub(super) struct Folders {
    folders:Vec<Folder>,seeded:bool,active_id:String,
    #[serde(skip)] open:bool,
    #[serde(skip)] edit:Option<usize>,
}
impl Folders{
    pub fn load()->Self{
        let mut state:Self=saved(KEY);
        if !state.seeded{
            state.seeded=true;
            state.active_id=ALL.into();
            state.folders=["strategy","nodes"].into_iter().enumerate().map(|(order,s)|Folder{
                id:format!("builtin-{s}"),name:format!("folder_builtin_{s}"),order,
                rules:vec![Rule{kind:"auto".into(),value:if order==0{"hasGroup"}else{"nodeOnly"}.into(),..Default::default()}],..Default::default()
            }).collect();
            store(KEY,&state);
        }
        state.folders.sort_by_key(|f|f.order);
        state.open=web_sys::window().and_then(|w|w.session_storage().ok()?).and_then(|s|s.get_item(OPEN).ok()?).as_deref()==Some("true");
        state
    }
    fn show(&mut self,on:bool){
        self.open=on;self.edit=None;
        if let Ok(Some(s))=web_sys::window().unwrap().session_storage(){let _=s.set_item(OPEN,if on{"true"}else{"false"});}
    }
    fn commit(&mut self){
        for (i,f) in self.folders.iter_mut().enumerate(){f.order=i;}
        store(KEY,self)
    }
}
fn select(id:&str,value:&str,options:&[(&str,&str)])->String{
    let mut s=format!("<span><select id='{id}'>");
    for (k,label) in options{let _=write!(s,"<option value='{k}' {}>{label}</option>",if *k==value{"selected"}else{""});}
    s+"</select></span>"
}
impl Page{
    pub(super) fn folder_setup(&self)->Result{
        let l=self.lang;
        let title=l.text("Manage folders","管理文件夹");
        let side=self.find("#px-side")?;
        side.set_inner_html(&format!("<header>{}<strong>{title}</strong>{}</header><section data-sort-host></section>",icons::FOLDER,btn("manager",title,icons::X_MARK)));
        side.insert_adjacent_html("afterend",&(open("px-manager",title,"<section></section>")+&ui::confirmation("px-delete","",l.text("Cancel","取消"),l.text("Delete","删除"))))?;
        Ok(())
    }
    pub(super) fn folders_render(&self,map:&Snapshot,list:&mut Vec<String>)->Result{
        let mut state=self.folders.borrow_mut();
        let on=match read("proxy-folder-mode-setting","auto").as_str(){"on"=>true,"off"=>false,_=>map.order.len()>20};
        let l=self.lang;let t=|a,b|l.text(a,b);
        let side=self.find("#px-side")?;
        let dialog=self.find("#px-manager")?.unchecked_into::<HtmlDialogElement>();
        let bar=self.find("#px-folders")?;
        // Capture the caret before closing the old surface. Closing a modal
        // moves focus to its opener synchronously.
        let caret=self.root.owner_document().and_then(|d|d.active_element())
            .filter(|el|el.has_attribute("data-rename"))
            .filter(|el|el.closest("#px-manager").ok().flatten().is_some()!=small())
            .map(|el|(input(&el).selection_start().ok().flatten(),input(&el).selection_end().ok().flatten()));
        bar.toggle_attribute_with_force("hidden",!on)?;
        side.toggle_attribute_with_force("hidden",!on||!state.open||small())?;
        let mobile=on&&state.open&&small();
        if !mobile&&dialog.open(){dialog.close();}
        if state.open{
            let inactive=if mobile{side.query_selector("section")?}else{dialog.query_selector("section")?};
            if let Some(el)=inactive && el.first_element_child().is_some(){el.set_text_content(None);el.remove_attribute("data-edit")?;}
        }
        if !on{return Ok(())}
        if !map.order.is_empty()&&state.active_id!=ALL&&state.active_id!=OTHER&&!state.folders.iter().any(|f|f.id==state.active_id){
            state.active_id=ALL.into();state.commit();
        }
        let mut rest:HashSet<_>=map.order.iter().map(String::as_str).collect();
        let mut tabs=String::from("<div>");
        let mut tab=|id:&str,name:&str,n:usize|{
            let active=state.active_id==id;
            let _=write!(tabs,r#"<button data-p="tab" data-tab="{}" aria-pressed="{active}">{}{}<small>{n}</small></button>"#,esc(id),if id==ALL{icons::SQUARES2_X2}else if id==OTHER{icons::INBOX}else if active{icons::FOLDER_OPEN}else{icons::FOLDER},esc(name));
        };
        tab(ALL,t("All","全部"),map.order.len());
        let mut rows=String::new();
        let mut matched=String::new();let mut count=0;
        for (i,f) in state.folders.iter().enumerate(){
            let mut names=f.matches(map);
            if state.edit==Some(i){
                for n in &map.order{if names.contains(n.as_str()){let _=write!(matched,"<span>{}</span>",esc(n));count+=1;}}
            }
            names.extend(f.manual_includes.iter().map(String::as_str).filter(|n|map.order.iter().any(|v|v==n)));
            rest.retain(|n|!names.contains(n));
            if state.active_id==f.id{list.retain(|n|names.contains(n.as_str()));}
            tab(&f.id,f.label(l),names.len());
            let _=write!(rows,r#"<div class="pf-row" data-folder="{}" data-sort-item="{i}"><i data-sort-handle>{}</i>{}<span>{}</span><small>{}</small><button data-p="edit" aria-label="{}">{}</button></div>"#,esc(&f.id),icons::BARS3,icons::FOLDER,esc(f.label(l)),names.len(),t("Edit","编辑"),icons::PENCIL_SQUARE);
        }
        if !rest.is_empty(){tab(OTHER,t("Uncategorized","未分类"),rest.len());}
        if state.active_id==OTHER{list.retain(|n|rest.contains(n.as_str()));}
        tabs+="</div>";tabs+=&btn("manager",t("Manage folders","管理文件夹"),icons::COG6_TOOTH);
        ui::patch(&bar,&tabs)?;
        if !state.open{return Ok(())}
        let host=if mobile{dialog.query_selector("section")?.unwrap()}else{side.query_selector("section")?.unwrap()};
        if mobile&&!dialog.open(){dialog.show_modal()?;}
        if self.drag.borrow().is_some(){return Ok(())}
        if let Some(f)=state.edit.and_then(|i|state.folders.get(i)){
            if attr(&host,"data-edit")!=f.id{
                host.set_attribute("data-edit",&f.id)?;
                let mut h=format!(r#"<div class="pf-editor"><div>{}<input class="ui-input" data-rename value="{}">{}</div><small>{}</small>"#,btn("back",t("Back","返回"),icons::ARROW_LEFT),esc(f.label(l)),btn("delete",t("Delete","删除"),icons::TRASH),t("Automatic rules","自动规则"));
                for (i,r) in f.rules.iter().enumerate(){
                    let _=write!(h,"<div class='pf-rule' data-rule='{i}'>");
                    h+=&select(&format!("pf-type-{i}"),&r.kind,&[("auto",t("Auto","自动")),("regex",t("Regex","正则")),("excludeRegex",t("Exclude","排除正则"))]);
                    if r.kind=="auto"{
                        h+=&select(&format!("pf-value-{i}"),&r.value,&[("hasGroup",t("Has groups","包含子组")),("nodeOnly",t("Nodes only","仅含节点"))]);
                    }else{let _=write!(h,r#"<input class="ui-input" data-pattern placeholder="^(JP|KR)-" value="{}">"#,esc(&r.pattern));}
                    h+=&btn("remove",t("Remove","移除"),icons::X_MARK);h+="</div>";
                }
                let _=write!(h,"<button data-p='rule'>{}{}</button><small class='pf-auto'></small><article></article><small class='pf-count'></small><input class='ui-input' data-manual placeholder='{}'><div class='pf-names'></div></div>",icons::PLUS,t("Add rule","添加规则"),t("Search groups","搜索代理组"));
                host.set_inner_html(&h);
                let items=host.query_selector_all("select")?;
                for i in 0..items.length(){let el=items.item(i).unwrap().unchecked_into::<HtmlSelectElement>();controls::enhance(&host.owner_document().unwrap(),&el,t("Rule","规则"))?;}
            }
            let find=|s:&str|host.query_selector(s).map(|v|v.unwrap());
            for (i,r) in f.rules.iter().enumerate(){
                if r.kind!="auto"{
                    let field=find(&format!("[data-rule='{i}'] input"))?;
                    if !r.pattern.is_empty()&&crate::logs::regex(&r.pattern,"").is_none(){
                        field.set_attribute("aria-invalid","true")?;
                    }else{field.remove_attribute("aria-invalid")?;}
                }
            }
            if let Some((start,end))=caret{
                let name=find("[data-rename]")?;
                input(&name).focus()?;
                if let (Some(a),Some(b))=(start,end){input(&name).set_selection_range(a,b)?;}
            }
            if count==0{matched+=t("No matches","没有匹配的代理组");}
            ui::patch(&find(".pf-auto")?,&format!("{} ({count})",t("Automatic matches","自动匹配的代理组")))?;
            ui::patch(&find("article")?,&matched)?;
            ui::patch(&find(".pf-count")?,&format!("{} ({})",t("Manual","手动加入"),f.manual_includes.len()))?;
            let q=input(&find("[data-manual]")?).value().to_lowercase();
            let mut h=String::new();
            for n in &map.order{if n.to_lowercase().contains(&q){
                let _=write!(h,r#"<label data-id="{}"><input type="checkbox" class="ui-check" value="{}" {}>{}</label>"#,esc(n),esc(n),if f.manual_includes.contains(n){"checked"}else{""},esc(n));
            }}
            ui::patch(&find(".pf-names")?,&h)?;
        }else{
            if host.query_selector("footer")?.is_none(){
                host.remove_attribute("data-edit")?;
                host.set_inner_html(&format!("<div data-sort-scroll data-sort-list='folders' data-sort-axis='y'></div><footer><input class='ui-input' data-new placeholder='{}'><button data-p='new' disabled aria-label='{}'>{}</button></footer>",t("New folder name","新文件夹名称"),t("Create","新建"),icons::PLUS));
            }
            ui::patch(&host.first_element_child().unwrap(),&rows)?;
        }
        Ok(())
    }
    pub(super) fn folder_option(&self,id:&str,v:&str)->Result{
        let mut s=self.folders.borrow_mut();
        let Some(i)=s.edit else{return Ok(())};
        let Some(j)=id.split('-').next_back().and_then(|x|x.parse::<usize>().ok()) else{return Ok(())};
        if let Some(rule)=s.folders[i].rules.get_mut(j){
            if id.starts_with("pf-type-"){*rule=Rule{kind:v.into(),value:if v=="auto"{"hasGroup"}else{""}.into(),..Default::default()};}
            else{rule.value=v.into();}
            s.commit();
        }
        drop(s);
        self.invalidate_editor()?;
        self.refresh(true)
    }
    fn invalidate_editor(&self)->Result{
        for id in ["#px-side section","#px-manager section"]{self.find(id)?.remove_attribute("data-edit")?;}
        Ok(())
    }
    pub(super) fn dragging(&self,e:&Event)->Result{
        let mut d=self.drag.borrow_mut();
        let Some(drag)=d.as_mut() else{return Ok(())};
        let mut dest=None;
        if let Some(p)=e.dyn_ref::<web_sys::PointerEvent>(){
            if !drag.matches(p){return Ok(())}
            if e.type_()!="pointercancel"{dest=drag.update(p)?;}
            if e.type_()=="pointermove"{return Ok(())}
        }
        d.take();drop(d);
        if let Some(m)=dest{
            let mut s=self.folders.borrow_mut();
            if m.from<s.folders.len()&&m.to<s.folders.len()&&m.from!=m.to{
                let f=s.folders.remove(m.from);s.folders.insert(m.to,f);s.commit();
            }
        }
        self.refresh(true)
    }
    pub(super) fn folder_event(&self,el:&Element,e:&Event,key:&str)->Result<bool>{
        let kind=e.type_();
        if kind=="pointerdown"&&el.closest("[data-sort-handle]")?.is_some(){
            self.drag.replace(controls::SortDrag::start(el,e.unchecked_ref())?);
            return Ok(true)
        }
        if !matches!(kind.as_str(),"click"|"input"|"change"|"keydown"){return Ok(false)}
        // Text fields commit on input; change belongs only to manual checkboxes.
        if kind=="change" && el.closest(".pf-names")?.is_none(){return Ok(false)}
        let mut s=self.folders.borrow_mut();
        if kind=="input"&&el.has_attribute("data-new"){
            el.next_element_sibling().unwrap().toggle_attribute_with_force("disabled",input(el).value().trim().is_empty())?;
            return Ok(true)
        }
        let op=if kind=="keydown"&&key=="Enter"&&el.has_attribute("data-new"){"new".into()}
            else if kind=="click"&&el.has_attribute("data-confirm"){"confirm".into()}
            else if kind=="click" {el.closest("[data-p]")?.map(|v|attr(&v,"data-p")).unwrap_or_default()}
            else{String::new()};
        let index=|sel:&str,k:&str|el.closest(sel).ok().flatten().and_then(|v|attr(&v,k).parse::<usize>().ok());
        match op.as_str(){
            "manager"=>{let show=!s.open;s.show(show);}
            "tab"=>{s.active_id=attr(&el.closest("[data-tab]")?.unwrap(),"data-tab");if s.edit.is_some(){s.edit=s.folders.iter().position(|f|f.id==s.active_id);}}
            "new"=>{
                let host=el.closest("footer")?.unwrap();
                let field=host.first_element_child().unwrap();
                let name=input(&field).value().trim().to_owned();
                if name.is_empty(){return Ok(true)}
                s.folders.push(Folder{id:format!("folder-{}-{}",js_sys::Date::now(),js_sys::Math::random()),name,..Default::default()});
                input(&field).set_value("");host.last_element_child().unwrap().set_attribute("disabled","")?;
            }
            "edit"=>{s.edit=index("[data-sort-item]","data-sort-item");if let Some(i)=s.edit{s.active_id=s.folders[i].id.clone();}}
            "back"=>s.edit=None,
            _=>{
                let Some(i)=s.edit else{return Ok(false)};
                let f=&mut s.folders[i];
                match op.as_str(){
                    "delete"=>{
                        let name=f.label(self.lang);
                        let msg=if self.lang==Language::Chinese{format!("确认删除文件夹「{name}」？")}else{format!("Delete folder “{name}”?")};
                        self.find("#px-delete p")?.set_text_content(Some(&msg));
                        self.find("#px-delete")?.set_attribute("data-folder",&f.id)?;
                        self.find("#px-delete")?.unchecked_ref::<HtmlDialogElement>().show_modal()?;return Ok(true)
                    }
                    "confirm"=>{self.find("#px-delete")?.unchecked_ref::<HtmlDialogElement>().close();s.folders.remove(i);s.edit=None;s.active_id=ALL.into();}
                    "rule"=>{f.rules.push(Rule{kind:"regex".into(),..Default::default()});self.invalidate_editor()?;}
                    "remove"=>{if let Some(j)=index("[data-rule]","data-rule"){f.rules.remove(j);self.invalidate_editor()?;}}
                    _ if kind=="input"&&el.has_attribute("data-rename")=>f.name=input(el).value(),
                    _ if kind=="input"&&el.has_attribute("data-pattern")=>if let Some(j)=index("[data-rule]","data-rule"){f.rules[j].pattern=input(el).value();},
                    _ if kind=="input"&&el.has_attribute("data-manual")=>{},
                    _ if kind=="change"&&el.closest(".pf-names")?.is_some()=>{
                        let n=input(el).value();f.manual_includes.retain(|v|v!=&n);if input(el).checked(){f.manual_includes.push(n);}
                    }
                    _=>return Ok(false),
                }
            }
        }
        s.commit();drop(s);self.refresh(true)?;Ok(true)
    }
    pub(super) fn manager_close(&self){
        if small(){self.folders.borrow_mut().show(false);}
    }
}
