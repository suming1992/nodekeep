use super::*;
use std::fmt::Write;
use crate::proxies::State;
fn speeds(session:&Session)->Map<(i64,i64)>{
    let mut result=Map::new();
    if session.phase!=Phase::Online{return result}
    for r in session.data.connections.published().active.values(){
        let list=if r.chain_list.is_empty(){std::slice::from_ref(&r.outbound)}else{&r.chain_list};
        for (i,n) in list.iter().enumerate(){
            if list[..i].contains(n){continue}
            let pair=result.entry(n.clone()).or_insert((0i64,0i64));
            pair.0=pair.0.saturating_add(r.speed(true,false));pair.1=pair.1.saturating_add(r.speed(false,false));
        }
    }
    result
}
struct Render<'a>{
    cfg:&'a Options,p:&'a State,lang:Language,speed:Map<(i64,i64)>,query:&'a str,
}
impl Render<'_>{
    fn pill(&self,g:&Group,node:Option<&str>)->String{
        let name=node.unwrap_or(&g.selected);
        let key=if node.is_some(){Test::Node(g.tag.clone(),name.into())}else{Test::Group(g.tag.clone())};
        let d=self.p.visible.delay(name);
        let mut body=if d==0{icons::BOLT.into()}else{format!("<span class=ui-number style='--value:{d}'>{d}</span>")};
        if self.p.progress.contains_key(&key){
            body+=r#"<i class="ui-dots"><b></b><b></b><b></b></i>"#;
        }
        let tip=self.p.visible.terminal(name).and_then(|k|self.p.visible.items.get(k)).filter(|i|i.time>0).map(|i|{
            let t=js_sys::Date::new(&JsValue::from_f64(i.time as f64*1000.));
            format!(r#"data-tip="{}-{:02}-{:02} {:02}:{:02}:{:02}  " data-delay="1000" data-tip-value="{d}ms" data-tone="px-t{}""#,t.get_full_year(),t.get_month()+1,t.get_date(),t.get_hours(),t.get_minutes(),t.get_seconds(),self.cfg.tone(d))
        }).unwrap_or_default();
        format!(r#"<button class="px-pill px-t{}" data-p="{}" aria-label="{} {d} ms" {tip}>{body}</button>"#,self.cfg.tone(d),if node.is_some(){"single"}else{"test"},self.lang.text("Test","测速"))
    }
    fn speed(&self,g:&Group)->String{
        let (down,up)=self.speed.get(&g.tag).copied().unwrap_or_default();
        let mut h="<div class=px-speed>".to_owned();
        for (v,svg,title) in [(down,icons::ARROW_DOWN,self.lang.text("Download speed","下载速度")),(up,icons::ARROW_UP,self.lang.text("Upload speed","上传速度"))]{
            let s=bytes(v);let (n,u)=s.split_once(' ').unwrap_or(("0","B"));
            let _=write!(h,"<span class='{}' title='{title}' aria-label='{title}'>{svg}{n} <small>{u}/s</small></span>",if v==0{"zero"}else{""});
        }
        h+"</div>"
    }
    fn card(&self,g:&Group,width:i32,compact:bool,panel:bool,offset:i32)->String{
        let l=self.lang;let c=self.cfg;let map=&self.p.visible;
        let nodes=c.nodes(g,map,self.query);
        let count=nodes.iter().filter(|n|map.delay(n)>0).count();
        let expanded=panel||(!compact&&c.expanded.get(&g.tag)==Some(&true));
        let selectable=g.selectable&&!g.kind.eq_ignore_ascii_case("loadbalance");
        let pending=self.p.selecting(&g.tag);
        let group=esc(&g.tag);
        let mobile=small();
        let marker=if mobile{icon(&g.tag,40,0,0)}else{icon(&g.tag,c.size,c.gap,0)};
        let mut h=format!(r#"<article data-id="{group}" data-group="{group}" class="px-card {} {} {} {} {}"><div class="px-head" data-p="{}"><div class="px-line">{marker}<button class="px-title" aria-expanded="{expanded}">{group}</button>"#,if compact{"mini"}else{""},if panel{"panel"}else{""},if selectable{"selectable"}else{""},if pending.is_some(){"busy"}else{""},if c.compact{"tiny"}else{""},if panel{"stay"}else if compact{"mobile"}else{"fold"});
        let info=format!("{} · {count}/{}",esc(&g.kind.to_uppercase()),g.items.len());
        let _=write!(h,r#"<span class="px-meta" data-tip="{info}" data-delay="700">{info}</span>"#);
        if !selectable{h+=&format!("<i aria-label='{}'>{}</i>",l.text("Read only","只读策略组"),icons::LOCK_CLOSED);}
        if !compact{
            if let Some(q)=c.filters.get(&g.tag){
                h+=&format!(r#"<div class="px-filter" data-p="stay"><input data-filter value="{}" placeholder="{} | Regex">{}</div>"#,esc(q),l.text("Search","搜索"),btn("reset",l.text("Clear","清空"),icons::X_MARK));
            }else{h+=&btn("filter",l.text("Search","搜索"),icons::MAGNIFYING_GLASS);}
        }
        let mut hide=String::new();
        if c.manage {
            let hidden=c.hidden.get(&g.tag)==Some(&true);
            let label=if hidden{l.text("Show group","显示代理组")}else{l.text("Hide group","隐藏代理组")};
            let _=write!(hide,r#"<button data-p="hide" data-tip="{label}" data-delay="500" aria-label="{label}" class="{}">{}</button>"#,if hidden{"add"}else{""},if hidden{icons::PLUS_CIRCLE_SOLID}else{icons::MINUS_CIRCLE_SOLID});
        }
        if !mobile{h+=&hide;h+=&self.pill(g,None);}
        h+="</div><div class=px-second>";
        if mobile{h+=&hide;}
        h+="<div class=px-now>";
        if !g.selected.is_empty(){
            h+=icons::ARROW_RIGHT_CIRCLE;
            let name=esc(&g.selected);
            let _=write!(h,r#"<span {}>{}{name}</span>"#,if map.group(&g.selected).is_some(){format!(r#"data-p="chain" data-link="{name}""#)}else{String::new()},icon(&g.selected,16,4,0));
            if c.final_node && let Some(n)=map.terminal(&g.selected) && n!=g.selected {h+=icons::ARROW_RIGHT_CIRCLE;h+=&icon(n,16,4,0);h+=&esc(n);}
        }
        h+="</div>";
        if !compact{h+=&self.speed(g);}
        if mobile{h+=&self.pill(g,None);}
        h+="</div></div>";
        if compact{return h+"</article>"}
        if expanded {
            let cols=((width+8)/(c.min as i32+8)).max(1) as usize;
            let step=if c.compact{56}else{68};
            let rows=nodes.len().div_ceil(cols);
            let offset=if offset<0&&c.truncate{
                let row=nodes.iter().position(|n|*n==g.selected).unwrap_or(0)/cols;
                if (row+1)*step>432{((row*step+step/2).saturating_sub(216)) as i32}else{0}
            }else{offset};
            let virtualize=c.truncate && rows>15 && !panel;
            let first=if virtualize{(offset.max(0) as usize/step).saturating_sub(3).min(rows.saturating_sub(12))}else{0};
            let last=if virtualize{(first+16).min(rows)}else{rows};
            let _=write!(h,r#"<div class="px-body" data-id="body" data-offset="{offset}"><div class="px-grid" role="radiogroup" aria-label="{group}" style="--min:{}px;padding-top:{}px;padding-bottom:{}px">"#,c.min,4+first*step,(rows-last)*step);
            if nodes.is_empty(){h+=&format!("<div class=px-empty>{}</div>",l.text("No data","暂无数据"));}
            for n in nodes.iter().skip(first*cols).take((last-first)*cols){
                let active=*n==g.selected.as_str();
                let kind=map.group(n).map(|v|&v.kind).or_else(||map.items.get(*n).map(|i|&i.kind)).map_or(String::new(),|s|s.to_ascii_lowercase().replacen("shadowsocks","ss",1).replacen("hysteria","hy",1).replacen("wireguard","wg",1));
                let busy=pending==Some(*n);
                let name=esc(n);
                let _=write!(h,r#"<div role="radio" tabindex="0" aria-checked="{active}" aria-disabled="{}" aria-busy="{busy}" class="px-node" data-id="{name}" data-node="{name}" data-p="choose"><div class="px-name {}" data-tip="{name}" data-delay="700">{}{name}</div><div class="px-desc"><span>{}</span>{}</div></div>"#,!selectable,if c.truncate{"clip"}else{""},icon(n,16,4,if active{2}else{1}),esc(&kind),if busy{format!("<small><i class=ui-spin></i>{}</small>",l.text("Switching…","切换中…"))}else{self.pill(g,Some(n))});
            }
            h+="</div></div>";
        }else if c.preview=="dots"||c.preview=="auto"&&width>16*nodes.len() as i32{
            h+="<div class=px-dots>";
            for n in nodes{
                let d=map.delay(n);let name=esc(n);let tone=c.tone(d);
                let _=write!(h,r#"<i data-id="{name}" data-p="choose" data-node="{name}" data-tip="{name}" data-tip-value="{}" data-tone="px-t{tone}" class="px-t{tone} {}"></i>"#,if d>0{format!(" {d}ms")}else{String::new()},if n==g.selected{"now"}else{""});
            }
            h+="</div>";
        }else{
            let mut counts=[0;4];for n in nodes{counts[c.tone(map.delay(n))]+=1;}
            h+="<div class=px-bar>";for (i,n) in counts.iter().enumerate(){let _=write!(h,"<i class=px-t{i} style='flex:{n}'></i>");}h+="</div>";
        }
        h+"</article>"
    }
    fn path(&self,start:&str,selected:&str,width:i32)->String{
        let mut h="<div class=px-path>".to_string();
        let map=&self.p.visible;
        let mut name=start;let mut seen=Vec::new();
        while !name.is_empty()&&!seen.contains(&name){
            if !seen.is_empty(){h+=icons::CHEVRON_RIGHT;}
            seen.push(name);
            let group=map.group(name);
            let _=write!(h,r#"<button data-p="path" data-link="{}" aria-pressed="{}" {}>{}{}</button>"#,esc(name),name==selected,if group.is_none(){"disabled"}else{""},icon(name,16,4,if name==selected{3}else{0}),esc(name));
            let Some(g)=group else{break};name=&g.selected;
        }
        let d=map.delay(start);
        if d>0{let _=write!(h,"<span class=px-t{}>{d}</span>",self.cfg.tone(d));}
        h+="</div>";
        if let Some(g)=map.group(selected){h+=&self.card(g,width-32,false,true,0);}
        h
    }
}
impl Page {
    pub(super) fn reveal(&self,name:&str,source:&Element)->Result{
        let dlg=self.find("#px-mobile")?.unchecked_into::<HtmlDialogElement>();
        let h=web_sys::window().unwrap().inner_height()?.as_f64().unwrap_or(800.);
        let r=source.get_bounding_client_rect();
        let many=self.session.borrow().data.proxies.visible.group(name).is_some_and(|g|g.items.len()>4);
        let top=(r.top()+r.bottom())/2.<h*if many{0.7}else{0.5};
        let mut off=if top{r.top()}else{h-r.bottom()};
        if off<h*0.15 || many && off>h*0.3{off=h*0.2;}
        self.mobile.replace(name.into());
        dlg.set_attribute("aria-label",name)?;
        let clip=match (top,r.left()<50.){
            (true,true)=>"0 52% calc(100% - 88px) 0",
            (true,false)=>"0 0 calc(100% - 88px) 52%",
            (false,true)=>"calc(100% - 88px) 52% 0 0",
            (false,false)=>"calc(100% - 88px) 0 0 52%",
        };
        dlg.set_attribute("style",&format!("{}:{off}px;--panel-max:{}px;--clip:{clip}",if top{"top"}else{"bottom"},(h-off-112.).max(88.)))?;
        dlg.remove_attribute("data-leaving")?;
        dlg.show_modal()?;
        Ok(())
    }
    pub fn refresh(&self,force:bool)->Result{
        if self.painting.replace(true){return Ok(())}
        let result=self.draw(force);
        self.painting.set(false);
        result
    }
    fn draw(&self,force:bool)->Result{
        let s=self.session.borrow();let p=&s.data.proxies;let map=&p.visible;
        if self.held.borrow().as_ref().is_some_and(|p|!p.secondary&&p.generation==s.generation&&p.epoch==s.proxy_epoch)
            && !force{return Ok(())}
        let root=if self.panel{self.root.clone()}else{self.find("#px-scroll")?};
        let width=root.client_width();let y=root.scroll_top();
        let rev=(s.generation,s.data.revisions[0],s.data.revisions[2],s.phase,width,y/96);
        if !force && self.seen.get()==Some(rev){return Ok(())}
        if self.seen.get().is_some_and(|old|old.0!=s.generation){
            if let Some(messages)=self.root.owner_document().and_then(|d|d.get_element_by_id("ui-messages")){messages.set_text_content(None);}
            for id in ["#px-mobile","#px-chain"]{if let Ok(d)=self.find(id){d.unchecked_ref::<HtmlDialogElement>().close();}}
        }
        if self.seen.get().is_some_and(|old|old.3==Phase::Online) && s.phase!=Phase::Online
            && let Some(messages)=self.root.owner_document().and_then(|d|d.get_element_by_id("ui-messages")){
            while let Some(info)=messages.query_selector(".info")?{info.remove();}
        }
        self.seen.set(Some(rev));
        // An empty filter represents an open editor only while its group exists.
        self.cfg.borrow_mut().filters.retain(|name,text|!text.is_empty()||map.group(name).is_some());
        let c=self.cfg.borrow();let q=self.query.borrow();let l=self.lang;
        let r=Render{cfg:&c,p,lang:l,speed:speeds(&s),query:&q};
        for (key,job) in &p.progress {
            if job.done==0{continue}
            let name=match key{Test::Group(n)=>n,Test::All=>l.text("All","全部"),_=>continue};
            ui::notice(&format!("{key:?}"),&format!("{name}\n{}/{} {}",job.done,job.total,l.text("tested","测试完成")),"info");
        }
        if self.panel{let (start,selected)=&*self.chain.borrow();ui::patch(&root,&r.path(start,selected,width))?;return self.bind_wheel(&root)}
        if let Ok(path)=self.find("#px-chain[open] .px-path-panel"){
            let (start,selected)=&*self.chain.borrow();
            ui::patch(&path,&r.path(start,selected,path.client_width()))?;
            self.bind_wheel(&path)?;
        }
        if let Ok(m)=self.find("#px-mobile[open]"){
            if let Some(g)=map.group(&self.mobile.borrow()){ui::patch(&m,&r.card(g,width-40,false,true,0))?;}
            else{m.unchecked_ref::<HtmlDialogElement>().close();}
        }
        let online=s.phase==Phase::Online;
        if let Ok(body)=self.find("#px-mobile[open] .px-body"){Self::fade(&body);}
        self.root.toggle_attribute_with_force("data-unselect",flag("disable-proxies-page-text-select",true))?;
        if let Some(b)=&s.profile{
            let name=esc(&crate::browser::backend_name(b));
            let version=s.data.version.as_ref().map(|v|format!("{} <b>sing-box {}</b><small>API v{}</small>",include_str!("sing-box.svg"),esc(&v.version),v.api)).unwrap_or_default();
            ui::patch(&self.find("#px-back")?,&format!(r##"<button type=button data-action=be-list aria-label='{}'><i class="{}"></i><span>{name}</span>{}</button><span>{version}</span>"##,l.text("Switch backend","切换后端"),if s.network!=crate::network::Network::Ready&&!matches!(s.phase,Phase::Idle|Phase::Rejected){"unknown"}else if online{"online"}else if s.phase==Phase::Connecting{"ui-spin"}else{"offline"},icons::CHEVRON_UP_DOWN))?;
        }
        self.root.toggle_attribute_with_force("data-bounce",flag("scroll-animation-effect",true))?;
        let mode=self.find("[data-p=mode]")?;
        mode.set_attribute("title",if c.global{l.text("Node search","节点搜索")}else{l.text("Group search","策略组搜索")})?;
        ui::patch(&mode,if c.global{icons::GLOBE_ALT}else{icons::RECTANGLE_GROUP})?;
        input(&self.find("#px-q")?).set_placeholder(if c.global{l.text("Search nodes | Regex","搜索节点 | Regex")}else{l.text("Search groups | Regex","搜索代理组 | Regex")});
        let all=self.find("[data-p=all]")?;
        let testing=p.progress.contains_key(&Test::All);
        all.toggle_attribute_with_force("disabled",!online||testing)?;
        ui::patch(&all,if testing{"<i class=ui-spin></i>"}else{icons::BOLT})?;
        let search=words(&q,"i");
        let matches=|n:&str|search.iter().all(|re|re.test(n));
        let mut list=map.order.clone();
        if map.group("GLOBAL").is_some()&&!flag("display-global-by-mode",false){list.push("GLOBAL".into());}
        list.retain(|n|if q.trim().is_empty(){c.manage||c.hidden.get(n)!=Some(&true)}else if c.global{map.group(n).is_some_and(|g|g.items.iter().any(|i|matches(&i.tag)))}else{matches(n)});
        self.folders_render(map,&mut list)?;
        let width=root.client_width();
        let toggle=self.find("[data-p=toggle]")?;
        let expanded=list.iter().any(|n|c.expanded.get(n)==Some(&true));
        toggle.set_attribute("aria-label",if expanded{l.text("Collapse all","收起全部")}else{l.text("Expand all","展开全部")})?;
        toggle.toggle_attribute_with_force("hidden",c.two&&width<640)?;
        ui::patch(&toggle,if expanded{icons::CHEVRON_UP}else{icons::CHEVRON_DOWN})?;
        let cols=if c.two&&list.len()>1{2}else{1};
        let mini=small()&&cols==2;
        let inner=(width-if small(){24}else{16}-12*(cols-1) as i32)/cols as i32-32;
        let mut html=String::new();
        if list.is_empty(){
            let text=if s.phase==Phase::Connecting{l.text("Connecting…","正在连接…")}else if !q.is_empty(){l.text("No matching groups","没有匹配的代理组")}else{l.text("No data","暂无数据")};
            html=format!("<div class=px-empty>{text}</div>");
        }else{
            for col in 0..cols{
                html+="<div class=px-column>";
                let mut top=0;
                for n in list.iter().skip(col).step_by(cols){
                    let Some(g)=map.group(n) else{continue};
                    let expanded=!mini&&c.expanded.get(n)==Some(&true);
                    let height=if expanded{512}else if mini{88}else{112};
                    if list.len()>40 && !expanded && (top+height<y-600||top>y+root.client_height()+600){
                        let _=write!(html,"<div style='height:{height}px'></div>");
                    }else{
                        html+=&r.card(g,inner,mini,false,*self.scroll.borrow().get(n).unwrap_or(&-1));
                    }
                    top+=height+12;
                }
                html+="</div>";
            }
        }
        self.shown.replace(list);
        let area=self.find("#px-list")?;
        area.toggle_attribute_with_force("inert",!online)?;
        ui::patch(&area,&html)?;
        let bodies=area.query_selector_all(".px-body")?;
        for i in 0..bodies.length(){
            let body=bodies.item(i).unwrap().unchecked_into::<Element>();
            let card=body.closest("[data-group]")?.unwrap();
            let name=attr(&card,"data-group");
            if !self.scroll.borrow().contains_key(&name){
                let offset=attr(&body,"data-offset").parse::<i32>().unwrap_or(0);
                body.set_scroll_top(offset);
                if !c.truncate && let Some(n)=body.query_selector("[aria-checked=true]")?{
                    let dy=(n.get_bounding_client_rect().top()-body.get_bounding_client_rect().top()) as i32;
                    if dy+n.client_height()>body.client_height(){body.set_scroll_top(dy+(n.client_height()-body.client_height())/2);}
                }
                self.scroll.borrow_mut().insert(name,body.scroll_top());
            }
            Self::fade(&body);
        }
        if self.restore.get() && !map.groups.is_empty(){
            self.restore.set(false);
            if let Some(storage)=web_sys::window().unwrap().session_storage()? && let Some(v)=storage.get_item("nodekeep-rust-b/px-scroll")?{
                let value:serde_json::Value=serde_json::from_str(&v).unwrap_or_default();
                let mut y=value["scrollTop"].as_i64().or(value.as_i64()).unwrap_or(0) as i32;
                if let Some(name)=value["item"].as_str(){
                    let cards=area.query_selector_all("[data-group]")?;
                    for i in 0..cards.length(){
                        let node=cards.item(i).unwrap().unchecked_into::<Element>();
                        if attr(&node,"data-group")==name{
                            y=(Self::card_top(&node)-root.get_bounding_client_rect().top()-value["offset"].as_f64().unwrap_or(0.)).round() as i32;
                            break
                        }
                    }
                }
                root.set_scroll_top(y);
            }
        }
        Ok(())
    }
}
