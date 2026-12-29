use super::*;
use crate::{icons,proxies::setting};
type Result<T=()>=std::result::Result<T,JsValue>;
#[wasm_bindgen]
extern "C"{
    #[wasm_bindgen(js_name=nkCurves)]
    fn curves(json:&str,live:bool);
}
#[derive(Default)]
pub(super) struct Dashboard{
    pub drag:Option<crate::controls::SortDrag>,
    pub reveal:bool,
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
        if speed{format!("{x:.1}")}else if x>=1000.{format!("1,{:03}{}",x as u64%1000,if x.fract()>0.{format!(".{}",(x*10.) as u64%10)}else{String::new()})}else{x.to_string()}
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
                let mut html=String::new();
                for (i,visible) in order(){if visible{match i{
                    0=>html+=&chart_card(l),
                    1=>html+=&network(l),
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
        let doc=&self.document;
        let session=self.session.borrow();
        let m=&session.data.metrics;
        if let Some(b)=session.profile.as_ref(){update(doc,"ov-name",&backend::name(b))}
        if let Some(v)=&session.data.version{
            update(doc,"ov-version",&format!("sing-box {}",v.version));
            update(doc,"ov-api",&format!("API v{}",v.api));
        }
        let active=session.data.connections.live.active.len();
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
            if doc.query_selector("canvas[data-series]")?.is_none(){curves("",false);return Ok(())}
            let series=m.series.each_ref().map(|q|q.iter().map(|p|(p.ms,p.value,p.init)).collect::<Vec<_>>());
            curves(&serde_json::to_string(&series).unwrap(),key.2);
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
            opts+=&format!("<option {}>{name}</option>",if checks::source(i)==j{"selected"}else{""});
        }
        rows+=&format!("<div class=ov-address><select id=ov-ip{i}>{opts}</select><div id=ov-result{i}></div></div>");
    }
    format!("<div class='ov-card network-card'><div class=ov-cols><div class=ov-unit><div class=ov-head><span class=ov-title>{ping}</span><button id=ov-ping data-action=ov-ping>{}</button></div><div id=ov-sites></div></div><div class=ov-unit><div class=ov-head><span class=ov-title>{ip}</span><button id=ov-eye data-action=ov-eye title='{eye}' aria-label='{}'></button><button id=ov-refresh data-action=ov-refresh aria-label='{}'>{}</button></div>{rows}</div></div></div>",icons::BOLT,l.text("Show or hide IP","显示或隐藏 IP"),l.text("Refresh IP","重新查 IP"),icons::ARROW_PATH)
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
    fn save_ov(&self,k:&str,v:&str)->Result{
        if let Some(s)=&self.storage&&crate::migration::write(s,&crate::migration::slot(k),v).is_err(){self.storage_warning()?}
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
            ping.set_attribute("title",label)?;ping.set_attribute("aria-label",label)?;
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
                    sites+=&format!("<i class={class} style='height:{h}%' title='{title}'></i>");
                }
                sites+="</div><div class=ov-avg>";
                let avg=(good.iter().sum::<u32>() as f64/good.len().max(1) as f64).round() as u32;
                for (k,x) in [("min",good.iter().copied().min().unwrap_or(0)),("avg",avg),("max",max)]{
                    let v=if max==0{"--".into()}else{x.to_string()};
                    sites+=&format!("<span>{k} <b class={}>{v}</b></span>",if max==0{"empty"}else{grade(x)});
                }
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
        let names=[l.text("Charts","流量图表"),l.text("Network","网络信息"),l.text("Earth","地球"),l.text("Topology","连接拓扑"),l.text("Connection History","连接历史")];
        let mut rows=String::new();
        for (i,(id,v)) in order().into_iter().enumerate(){
            rows+=&format!("<div data-sort-item={i}><span data-sort-handle>{}</span><label>{}<input class=ui-switch role=switch type=checkbox data-action=ov-toggle-{i} {}></label></div>",icons::BARS3,names[id],if v{"checked"}else{""});
        }
        element(&self.document,"ov-dialog")?.set_inner_html(&format!("<header>{}<button data-action=ov-close aria-label='{}'>{}</button></header><div class=dialog-body data-sort-host data-sort-axis=y>{rows}</div>",l.text("Card Settings","卡片设置"),l.text("Close","关闭"),icons::X_MARK));
        Ok(())
    }
    fn reorder(&mut self,rows:&[(usize,bool)])->Result{
        self.save_ov("overview-card-order",&save_rows(rows))?;
        element(&self.document,"ov-list")?.remove_attribute("data-ready")?;
        self.dashboard()
    }
    pub(super) fn ov_action(&mut self,op:&str)->Result{
        match op{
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
    pub(super) fn install_overview(&mut self,host:&EventTarget)->Result{
        for kind in ["change","pointerdown","pointermove","pointerup","pointercancel"]{
            self.listeners.push(Listener::new(host,kind,move|e|{
                let Some(el)=e.target().and_then(|v|v.dyn_into::<Element>().ok())else{return};
                if kind=="change"&&!el.id().starts_with("ov-ip"){return}
                if kind!="change"&&el.closest("#ov-dialog").ok().flatten().is_none(){return}
                APP.with(|slot|if let Some(app)=slot.borrow().as_ref(){guarded(app,|a|{
                    if kind=="change"{
                        let n=usize::from(el.id()=="ov-ip1");
                        a.save_ov(["ip-check-primary-api","ip-check-secondary-api"][n],&el.unchecked_ref::<HtmlSelectElement>().value())?;
                        checks::lookup(checks::source(n),true);
                        return a.dashboard()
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
