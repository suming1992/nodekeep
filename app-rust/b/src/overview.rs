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
    for i in 0..5{if !items.iter().any(|&(j,_)|i==j){items.push((i,true))}}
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
                    _=>{}
                }}}
                list.set_inner_html(&html);
                list.set_attribute("data-ready","")?;
                mounted=true;
            }
        }
        if let Some(embed)=doc.get_element_by_id("ov-embed")&&embed.first_element_child().is_none(){
            embed.set_inner_html(&chart_card(l));mounted=true;
        }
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
