use super::*;
use crate::{connection_fields::escape, controls::{self,Controls,Action},icons,migration::{self,Map},transfer,ui};
use web_sys::{HtmlDialogElement,HtmlInputElement,KeyboardEvent,UrlSearchParams};
type Res<T=()> = Result<T,JsValue>;
struct Item{
    group:usize, section:usize, anchor:&'static str, key:&'static str, label:&'static str, default:&'static str,
}
include!("settings_catalog.rs");
#[path="shortcuts.rs"] mod shortcuts;
#[path="appearance.rs"] mod appearance;
#[path="icon_settings.rs"] mod icon_settings;
#[path="label_editor.rs"] pub(crate) mod label_editor;
const ICON:[&str;5]=[icons::SERVER,icons::HOME,icons::SQUARES2_X2,icons::GLOBE_ALT,icons::ARROWS_RIGHT_LEFT];
const ORDER:&str="settings-menu-order";
const HIDDEN:&str="hidden-settings-items";
fn local(l:Language,s:&str)->&str{
    s.split_once('|').map_or(s,|(a,b)|if l==Language::Chinese{b}else{a})
}
fn checked(v:bool)->&'static str{if v{"checked"}else{""}}
fn data(s:&Storage)->Map{
    migration::load(s).and_then(|m|transfer::export(&m)).unwrap_or_default()
}
fn write(s:&Storage,mut changes:Map)->Result<(),()>{
    if let Some(size)=changes.get("proxy-card-size"){
        changes.insert("min-proxy-card-width".into(),if size=="small"{"130"}else{"145"}.into());
    }
    let mut m=migration::load(s)?;
    migration::project(&mut m,&changes,false)?;
    migration::commit(s,m)
}
fn get<'a>(m:&'a Map,k:&str)->&'a str{
    m.get(k).map(String::as_str).unwrap_or_else(||ITEMS.iter().find(|r|r.key==k).map_or("",|r|r.default))
}
struct Model{
    lang:Language,values:Map,hidden:std::collections::BTreeMap<String,bool>,order:Vec<usize>,mobile:bool,wide:bool,
}
impl Model{
    fn new(app:&App)->Self{
        let mut values=app.storage.as_ref().map(data).unwrap_or_default();
        let lang=app.prefs.language;
        if let Some(s)=&app.storage&&let Some(v)=migration::read(s,&migration::slot("css-enabled")){values.insert("css-enabled".into(),v);}
        values.insert("language".into(),lang.code().into());
        let requested:Vec<String>=serde_json::from_str(get(&values,ORDER)).unwrap_or_default();
        let mut order=vec![];
        for name in requested.iter().map(String::as_str).chain(GROUP){
            if let Some(i)=GROUP.iter().position(|v|*v==name)&&!order.contains(&i){order.push(i)}
        }
        let mobile=app.window.inner_width().ok().and_then(|n|n.as_f64()).unwrap_or(1200.)<=768.;
        // The shell stays hidden until WASM startup returns.
        let width=app.root.client_width();
        let wide=if width>0{width>=900}else{
            let rail=if app.flag("is-sidebar-collapsed",true){72.}else{256.};
            app.window.inner_width().ok().and_then(|n|n.as_f64()).unwrap_or_default()>=900.+rail
        };
        if !values.contains_key("emoji"){
            values.insert("emoji".into(),appearance::default_emoji(app).into());
        }
        let hidden=serde_json::from_str(get(&values,HIDDEN)).unwrap_or_default();
        Self{lang,values,hidden,order,mobile,wide}
    }
    fn hidden(&self,k:&str)->bool{self.hidden.get(k)==Some(&true)}
    fn visible(&self,item:&Item)->bool{
        let val=|k| get(&self.values,k);
        match item.key{
            "dark-theme"=>val("auto-theme")=="true",
            "blur-intensity"|"dashboard-transparent"=>!val("custom-background-image").is_empty(),
            "scroll-animation-effect"|"swipe-in-pages"|"disable-pull-to-refresh"=>self.mobile,
            "swipe-in-tabs"=>self.mobile&&val("swipe-in-pages")=="true",
            "keyboard-shortcuts"|"show-statistics-when-sidebar-collapsed"|"number-of-charts-in-sidebar"=>!self.mobile,
            "table-width-mode"|"connection-table-size"=>match val("connection-display-style"){"card"=>false,"table"=>true,_=>!self.mobile},
            _=>true
        }
    }
    fn row(&self,r:&Item)->String{
        let t=|a,b|self.lang.text(a,b);
        let k=r.key;
        let name=match k{"config"=>t("Dashboard settings","面板配置"),"icon-reflect-list"=>t("Custom icons","自定义图标"),_=>local(self.lang,r.label)};
        let mut label=name.to_string();
        let value=get(&self.values,k);
        let v=escape(value);
        let names;
        let mut note="";
        let mut tip="";
        let mut extra="";
        let mut id=k.to_string();
        let choices=match k{
            "default-theme"|"dark-theme"=>{names=appearance::themes(&self.values);&names},
            "font"=>{
                if value=="PingFang"{note=t("Requires the font on this device.","设备上装了才会生效")}
                "MiSans,SarasaUi,PingFang,FiraSans,SystemUI"
            }
            "emoji"=>"twemoji,noto-color-emoji",
            "language"=>"en-US:English,zh-CN:简体中文",
            "number-of-charts-in-sidebar"=>"1,2,3",
            "proxy-preview-type"=>"auto:Auto|自动,dots:Dots|点,bar:Bar|条",
            "proxy-folder-mode-setting"=>"auto:Auto|自动,on:On|开启,off:Off|关闭",
            "proxy-card-size"|"connection-table-size"=>"small:Small|小,large:Large|大",
            "connection-display-style"=>"auto:Auto|自动,card:Card|卡片,table:Table|表格",
            "proxy-chain-direction"=>"normal:Normal|正常,reverse:Reverse|反向",
            "table-width-mode"=>"auto:Auto|自动,manual:Manual|手动",
            "geoip-info-api"=>{tip=t("Connection detail IP lookups only. IP checks and the globe have separate sources.","仅用于连接详情的 IP 查询，IP 检查和地球各有独立的数据源。");"ip.sb,ipwho.is,ipapi.is"},
            _=>""
        };
        let input=if !choices.is_empty(){
            let mut h=format!("<select data-pref='{k}' id='{k}' aria-label='{name}'>");
            for entry in choices.split(','){
                let (key,text)=entry.split_once(':').unwrap_or((entry,entry));
                h+=&format!("<option value='{key}' {}>{}</option>",if key==value{"selected"}else{""},local(self.lang,text))
            }
            id+="-trigger";
            h+="</select>";
            if k=="default-theme"{h+=&format!("<button id=st-add-theme data-open-dialog=st-theme aria-label='{}'>{}</button>",t("Custom theme","自定义主题"),icons::PLUS)}
            h
        }else{match k{
            "custom-css"=>{
                if !v.is_empty()&&get(&self.values,"css-enabled")!="true"{label+=&format!("<small id=st-css-disabled>{}</small>",t("Disabled. Review and save to enable.","已停用，请检查后手动保存启用。"))}
                format!("<button id=custom-css {} aria-label='{name}' data-open-dialog=st-css>{}</button>",if v.is_empty(){""}else{"data-active"},icons::PENCIL_SQUARE)
            }
            "custom-background-image"=>{extra="wrap";format!("<input type=text class=ui-input id='{k}' value='{v}'><button aria-label='{}' data-clear='{k}'>{}</button><button id=st-upload aria-label='{}'>{}</button><input id=st-picture type=file hidden accept='image/*'>",t("Clear","清空"),icons::X_MARK,t("Upload","上传"),icons::ARROW_UP_TRAY)},
            "dashboard-transparent"|"blur-intensity"=>{
                extra="sub";
                let (max,unit)=if k=="blur-intensity"{(40,"px")}else{(100,"%")};
                let pct=v.parse::<f64>().unwrap_or_default()*100./max as f64;
                format!("<input type=range style='--fill:{pct}%' id='{k}' min=0 max={max} value='{v}'><output for='{k}'>{v}{unit}</output>")
            }
            "backend"=>return format!("<div tabindex=-1 data-anchor='{}' class=st-backend><a href='https://github.com/SagerNet/sing-box' target=_blank rel=noreferrer><b>{name}</b> {} <span class=st-version>sing-box <span id=be-version></span></span><small data-tip='{}'>API v1</small></a><button popovertarget=backend-menu><i class=st-dot></i><span id=be-current></span>{}</button></div>",r.anchor,include_str!("sing-box.svg"),t("Native API v1","原生 API v1"),icons::CHEVRON_UP_DOWN),
            "source-ip-label-list"=>{
                let n=serde_json::from_str::<Vec<crate::log_settings::Label>>(value).unwrap_or_default().len();
                label+=&format!("<span id=cn-label-count>{}</span>",if n==0{String::new()}else{format!(" ({n})")});
                format!("<button id=source-ip-label-list aria-label='{name}'>{}</button>",icons::PENCIL_SQUARE)
            }
            "icon-reflect-list"=>{
                let count=serde_json::from_str::<Vec<serde_json::Value>>(value).unwrap_or_default().len();
                label+=&format!(" (<span id=st-icon-count>{count}</span>)");
                format!("<button id=icon-reflect-list data-open-dialog=st-icons aria-label='{name}'>{}</button>",icons::PENCIL_SQUARE)
            }
            "keyboard-shortcuts"=>format!("<button id=keyboard-shortcuts aria-label='{name}' data-open-dialog=st-keys>{}</button>",icons::PENCIL_SQUARE),
            "config"=>format!("<button id=config aria-label='{name}' data-open-dialog=st-config>{}</button>",icons::COG6_TOOTH),
            "updates"=>{
                extra="wrap";
                note=t("Updates are not checked automatically. Replace the dashboard files manually from a NodeKeep release. The dashboard does not upgrade the core.","默认不检查更新，面板也不会触发内核升级。请自行下载 NodeKeep 发布包并替换静态文件（目标 Releases 地址以仓库迁移上线后为准）。");
                format!(concat!("<a id=updates target=_blank rel=noreferrer href='https://github.com/",include_str!("../repository"),"/releases'>{}</a>"),t("View releases","查看发布"))
            },
            "low-latency"|"medium-latency"|"proxy-group-icon-size"|"proxy-group-icon-margin"=>{
                let unit=if k.ends_with("latency"){"ms"}else{""};
                format!("<input class=ui-input type=number step=any id='{k}' value='{v}' data-pref='{k}'>{unit}")
            },
            "geoip-country-database-url"|"geoip-asn-database-url"=>{
                extra="wrap";
                tip=t("The browser downloads and caches this database. Leave blank to use the default.","用于本地解析连接 IP 的归属信息，从该地址加载 mmdb 并缓存在浏览器中。留空则使用默认地址。");
                let file=if k.contains("country"){"Country"}else{"ASN"};
                let url=if v.is_empty(){format!("https://testingcf.jsdelivr.net/gh/P3TERX/GeoLite.mmdb@download/GeoLite2-{file}.mmdb")}else{v};
                format!("<input class=ui-input type=url id='{k}' value='{url}' data-pref='{k}'><button data-clear='{k}' aria-label='{}'>{}</button>",t("Clear","清空"),icons::X_MARK)
            },
            _ if matches!(r.default,"true"|"false")=>{
                if k=="disable-pull-to-refresh"{tip=t("Turn this on if scrolling triggers refreshes.","上下滚动时经常卡顿或误触发下拉刷新时，可尝试开启。")}
                if k=="swipe-in-tabs"{extra="sub"}
                format!("<input class=ui-switch role=switch type=checkbox id='{k}' data-pref='{k}' {}>",checked(value=="true"))
            },
            _=>return String::new()
        }};
        if !tip.is_empty(){label+=&format!(" <button class=st-help data-tip='{tip}' aria-label='{tip}'>{}</button>",icons::QUESTION_MARK_CIRCLE)}
        if !note.is_empty(){label+=&format!("<small>{note}</small>")}
        format!("<div data-anchor='{}' tabindex=-1 class='st-row {extra}'><label for='{id}'>{label}</label><div class=st-field>{input}</div></div>",r.anchor)
    }
}

