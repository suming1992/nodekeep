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
        let style=if setting("earth-visual-mode").as_deref()==Some("space"){"selected"}else{""};
        format!("<div class='ov-card earth-card'><header class=ov-toolbar><span class=ov-title>{}</span><div class=earth-tools><div>{}{}</div><select id=ov-style><option value=flat>{}</option><option value=space {style}>{}</option></select>{}{}{}</div></header><div id=ov-earth><canvas class=earth-gl></canvas><canvas class=earth-overlay></canvas><div class=earth-top><select id=ov-ip2>{apis}</select><div>{} <code id=earth-local>—</code>{}</div>{}<section role=status id=earth-flags></section></div><div id=earth-center></div><div class=earth-links><a href='https://db-ip.com/db/lite.php' target=_blank rel=noreferrer>DB-IP City Lite</a> · <a href='https://db-ip.com/' target=_blank rel=noreferrer>DB-IP</a> · CC BY 4.0<br><a href='https://www.solarsystemscope.com/textures/' target=_blank rel=noreferrer>Solar System Scope · CC BY 4.0</a></div><div class=earth-legend><span>{}</span><span>{}</span><span>{}</span></div><div id=earth-tip hidden></div><div class=earth-wheel></div></div></div>",
            t("Global connections","全球连接"),btn("3d","3D","3D"),btn("2d","2D","2D"),t("Flat","扁平"),t("Space","星空"),
            btn("labels",t("City names","城市名"),icons::MAP_PIN),btn("spin",t("Rotation","自转"),icons::PAUSE),btn("full",t("Fullscreen","全屏"),icons::ARROWS_POINTING_OUT),
            t("Local IP","本机 IP"),btn("eye",t("Show or hide IP","显示或隐藏 IP"),icons::EYE_SLASH),btn("retry",t("Check local IP","查询本机 IP"),icons::ARROW_PATH),
            t("Local","本机"),t("Proxied","经代理"),t("Direct","直连"))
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
            for (id,title) in [("ov-ip2","IP"),("ov-style",l.text("Style","地球样式"))]{
                crate::controls::enhance(doc,element(doc,id)?.unchecked_ref(),title)?
            }
        }
        let flat=setting("earth-projection").as_deref()==Some("2d");
        let space=setting("earth-visual-mode").as_deref()==Some("space");
        let api=checks::source(2);
        let (rev,busy,answer)=checks::STATE.with_borrow(|s|(s.revision,s.busy[api],s.results[api].clone()));
        let local=answer.as_ref().and_then(|v|v.as_ref().ok());
        let ip=if let Some(info)=local{
            if self.ov.globe.reveal{&info.ip}else if info.ip.contains(':'){"****:****"}else{"***.***.***.***"}
        }else{"—"};
        update(doc,"earth-local",ip);
        let session=self.session.borrow();
        let k=(session.generation,session.data.revisions[2],rev,api);
        let same=self.ov.globe.key==Some(k);
        let mode=if flat{"2d"}else{"3d"};
        if same&&action.is_empty()&&root.get_attribute("data-map").as_deref()==Some(mode)&&root.has_attribute("data-space")==space{return Ok(())}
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
