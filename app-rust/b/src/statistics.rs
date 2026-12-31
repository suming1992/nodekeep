use super::*;
use crate::{history,suffix};
use wasm_bindgen_futures::spawn_local;
use serde::{Deserialize,Serialize};

const BY:&str="cache/connection-history-aggregation-type";
const SORT:&str="cache/connection-history-sorting";
const INTERVAL:&str="connection-history-auto-cleanup-interval";
const COLS:[&str;5]=["key","download","upload","total","count"];
#[derive(Serialize,Deserialize)]
struct Sort{id:String,desc:bool}
fn sorting()->Vec<Sort>{
    setting(SORT).and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_else(||vec![Sort{id:"download".into(),desc:true}])
}
fn group()->usize{
    crate::overview_rule::group_index(setting(BY).as_deref(), &history::TYPES)
}
pub(super) fn selected_by()->&'static str{history::TYPES[group()]}
fn days()->u32{crate::overview_rule::period_days(setting(INTERVAL).as_deref())}
pub(super) fn selected_period()->&'static str{crate::overview_rule::period_option(setting(INTERVAL).as_deref())}
fn names(l:Language)->[&'static str;5]{
    [l.text("Source IP","源IP"),l.text("Host","主机"),l.text("Process","进程"),l.text("Outbound","出站节点"),l.text("Proxy group","策略组")]
}
#[derive(Default)]
pub(super) struct Stats{
    cleaned:Option<String>,
    data:Option<(u64,u64,u64,usize,bool)>,
    rows:Vec<(String,[u64;4])>,
    top:Option<usize>,
    load:Rc<Cell<u8>>,
    start:f64,
}
impl App{
    pub(super) fn stats_card(&self)->String{
        let l=self.prefs.language;
        let mut types=String::new();
        let mut intervals=String::new();
        let mut boxes=String::new();
        let mut heads=String::new();
        let check=|v|if v{"selected"}else{""};
        for (i,name) in [l.text("By source IP","按源IP"),l.text("By destination","按目标地址"),l.text("By process","按进程"),l.text("By outbound","按出站节点"),l.text("By proxy group","按策略组")].iter().enumerate(){
            types+=&format!("<option value={} {}>{name}</option>",history::TYPES[i],check(group()==i));
        }
        for (v,n,t) in [("never",0,l.text("Never","永不")),("week",7,l.text("Weekly","每周")),("month",30,l.text("Monthly","每月")),("quarter",90,l.text("Quarterly","每季度"))]{
            intervals+=&format!("<option value={v} {}>{t}</option>",check(days()==n));
        }
        let labels=["",l.text("Download","下载"),l.text("Upload","上传"),l.text("Total traffic","总流量"),l.text("Connection count","连接数")];
        for i in [0,3,2,1,4]{boxes+=&format!("<div><span class=ov-title id=ov-label{i}>{}</span><div id=ov-sum{i}></div></div>",labels[i])}
        for i in [0,2,1,3,4]{let name=labels[i];heads+=&format!("<th><button data-sort-col={i}><span id=ov-col{i}>{name}</span><span id=ov-dir{i}></span></button></th>")}
        let by=l.text("Aggregate by","聚合方式");
        let interval=l.text("Auto cleanup interval","自动清理间隔");
        format!("<div class='ov-card history-card'><div class=ov-summary><header><div><span class=ov-title>{}</span><button data-action=ov-clear aria-label='{}'>{}</button><button id=ov-help>{}</button></div><div><button id=ov-reload data-action=ov-reload hidden>{}</button>{by}<select id=ov-by aria-label='{by}'>{types}</select></div><div>{interval}<select id=ov-period aria-label='{interval}'>{intervals}</select></div></header><div id=ov-boxes>{boxes}</div></div><div id=ov-scroll><table><thead><tr>{heads}</tr></thead><tbody id=ov-body></tbody></table></div><div id=ov-copy class=ui-notice role=status></div></div>",l.text("Connection statistics","连接统计"),l.text("Clear connection history","清空连接历史"),icons::TRASH,icons::QUESTION_MARK_CIRCLE,icons::ARROW_PATH)
    }
    pub(super) fn stats_refresh(&mut self,mounted:bool)->Result{
        let doc=&self.document;
        let st=&mut self.ov.stats;
        let Some(scroll)=doc.get_element_by_id("ov-scroll")else{
            if st.data.is_some(){*st=Stats::default()}
            return Ok(())
        };
        let l=self.prefs.language;
        if mounted{
            st.cleaned=None;st.data=None;
            for id in ["ov-by","ov-period"]{
                let sel=element(doc,id)?;
                crate::controls::enhance(doc,sel.unchecked_ref(),&sel.get_attribute("aria-label").unwrap_or_default())?
            }
        }
        let session=self.session.borrow();
        let shared=&session.data.history;
        let id=shared.borrow().id.clone();
        if shared.borrow().loaded&&st.cleaned.as_ref()!=Some(&id){
            history::cleanup(shared,self.prefs.backends.iter().map(|b|b.id.clone()).collect(),days());
            st.cleaned=Some(id.clone());
        }
        let by=group();
        let reload=element(doc,"ov-reload")?;
        if by==1&&!suffix::ready()&&st.load.get()==0{
            st.start=monotonic_ms();st.load.set(1);
            let state=st.load.clone();
            let h=shared.clone();
            spawn_local(async move{
                let ok=match suffix::asset("public-suffix.txt").await{
                    Ok(buf)=>String::from_utf8(js_sys::Uint8Array::new(&buf).to_vec()).is_ok_and(|s|suffix::install(&s)),
                    Err(_)=>false
                };
                if ok{let mut history=h.borrow_mut();history.data.regroup();history.changed()}
                state.set(if ok{0}else{2});
            });
        }
        let loading=st.load.get()==1;
        reload.toggle_attribute_with_force("hidden",by!=1||suffix::ready()||loading&&monotonic_ms()-st.start<300.)?;
        reload.toggle_attribute_with_force("disabled",loading)?;
        let title=if loading{l.text("Loading domain rules. Showing full host names for now.","正在加载域名规则，先按完整主机名显示")}else{l.text("Couldn't load domain rules. Showing full host names. Select to retry.","域名规则加载失败，先按完整主机名显示。点这里重试")};
        reload.set_attribute("title",title)?;reload.set_attribute("aria-label",title)?;
        let h=shared.borrow();
        let key=(session.generation,session.data.revisions[2],h.serial,by,suffix::ready());
        if st.data!=Some(key){
            st.data=Some(key);st.top=None;
            let date=js_sys::Date::new(&(h.data.started as f64).into());
            let m=(js_sys::Date::now()-h.data.started as f64)/60000.;
            let hours=m/60.;let days=hours/24.;
            let many=|n:f64,en:&'static str,zh:&'static str|format!("{n:.0}{}",l.text(en,zh));
            let ago=if m<0.75{l.text("seconds ago","几秒前").to_owned()}
                else if m<1.5{l.text("a minute ago","1 分钟前").to_owned()}
                else if m<45.{many(m," minutes ago"," 分钟前")}
                else if m<90.{l.text("an hour ago","1 小时前").to_owned()}
                else if hours<22.{many(hours," hours ago"," 小时前")}
                else if hours<36.{l.text("a day ago","1 天前").to_owned()}
                else if days<26.{many(days," days ago"," 天前")}
                else if days<46.{l.text("a month ago","1 个月前").to_owned()}
                else{many(days/30.4," months ago"," 个月前")};

            let info=format!("{}\n{}{:04}-{:02}-{:02} {:02}:{:02} ({ago})",l.text("Only connections opened while the dashboard is open are counted.","只能统计面板打开期间的连接。"),l.text("Tracking started at: ","记录开始时间："),date.get_full_year(),date.get_month()+1,date.get_date(),date.get_hours(),date.get_minutes());
            let help=element(doc,"ov-help")?;help.set_attribute("data-tip",&info)?;help.set_attribute("aria-label",&info)?;
            let mut rows=h.data.groups[by].clone();
            for r in session.data.connections.live.active.values(){
                let raw=history::keys(r)[by];
                let k=if by==1{suffix::domain(raw)}else{raw.into()};
                let v=rows.entry(k).or_default();
                v[0]=v[0].saturating_add(r.downlink_total.max(0) as u64);
                v[1]=v[1].saturating_add(r.uplink_total.max(0) as u64);v[2]+=1;
            }
            let name=names(l)[by];
            update(doc,"ov-label0",name);update(doc,"ov-col0",name);
            let mut totals=[0u64;4];
            let cfg=crate::connection_page::saved_options(self.storage.as_ref());
            st.rows=rows.into_iter().map(|(k,[d,u,c])|{
                let v=[d,u,d.saturating_add(u),c];
                for (n,x) in totals.iter_mut().zip(v){*n=n.saturating_add(x)}
                (if by==0{cfg.label(&k,&id)}else{k},v)
            }).collect();
            update(doc,"ov-sum0",&st.rows.len().to_string());
            for (i,v) in totals.into_iter().enumerate(){
                update(doc,&format!("ov-sum{}",i+1),&if i==3{v.to_string()}else{bytes(v,false,false)});
            }
            let sort=sorting();
            for (i,col) in COLS.iter().enumerate(){
                let dir=sort.iter().find(|s|s.id==*col).map_or("none",|s|if s.desc{"descending"}else{"ascending"});
                let cell=element(doc,&format!("ov-dir{i}"))?;
                if cell.get_attribute("data-dir").as_deref()!=Some(dir){
                    cell.set_attribute("data-dir",dir)?;
                    cell.set_inner_html(match dir{"descending"=>icons::ARROW_DOWN_CIRCLE,"ascending"=>icons::ARROW_UP_CIRCLE,_=>""});
                    if let Some(th)=cell.closest("th")?{th.set_attribute("aria-sort",dir)?}
                }
            }

            st.rows.sort_by(|a,b|{
                for s in &sort{
                    let Some(i)=COLS.iter().position(|k|*k==s.id)else{continue};
                    let ord=if i==0{a.0.cmp(&b.0)}else{a.1[i-1].cmp(&b.1[i-1])};
                    if !ord.is_eq(){return if s.desc{ord.reverse()}else{ord}}
                }
                std::cmp::Ordering::Equal
            });
        }
        let first=(scroll.scroll_top().max(0) as usize/36).saturating_sub(24).min(st.rows.len());
        if st.top==Some(first){return Ok(())}
        st.top=Some(first);
        let last=(first+60).min(st.rows.len());
        let spacer=|n:usize|format!("<tr aria-hidden=true style='height:{}px'><td colspan=5></td></tr>",36*n);
        let mut body=spacer(first);
        for (idx,(name,values)) in st.rows[first..last].iter().enumerate(){
            let k=escape(name);
            let icon=if by>=3{crate::color_icon::icon(name,16,4,0)}else{String::new()};
            body+=&format!("<tr class=ov-row data-alt={}><td title='{k}'>{icon}{k}</td>",(first+idx)%2);
            for i in [1,0,2,3]{let n=values[i];
                body+=&format!("<td title='{n}'>{}</td>",if i==3{n.to_string()}else{bytes(n,false,false)});
            }
            body+="</tr>";
        }
        body+=&spacer(st.rows.len()-last);
        if st.rows.is_empty(){
            body=format!("<tr class=ov-none><td colspan=5><div>{}<span>{}</span></div></td></tr>",icons::CIRCLE_STACK,l.text("No data","暂无数据"));
        }
        crate::ui::patch(&element(doc,"ov-body")?,&body)?;
        Ok(())
    }
    pub(super) fn stats_action(&mut self,op:&str)->Result{
        if op=="ov-reload"{self.ov.stats.load.set(0);return self.dashboard()}
        let shared=self.session.borrow().data.history.clone();
        let session=self.session.clone();
        let l=self.prefs.language;
        spawn_local(async move{
            let message=l.text("Are you sure you want to clear connection history for the current backend? This action cannot be undone.","确定要清空当前后端的连接历史数据吗？此操作不可恢复。");
            if crate::ui::confirm_settings(message,"history",None).await.0&&Rc::ptr_eq(&shared,&session.borrow().data.history){
                let shared_copy=Rc::downgrade(&shared);
                let session=Rc::downgrade(&session);
                history::clear(&shared,Some(Box::new(move|ok|{
                    if !session.upgrade().is_some_and(|s|shared_copy.ptr_eq(&Rc::downgrade(&s.borrow().data.history))){return}
                    if ok{crate::ui::notice("history",l.text("Connection history data cleared successfully","连接历史数据清空成功"),"ok")}
                    else{crate::ui::notice("history",l.text("Failed to clear connection history","连接历史数据清空失败"),"error")}
                })));

            }
        });
        Ok(())
    }
    pub(super) fn stats_install(&mut self,host:&EventTarget)->Result{
        for kind in ["click","contextmenu","change","scroll"]{
            self.listeners.push(Listener::capture(host,kind,move|event|{
                let Some(el)=event.target().and_then(|e|e.dyn_into::<Element>().ok())else{return};
                if el.closest(".history-card").ok().flatten().is_none(){return}
                APP.with(|slot|if let Some(app)=slot.borrow().as_ref(){guarded(app,|a|{
                    match kind{
                        "change" if el.id()=="ov-by"||el.id()=="ov-period"=>{
                            a.ov_select(&el.id(),&el.unchecked_ref::<HtmlSelectElement>().value())?
                        },
                        "contextmenu" if el.matches(".ov-row td")?=>{
                            event.prevent_default();
                            let raw=el.get_attribute("title").unwrap_or_default();
                            if raw!="-"&&!raw.is_empty(){crate::controls::copy(raw,element(&a.document,"ov-copy")?,a.prefs.language)}
                        },
                        "scroll" if el.id()=="ov-scroll"=>a.stats_refresh(false)?,
                        "click" if el.closest("#ov-copy button")?.is_some()=>element(&a.document,"ov-copy")?.set_text_content(None),
                        "click"=>if let Some(btn)=el.closest("[data-sort-col]")?{
                            let i=btn.get_attribute("data-sort-col").unwrap().parse::<usize>().unwrap();
                            let mut rows=sorting();
                            let old=rows.iter().position(|s|s.id==COLS[i]);
                            let mut next=Some(i!=0);
                            if let Some(pos)=old{let was=rows.remove(pos);next=(was.desc==(i!=0)).then_some(!was.desc)}
                            if !event.unchecked_ref::<web_sys::MouseEvent>().shift_key(){rows.clear()}
                            if let Some(desc)=next{rows.insert(old.unwrap_or(rows.len()).min(rows.len()),Sort{id:COLS[i].into(),desc})}
                            a.save_ov(SORT,&serde_json::to_string(&rows).unwrap())?;
                            a.ov.stats.data=None;a.stats_refresh(false)?
                        },
                        _=>{}
                    }
                    Ok(())
                })})
            })?);
        }
        Ok(())
    }
}