fn jump(i:usize,key:&str)->String{
    let mut url=format!("#/settings?section={}",GROUP[i]);
    if !key.is_empty(){url+=&format!("&setting={key}")}
    url
}
fn dialog(id:&str,title:&str,body:&str,lang:Language)->String{
    format!("<dialog class=ui-dialog id='{id}' tabindex=-1 aria-label='{title}'><div class=dialog-head><strong>{title}</strong><button data-close-dialog aria-label='{}'>{}</button></div><div class=dialog-body>{body}</div></dialog>",lang.text("Close","关闭"),icons::X_MARK)
}
impl Model{
    fn groups(&self)->impl Iterator<Item=usize>+'_{
        self.order.iter().copied().filter(|&i|!self.hidden(GROUP[i]))
    }
    fn section(&self,i:usize,release:&str)->String{
        let mut html=format!("<header><i>{}</i><div><h2>{}</h2><small>{}</small></div></header>",ICON[i],local(self.lang,NAME[i]),local(self.lang,DESC[i]));
        if i==1{
            html+=&format!(concat!("<div class=st-brand><img alt='' width=28 height=28 src='./assets/{release}/icons/icon.svg'><div><a href='https://github.com/",include_str!("../repository"),"' target=_blank rel=noreferrer>NodeKeep</a> v{} <code>{}</code><small>sing-box Dashboard</small></div></div>"),option_env!("NODEKEEP_VERSION").unwrap_or(include_str!("../version")),release.chars().take(8).collect::<String>(),release=release);
        }
        let mut section=None;
        for r in ITEMS.iter().filter(|r|r.group==i&&self.visible(r)&&!self.hidden(r.anchor)){
            let row=self.row(r);
            if row.is_empty(){continue}
            if section!=Some(r.section){
                if section.is_some(){html+="</div>"}
                html+=&format!("<h3>{}</h3><div class=st-card>",local(self.lang,SECTION[r.section]));
                section=Some(r.section)
            }
            html+=&row;
            if r.key=="geoip-asn-database-url" || (r.key=="geoip-country-database-url" && self.hidden("generalSettings.geoipASNDatabaseURL")) {
                html+="<div class=st-row><span><small><a href='https://www.maxmind.com' target=_blank rel=noreferrer>This product includes GeoLite Data created by MaxMind, available from https://www.maxmind.com</a></small></span></div>";
            }
        }
        if section.is_some(){html+="</div>"}
        if i==1{
            html+=&format!("<h3>{}</h3><div class=st-card><a class=st-row href='./THIRD_PARTY_NOTICES.txt' target=_blank rel=noreferrer><span>{}<small>{}</small></span>{}</a></div>",
                self.lang.text("About","关于"),self.lang.text("Licenses and third-party notices","许可与第三方声明"),
                self.lang.text("This software uses the MiSans font","本软件使用了 MiSans 字体"),icons::CHEVRON_RIGHT);
        }
        html
    }
    fn search(&self,query:&str)->String{
        let q=query.trim().to_lowercase();
        if q.is_empty(){return String::new()}
        let mut out=String::new();
        let mut hidden=0;
        for &i in &self.order{
            let mut first=true;
            for r in ITEMS.iter().filter(|r|r.group==i&&self.visible(r)){
                let alias=match r.key{"config"=>"Dashboard settings|面板配置","custom-css"=>"css style",_=>""};
                if ![r.label,NAME[i],SECTION[r.section],alias].iter().any(|s|s.to_lowercase().contains(&q)){continue}
                if self.hidden(r.anchor)||self.hidden(GROUP[i]){hidden+=1;continue}
                if self.row(r).is_empty(){continue}
                if first{out+=&format!("<h4>{}</h4>",local(self.lang,NAME[i]));first=false}
                out+=&format!("<button data-go='{}'>{}<span>{}<small>{}</small></span>{}</button>",jump(i,r.anchor),ICON[i],local(self.lang,r.label),local(self.lang,SECTION[r.section]),icons::CHEVRON_RIGHT)
            }
        }
        if hidden>0{
            let msg=self.lang.text("Hidden matches","在已隐藏设置中找到");
            out+=&format!("<button data-open-dialog=st-custom>{} {msg} {hidden} {}</button>",icons::EYE_SLASH,self.lang.text("","项"))
        }
        if out.is_empty(){out=format!("<p>{}</p>",self.lang.text("No matching settings","没有找到匹配的设置"))}
        out
    }
    fn custom(&self)->String{
        let t=|a,b|self.lang.text(a,b);
        let mut out=format!("<p>{}</p><button data-preset=all>{}</button><button data-preset=basic>{}</button>",t("Choose categories and items to display, and reorder categories.","选择需要显示的类别和设置项，并调整类别顺序。"),t("Show all","全部显示"),t("Simplified","精简显示"));
        for &i in &self.order{
            let name=local(self.lang,NAME[i]);
            out+=&format!("<details open data-group={i}><summary><input class=ui-switch type=checkbox aria-label='{name}' data-show='{}' {}><span>{name}</span><button data-up={i} aria-label='{}'>{}</button><button data-down={i} aria-label='{}'>{}</button>{}</summary><div>",GROUP[i],checked(!self.hidden(GROUP[i])),t("Move up","上移"),icons::CHEVRON_UP,t("Move down","下移"),icons::CHEVRON_DOWN,icons::CHEVRON_RIGHT);
            for r in ITEMS.iter().filter(|r|r.group==i&&r.key=="config").chain(ITEMS.iter().filter(|r|r.group==i&&r.key!="config")){
                out+=&format!("<label><input type=checkbox data-show='{}' {}>{}</label>",r.anchor,checked(!self.hidden(r.anchor)),local(self.lang,r.label))
            }
            out+="</div></details>"
        }
        out
    }
    fn html(&self,current:Option<usize>,backend:&str,release:&str)->String{
        let t=|a,b|self.lang.text(a,b);
        let title=t("Settings","设置");
        let customize=t("Customize settings","自定义设置页");
        let custom=format!("<button id=st-customize data-open-dialog=st-custom data-tip='{customize}' aria-label='{customize}'>{}{}</button>",icons::ADJUSTMENTS_HORIZONTAL,if self.wide{t("Customize","自定义")}else{""});
        let custom=if js_sys::Reflect::get(&js_sys::global(),&"nkInstalled".into()).ok().and_then(|v|v.as_bool())==Some(true) {
            let name=t("Refresh","刷新");
            let refresh=format!("<button type=button id=st-refresh data-tip='{name}' aria-label='{name}'>{}</button>",icons::ARROW_PATH);
            if self.wide{format!("{custom}{refresh}")}else{format!("{refresh}{custom}")}
        }else{custom};
        let status=format!("<button class=st-status data-action=be-list><i class=st-dot></i><span>{}</span></button>",escape(backend));
        let placeholder=t("Search settings","搜索设置");
        let search=format!("<div class=st-search>{}<input type=text class=ui-input id=st-query placeholder='{placeholder}' aria-label='{placeholder}' autocomplete=off><button id=st-clear aria-label='{}'>{}</button><div id=st-results></div></div>",icons::MAGNIFYING_GLASS,t("Clear","清空"),icons::X_MARK);
        let mut top=String::new();
        let mut nav=String::new();
        for i in self.groups(){
            let name=local(self.lang,NAME[i]);
            let active=current==Some(i);
            if self.wide{
                nav+=&format!("<button data-go='{}' aria-current='{active}'>{}{name}</button>",jump(i,""),ICON[i])
            }else if current.is_some(){
                nav+=&format!("<option value='{}' {}>{name}</option>",GROUP[i],if active{"selected"}else{""})
            }else{
                nav+=&format!("<button data-go='{}'><i>{}</i><span>{name}<small>{}</small></span>{}</button>",jump(i,""),ICON[i],local(self.lang,DESC[i]),icons::CHEVRON_RIGHT)
            }
        }
        if self.wide{top=format!("<h2>{title}</h2>{status}{search}<nav>{nav}</nav>{custom}")}
        else if current.is_some(){
            top+=&format!("<button id=st-back aria-label='{}'>{}</button><select id=st-section aria-label='{title}'>{nav}</select>{status}<button id=st-find aria-label='{placeholder}'>{}</button>{custom}{search}",t("Back","返回"),icons::CHEVRON_LEFT,icons::MAGNIFYING_GLASS)
        }else{top+=&format!("<strong>{title}</strong>{status}{custom}{search}")}
        let main=if let Some(i)=current{self.section(i,release)}else if self.groups().next().is_none(){
            format!("<h2>{title}</h2><p class=st-empty>{}</p>",t("No visible categories. Restore them in Customize settings.","当前没有可见类别，可在自定义设置页中恢复。"))
        }else{format!("<h2>{title}</h2><nav class=st-card>{nav}</nav>")};
        format!("<aside>{top}</aside><article>{main}</article>{}{}",dialog("st-custom",customize,&self.custom(),self.lang),self.config())
    }
}

