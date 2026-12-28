use super::*;
use serde_json::{Value,json};
use wasm_bindgen_futures::spawn_local;
const WALL:&str="custom-background-image";
const THEMES:&str="light,dark,light-neutral,dark-neutral,halloween,forest,dracula,night,dim,nord,sunset,abyss,cupcake,dark-daisyui5";
const COLORS:&str="base-100 base-200 base-300 base-content primary primary-content secondary secondary-content accent accent-content neutral neutral-content info info-content success success-content warning warning-content error error-content";
const DEFAULT:&str=include_str!("custom_theme.json");
thread_local! {static DRAFT:RefCell<Option<Value>>=const{RefCell::new(None)};}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name=nkHex)]
    fn hex_color(value:&str)->String;
    #[wasm_bindgen(js_name=nkPaint,catch)]
    fn paint(name:&str,custom:&str,font:&str,emoji:&str,background:&str,opacity:u32,blur:u32)->Result<(),JsValue>;
    #[wasm_bindgen(js_name=nkThemePreset)]
    fn preset(name:&str)->String;
    #[wasm_bindgen(js_name=nkDropPicture)]
    pub(super) fn drop_picture(key:&str);
    #[wasm_bindgen(js_name=nkStorePicture,catch)]
    async fn store_picture(key:&str,url:&str)->Result<JsValue,JsValue>;
}
fn custom(values:&Map)->Option<Value>{
    serde_json::from_str::<Value>(get(values,"custom-themes")).ok()?.get(0).filter(|v|v.is_object()).cloned()
}
pub(super) fn themes(values:&Map)->String{
    let mut names=THEMES.to_string();
    if js_sys::Reflect::get(&js_sys::global(),&"ksu".into()).is_ok_and(|v|v.is_truthy()){
        names=names.replace("dark-neutral","dark-neutral,light-monet,dark-monet")
    }
    if custom(values).is_some(){names+=",custom"}
    names
}
fn normalized(raw:&str,night:bool,values:&Map)->String{
    match raw{
        "dark-apple"=>"dark","lofi"|"wireframe"=>"light","black"|"business"=>"dark-neutral",
        name if THEMES.split(',').any(|n|n==name)||name=="custom"&&custom(values).is_some()||matches!(name,"light-monet"|"dark-monet")=>name,
        _ if night=>"dark",_=>"light"
    }.into()
}
impl App{
    pub(in crate::browser) fn appearance(&self)->Res{
        let Some(s)=&self.storage else{return Ok(())};
        let mut values=Map::new();
        for key in ["auto-theme","default-theme","dark-theme","custom-themes","font","emoji",WALL,"dashboard-transparent","blur-intensity"]{
            if let Some(v)=migration::read(s,&migration::slot(key)){values.insert(key.into(),v);}
        }
        let mut changes=Map::new();
        for key in ["default-theme","dark-theme"]{
            if let Some(raw)=values.get(key){
                let v=normalized(raw,key=="dark-theme",&values);
                if v!=*raw{changes.insert(key.into(),v);}
            }
        }
        if !changes.is_empty(){
            values.extend(changes.clone());
            if !migration::unsafe_storage(){let _=write(s,changes);}
        }
        let val=|k| get(&values,k);
        let auto=values.get("auto-theme").map_or(self.prefs.theme==settings::Theme::System,|v|v=="true");
        let night=auto&&self.window.match_media("(prefers-color-scheme: dark)")?.is_some_and(|v|v.matches());
        let name=if night{val("dark-theme")}else if !values.contains_key("default-theme")&&!auto&&self.prefs.theme==settings::Theme::Dark{"dark"}else{val("default-theme")};
        let emoji=if val("emoji").is_empty(){default_emoji(self)}else{val("emoji")};
        let custom=if name=="custom"{custom(&values).unwrap_or_default().to_string()}else{String::new()};
        paint(name,&custom,val("font"),emoji,val(WALL),val("dashboard-transparent").parse().unwrap_or(90u32).min(100),val("blur-intensity").parse().unwrap_or(10u32).min(40))?;
        crate::color_icon::refresh();
        Ok(())
    }
    fn update_look(&mut self,values:Map)->Res{
        let s=self.storage.as_ref().ok_or("storage")?;
        write(s,values).map_err(|_|JsValue::NULL)?;
        self.prefs.theme=Preferences::load(&self.window,Some(s)).theme;
        self.appearance()
    }
    fn upload_background(&self,input:&HtmlInputElement){
        let Some(file)=input.files().and_then(|list|list.item(0))else{return};
        input.set_value("");
        let lang=self.prefs.language;
        spawn_local(async move{
            let key=format!("local-image-rust-{}",js_sys::Date::now());
            let result=async{
                let src=icon_settings::image_data(file,false).await?;
                store_picture(&key,&src).await?.as_string().ok_or(JsValue::NULL)
            }.await;
            let Ok(tone)=result else{ui::notice("settings",lang.text("Cannot save picture","无法保存背景图"),"failure");return};
            let mut mismatch=false;
            let mut saved=false;
            run(|a|{
                if a.route!=Some(Route::Settings){return Ok(())}
                let root=a.document.document_element().ok_or("root")?;
                mismatch=a.window.get_computed_style(&root)?.is_some_and(|cs|cs.get_property_value("color-scheme").unwrap_or_default()!=tone);
                a.store_setting(WALL,key.clone())?;
                saved=true;
                Ok(())
            });
            if !saved{
                run(|a|{
                    if let Some(s)=&a.storage&&migration::load(s).is_ok_and(|m|m.get(&migration::slot(WALL))!=Some(&key)){drop_picture(&key)}
                    Ok(())
                });
                return
            }
            let prompt=if tone=="dark"{lang.text("Switch to dark theme?","是否切换到深色主题？")}else{lang.text("Switch to light theme?","是否切换到浅色主题？")};
            if mismatch&&ui::ask(prompt).await{
                run(|a|{
                    let Some(s)=&a.storage else{return Ok(())};
                    if migration::read(s,&migration::slot(WALL)).as_ref()!=Some(&key){return Ok(())}
                    a.update_look(Map::from([("auto-theme".into(),"false".into()),("default-theme".into(),tone)]))?;
                    a.render_settings()
                })
            }
        })
    }
    fn fill_editor(&self,v:&Value)->Res{
        let fields=element(&self.document,"st-theme")?.query_selector_all("[data-var]")?;
        let defaults:Value=serde_json::from_str(DEFAULT).unwrap();
        for i in 0..fields.length(){
            let f=fields.item(i).unwrap().unchecked_into::<HtmlInputElement>();
            let k=f.get_attribute("data-var").unwrap();
            let text=v[&k].as_str().unwrap_or_else(||defaults[&k].as_str().unwrap_or_default());
            if f.type_()=="checkbox"{f.set_checked(matches!(text,"1"|"dark"))}else if f.type_()=="color"{let color=hex_color(text);f.set_value(if color.is_empty(){defaults[&k].as_str().unwrap_or("#000000")}else{&color})}else{f.set_value(text)}
        }
        Ok(())
    }
    fn editor_value(&self)->Res<Value>{
        let fields=element(&self.document,"st-theme")?.query_selector_all("[data-var]")?;
        let mut v=json!({"name":"custom","id":"","default":false,"prefersdark":false});
        for i in 0..fields.length(){
            let f=fields.item(i).unwrap().unchecked_into::<HtmlInputElement>();
            let k=f.get_attribute("data-var").unwrap();
            let text=if k=="color-scheme"{if f.checked(){"dark"}else{"light"}.into()}else if f.type_()=="checkbox"{u8::from(f.checked()).to_string()}else{f.value()};
            v[k]=json!(text)
        }
        Ok(v)
    }
    pub(super) fn appearance_event(&mut self,t:&Element,e:&Event)->Res<bool>{
        let kind=e.type_();
        let id=t.id();
        let s=self.storage.as_ref().ok_or("storage")?;
        if kind=="input"&&t.has_attribute("data-var"){let v=self.editor_value()?;DRAFT.with(|d|d.replace(Some(v)));return Ok(true)}
        if kind=="change"&&id=="st-picture"{self.upload_background(t.unchecked_ref());return Ok(true)}
        if kind=="input"&&matches!(id.as_str(),"dashboard-transparent"|"blur-intensity"|WALL){
            self.store_setting(&id,t.unchecked_ref::<HtmlInputElement>().value())?;
            return Ok(true)
        }
        if kind!="click"{return Ok(false)}
        match id.as_str(){
            "st-upload"=>element(&self.document,"st-picture")?.unchecked_ref::<HtmlInputElement>().click(),
            "custom-css"=>{
                let text=migration::read(s,&migration::slot("custom-css")).unwrap_or_default();
                js_sys::Reflect::set(&element(&self.document,"st-code")?.into(),&"value".into(),&text.into())?;
                return Ok(false)
            }
            "st-css-reset"|"st-css-save"=>{
                let save=id=="st-css-save";
                let code=element(&self.document,"st-code")?;
                let text=if save{js_sys::Reflect::get(&code,&"value".into())?.as_string().unwrap_or_default()}else{String::new()};
                let mut m=migration::load(s).map_err(|_|JsValue::NULL)?;
                m.insert(migration::slot("css-enabled"),(!text.is_empty()).to_string());
                m.insert(migration::slot("custom-css"),text.clone());
                migration::commit(s,m).map_err(|_|JsValue::NULL)?;
                transfer::apply(&self.window,s)?;
                if save{element(&self.document,"st-css")?.unchecked_ref::<HtmlDialogElement>().close()}else{js_sys::Reflect::set(&code,&"value".into(),&"".into())?;}
                element(&self.document,"custom-css")?.toggle_attribute_with_force("data-active",!text.is_empty())?;
                if let Some(e)=self.document.get_element_by_id("st-css-disabled"){e.remove()}
            }
            "st-add-theme"=>{
                let v=DRAFT.with(|d|d.borrow().clone()).or_else(||custom(&data(s))).unwrap_or_default();
                self.fill_editor(&v)?;
                return Ok(false)
            }
            "st-reset-theme"=>{
                let name=element(&self.document,"st-base")?.unchecked_ref::<HtmlSelectElement>().value();
                let v=serde_json::from_str(&preset(&name)).map_err(|_|JsValue::NULL)?;
                self.fill_editor(&v)?;
                DRAFT.with(|d|d.replace(Some(v)));
            }
            "st-save-theme"=>{
                let v=self.editor_value()?;
                self.update_look(Map::from([("custom-themes".into(),json!([v]).to_string()),("default-theme".into(),"custom".into()),("dark-theme".into(),"custom".into())]))?;
                for k in ["default-theme","dark-theme"]{
                    if let Some(sel)=self.document.get_element_by_id(k){
                        if sel.query_selector("option[value=custom]")?.is_none(){sel.insert_adjacent_html("beforeend","<option value=custom>custom</option>")?}
                        let sel=sel.unchecked_ref::<HtmlSelectElement>();
                        sel.set_value("custom");controls::sync(sel)?
                    }
                }
            }
            _=>return Ok(false)
        }
        Ok(true)
    }
}
pub(super) fn default_emoji(app:&App)->&'static str{
    let ua=app.window.navigator().user_agent().unwrap_or_default();
    if ["Macintosh","iPhone","iPad"].iter().any(|k|ua.contains(k)){"twemoji"}else{"noto-color-emoji"}
}
impl Model{
    pub(super) fn look_dialogs(&self)->String{
        let t=|a,b|self.lang.text(a,b);
        let mut h=String::from("<h3>Color</h3><section class=st-colors>");
        for k in COLORS.split_whitespace(){h+=&format!("<label>{k}<input type=color data-var=--color-{k}></label>")}
        for (section,keys) in [("Radius","radius-box radius-field radius-selector"),("Size","size-field size-selector border"),("Effect","depth noise dark")]{
            h+=&format!("</section><h3>{section}</h3><section>");
            for k in keys.split_whitespace(){
                let id=if k=="dark"{"color-scheme".into()}else{format!("--{k}")};
                let label=k.split_once('-').map_or(k,|(_,s)|s);
                let attr=if section=="Effect"{"type=checkbox class=ui-switch"}else{"type=text class=ui-input"};
                h+=&format!("<label>{label}<input {attr} data-var='{id}'></label>")
            }
        }
        let reset=t("Reset","重置");let save=t("Save","保存");
        h+="</section><footer><select id=st-base aria-label='Theme'>";
        for k in THEMES.split(','){h+=&format!("<option value={k}>{k}</option>")}
        h+=&format!("</select><button id=st-reset-theme>{reset}</button><a target=_blank rel=noreferrer href='https://daisyui.com/theme-generator/'>{}</a><button class=st-main id=st-save-theme>{save}</button></footer>",t("Details","更多详情"));
        let css=format!("<small>{}</small><textarea id=st-code spellcheck=false aria-label=CSS placeholder='#app {{&#10;  font-size: 14px;&#10;}}'></textarea><footer><button id=st-css-reset>{reset}</button><button class=st-main id=st-css-save>{save}</button></footer>",t("Styles are applied as written. Invalid rules can disrupt the interface. External URLs may send requests.","以下样式会原样注入页面，无效的规则可能导致界面显示异常。外链可能发起请求。"));
        dialog("st-theme",t("Custom theme","自定义主题"),&h,self.lang)+&dialog("st-css",t("Custom CSS","自定义 CSS"),&css,self.lang)
    }
}
