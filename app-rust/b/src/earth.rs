use super::*;
#[wasm_bindgen]
extern "C"{
    #[wasm_bindgen(js_name=nkEarth)]
    fn earth(payload:&str,flat:bool,space:bool,action:&str);
}
#[derive(Default)]
pub(super) struct Globe{
    key:Option<(u64,u64,u64,usize)>,
    reveal:bool,
}
impl App{
    pub(super) fn earth_card(&self)->String{
        let l=self.prefs.language;
        let t=|a,b|l.text(a,b);
        let mut apis=String::new();
        for (i,name) in checks::API.iter().enumerate(){apis+=&format!("<option value='{name}' {}>{name}</option>",if i==checks::source(2){"selected"}else{""})}
        let btn=|id:&str,label:&str,icon:&str|format!("<button id=ov-earth-{id} data-action=ov-earth-{id} aria-label='{label}' title='{label}'>{icon}</button>");
        let [style,flat]=if setting("earth-visual-mode").as_deref()==Some("space"){["selected",""]}else{["","selected"]};
        format!("<div class='ov-card earth-card'><header class=ov-toolbar><span class=ov-title>{}</span><div class=earth-tools><div>{}{}</div><select id=ov-style><option value=space {style}>{}</option><option value=flat {flat}>{}</option></select>{}{}{}</div></header><div id=ov-earth><canvas class=earth-gl></canvas><canvas class=earth-overlay></canvas><div class=earth-top><select id=ov-ip2>{apis}</select><div>{} <code id=earth-local>—</code>{}</div>{}<section role=status id=earth-flags></section></div><div id=earth-center></div><div class=earth-links><a href='https://db-ip.com/db/lite.php' target=_blank rel=noreferrer>DB-IP City Lite · CC&nbsp;BY&nbsp;4.0</a><br><a href='https://www.solarsystemscope.com/textures/' target=_blank rel=noreferrer>Solar System Scope · CC&nbsp;BY&nbsp;4.0</a></div><div class=earth-legend><span>{}</span><span>{}</span><span>{}</span></div><div id=earth-tip hidden></div><div class=earth-wheel></div></div></div>",
            t("Global connections","全球连接"),btn("3d","3D","3D"),btn("2d","2D","2D"),t("Space","星空"),t("Flat","扁平"),
            btn("labels",t("Hide city names","隐藏城市名称"),icons::MAP_PIN),btn("spin",t("Pause globe rotation","停止地球自转"),icons::PAUSE),btn("full",t("Expand globe view","扩展地球画面"),icons::ARROWS_POINTING_OUT),
            t("Local IP","本机 IP"),btn("eye",t("Show or hide local IP","显示或隐藏本机 IP"),icons::EYE_SLASH),btn("retry",t("Check local IP","查询本机 IP"),icons::ARROW_PATH),
            t("Local device","本机"),t("Via proxy","经代理"),t("Direct","直连"))
    }
    pub(super) fn earth_action(&mut self,action:&str)->Result{
        let doc=&self.document;
        let button=element(doc,&format!("ov-earth-{action}"))?;
        match action{
            "retry"=>checks::lookup(checks::source(2),true),
            "eye"=>{self.ov.globe.reveal=!self.ov.globe.reveal;button.set_inner_html(if self.ov.globe.reveal{icons::EYE}else{icons::EYE_SLASH})}
            "2d"|"3d"=>self.save_ov("earth-projection",action)?,
            "full"=>{
                let card=button.closest(".earth-card")?.unwrap();
                button.set_inner_html(if card.toggle_attribute("data-full")?{icons::ARROWS_POINTING_IN}else{icons::ARROWS_POINTING_OUT})
            }
            "spin"|"labels"=>{
                let off=button.toggle_attribute("data-off")?;
                if action=="spin"{button.set_inner_html(if off{icons::PLAY}else{icons::PAUSE})}
            }
            _=>{}
        }
        self.earth_refresh(false,action)
    }
    pub(super) fn earth_refresh(&mut self,mounted:bool,action:&str)->Result{
        let doc=&self.document;
        let Some(root)=doc.get_element_by_id("ov-earth")else{self.ov.globe=Default::default();return Ok(())};
        let l=self.prefs.language;
        if mounted{
            self.ov.globe=Default::default();
            for (id,title) in [("ov-ip2",l.text("Public IP service","公网 IP 服务")),("ov-style",l.text("Globe style","地球样式"))]{
                crate::controls::enhance(doc,element(doc,id)?.unchecked_ref(),title)?
            }
        }
        if mounted || matches!(action,"spin"|"labels"|"full"){
            for id in ["spin","labels","full"]{
                let b=element(doc,&format!("ov-earth-{id}"))?;
                let off=b.has_attribute("data-off");
                let (pressed,label)=match id{
                    "spin"=>(off,if off{l.text("Resume globe rotation","继续地球自转")}else{l.text("Pause globe rotation","停止地球自转")}),
                    "labels"=>(!off,if off{l.text("Show city names","显示城市名称")}else{l.text("Hide city names","隐藏城市名称")}),
                    _=>{let full=root.closest(".earth-card[data-full]")?.is_some();(full,if full{l.text("Restore globe view","还原地球画面")}else{l.text("Expand globe view","扩展地球画面")})}
                };
                b.set_attribute("aria-pressed",if pressed{"true"}else{"false"})?;
                b.set_attribute("title",label)?;b.set_attribute("aria-label",label)?;
            }
        }
        let flat=setting("earth-projection").as_deref()==Some("2d");
        let space=setting("earth-visual-mode").as_deref()==Some("space");
        let api=checks::source(2);
        let (rev,busy,answer)=checks::STATE.with_borrow(|s|(s.revision,s.busy[api],s.results[api].clone()));
        let local=answer.as_ref().and_then(|v|v.as_ref().ok());
        let ip=if busy{l.text("Getting...","获取中...").to_owned()}else{match &answer{
            Some(Ok(info)) if self.ov.globe.reveal=>info.ip.clone(),
            Some(Ok(info))=>masked(&info.ip),
            Some(Err(_))=>l.text("Lookup failed","查询失败").to_owned(),
            None=>"—".to_owned(),
        }};
        update(doc,"earth-local",&ip);

        let session=self.session.borrow();
        let k=(session.generation,session.data.revisions[2],rev,api);
        let same=self.ov.globe.key==Some(k);
        let mode=if flat{"2d"}else{"3d"};
        if same&&action.is_empty()&&root.get_attribute("data-map").as_deref()==Some(mode)&&root.has_attribute("data-space")==space{return Ok(())}
        for projection in ["3d","2d"] {
            element(doc,&format!("ov-earth-{projection}"))?.set_attribute(
                "aria-pressed", if projection == mode { "true" } else { "false" }
            )?;
        }
        root.set_attribute("data-map",mode)?;
        root.toggle_attribute_with_force("data-space",space)?;
        self.ov.globe.key=Some(k);
        let mut payload=String::new();
        if !same{
            let lang=l.text("en","zh-CN");
            let rows=session.data.connections.live.active.values().map(|r|{
                let ip=crate::connection_fields::address(&r.destination).0;
                (ip,if r.domain.is_empty(){ip}else{&r.domain},r.outbound_type=="direct",r.downlink.max(0),r.uplink.max(0),r.downlink_total.max(0))
            }).collect::<Vec<_>>();
            payload=serde_json::to_string(&(lang,local,&rows,busy,answer.is_none())).unwrap()
        }
        earth(&payload,flat,space,action);Ok(())
    }
}
fn masked(ip:&str)->String{
    match ip.parse(){
        Ok(std::net::IpAddr::V4(ip))=>{let o=ip.octets();format!("{}.{}.*.*",o[0],o[1])}
        Ok(std::net::IpAddr::V6(ip))=>{let s=ip.segments();format!("{:x}:{:x}:****:****",s[0],s[1])}
        Err(_)=>"—".into(),
    }
}