impl Model{
    fn config(&self)->String{
        let t=|a,b|self.lang.text(a,b);
        let mut body=format!("<h3>{}</h3><div class=st-card>",t("JSON file","JSON 文件"));
        for (label,action,icon) in [(t("Export settings to file","导出设置到文件"),"data-action=export-settings",icons::ARROW_UP_TRAY),(t("Import settings from file","从文件导入设置"),"id=st-file",icons::ARROW_DOWN_TRAY)]{
            let note=if action=="data-action=export-settings"{t("<small>Includes source labels, group names and URL tokens. Excludes backend addresses and passwords.</small>","<small>不含后端地址和密码。包含来源标签、分组名称和自定义网址中的令牌。</small>")}else{""};
            body+=&format!("<div class=st-row><span>{label}{note}</span><button {action} aria-label='{label}'>{icon}</button></div>")
        }
        let import=t("Import settings from URL","从 URL 导入设置");
        body+=&format!("<input type=file hidden id=settings-file accept='.json,application/json'></div><h3>URL</h3><div class=st-card><div class='st-row wrap'><label for=import-settings-url>{import}</label><div class=st-field><input class=ui-input id=import-settings-url><button id=st-url-reset hidden>{}</button><span id=st-url-help tabindex=0 data-tip='{}'>{}</span><button data-action=import-url aria-label='{import}'>{}</button></div></div>",t("Reset","重置"),t("Use a trusted settings file URL","请填写可信的设置文件网址"),icons::QUESTION_MARK_CIRCLE,icons::ARROW_DOWN_TRAY);
        for (id,label) in [("auto-import-settings",t("Auto-import from URL","自动从 URL 导入设置")),("skip-confirm",t("Confirm before overwriting local settings","覆盖本地设置前确认"))]{
            let help=if id=="auto-import-settings"{format!("<span tabindex=0 data-tip='{}'>{}</span>",t("Check the URL on startup. Sensitive changes require confirmation.","启动时检查网址，敏感变更仍需确认。"),icons::QUESTION_MARK_CIRCLE)}else{String::new()};
            body+=&format!("<label class=st-row><span>{label}{help}</span><input class=ui-switch type=checkbox role=switch id={id}></label>")
        }
        body+="</div><div role=status id=st-error></div>";
        dialog("st-config",t("Dashboard settings","面板配置"),&body,self.lang).replacen("</strong>",&format!("</strong><button data-action=reset-settings>{}</button>",t("Restore defaults","恢复默认设置")),1)
    }
}

