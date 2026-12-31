#[path="earth.rs"] mod earth;
#[path="statistics.rs"] mod statistics;
use super::*;
use crate::{icons,proxies::setting};
type Result<T=()>=std::result::Result<T,JsValue>;
use crate::charts::{curves,topology_draw};
#[derive(Default)]
pub(super) struct Dashboard{
    pub drag:Option<crate::controls::SortDrag>,
    pub reveal:bool,
    stats:statistics::Stats,
    globe:earth::Globe,
    flow:Option<(u64,u64,bool,bool)>,
    geo:crate::geo::Geo,
    network:Option<(u64,bool,u32,u32)>,
    pub revision:Option<(u64,u64,bool)>,
}
pub const CARDS:[&str;5]=["ChartsCard","NetworkCard","EarthGlobeCard","TopologyCharts","ConnectionHistory"];
pub fn order()->Vec<(usize,bool)>{
    let mut items=Vec::new();
    if let Some(serde_json::Value::Array(rows))=setting("overview-card-order").and_then(|v|serde_json::from_str(&v).ok()){
        for row in rows{
            if let Some(i)=CARDS.iter().position(|&key|row["card"]==key)&&!items.iter().any(|&(j,_)|i==j){items.push((i,row["visible"]!=false))}
        }
    }
    for i in 0..5{if !items.iter().any(|&(j,_)|i==j){let pos=if i==2{items.iter().position(|x|x.0==3)}else{None};items.insert(pos.unwrap_or(items.len()),(i,true))}}
    items
}
pub fn units(n:u64,mem:bool,speed:bool,side:bool)->(String,String){
    let suffix=if mem{&["B","KiB","MiB","GiB","TiB"][..]}else{&["B","kB","MB","GB","TB","PB","EB"][..]};
    let mut v=n as f64;
    let mut i=0;
    let base=if mem{1024.}else{1000.};
    while v>=base&&i+1<suffix.len(){v/=base;i+=1}
    let s=if side&&speed&&i==0{i=1;format!("{:.1}",v/1000.)}
    else if side{
        let x=(v*10.).floor()/10.;
        if speed{x.to_string()}else if x>=1000.{format!("1,{:03}{}",x as u64%1000,if x.fract()>0.{format!(".{}",(x*10.) as u64%10)}else{String::new()})}else{x.to_string()}
    }else{
        let k=if v>=100.{1.}else if v>=10.{10.}else{100.};
        ((v*k).round()/k).to_string()
    };
    (s,format!("{}{}",suffix[i],if speed{"/s"}else{""}))
}
pub fn bytes(n:u64,mem:bool,side:bool)->String{
    let (n,u)=units(n,mem,false,side);format!("{n} {u}")
}
fn update(doc:&Document,id:&str,s:&str){
    if let Some(e)=doc.get_element_by_id(id)&&e.text_content().as_deref()!=Some(s){e.set_text_content(Some(s))}
}
fn chart_card(l:Language)->String{
    let mut body=String::new();
    for (i,name) in [l.text("Upload","上传"),l.text("Download","下载"),l.text("Connections","连接")].iter().enumerate(){
        let field=if i==2{3}else{i};
        body+=&format!("<div class=ov-unit><div class=ov-title>{name}</div><div class=ov-big><span id=ov-num{i}></span><span id=ov-unit{i}></span></div><div class=ov-plot><canvas role=img data-series={field}></canvas><span>{}</span></div><div id=ov-total{i}></div></div>",l.text("Traffic statistics unavailable on this backend","当前后端未提供流量统计"));
    }
    format!("<div class='ov-card charts-card'><div class=ov-cols>{body}</div></div>")
}
impl App{
    pub(super) fn dashboard(&mut self)->Result{
        if self.document.hidden(){return Ok(())}
        let l=self.prefs.language;
        let doc=&self.document;
        let mut mounted=false;
        if let Some(root)=doc.get_element_by_id("overview"){
            if root.first_element_child().is_none(){
                root.set_inner_html(&format!("<header class=ctrls-bar><span id=ov-name></span>{}<span id=ov-version></span><small id=ov-api></small><button data-action=ov-cards aria-label='{}'>{}</button></header><div id=ov-list></div><dialog class=ui-dialog id=ov-dialog></dialog>",include_str!("sing-box.svg"),l.text("Card Settings","卡片设置"),icons::COG6_TOOTH));
            }
            let list=element(doc,"ov-list")?;
            if !list.has_attribute("data-ready"){
                let cards=order();
                let canonical=save_rows(&cards);
                if setting("overview-card-order").is_some_and(|v|v!=canonical){self.save_ov("overview-card-order",&canonical)?}
                let mut html=String::new();
                for (i,visible) in cards{if visible{match i{
                    0=>html+=&chart_card(l),
                    1=>html+=&network(l),
                    2=>html+=&self.earth_card(),
                    3=>html+=&self.flow_card(),
                    4=>html+=&self.stats_card(),
                    _=>{}
                }}}
                list.set_inner_html(&html);
                list.set_attribute("data-ready","")?;
                mounted=true;
            }
        }
        if let Some(embed)=doc.get_element_by_id("ov-embed")&&embed.first_element_child().is_none(){
            embed.set_inner_html(&(chart_card(l)+&network(l)));mounted=true;
        }
        if mounted{self.ov.reveal=false;self.ov.network=None}
        if doc.get_element_by_id("ov-ping").is_some(){self.refresh_network()?}
        self.stats_refresh(mounted)?;
        self.earth_refresh(mounted,"")?;
        let doc=&self.document;
        let session=self.session.borrow();
        if let Some(flow)=doc.get_element_by_id("ov-flow"){
            let enabled=self.flag("topology-apply-connection-filter",true);
            let mobile=self.window.inner_width()?.as_f64().unwrap_or_default()<=768.;
            let k=(session.generation,session.data.revisions[2],enabled,mobile);
            if mounted{self.ov.flow=None}
            if !flow.has_attribute("data-paused")&&(self.ov.flow!=Some(k)||self.ov.geo.dirty()){
                let cfg=crate::connection_page::saved_options(self.storage.as_ref());
                topology_draw(crate::connection_page::topology(&session,&cfg,l,enabled,mobile,&mut self.ov.geo),l.text("Source IP address|Rule match|Proxy chain entry|Proxy chain exit|Node type|Connection count","源IP地址|规则匹配|代理链入口|代理链出口|节点类型|连接数"));
                self.ov.flow=Some(k);
            }
        }
        let m=&session.data.metrics;
        if let Some(b)=session.profile.as_ref(){update(doc,"ov-name",&backend::name(b))}
        if let Some(v)=&session.data.version{
            update(doc,"ov-version",&format!("sing-box {}",v.version));
            update(doc,"ov-api",&format!("API v{}",v.api));
            for (id,tip) in [("ov-version",format!("sing-box {}",v.version)),("ov-api",format!("{} v{}",l.text("Native API","原生 API"),v.api))]{
                if let Some(el)=doc.get_element_by_id(id) && el.get_attribute("data-tip").as_deref()!=Some(&tip){el.set_attribute("data-tip",&tip)?}
            }
        }
        if doc.get_element_by_id("ov-flow").is_none()&&self.ov.flow.take().is_some(){
            self.ov.geo=Default::default()
        }
        let active=session.data.connections.live.active.len();
        mounted|=self.sidebar_metrics(&session,active)?;
        let unavailable=l.text("Unavailable","不可用");
        if doc.get_element_by_id("ov-num0").is_some(){
            for i in 0..3{
                let missing=i<2&&!m.available;
                let (n,u)=if i==2{(active.to_string(),String::new())}else if missing{(unavailable.into(),String::new())}else{units(m.speed[i],false,true,false)};
                let label=if i==2{l.text("Memory usage","内存使用")}else{l.text("Total","总计")};
                let total=if missing{unavailable.into()}else if i==2{bytes(m.memory,true,false)}else{bytes(m.totals[i],false,false)};
                update(doc,&format!("ov-num{i}"),&n);update(doc,&format!("ov-unit{i}"),&u);
                update(doc,&format!("ov-total{i}"),&format!("{label} {total}"));
                let unit=element(doc,&format!("ov-num{i}"))?.parent_element().unwrap().parent_element().unwrap();
                unit.toggle_attribute_with_force("data-missing",missing)?;
                if let Some(c)=unit.query_selector("canvas")?{
                    c.set_attribute("aria-label",&format!("{} {n} {u}",unit.first_element_child().unwrap().text_content().unwrap_or_default()))?;
                }
            }
        }
        let key=(session.generation,session.data.revisions[1],session.phase==Phase::Online);
        if mounted||self.ov.revision!=Some(key){
            self.ov.revision=Some(key);
            if doc.query_selector("canvas[data-series]")?.is_none(){curves(None,false);return Ok(())}
            curves(Some(&m.series),key.2);
        }
        Ok(())
    }
}

