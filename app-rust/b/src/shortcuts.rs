use super::*;
const KEY:&str="keyboard-shortcuts";
const ACTIONS:[(&str,&str);9]=[
    ("sidebar:toggle","B"),("proxies:toggle-manage-hidden-group","H"),
    ("backend:previous","P"),("backend:next","N"),
    ("page:1","1"),("page:2","2"),("page:3","3"),("page:4","4"),("page:5","5")
];
fn code(event:&KeyboardEvent)->String{
    let key=event.key();
    let name=match key.as_str(){
        "Control"|"Shift"|"Meta"|"Alt"|"Dead"|"Unidentified"=>return String::new(),
        " "=>"Space".into(),"+"=>"Plus".into(),
        _ if key.chars().count()==1=>key.to_uppercase(),
        _=>key
    };
    let mut result=String::new();
    for (on,prefix) in [(event.ctrl_key(),"Ctrl+"),(event.meta_key(),"Meta+"),(event.alt_key(),"Alt+"),(event.shift_key(),"Shift+")]{
        if on{result+=prefix}
    }
    result+&name
}
fn binding<'a>(keys:&'a Map,i:usize)->&'a str{
    keys.get(ACTIONS[i].0).map_or(ACTIONS[i].1,String::as_str)
}
impl Model{
    pub(super) fn shortcuts(&self)->String{
        let t=|a,b|self.lang.text(a,b);
        let mut html=format!("<p>{}</p>",t("Press a key or combination in a field. Backspace or Delete clears it.","点击输入框后可直接按单键或组合键设置快捷键，按 Backspace 或 Delete 可清空。"));
        let split=get(&self.values,"split-overview-page")=="true";
        let map=serde_json::from_str(get(&self.values,KEY)).unwrap_or_default();
        for i in 0..8+usize::from(split){
            let name=match i{
                0=>t("Toggle sidebar","展开/收起侧边栏").to_owned(),
                1=>t("Manage hidden groups","管理隐藏代理组").to_owned(),
                2=>t("Previous backend","切换到上一个后端").to_owned(),
                3=>t("Next backend","切换到下一个后端").to_owned(),
                _=>format!("{}{}",view::NAV[i-4+usize::from(!split)].0.title(self.lang),t(" page","页"))
            };
            html+=&format!("<div><label for=st-key-{i}>{name}</label><input class=ui-input readonly id=st-key-{i} data-key-index={i} value='{}' placeholder='{}'><button data-reset-key={i}>{}</button></div>",escape(binding(&map,i)),t("Press any key","按下任意键"),t("Reset","重置"));
        }
        html+=&format!("<p id=st-duplicates role=status>{}</p><button data-reset-key=all>{}</button>",escape(&duplicates(&map,self.lang)),t("Reset keyboard shortcuts","重置快捷键"));
        dialog("st-keys",t("Keyboard shortcuts","快捷键设置"),&html,self.lang)
    }
}
fn duplicates(keys:&Map,lang:Language)->String{
    for i in 1..ACTIONS.len(){
        let current=binding(keys,i);
        if !current.is_empty()&&(0..i).any(|j|binding(keys,j).eq_ignore_ascii_case(current)){
            return format!("{} {current}{}",lang.text("Duplicate shortcut:","检测到重复快捷键："),lang.text(". Only the first action is used.","。只有第一项会生效。"))
        }
    }
    String::new()
}
impl App{
    fn key_map(&self)->Map{
        self.storage.as_ref().and_then(|s|migration::read(s,&migration::slot(KEY))).and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub(super) fn save_key(&self,index:&str,new:Option<String>)->Res{
        let mut keys=self.key_map();
        if index=="all"{keys.clear()}
        else if let Some((action,default))=index.parse::<usize>().ok().and_then(|i|ACTIONS.get(i)).copied(){
            if let Some(value)=new.filter(|s|s!=default){keys.insert(action.into(),value);}
            else{keys.remove(action);}
        }
        migration::write(self.storage.as_ref().ok_or("storage")?,&migration::slot(KEY),&serde_json::to_string(&keys).unwrap()).map_err(|_|JsValue::NULL)?;
        for i in 0..ACTIONS.len(){
            if let Some(input)=self.document.get_element_by_id(&format!("st-key-{i}")){
                input.unchecked_ref::<HtmlInputElement>().set_value(binding(&keys,i))
            }
        }
        set_text(&self.document,"st-duplicates",&duplicates(&keys,self.prefs.language));
        Ok(())
    }
    fn shortcut(&mut self,k:&KeyboardEvent)->Res{
        if k.default_prevented()||k.is_composing()||k.key_code()==229{return Ok(())}
        let Some(target)=k.target().and_then(|v|v.dyn_into::<Element>().ok())else{return Ok(())};
        if let Some(index)=target.get_attribute("data-key-index"){
            if k.key()=="Tab"{return Ok(())}
            k.prevent_default();
            if k.key()=="Escape"{return target.unchecked_ref::<HtmlElement>().blur()}
            let mut value=code(k);
            if value.is_empty(){return Ok(())}
            if matches!(k.key().as_str(),"Backspace"|"Delete"){value.clear()}
            return self.save_key(&index,Some(value))
        }
        if target.closest("input,textarea,select,[contenteditable],[role=combobox]:not([data-select]),[role=menu]")?.is_some()
            ||self.document.query_selector("dialog[open],.ui-menu:popover-open,#backend-menu:popover-open")?.is_some(){return Ok(())}
        let value=code(k);
        if value.is_empty(){return Ok(())}
        let keys=self.key_map();
        let Some(i)=(0..ACTIONS.len()).find(|&i|binding(&keys,i).eq_ignore_ascii_case(&value))else{return Ok(())};
        let n=self.prefs.backends.len();
        if i>=2&&self.prefs.active_backend().is_none(){return Ok(())}
        match i{
            0=>{k.prevent_default();self.action("sidebar")?}
            1=>{
                k.prevent_default();
                let s=self.storage.as_ref().ok_or("storage")?;
                let key=migration::slot("manage-hidden-group-mode");
                let enabled=migration::read(s,&key).as_deref()!=Some("true");
                migration::write(s,&key,&enabled.to_string()).map_err(|_|JsValue::NULL)?;
                if let Some(p)=self.page.as_ref().and_then(|p|p.proxies.as_ref()){p.sync_settings()?}
            }
            2|3 if n>1=>{
                k.prevent_default();
                let current=self.prefs.backends.iter().position(|b|Some(&b.id)==self.prefs.active_id.as_ref()).unwrap_or(0);
                let next=(current+if i==2{n-1}else{1})%n;
                self.backend_action(&format!("be-switch:{}",self.prefs.backends[next].id))?
            }
            4.. =>if let Some((route,_))=view::NAV.get(i-4+usize::from(!self.flag("split-overview-page",false))){
                k.prevent_default();self.window.location().set_hash(route.path())?
            }
            _=>{}
        }
        Ok(())
    }
    pub(super) fn install_keys(&mut self)->Res{
        self.listeners.push(Listener::new(&self.document,"keydown",|e|APP.with(|slot|{
            if let Some(app)=slot.borrow().as_ref()&&let Ok(mut state)=app.try_borrow_mut()
                &&state.shortcut(e.unchecked_ref()).is_err(){ui::notice("keys",state.prefs.language.text("Shortcut failed","快捷键操作失败"),"failure")}
        }))?);
        Ok(())
    }
}