fn run(f:impl FnOnce(&mut App)->Res){
    APP.with(|slot|{
        if let Some(app)=slot.borrow().as_ref()&&let Ok(mut a)=app.try_borrow_mut()
            &&f(&mut a).is_err(){ui::notice("settings",a.prefs.language.text("Settings operation failed","设置操作失败"),"failure")}
    })
}
impl App{
    pub(super) fn setup_config(&self)->Res{
        element(&self.document,"settings")?.set_inner_html(&Model::new(self).config());
        if let Some(s)=&self.storage{transfer::mount(&self.window,s)}
        Ok(())
    }
    fn go_settings(&mut self,url:&str)->Res{
        let history=self.window.history()?;
        let single=self.root.client_width()<900;
        if single&&self.document.get_element_by_id("st-section").is_none(){
            history.push_state_with_url(&"settings-list".into(),"",Some(url))?
        }else{
            history.replace_state_with_url(&history.state()?,"",Some(url))?
        }
        self.root.set_scroll_top(0);
        self.render_settings()
    }
    pub(super) fn render_settings(&mut self)->Res{
        self.st_controls.dismiss();
        let model=Model::new(self);
        let hash=self.window.location().hash()?;
        let query=UrlSearchParams::new_with_str(hash.split_once('?').map_or("",|p|p.1))?;
        let wanted=query.get("section").or_else(||query.get("scrollTo"));
        let requested=model.groups().find(|&i|Some(GROUP[i])==wanted.as_deref());
        let current=requested.or_else(||if model.wide{model.groups().next()}else{None});
        crate::checks::show(current==Some(2)&&!self.flag("split-overview-page",false),true,false);
        let key=query.get("setting").unwrap_or_default();
        let anchor=ITEMS.iter().find(|r|Some(r.group)==requested&&r.anchor==key);
        let canonical=current.map_or_else(||"#/settings".to_owned(),|i|jump(i,anchor.map_or("",|r|r.anchor)));
        if hash!=canonical{self.window.history()?.replace_state_with_url(&JsValue::NULL,"",Some(&canonical))?}
        let doc=&self.document;
        let root=element(doc,"settings")?;
        let release=doc.document_element().and_then(|el|el.get_attribute("data-release")).unwrap_or_default();
        let backend=element(doc,"backend-name")?.text_content().unwrap_or_default();
        let previous=root.get_attribute("data-url");
        let entering=previous.as_deref()!=Some(&canonical);
        root.set_attribute("data-url",&canonical)?;
        root.toggle_attribute_with_force("data-enter",entering)?;
        root.set_class_name(if model.wide{"wide"}else if current.is_some(){"single"}else{"index"});
        root.toggle_attribute_with_force("data-mobile",model.mobile)?;
        root.set_inner_html(&model.html(current,&backend,&release));
        if current==Some(2)&&!self.flag("split-overview-page",false)&&let Some(card)=root.query_selector("article .st-card")?{
            card.insert_adjacent_html("afterbegin","<div id=ov-embed></div>")?;
        }
        if current==Some(4){
            root.insert_adjacent_html("beforeend",&dialog("cn-labels",model.lang.text("Source IP labels","源IP标签"),"",model.lang))?
        }
        if current==Some(3){root.insert_adjacent_html("beforeend",&self.icon_dialog())?}
        if current==Some(1){root.insert_adjacent_html("beforeend",&model.look_dialogs())?}
        if current==Some(1)&&!model.mobile{root.insert_adjacent_html("beforeend",&model.shortcuts())?}
        let selects=root.query_selector_all("select")?;
        for i in 0..selects.length(){
            if let Some(node)=selects.item(i){
                let sel=node.unchecked_ref::<HtmlSelectElement>();
                controls::enhance(doc,sel,&sel.get_attribute("aria-label").unwrap_or_default())?
            }
        }
        if let Some(s)=&self.storage{transfer::mount(&self.window,s)}
        if entering&&let Some(r)=anchor&&let Some(el)=root.query_selector(&format!("[data-anchor='{}']",r.anchor))?{
            el.set_attribute("data-flash","")?;
            el.unchecked_ref::<HtmlElement>().focus()?;
            el.scroll_into_view();
        }
        self.phase=None;
        self.refresh()
    }
    fn customize(&mut self,target:&Element)->Res{
        let mut m=Model::new(self);
        if let Some(k)=target.get_attribute("data-show"){
            if target.unchecked_ref::<HtmlInputElement>().checked(){m.hidden.remove(&k);}else{m.hidden.insert(k,true);}
        }else if let Some(preset)=target.get_attribute("data-preset"){
            m.hidden.clear();m.order=(0..5).collect();
            if preset=="basic"{
                for group in &GROUP[3..]{m.hidden.insert(group.to_string(),true);}
                for r in &ITEMS{
                    if matches!(r.key,"emoji"|"language"|"geoip-info-api"|"scroll-animation-effect"|"swipe-in-pages"|"swipe-in-tabs"|"disable-pull-to-refresh"|"number-of-charts-in-sidebar"|"two-columns"|"proxy-preview-type"|"proxy-card-size"|"proxy-group-icon-size"|"proxy-group-icon-margin"){m.hidden.insert(r.anchor.into(),true);}
                }
            }
        }else{
            let up=target.has_attribute("data-up");
            let Some(id)=target.get_attribute(if up{"data-up"}else{"data-down"}).and_then(|v|v.parse::<usize>().ok())else{return Ok(())};
            let Some(at)=m.order.iter().position(|&i|i==id)else{return Ok(())};
            let dest=if up{at.saturating_sub(1)}else{(at+1).min(4)};
            if dest==at{return Ok(())}
            m.order.swap(at,dest)
        }
        let order=m.order.iter().map(|&i|GROUP[i]).collect::<Vec<_>>();
        let changes=Map::from([(ORDER.into(),serde_json::to_string(&order).unwrap()),(HIDDEN.into(),serde_json::to_string(&m.hidden).unwrap())]);
        let dialog=element(&self.document,"st-custom")?;
        let scroll=dialog.query_selector(".dialog-body")?.map_or(0,|el|el.scroll_top());
        let closed=(0..5).filter(|i|dialog.query_selector(&format!("[data-group='{i}']:not([open])")).ok().flatten().is_some()).collect::<Vec<_>>();
        let result=write(self.storage.as_ref().ok_or("storage")?,changes);
        self.render_settings()?;
        let next=element(&self.document,"st-custom")?;
        for i in closed{if let Some(el)=next.query_selector(&format!("[data-group='{i}']"))?{el.remove_attribute("open")?}}
        next.unchecked_ref::<HtmlDialogElement>().show_modal()?;
        if let Some(el)=next.query_selector(".dialog-body")?{el.set_scroll_top(scroll)}
        result.map_err(|_|JsValue::NULL)
    }
    fn store_setting(&mut self,id:&str,value:String)->Res{
        if id=="st-section"{
            if let Some(i)=GROUP.iter().position(|k|*k==value){self.go_settings(&jump(i,""))?}
            return Ok(())
        }
        if id=="st-base"{
            let sel=element(&self.document,id)?.unchecked_into::<HtmlSelectElement>();
            sel.set_value(&value);
            return controls::sync(&sel)
        }
        if !ITEMS.iter().any(|r|r.key==id){return Ok(())}
        let s=self.storage.as_ref().ok_or("storage")?;
        if id.ends_with("-database-url")&&!value.is_empty()&&transfer::valid_url(&self.window,&value).is_err(){
            ui::notice("settings",self.prefs.language.text("Invalid database URL","归属库网址无效"),"failure");
            return Ok(())
        }
        let before=if id=="custom-background-image"{migration::read(s,&migration::slot(id)).unwrap_or_default()}else{String::new()};
        let look=matches!(id,"auto-theme"|"default-theme"|"dark-theme"|"custom-background-image"|"font"|"emoji"|"blur-intensity"|"dashboard-transparent");
        let mut changes=Map::from([(id.into(),value.clone())]);
        if id=="default-theme"{changes.insert("auto-theme".into(),(self.prefs.theme==settings::Theme::System).to_string());}
        if write(s,changes).is_err(){
            self.render_settings()?;
            return Err(JsValue::NULL)
        }
        if id=="language"{return self.reload_language()}
        if look{
            self.prefs.theme=Preferences::load(&self.window,Some(s)).theme;
            self.appearance()?;
            if id=="custom-background-image"{
                if before!=value&&migration::load(s).is_ok_and(|m|m.get(&migration::slot(id))==Some(&value)){appearance::drop_picture(&before)}
                if self.route!=Some(Route::Settings){return Ok(())}
                let el=element(&self.document,id)?.unchecked_into::<HtmlInputElement>();
                if el.value()!=value{el.set_value(&value)}
                if before.is_empty()!=value.is_empty(){
                    let focus=el.matches(":focus")?;
                    let pos=el.selection_start().ok().flatten();
                    self.render_settings()?;
                    if focus{
                        let new=element(&self.document,id)?.unchecked_into::<HtmlInputElement>();
                        new.focus()?;new.set_selection_start(pos)?;new.set_selection_end(pos)?
                    }
                }
            }
            if let Some(out)=self.document.query_selector(&format!("output[for='{id}']"))?{
                out.set_text_content(Some(&format!("{value}{}",if id=="blur-intensity"{"px"}else{"%"})))
            }
        }
        if id=="scroll-animation-effect"{self.root.toggle_attribute_with_force("data-bounce",value=="true")?;}
        if id=="disable-pull-to-refresh"{self.root.toggle_attribute_with_force("data-no-pull",value=="true")?;}
        if id=="split-overview-page"{self.navigation(Route::Settings)?}
        if matches!(id,"split-overview-page"|"auto-theme"|"font"|"connection-display-style"|"swipe-in-pages"){
            self.render_settings()?;
            if let Some(el)=self.document.get_element_by_id(&format!("{id}-trigger")).or_else(||self.document.get_element_by_id(id)){el.unchecked_ref::<HtmlElement>().focus()?}
        }else if let Some(el)=self.document.get_element_by_id(id)&&let Some(sel)=el.dyn_ref::<HtmlSelectElement>(){
            sel.set_value(&value);controls::sync(sel)?
        }
        Ok(())
    }
    fn setting_event(&mut self,e:&Event,target:&Element)->Res{
        let kind=e.type_();
        let key=e.dyn_ref::<KeyboardEvent>().map(|ev|ev.key()).unwrap_or_default();
        let btn=target.closest("button")?;
        let stat=target.closest("#ov-stats [data-tip]")?;
        let t=btn.as_ref().or(stat.as_ref()).unwrap_or(target);
        let id=t.id();
        // The release link is not a labelable form control. Leave navigation
        // to an explicit click on the link, even when its explanation wraps.
        if kind=="click"&&target.closest("label[for=updates]")?.is_some(){
            return element(&self.document,"updates")?.unchecked_ref::<HtmlElement>().focus()
        }
        if key=="Escape"&&t.has_attribute("data-select")&&self.st_controls.opened(&id){
            e.prevent_default();e.stop_propagation();self.st_controls.dismiss();return Ok(())
        }
        if target.has_attribute("data-label-key"){
            let open=self.st_controls.opened(&id);
            if matches!(kind.as_str(),"focusout"|"input")||kind=="click"&&open{
                self.st_controls.dismiss();return Ok(())
            }
            if kind=="click"||!open&&kind=="keydown"&&matches!(key.as_str(),"ArrowDown"|"ArrowUp"){
                e.prevent_default();return self.show_label_choices(target)
            }
        }else if let Some(list)=target.get_attribute("data-suggest"){
            if kind=="focusout"{self.st_controls.dismiss()}
            if matches!(kind.as_str(),"focusin"|"input"){
                let q=target.unchecked_ref::<HtmlInputElement>().value().to_lowercase();
                let items=element(&self.document,&list)?.query_selector_all("option")?;
                let choices=(0..items.length()).filter_map(|i|items.item(i)?.unchecked_ref::<Element>().get_attribute("value")).filter(|v|v.to_lowercase().contains(&q)).collect::<Vec<_>>();
                self.st_controls.open(target,Some(&choices),"")?;
            }
        }
        if target.has_attribute("data-suggest")||target.closest("[data-history]")?.is_some(){
            match self.st_controls.event(target,e)?{
                Action::History(value)=>{
                    let input=self.document.active_element().ok_or("focus")?;
                    input.unchecked_ref::<HtmlInputElement>().set_value(&value);
                    if let Some(row)=input.closest(".st-icon")?{self.update_icon(&row,"input")?}
                    if let Some(row)=input.closest(".cn-label-edit")?{self.edit_label(&row,false)?}
                    return Ok(())
                }
                Action::Handled=>return Ok(()),
                _=>{}
            }
        }
        if kind=="input"&&t.matches("input[type=range]")?{
            let input=t.unchecked_ref::<HtmlInputElement>();
            let pct=100.*input.value_as_number()/input.max().parse::<f64>().unwrap_or(100.);
            input.style().set_property("--fill",&format!("{pct}%"))?;
        }
        if self.appearance_event(t,e)?{return Ok(())}
        if self.icon_event(t,e)?{return Ok(())}
        if kind=="click"&&Controls::activate_trigger(target)?{self.st_controls.dismiss();return Ok(())}
        match self.st_controls.event(t,e)?{
            Action::Select(id,v)=>{
                if id=="be-protocol"{
                    let sel=element(&self.document,&id)?.unchecked_into::<HtmlSelectElement>();sel.set_value(&v);controls::sync(&sel)?;
                    return self.schedule()
                }
                if id.starts_with("ov-"){return self.ov_select(&id,&v)}
                return self.store_setting(&id,v)
            },
            Action::Handled=>return Ok(()),
            _=>{}
        }
        if t.has_attribute("data-select"){
            if kind=="focusout"{self.st_controls.dismiss()}
            if kind=="click"||kind=="keydown"&&matches!(key.as_str(),"ArrowUp"|"ArrowDown"|"Enter"|" "){
                e.prevent_default();
                if self.st_controls.opened(&id){self.st_controls.dismiss()}else{self.st_controls.open(t,None,"")?}
            }
            return Ok(())
        }
        if kind=="mousedown"&&t.closest("#st-results")?.is_some(){e.prevent_default()}
        if kind=="pointermove"&&t.closest("#st-results")?.is_some()&&t.tag_name()=="BUTTON"{
            if let Some(old)=self.root.query_selector("#st-results [aria-selected]")?{old.remove_attribute("aria-selected")?}
            t.set_attribute("aria-selected","true")?;
        }
        if id=="st-query"{
            let panel=element(&self.document,"st-results")?;
            let input=t.unchecked_ref::<HtmlInputElement>();
            match kind.as_str(){
                "input"|"focusin"=>{
                    panel.set_inner_html(&Model::new(self).search(&input.value()));
                    if let Some(first)=panel.query_selector("button")?{first.set_attribute("aria-selected","true")?}
                },
                "focusout"=>panel.set_inner_html(""),
                "keydown" if key=="Escape"=>{e.prevent_default();panel.set_inner_html("")},
                "keydown" if matches!(key.as_str(),"ArrowDown"|"ArrowUp"|"Enter")=>{
                    let items=panel.query_selector_all("button")?;
                    let n=items.length();
                    if n==0{return Ok(())}
                    e.prevent_default();
                    for i in 0..n{
                        let item=items.item(i).unwrap().unchecked_into::<Element>();
                        if !item.has_attribute("aria-selected"){continue}
                        if key=="Enter"{
                            if let Some(url)=item.get_attribute("data-go"){return self.go_settings(&url)}
                            panel.set_inner_html("");
                            element(&self.document,"st-custom")?.unchecked_ref::<HtmlDialogElement>().show_modal()?;
                            return Ok(())
                        }
                        item.remove_attribute("aria-selected")?;
                        let next=items.item(if key=="ArrowDown"{(i+1)%n}else{(i+n-1)%n}).unwrap().unchecked_into::<Element>();
                        next.set_attribute("aria-selected","true")?;
                        let top=next.unchecked_ref::<HtmlElement>().offset_top();
                        panel.set_scroll_top(top-panel.client_height()/2);
                        break
                    }
                },
                _=>{}
            }
            return Ok(())
        }
        if kind=="change"&&t.has_attribute("data-show")||kind=="click"&&t.matches("[data-up],[data-down],[data-preset]")?{
            return self.customize(t)
        }
        if kind=="click"{
            if let Some(index)=t.get_attribute("data-reset-key"){return self.save_key(&index,None)}
            if let Some(url)=t.get_attribute("data-go"){return self.go_settings(&url)}
            if let Some(k)=t.get_attribute("data-clear"){
                let input=element(&self.document,&k)?.unchecked_into::<HtmlInputElement>();
                input.set_value("");
                input.focus()?;
                return self.store_setting(&k,String::new())
            }
            match id.as_str(){
                "st-clear"=>{
                    let input=element(&self.document,"st-query")?.unchecked_into::<HtmlInputElement>();
                    input.set_value("");input.focus()?;
                    element(&self.document,"st-results")?.set_inner_html("");
                }
                "st-file"=>element(&self.document,"settings-file")?.unchecked_ref::<HtmlInputElement>().click(),
                "st-url-reset"=>element(&self.document,"import-settings-url")?.unchecked_ref::<HtmlInputElement>().set_value("./zashboard-settings.json"),
                "st-back"=>{
                    let history=self.window.history()?;
                    if history.state()?.as_string().as_deref()==Some("settings-list"){return history.back()}
                    history.replace_state_with_url(&JsValue::NULL,"",Some("#/settings"))?;
                    self.root.set_scroll_top(0);
                    return self.render_settings()
                }
                "st-find"=>{element(&self.document,"settings")?.toggle_attribute("data-search")?;}
                _=>{}
            }
        }
        if id=="import-settings-url"||id=="st-url-reset"{transfer::url_hint(&self.window)}
        if (kind=="change"&&matches!(id.as_str(),"auto-import-settings"|"skip-confirm"|"import-settings-url"))||(kind=="click"&&id=="st-url-reset"){
            let ok=transfer::action(&self.window,self.storage.as_ref().ok_or("storage")?,"save-import").is_ok();
            set_text(&self.document,"st-error",if ok{""}else{self.prefs.language.text("Check the URL or storage","请检查网址或存储空间")});
            return Ok(())
        }
        if !t.has_attribute("data-pref"){return Ok(())}
        if let Some(input)=t.dyn_ref::<HtmlInputElement>(){
            let mut value=input.value();
            if input.type_()=="url"{
                if kind=="input"{
                    let input=input.clone();
                    let callback=Closure::once_into_js(move||{
                        if input.is_connected()&&input.value()==value{run(|a|a.store_setting(&id,value.trim().into()))}
                    });
                    self.window.set_timeout_with_callback_and_timeout_and_arguments_0(callback.unchecked_ref(),800)?;
                    return Ok(())
                }
                if kind=="change"{return self.store_setting(&id,value.trim().into())}
                return Ok(())
            }
            if kind!="change"{return Ok(())}
            if input.type_()=="checkbox"{value=input.checked().to_string()}
            if input.type_()=="number"{
                let (min,max)=match id.as_str(){"proxy-group-icon-size"=>(8.,64.),"proxy-group-icon-margin"=>(0.,32.),_=>(1.,10000.)};
                value=value.parse::<f64>().ok().filter(|n|n.is_finite()).unwrap_or(min).clamp(min,max).to_string();
                input.set_value(&value)
            }
            return self.store_setting(&id,value)
        }
        if kind=="change"&&let Some(sel)=t.dyn_ref::<HtmlSelectElement>(){return self.store_setting(&id,sel.value())}
        Ok(())
    }
    pub(super) fn install_settings(&mut self,host:&HtmlElement)->Res{
        self.install_keys()?;
        self.install_labels()?;
        self.listeners.push(Listener::capture(host,"close",|e|{
            if let Some(t)=e.target().and_then(|t|t.dyn_into::<Element>().ok())&&t.is_connected(){run(|a|a.setting_event(&e,&t))}
        })?);
        for kind in ["dragover","dragleave","drop","click","change","input","focusin","focusout","keydown","mouseover","mouseout","mousedown","pointermove","touchstart","touchmove","touchend","touchcancel"]{
            self.listeners.push(Listener::new(host,kind,move|e|{
                if let Some(target)=e.target().and_then(|el|el.dyn_into::<Element>().ok())&&target.closest("#settings,#overview,#ov-stats,#ov-foot,#be-start,#be-manager,#cn-labels [data-suggest],#cn-labels [data-history]").ok().flatten().is_some(){
                    run(|a|a.setting_event(&e,&target))
                }
            })?)
        }
        self.listeners.push(Listener::new(&self.window,"resize",|_|run(|a|{
            if a.route!=Some(Route::Settings){return Ok(())}
            let el=element(&a.document,"settings")?;
            let mobile=a.window.inner_width()?.as_f64().unwrap_or(1200.)<=768.;
            if el.matches(".wide")?!=(a.root.client_width()>=900)||el.has_attribute("data-mobile")!=mobile{return a.render_settings()}
            a.st_controls.reposition()
        }))?);
        Ok(())
    }
}
