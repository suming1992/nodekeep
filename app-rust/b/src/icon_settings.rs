use super::*;
use serde_json::{Value,json};
use wasm_bindgen_futures::{spawn_local,JsFuture};
const KEY:&str="icon-reflect-list";

pub(super) async fn image_data(file:web_sys::File,svg_text:bool)->Res<String>{
    let mime=file.type_();
    if !mime.starts_with("image/"){return Err(JsValue::NULL)}
    if svg_text&&mime=="image/svg+xml"{
        let text=JsFuture::from(file.text()).await?.as_string().ok_or("image")?;
        return Ok(format!("data:{mime},{text}"))
    }
    let bytes=js_sys::Uint8Array::new(&JsFuture::from(file.array_buffer()).await?).to_vec();
    let mut out=format!("data:{mime};base64,");
    let w=web_sys::window().ok_or("window")?;
    for chunk in bytes.chunks(3*8192){
        out+=&w.btoa(&chunk.iter().copied().map(char::from).collect::<String>())?
    }
    Ok(out)
}
fn preview(url:&str)->String{
    if url.is_empty(){return icons::ARROW_UP_TRAY.into()}
    let url=if let Some(raw)=url.strip_prefix("data:image/svg+xml,").filter(|s|s.trim_start().starts_with('<')){
        format!("data:image/svg+xml,{}",String::from(js_sys::encode_uri_component(raw)))
    }else{url.into()};
    format!("<img alt='' referrerpolicy=no-referrer src='{}'>",escape(&url))
}
fn row(l:Language,index:Option<usize>,name:&str,url:&str)->String{
    let t=|a,b|l.text(a,b);
    let id=index.map_or_else(||"new".into(),|i|i.to_string());
    let (op,action,icon,hint)=if index.is_none(){("add",t("Add","添加"),icons::PLUS,t("Drop an image or enter URL","拖拽图片或输入 URL"))}
        else{("delete",t("Delete","删除"),icons::TRASH,"Icon URL")};
    let clear=t("Clear","清空");let cross=icons::X_MARK;
    let group=t("Group name","组名");
    format!("<div class=st-icon data-index={id}><button data-icon=upload aria-label='{}'>{}</button><input hidden type=file accept='image/*'><div><input class=ui-input data-name data-suggest=st-groups autocomplete=off placeholder='{group}' value='{}'><input class=ui-input data-url type=text placeholder='{hint}' value='{}'><button data-icon=clear aria-label='{clear}'>{cross}</button></div><button data-icon={op} aria-label='{action}'>{icon}</button></div>",t("Upload image","上传图片"),preview(url),escape(name),escape(url))
}
impl App{
    fn icon_items(&self)->Vec<Value>{
        self.storage.as_ref().and_then(|s|migration::read(s,&migration::slot(KEY))).and_then(|v|serde_json::from_str(&v).ok()).unwrap_or_default()
    }
    fn draw_icons(&self,list:&[Value])->Res{
        let mut html=String::new();
        for (i,item) in list.iter().enumerate(){
            html+=&row(self.prefs.language,Some(i),item["name"].as_str().unwrap_or_default(),item["icon"].as_str().unwrap_or_default())
        }
        set_text(&self.document,"st-icon-count",&list.len().to_string());
        element(&self.document,"st-icon-list")?.set_inner_html(&html);
        let session=self.session.borrow();
        let groups=&session.data.proxies.visible.groups;
        let options=groups.iter().filter(|g|!list.iter().any(|item|item["name"]==g.tag)).map(|g|format!("<option value='{}'></option>",escape(&g.tag))).collect::<String>();
        element(&self.document,"st-groups")?.set_inner_html(&options);
        Ok(())
    }
    pub(super) fn icon_dialog(&self)->String{
        dialog("st-icons",self.prefs.language.text("Custom icons","自定义图标"),&format!("<div hidden id=st-groups></div>{}<div id=st-icon-list></div>",row(self.prefs.language,None,"","")),self.prefs.language)
    }
    pub(super) fn update_icon(&self,row:&Element,op:&str)->Res{
        let index=row.get_attribute("data-index").and_then(|s|s.parse::<usize>().ok());
        let mut list=self.icon_items();
        let field=|sel:&str|->Res<HtmlInputElement>{Ok(row.query_selector(sel)?.ok_or("icon")?.unchecked_into())};
        let title=field("[data-name]")?;
        let source=field("[data-url]")?;
        let (name,icon)=(title.value(),source.value());
        if op!="delete"{
            if let Some(btn)=row.query_selector("[data-icon=upload]")?{btn.set_inner_html(&preview(&icon))}
            if index.is_none()&&(op!="add"||name.is_empty()||icon.is_empty()){return Ok(())}
        }
        match index{
            Some(i) if i>=list.len()=>return Ok(()),
            Some(i) if op=="delete"=>{list.remove(i);}
            Some(i)=>{
                if !list[i].is_object(){return Err(JsValue::NULL)}
                list[i]["name"]=json!(name);list[i]["icon"]=json!(icon)
            }
            None=>list.push(json!({"name":name,"icon":icon,"uuid":format!("{}-{}",js_sys::Date::now(),js_sys::Math::random())}))
        }
        migration::write(self.storage.as_ref().ok_or("storage")?,&migration::slot(KEY),&serde_json::to_string(&list).unwrap()).map_err(|_|JsValue::NULL)?;
        if index.is_none(){title.set_value("");source.set_value("");row.query_selector("[data-icon=upload]")?.unwrap().set_inner_html(icons::ARROW_UP_TRAY)}
        if op!="input"{self.draw_icons(&list)?}
        Ok(())
    }
    pub(super) fn icon_event(&self,t:&Element,e:&Event)->Res<bool>{
        let kind=e.type_();
        if kind=="click"&&t.id()==KEY{self.draw_icons(&self.icon_items())?;return Ok(false)}
        if kind=="close"&&t.id()=="st-icons"{
            if let Some(row)=t.query_selector("[data-index=new]")?{self.update_icon(&row,"add")?}
            return Ok(true)
        }
        let Some(row)=t.closest(".st-icon")?else{return Ok(false)};
        let button=t.get_attribute("data-icon");
        let mut file=None;
        match kind.as_str(){
            "click"=>match button.as_deref(){
                Some("clear")=>{row.query_selector("[data-url]")?.unwrap().unchecked_ref::<HtmlInputElement>().set_value("");self.update_icon(&row,"input")?}
                Some("upload")=>row.query_selector("[type=file]")?.ok_or("file")?.unchecked_ref::<HtmlInputElement>().click(),
                Some(op)=>self.update_icon(&row,op)?,
                _=>return Ok(false)
            },
            "keydown" if e.unchecked_ref::<KeyboardEvent>().key()=="Enter"&&t.tag_name()=="INPUT"=>{e.prevent_default();self.update_icon(&row,"add")?}
            "input" if t.matches("[data-url],[data-name]")?=>self.update_icon(&row,"input")?,
            "change" if t.matches("[type=file]")?=>{
                let input=t.unchecked_ref::<HtmlInputElement>();
                file=input.files().and_then(|files|files.item(0));input.set_value("")
            }
            "dragover"|"dragleave"|"drop"=>{
                e.prevent_default();row.toggle_attribute_with_force("data-over",kind=="dragover")?;
                if kind=="drop"{file=e.unchecked_ref::<web_sys::DragEvent>().data_transfer().and_then(|d|d.files()).and_then(|f|f.item(0))}
            }
            _=>return Ok(false)
        }
        if let Some(file)=file{
            spawn_local(async move{
                if let Ok(data)=image_data(file,true).await&&row.is_connected(){
                    run(|a|{
                        row.query_selector("[data-url]")?.ok_or("field")?.unchecked_ref::<HtmlInputElement>().set_value(&data);
                        a.update_icon(&row,"input")
                    })
                }
            })
        }
        Ok(true)
    }
}