use crate::{checks,connection_fields::escape};
fn network(l:Language)->String{
    let ping=l.text("Latency","延迟");
    let ip=l.text("Network Info","网络信息");
    let eye=l.text("Hide IP when taking a screenshot","截图时请确保隐藏IP");
    let mut rows=String::new();
    for i in 0..2{
        let mut opts=String::new();
        for (j,name) in checks::API.iter().enumerate(){
            opts+=&format!("<option value='{name}' {}>{name}</option>",if checks::source(i)==j{"selected"}else{""});
        }
        rows+=&format!("<div class=ov-address><select id=ov-ip{i}>{opts}</select><div id=ov-result{i}></div></div>");
    }
    format!("<div class='ov-card network-card'><div class=ov-cols><div class=ov-unit><div class=ov-head><span class=ov-title>{ping}</span><button id=ov-ping data-action=ov-ping>{}</button></div><div id=ov-sites></div></div><div class=ov-unit><div class=ov-head><span class=ov-title>{ip}</span><button id=ov-eye data-action=ov-eye data-tip='{eye}' aria-label='{}'></button><button id=ov-refresh data-action=ov-refresh aria-label='{}'>{}</button></div>{rows}</div></div></div>",icons::BOLT,l.text("Show or hide IP","显示或隐藏 IP"),l.text("Refresh IP","重新查 IP"),icons::BOLT)
}
fn location(info:&checks::Info,api:usize,show:bool,l:Language)->String{
    let mut fields=Vec::new();
    let mut add=|v:&str|if !v.is_empty()&&!fields.iter().any(|s|s==v){fields.push(v.to_owned())};
    add(&info.country);
    if api==0{
        if show{add(&info.region);add(&info.city);add(&info.org)}
        else if [&info.country,&info.region,&info.city,&info.org].iter().any(|s|!s.is_empty()){add("** ** **")}
    }else{add(&info.org)}
    if fields.is_empty(){fields.push(l.text("Unknown","未知").into())}
    let mask=if show{info.ip.clone()}else if let Ok(ip)=info.ip.parse::<std::net::Ipv6Addr>(){
        let s=ip.segments();format!("{:x}:{:x}:****:****",s[0],s[1])
    }else{"***.***.***.***".into()};
    format!("{} <small>({mask})</small>",escape(&fields.join(" ")))
}
fn save_rows(rows:&[(usize,bool)])->String{
    serde_json::Value::Array(rows.iter().map(|&(i,v)|serde_json::json!({"card":CARDS[i],"visible":v})).collect()).to_string()
}
impl App{
    fn save_ov_result(&self,k:&str,v:&str)->bool{
        crate::save_notice::save_or_notify(
            || self.storage.as_ref().ok_or(())
                .and_then(|s|crate::migration::write(s,&crate::migration::slot(k),v)),
            || crate::ui::save_failed(),
        )
    }
    fn save_ov(&self,k:&str,v:&str)->Result{
        let _=self.save_ov_result(k,v);
        Ok(())
    }
    fn ov_display_value(&self,id:&str)->Option<String>{
        match id{
            "ov-style"=>Some(crate::overview_rule::style_option(setting("earth-visual-mode").as_deref()).into()),
            "ov-by"=>Some(statistics::selected_by().into()),
            "ov-period"=>Some(statistics::selected_period().into()),
            _=>{
                let n=id.strip_prefix("ov-ip")?.parse::<usize>().ok().filter(|i|*i<3)?;
                let key=["ip-check-primary-api","ip-check-secondary-api","earth-ip-info-api"][n];
                Some(checks::API[crate::overview_rule::api_index(setting(key).as_deref(),&checks::API,n)].into())
            }
        }
    }
    fn restore_ov_select(&self,id:&str)->Result{
        let Some(value)=self.ov_display_value(id) else{return Ok(())};
        let Some(sel)=self.document.get_element_by_id(id).and_then(|el|el.dyn_into::<HtmlSelectElement>().ok()) else{return Ok(())};
        if sel.value()!=value{
            sel.set_value(&value);
            crate::controls::sync(&sel)?;
        }
        Ok(())
    }
    fn restore_ov_filter(&self,checked:bool)->Result{
        if let Some(input)=self.document.query_selector("#ov-flow input[data-action=ov-filter]")?.and_then(|el|el.dyn_into::<web_sys::HtmlInputElement>().ok()){
            input.set_checked(checked);
        }
        Ok(())
    }
    fn refresh_network(&mut self)->Result{
        let doc=&self.document;
        let l=self.prefs.language;
        let threshold=|k,d|setting(k).and_then(|v|v.parse::<u32>().ok()).unwrap_or(d);
        let (low,mid)=(threshold("low-latency",400),threshold("medium-latency",800));
        let grade=|x|if x<low{"fast"}else if x<mid{"mid"}else{"slow"};
        checks::STATE.with_borrow(|s|->Result{
            let key=(s.revision,self.ov.reveal,low,mid);
            if self.ov.network==Some(key){return Ok(())}
            self.ov.network=Some(key);let ping=element(doc,"ov-ping")?;
            ping.toggle_attribute_with_force("disabled",s.running)?;
            let label=if s.running{l.text("Testing","正在检测")}else{l.text("Retest latency","重新测延迟")};
            ping.set_attribute("aria-label",label)?;
            let mut sites=String::new();
            for (i,name) in ["Baidu","Cloudflare","GitHub","YouTube"].iter().enumerate(){
                let times=&s.times[i];
                let good=times.iter().copied().filter(|&x|x>0).collect::<Vec<_>>();
                let max=good.iter().copied().max().unwrap_or(0);
                sites+=&format!("<div><div class=ov-bars><span>{name}</span>");
                for n in 0..10{
                    let (class,h,title)=match times.get(n){
                        None=>("empty",18,String::new()),
                        Some(0)=>("fail",100,l.text("Speed test timeout","测速超时").into()),
                        Some(&x)=>(grade(x),(100*x/max).max(18),format!("{x}ms"))
                    };
                    let tip=if title.is_empty(){String::new()}else{format!("data-tip='{}'",escape(&title))};
                    sites+=&format!("<i class={class} style='height:{h}%' {tip}></i>");
                }
                sites+="</div><div class=ov-avg>";
                let avg=(good.iter().sum::<u32>() as f64/good.len().max(1) as f64).round() as u32;
                if max==0{sites+="<b class=empty>--</b>"}
                else{for (k,x) in [("min",good.iter().copied().min().unwrap_or(0)),("avg",avg),("max",max)]{
                    sites+=&format!("<span>{k} <b class={}>{x}ms</b></span>",grade(x));
                }}

                sites+="</div></div>";
            }
            crate::ui::patch(&element(doc,"ov-sites")?,&sites)?;
            element(doc,"ov-eye")?.set_inner_html(if self.ov.reveal{icons::EYE}else{icons::EYE_SLASH});
            let mut busy=false;
            for n in 0..2{
                let api=checks::source(n);
                let select=element(doc,&format!("ov-ip{n}"))?;
                if !select.has_attribute("hidden"){crate::controls::enhance(doc,select.unchecked_ref(),&format!("IP {}",n+1))?}
                let mut html=String::new();
                if s.busy[api]{busy=true;html+=l.text("Fetching...","获取中...")}
                else if let Some(r)=&s.results[api]{html=match r{Ok(info)=>location(info,api,self.ov.reveal,l),Err(_)=>l.text("Lookup failed","查询失败").into()}}
                element(doc,&format!("ov-result{n}"))?.set_inner_html(&html);
            }
            element(doc,"ov-refresh")?.toggle_attribute_with_force("data-busy",busy)?;
            Ok(())
        })
    }
    fn ov_rows(&self)->Result{
        let l=self.prefs.language;
        let names=[l.text("Charts card","图表卡片"),l.text("Network card","网络卡片"),l.text("Global connections","全球连接"),l.text("Topology charts","拓扑图表"),l.text("Connection history","连接历史")];
        let mut rows=String::new();
        for (i,(id,v)) in order().into_iter().enumerate(){
            rows+=&format!("<div data-sort-item={i}><span data-sort-handle>{}</span><label>{}<input class=ui-switch role=switch type=checkbox data-action=ov-toggle-{i} {}></label></div>",icons::BARS3,names[id],if v{"checked"}else{""});
        }
        element(&self.document,"ov-dialog")?.set_inner_html(&format!("<header>{}<button data-action=ov-close aria-label='{}'>{}</button></header><div class=dialog-body data-sort-list=cards data-sort-axis=y>{rows}</div>",l.text("Card Settings","卡片设置"),l.text("Close","关闭"),icons::X_MARK));
        Ok(())
    }
    fn reorder(&mut self,rows:&[(usize,bool)])->Result{
        let visible=|i|rows.contains(&(i,true));
        let network=visible(1)&&self.document.get_element_by_id("ov-ping").is_none();
        let earth=visible(2)&&!order().contains(&(2,true));
        let failed=self.save_ov_result("overview-card-order",&save_rows(rows));
        if crate::save_notice::redraw_card_switches(failed){
            self.ov_rows()?;
        }
        checks::auto(network,earth);
        element(&self.document,"ov-list")?.remove_attribute("data-ready")?;
        self.dashboard()
    }
    pub(super) fn ov_action(&mut self,op:&str)->Result{
        match op{
            _ if op.starts_with("ov-pause-")=>{
                let btn=element(&self.document,op)?;
                let paused=btn.parent_element().unwrap().toggle_attribute("data-paused")?;
                btn.set_inner_html(if paused{icons::PLAY_CIRCLE}else{icons::PAUSE_CIRCLE});
                btn.set_attribute("aria-pressed",if paused{"true"}else{"false"})?;curves(None,self.session.borrow().phase==Phase::Online);
            },
            "ov-filter"=>{
                let key="topology-apply-connection-filter";
                let stored=self.flag(key,true);
                let wanted=!stored;
                let failed=self.save_ov_result(key,&wanted.to_string());
                self.restore_ov_filter(crate::overview_rule::switch_after_save(failed,wanted,stored))?;
            },
            "ov-stop"|"ov-full"=>{
                let root=element(&self.document,"ov-flow")?;
                let btn=element(&self.document,op)?;
                let l=self.prefs.language;
                let (icon,label)=if op=="ov-stop"{
                    if root.toggle_attribute("data-paused")?{(icons::PLAY,l.text("Resume topology updates","继续拓扑更新"))}else{(icons::PAUSE,l.text("Pause topology updates","暂停拓扑更新"))}
                }else if root.toggle_attribute("data-full")?{(icons::ARROWS_POINTING_IN,l.text("Restore topology view","还原拓扑画面"))}else{(icons::ARROWS_POINTING_OUT,l.text("Expand topology view","扩展拓扑画面"))};
                btn.set_attribute("aria-pressed",if root.has_attribute(if op=="ov-stop"{"data-paused"}else{"data-full"}){"true"}else{"false"})?;btn.set_inner_html(icon);btn.set_attribute("title",label)?;btn.set_attribute("aria-label",label)?;
            }
            "ov-clear"|"ov-reload"=>return self.stats_action(op),
            _ if op.starts_with("ov-earth-")=>return self.earth_action(&op[9..]),
            "ov-eye"=>self.ov.reveal=!self.ov.reveal,
            "ov-ping"=>checks::measure(),
            "ov-refresh"=>{let a=checks::source(0);let b=checks::source(1);checks::lookup(a,true);if a!=b{checks::lookup(b,true)}},
            "ov-cards"=>{self.ov_rows()?;element(&self.document,"ov-dialog")?.unchecked_ref::<web_sys::HtmlDialogElement>().show_modal()?},
            "ov-close"=>element(&self.document,"ov-dialog")?.unchecked_ref::<web_sys::HtmlDialogElement>().close(),
            _=>if let Some(i)=op.strip_prefix("ov-toggle-").and_then(|v|v.parse::<usize>().ok()){
                let mut rows=order();if let Some(row)=rows.get_mut(i){row.1=!row.1;return self.reorder(&rows)}
            }
        }
        self.dashboard()
    }
    pub(super) fn ov_select(&mut self,id:&str,v:&str)->Result{
        let sel=element(&self.document,id)?.unchecked_into::<HtmlSelectElement>();
        sel.set_value(v);crate::controls::sync(&sel)?;
        let mut failed=false;
        let mut lookup=None;
        if id=="ov-style"{failed=self.save_ov_result("earth-visual-mode",v)}
        else if id=="ov-by"||id=="ov-period"{
            failed=self.save_ov_result(if id=="ov-by"{"cache/connection-history-aggregation-type"}else{"connection-history-auto-cleanup-interval"},v);
        }else if let Some(n)=id.strip_prefix("ov-ip").and_then(|s|s.parse::<usize>().ok()).filter(|i|*i<3){
            failed=self.save_ov_result(["ip-check-primary-api","ip-check-secondary-api","earth-ip-info-api"][n],v);
            lookup=Some(n);
        }
        if failed{self.restore_ov_select(id)?;}
        else if let Some(n)=lookup{checks::lookup(checks::source(n),true);}
        self.dashboard()
    }
    pub(super) fn install_overview(&mut self,host:&EventTarget)->Result{
        self.stats_install(host)?;
        for kind in ["change","pointerdown","pointermove","pointerup","pointercancel"]{
            self.listeners.push(Listener::new(host,kind,move|e|{
                let Some(el)=e.target().and_then(|v|v.dyn_into::<Element>().ok())else{return};
                if kind=="change"&&!el.id().starts_with("ov-ip"){return}
                if kind!="change"&&el.closest("#ov-dialog").ok().flatten().is_none(){return}
                APP.with(|slot|if let Some(app)=slot.borrow().as_ref(){guarded(app,|a|{
                    if kind=="change"{
                        return a.ov_select(&el.id(),&el.unchecked_ref::<HtmlSelectElement>().value())
                    }
                    let p=e.unchecked_ref::<web_sys::PointerEvent>();
                    if kind=="pointerdown"{a.ov.drag=crate::controls::SortDrag::start(&el,p)?}
                    else if let Some(drag)=a.ov.drag.as_mut().filter(|d|d.matches(p)){
                        let mv=if kind=="pointercancel"{None}else{drag.update(p)?};
                        if kind!="pointermove"{a.ov.drag=None;
                            if let Some(m)=mv&&m.from!=m.to&&m.from<5&&m.to<5{
                                let mut rows=order();let row=rows.remove(m.from);rows.insert(m.to,row);a.reorder(&rows)?;a.ov_rows()?
                            }
                        }
                    }
                    Ok(())
                })})
            })?);
        }
        Ok(())
    }
}

impl App{
    fn sidebar_metrics(&self,session:&Session,active:usize)->Result<bool>{
        let doc=&self.document;
        let Some(side)=doc.get_element_by_id("ov-side")else{return Ok(false)};
        let stats=element(doc,"ov-stats")?;
        let foot=element(doc,"ov-foot")?;
        let l=self.prefs.language;
        let m=&session.data.metrics;
        let expanded=element(doc,"rail")?.has_attribute("data-expanded");
        let desktop=self.window.inner_width()?.as_f64().unwrap_or(0.)>768.;
        let display=desktop&&(expanded||self.flag("show-statistics-when-sidebar-collapsed",true));
        let mode=format!("{display}{expanded}{}{}",m.available,l.text("en","zh"));
        let changed=stats.get_attribute("data-mode").as_deref()!=Some(&mode);
        let titles=[l.text("Connections","连接"),l.text("Memory usage","内存使用"),l.text("Download","下载"),l.text("Upload","上传"),l.text("DL speed","下载速度"),l.text("UL speed","上传速度")];
        if changed{
            stats.set_attribute("data-mode",&mode)?;
            side.set_inner_html("");foot.set_inner_html("");stats.set_inner_html("");
            if display&&expanded{
                let mut plots=String::new();
                for (i,(name,series)) in [(l.text("Traffic","流量"),"0,1"),(titles[1],"2"),(titles[0],"3")].iter().enumerate(){
                    plots+=&format!("<div><header>{name}");
                    if i==0&&!m.available{plots+=&format!("</header><center>{}</center></div>",l.text("Unavailable","不可用"));continue}
                    if i==0{plots+=&format!("<span>{}</span><span>{}</span>",titles[5],titles[4])}
                    plots+=&format!("</header><button id=ov-pause-{i} data-action=ov-pause-{i} aria-label='{} {name}' aria-pressed=false>{}</button><div class=ov-plot><canvas role=img aria-label='{name}' data-series='{series}'></canvas></div></div>",l.text("Pause","暂停"),icons::PAUSE_CIRCLE);
                }
                side.set_inner_html(&plots);
                foot.set_inner_html(&format!("{}<span id=ov-sver data-delay=700></span><small id=ov-sapi></small>",include_str!("sing-box.svg").replace("id=\"","id=\"side-").replace("url(#","url(#side-").replace("href=\"#","href=\"#side-")));
                // Two columns: connections/memory, then total/speed for each direction.
                stats.set_inner_html(&[0,1,3,5,2,4].into_iter().map(|i|format!("<div>{}<div id=ov-v{i}></div></div>",titles[i])).collect::<String>());
            }else if display{
                stats.set_inner_html(&[(0,icons::ARROWS_RIGHT_LEFT),(2,icons::ARROW_UP),(1,icons::ARROW_DOWN),(3,icons::CPU_CHIP)].into_iter().map(|(i,svg)|format!("<div id=ov-g{i} data-tip-right>{svg}<span id=ov-v{i}></span><small id=ov-u{i}></small><small id=ov-t{i}></small></div>")).collect::<String>());
            }
        }
        if !display{return Ok(changed)}
        let speed=|i|units(m.speed[i],false,true,true);
        let values=[(active.to_string(),String::new()),units(m.memory,true,false,true),units(m.totals[1],false,false,true),units(m.totals[0],false,false,true),speed(1),speed(0)];
        let full=|i:usize|format!("{} {}",values[i].0,values[i].1).trim_end().to_string();
        if expanded{
            let count=setting("number-of-charts-in-sidebar").and_then(|s|s.parse::<usize>().ok()).unwrap_or(1).clamp(1,3);
            side.set_attribute("style",&format!("height:{}px",count*120))?;
            let mut ver=String::new();let mut api=String::new();
            if session.phase==Phase::Online&&let Some(v)=&session.data.version{ver=format!("sing-box {}",v.version);api=format!("API v{}",v.api)}
            update(doc,"ov-sver",&ver);update(doc,"ov-sapi",&api);
            element(doc,"ov-sver")?.set_attribute("data-tip",&ver)?;
            foot.toggle_attribute_with_force("hidden",ver.is_empty())?;
            for i in 0..6{
                let id=format!("ov-v{i}");
                if i>=2&&!m.available{
                    update(doc,&id,l.text("Unavailable","不可用"));
                    element(doc,&id)?.set_attribute("data-tip",l.text("Traffic statistics unavailable on this backend","当前后端未提供流量统计"))?;
                }else{element(doc,&id)?.remove_attribute("data-tip")?;update(doc,&id,&full(i))}
            }
        }else{
            for (i,n) in [0,4,5,1].into_iter().enumerate(){
                let missing=n>1&&!m.available;
                let total=if n>1&&!missing{full(n-2)}else{String::new()};
                let tip=if missing{format!("{} · {}",titles[n],l.text("Unavailable","不可用"))}else if n>1{format!("{} · {} {total}",titles[n],titles[n-2])}else{titles[n].into()};
                let g=element(doc,&format!("ov-g{i}"))?;
                g.set_attribute("aria-label",&tip)?;g.set_attribute("data-tip",&tip)?;
                update(doc,&format!("ov-v{i}"),if missing{"—"}else{&values[n].0});
                update(doc,&format!("ov-u{i}"),if missing{""}else{&values[n].1});
                update(doc,&format!("ov-t{i}"),&total);
            }
        }
        Ok(changed)
    }
}

impl App{
    fn flow_card(&self)->String{
        let l=self.prefs.language;
        let filter=l.text("Apply connection filters","应用连接筛选");
        let pause=l.text("Pause topology updates","暂停拓扑更新");
        let full=l.text("Expand topology view","扩展拓扑画面");
        format!("<div id=ov-flow class=ov-card><header class=ov-toolbar><span class=ov-title>{}</span><label title='{filter}'><span>{filter}</span><input type=checkbox role=switch class=ui-switch data-action=ov-filter {}></label><button id=ov-stop aria-pressed=false data-action=ov-stop title='{pause}' aria-label='{pause}'>{}</button><button id=ov-full aria-pressed=false data-action=ov-full title='{full}' aria-label='{full}'>{}</button></header><div id=ov-frame><canvas id=ov-sankey></canvas><span>{}</span><div hidden></div></div></div>",l.text("Connection topology","连接拓扑"),if self.flag("topology-apply-connection-filter",true){"checked"}else{""},icons::PAUSE,icons::ARROWS_POINTING_OUT,l.text("No data","暂无数据"))
    }
}
