//! Local-only packaged dashboard checks. Only display::restricted_and_recovery uses a fixed CDP preload.
use super::*;
use std::path::PathBuf;

fn package(name: &str) -> Result<Site> {
    let dir = std::env::var_os("NODEKEEP_PACKAGES").ok_or_else(|| bad("NODEKEEP_PACKAGES"))?;
    Site::checked(&PathBuf::from(dir).join(name).join("dist"))
}

#[test]
#[ignore = "requires local archives only"]
fn manifests() -> Result<()> {
    let mut ids = std::collections::BTreeSet::new();
    for name in ["400", "401", "base", "4.0.2", "4.0.3"] {
        assert!(ids.insert(package(name)?.release()?.to_owned()));
    }
    Ok(())
}

use std::{io::Write, sync::{Arc, Mutex}, collections::BTreeMap};

type Snapshot = BTreeMap<String, Vec<Cached>>;
#[derive(Clone,Copy,Debug,PartialEq)]
enum Fault { Missing, Html, Wrong, Short, Unavailable }

#[derive(Clone)]
struct Deployment {
    site: Arc<Site>,
    fault: Option<Fault>,
    hits: usize,
    octet: bool,
}
impl Deployment {
    fn new(site: &Arc<Site>) -> Self {
        Self {site:site.clone(), fault:None, hits:0, octet:false}
    }
    fn serve(&self, port: Option<u16>, mount: &'static str, sibling: Option<Arc<Site>>)
        -> Result<(Server, Arc<Mutex<Self>>)> {
        let shared = Arc::new(Mutex::new(self.clone()));
        let handle = shared.clone();
        let host = Server::start(port, move |r, stream| {
            let out = stream.get_mut();
            if let (Some(other), Some(path)) = (&sibling, r.path.strip_prefix("/other")) {
                return other.file(path, false).write(out);
            }
            let Some(path) = r.path.strip_prefix(mount) else {
                return Response::new(404, "text/plain", "").write(out);
            };
            let mut d = handle.lock().unwrap();
            let file = path.split('?').next().unwrap();
            let wasm = file.ends_with("/dashboard_bg.wasm");
            let mut reply = d.site.file(path, false);
            if let Some(kind) = d.fault {
                if if kind == Fault::Unavailable { file == "/" || file == "/index.html" } else { wasm } {
                    d.hits += 1;
                    reply = match kind {
                        Fault::Missing => Response::new(404,"text/plain","missing"),
                        Fault::Html => Response::new(200,"text/html","<p>error</p>"),
                        Fault::Wrong => Response::new(200,"application/wasm",b"\0asm\x01\0\0\0".to_vec()),
                        Fault::Short => {
                            write!(out,"HTTP/1.1 200 OK\r\nContent-Type: application/wasm\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",reply.body.len())?;
                            return out.write_all(&reply.body[..reply.body.len()/2]);
                        }
                        Fault::Unavailable => Response::new(503,"text/plain","unavailable"),
                    };
                }
            }
            if wasm && d.octet {
                reply.mime = "application/octet-stream".into();
                d.hits += 1;
            }
            drop(d);
            reply.write(out)
        })?;
        Ok((host, shared))
    }
}

fn open(b: &mut Browser, scope: &str, site: &Site) -> Result<Page> {
    let p = b.page()?;
    b.goto(&p, scope)?;
    b.wait(&p, "#app[data-running]:not([hidden])")?;
    check_release(b, &p, site)?;
    Ok(p)
}
fn check_release(b: &mut Browser, p: &Page, site: &Site) -> Result<()> {
    let actual = b.attr(p, "html", "data-release")?.unwrap_or_default();
    assert_eq!(actual, site.release()?, "displayed release");
    Ok(())
}
fn caches(b: &mut Browser, p: &Page, scope: &str) -> Result<Snapshot> {
    let origin = scope.split('/').take(3).collect::<Vec<_>>().join("/");
    let prefix = format!("nodekeep-rust-b:{}:verified:", scope.replace(':',"%3A").replace('/',"%2F"));
    b.cache_snapshot(p, &origin, &[&prefix], &[])
}
fn until(probe: impl FnMut() -> Result<bool>) -> Result<()> {
    wait_for(Duration::from_secs(9), Duration::from_millis(80), probe)?;
    Ok(())
}
fn installed(b: &mut Browser, p: &Page, scope: &str, site: &Site, count: usize, waiting: bool) -> Result<Snapshot> {
    let id = site.release()?;
    println!("expect {scope} {id}, caches={count}, waiting={waiting}");
    let mut result = Snapshot::new();
    until(|| {
        // During activation the worker removes the previous caches between
        // list and read. Only this transient snapshot error can be retried.
        result = match caches(b,p,scope) {
            Err(e) if e.to_string().contains("cache not found") => return Ok(false),
            other => other?,
        };
        if result.len() != count { return Ok(false); }
        let Some((_,rows)) = result.iter().find(|(key,_)| key.ends_with(id)) else { return Ok(false) };
        if rows.len() != 22 + usize::from(waiting) { return Ok(false); }
        for entry in rows {
            if entry.url.ends_with("/.offline-rollover") { continue; }
            let rel = entry.url.strip_prefix(scope).ok_or_else(|| bad("outside scope"))?;
            let expected = site.file(&format!("/{rel}"),false);
            assert_eq!((entry.status, &entry.sha256), (200, &digest(&expected.body)));
        }
        Ok(rows.iter().any(|r| r.url.ends_with("/.offline-rollover")) == waiting)
    })?;
    Ok(result)
}
fn activate(b: &mut Browser, p: &Page, scope: &str) -> Result<()> {
    let before = b.events(p).len();
    b.update_worker(p,scope)?;
    until(|| Ok(b.events(p).iter().skip(before).any(|e| e["params"]["versions"].as_array()
        .is_some_and(|vs|vs.iter().any(|v|v["status"]=="activated" &&
            v["scriptURL"].as_str().is_some_and(|url|url.starts_with(scope)))))))
}
fn settle(b: &mut Browser, p: &Page) -> Result<()> {
    until(|| Ok(b.events(p).iter().any(|e| e["params"]["versions"].as_array()
        .is_some_and(|vs|vs.iter().any(|v|v["status"]=="activated")))))?;
    Ok(())
}
fn done(b: Browser) -> Result<()> {
    assert_eq!(b.dropped_events(),0);
    b.close()
}

#[test]
#[ignore = "one registered Chrome launch"]
fn b_faults() -> Result<()> {
    let old = Arc::new(package("400")?);
    let new = Arc::new(package("401")?);
    let mut b = Browser::launch()?;
    let mut ports = std::collections::BTreeSet::new();
    for (i,fault) in [Fault::Missing, Fault::Html, Fault::Wrong, Fault::Short, Fault::Unavailable].into_iter().enumerate() {
        println!("fault {fault:?}");
        let port = 48130 + i as u16;
        let (host,d) = Deployment::new(&old).serve(Some(port),"/panel",None)?;
        let scope = format!("{}/panel/",host.url());
        let tab = open(&mut b,&scope,&old)?;
        let initial = installed(&mut b,&tab,&scope,&old,1,false)?;
        settle(&mut b,&tab)?;
        let mut broken = Deployment::new(&new);
        broken.fault = Some(fault);
        *d.lock().unwrap() = broken.clone();
        b.update_worker(&tab,&scope)?;
        until(|| Ok(d.lock().unwrap().hits > 0))?;
        until(|| Ok(b.events(&tab).iter().any(|e| e["method"]=="ServiceWorker.workerErrorReported" ||
            e["params"]["versions"].as_array().is_some_and(|vs|vs.iter().any(|v|v["status"]=="redundant")))))?;
        let online = open(&mut b,&scope,&old)?;
        b.close_page(online)?;
        assert_eq!(caches(&mut b,&tab,&scope)?,initial);
        assert!(d.lock().unwrap().hits>0);
        if i == 0 {
            let (fresh,_) = broken.serve(Some(48150),"/panel",None)?;
            let first = b.page()?;
            b.goto(&first,&format!("{}/panel/", fresh.url()))?;
            b.wait(&first,"#recovery[data-failure=load]")?;
            b.close_page(first)?;
        }
        drop(host);
        assert!(std::net::TcpStream::connect(("127.0.0.1",port)).is_err());
        let offline = open(&mut b,&scope,&old)?;
        b.close_page(offline)?;
        let (fixed,_) = Deployment::new(&new).serve(Some(port),"/panel",None)?;
        activate(&mut b,&tab,&scope)?;
        installed(&mut b,&tab,&scope,&new,2,false)?;
        let upgraded = open(&mut b,&scope,&new)?;
        check_release(&mut b,&tab,&old)?;
        drop(fixed);
        let again = open(&mut b,&scope,&new)?;
        for p in [again,upgraded,tab] { b.close_page(p)?; }
        assert_eq!(b.dropped_events(),0);
        assert!(ports.insert(port));
    }
    assert_eq!(ports.len(),5);
    done(b)
}

#[test]
#[ignore = "two registered Chrome launches including restart"]
fn c_rollback() -> Result<()> {
    let old = Arc::new(package("400")?);
    let new = Arc::new(package("401")?);
    let mut deployment = Deployment::new(&old);
    deployment.octet = true;
    let (host,d) = deployment.serve(Some(48140),"",None)?;
    let scope = host.url()+"/";
    let mut b = Browser::launch()?;
    let tab = open(&mut b,&scope,&old)?;
    let initial = installed(&mut b,&tab,&scope,&old,1,false)?;
    settle(&mut b,&tab)?;
    assert!(d.lock().unwrap().hits>0);
    d.lock().unwrap().site = new.clone();
    activate(&mut b,&tab,&scope)?;
    let both = installed(&mut b,&tab,&scope,&new,2,false)?;
    let second = open(&mut b,&scope,&new)?;
    check_release(&mut b,&tab,&old)?;
    d.lock().unwrap().site = old.clone();
    activate(&mut b,&second,&scope)?;
    let back = open(&mut b,&scope,&old)?;
    assert_eq!(caches(&mut b,&back,&scope)?,both);
    for (key,rows) in initial { assert_eq!(both[&key],rows); }
    check_release(&mut b,&second,&new)?;
    drop(host);
    assert_eq!(b.dropped_events(),0);
    assert!(std::net::TcpStream::connect(("127.0.0.1",48140)).is_err());
    let mut b = b.restart()?;
    assert!(std::net::TcpStream::connect(("127.0.0.1",48140)).is_err());
    let offline = open(&mut b,&scope,&old)?;
    assert_eq!(caches(&mut b,&offline,&scope)?,both);
    done(b)
}

#[test]
#[ignore = "one registered Chrome launch"]
fn d_capacity() -> Result<()> {
    let sites = ["400","401","4.0.2","4.0.3"].into_iter()
        .map(|name| package(name).map(Arc::new)).collect::<Result<Vec<_>>>()?;
    let (host,d) = Deployment::new(&sites[0]).serve(None,"/board",Some(sites[0].clone()))?;
    let scope = host.url()+"/board/";
    let other = host.url()+"/other/";
    let mut b = Browser::launch()?;
    let sibling = open(&mut b,&other,&sites[0])?;
    let saved = installed(&mut b,&sibling,&other,&sites[0],1,false)?;
    let mut tabs = vec![open(&mut b,&scope,&sites[0])?];
    installed(&mut b,&tabs[0],&scope,&sites[0],1,false)?;
    settle(&mut b,&tabs[0])?;
    for i in 1..4 {
        d.lock().unwrap().site = sites[i].clone();
        if i == 3 { b.update_worker(&tabs[0],&scope)?; }
        else { activate(&mut b,&tabs[0],&scope)?; }
        installed(&mut b,&tabs[0],&scope,&sites[i],i+1,i==3)?;
        tabs.push(open(&mut b,&scope,&sites[i.min(2)])?);
    }
    for (i,p) in tabs.iter().enumerate() { check_release(&mut b,p,&sites[i.min(2)])?; }
    drop(host);
    while tabs.len()>1 { b.close_page(tabs.pop().unwrap())?; }
    installed(&mut b,&sibling,&scope,&sites[3],4,true)?;
    let before = b.events(&sibling).len();
    b.close_page(tabs.pop().unwrap())?;
    until(|| Ok(b.events(&sibling).iter().skip(before).any(|e| e["params"]["versions"].as_array()
        .is_some_and(|vs|vs.iter().any(|v|v["status"]=="activated" &&
            v["scriptURL"].as_str().is_some_and(|url|url.starts_with(&scope)))))))?;
    installed(&mut b,&sibling,&scope,&sites[3],1,false)?;
    let _last = open(&mut b,&scope,&sites[3])?;
    assert_eq!(caches(&mut b,&sibling,&other)?,saved);
    let _other = open(&mut b,&other,&sites[0])?;
    done(b)
}

const PREF: &str = "nodekeep-rust-b/preferences-v1";
const ORDER: &str = "nodekeep-rust-b/proxies-v1/overview-card-order";
fn saved(b: &mut Browser, p: &Page, origin: &str, key: &str) -> Result<Value> {
    let entries = b.storage(p, origin)?;
    let data: BTreeMap<String,String> = serde_json::from_str(entries.get("nodekeep-rust-b/settings-v2")
        .ok_or_else(|| bad("missing settings-v2"))?)?;
    Ok(serde_json::from_str(data.get(key).ok_or_else(|| bad(key))?)?)
}
fn click(b: &mut Browser,p: &Page, selector: &str) -> Result<()> {
    b.wait(p,selector)?;
    b.click_selector(p,selector)
}
fn connect(b: &mut Browser,p: &Page,port: u16) -> Result<()> {
    b.fill(p,"#token","synthetic-test")?;
    b.fill(p,"#be-host","127.0.0.1")?;
    b.fill(p,"#be-port",&port.to_string())?;
    b.fill(p,"#be-path","/edge")?;
    let editing = b.node(p,"#be-manager[open] #be-save")? != 0;
    click(b,p,"#be-save:not([disabled]):not([aria-disabled])")?;
    if editing { click(b,p,"#be-manager[open] [data-action=be-switch-0]")?; }
    b.wait(p,"#connection-status[data-phase=online]")?;
    Ok(())
}
fn seed(b: &mut Browser, site: &Arc<Site>, entries: &[(&str,String)]) -> Result<(Server,Page)> {
    let files = site.clone();
    let host = Server::serve(None,move |r| {
        if r.path == "/seed" { Response::new(200,"text/html","<title>Seed</title>") }
        else { files.file(&r.path,false) }
    })?;
    let p = b.page()?;
    let origin = host.url();
    b.goto(&p,&format!("{origin}/seed"))?;
    b.wait(&p,"title")?;
    for (key,value) in entries { b.store(&p,&origin,key,value)?; }
    b.goto(&p,&format!("{origin}/#/setup"))?;
    b.wait(&p,"#app[data-running]")?;
    Ok((host,p))
}
fn no_backend(b: &Browser,p: &Page) {
    for event in b.events(p) {
        let method = &event["method"];
        assert_ne!(method,"Network.webSocketCreated");
        let url = event["params"]["request"]["url"].as_str().unwrap_or("");
        assert!(!url.contains("/daemon.StartedService/"), "unexpected backend probe");
    }
}
#[test]
#[ignore = "one registered Chrome launch"]
fn a_login() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut state = mock::State::default();
    state.token = Some("synthetic-test".into());
    let mock = mock::Mock::mounted(state,None,"/edge")?;
    let port = mock.server.port;
    let mut rows = vec![];
    let mut add = |host:&str, port:&str, path:&str, proto:&str| {
        let id = format!("row-{}",rows.len());
        rows.push(json!({"uuid":id,"host":host,"protocol":proto,"port":port,
            "secondaryPath":path,"type":"singbox","password":"synthetic-test"}));
    };
    for host in ["","   "] {
        for path in ["/x","//x","/x/api"] {
            for port in ["","7777"] { add(host,port,path,"http"); }
        }
    }
    for (port,proto) in [("0","http"),("65536","http"),("80","ftp")] {
        add("127.0.0.1",port,"",proto);
    }
    for (host,port,path) in [("127.0.0.1","80",""),("::1","8080","/edge/api"),
        ("[::1]","","/edge/api"),("localhost","8080","/api"),("LocalHost","80","//api")] {
        add(host,port,path,"http");
    }
    let mut b = Browser::launch()?;
    let list = serde_json::to_string_pretty(&rows)?;
    let key = "nodekeep-beta/setup/api-list";
    let (mix,p) = seed(&mut b,&site,&[(key,list.clone()),("nodekeep-beta/setup/active-uuid","row-0".into())])?;
    let data = saved(&mut b,&p,&mix.url(),PREF)?;
    let endpoints:Vec<_> = data["backends"].as_array().unwrap().iter().map(|v|v["endpoint"].as_str().unwrap()).collect();
    assert_eq!(endpoints,["http://127.0.0.1","http://[::1]:8080/edge/api","http://[::1]/edge/api",
        "http://localhost:8080/api","http://localhost//api"]);
    assert!(data["active_id"].is_null());
    assert_eq!(b.storage(&p,&mix.url())?[key],list);
    b.clear(&p,"#be-host")?;
    b.wait(&p,"#be-save[disabled]")?;
    b.click_selector(&p,"#be-save")?;
    thread::sleep(Duration::from_millis(650));
    no_backend(&b,&p);
    assert_eq!(saved(&mut b,&p,&mix.url(),PREF)?,data);
    b.close_page(p)?;
    println!("mixed import and invalid form passed");

    let invalid = json!({"active_id":"stored","backends":[{"id":"stored","endpoint":"http:///x/api",
        "label":null,"password":"synthetic-test"}]});
    let (repair,p) = seed(&mut b,&site,&[(PREF,invalid.to_string())])?;
    thread::sleep(Duration::from_millis(650));
    no_backend(&b,&p);
    assert_eq!(saved(&mut b,&p,&repair.url(),PREF)?["backends"][0]["endpoint"],"http:///x/api");
    if b.node(&p,"#be-failure[open] [data-action=be-edit-0]")? == 0 {
        click(&mut b,&p,"#be-setup [data-action=be-list]")?;
    }
    click(&mut b,&p,"dialog[open] [data-action=be-edit-0]")?;
    connect(&mut b,&p,port)?;
    let repaired = saved(&mut b,&p,&repair.url(),PREF)?;
    assert_eq!(repaired["active_id"],"stored");
    assert_eq!(repaired["backends"][0]["id"],"stored");
    assert_eq!(repaired["backends"][0]["endpoint"],format!("http://127.0.0.1:{port}/edge"));
    assert_eq!(repaired["backends"].as_array().unwrap().len(),1);
    b.close_page(p)?;
    println!("same-ID repair passed");

    let cards = "config/overview-card-order";
    let legacy = ["ConnectionHistory","ProviderTrafficOverview","NetworkCard","RuleHitCountCard",
        "ChartsCard","EarthGlobeCard","HonkStatsCard","TopologyCharts"].map(|card|
        json!({"card":card,"visible":card=="ChartsCard"}));
    let raw = format!(" {}\n",serde_json::to_string_pretty(&legacy)?);
    let (host,p) = seed(&mut b,&site,&[(cards,raw.clone()),("config/auto-ip-check","false".into())])?;
    let start = mock.state.lock().unwrap().requests.len();
    connect(&mut b,&p,port)?;
    until(||{
        let state = mock.state.lock().unwrap();
        let requests = &state.requests[start..];
        Ok(["GetVersion","SubscribeGroups","SubscribeStatus","SubscribeConnections","SubscribeOutbounds"]
            .iter().all(|name|requests.iter().any(|r| r.method==*name && r.authorized && r.status==Some(0))))
    })?;
    println!("authenticated subpath and four streams passed");
    b.goto(&p,&format!("{}/#/overview",host.url()))?;
    let mut expected = vec![legacy[0].clone(),legacy[2].clone(),legacy[4].clone(),legacy[5].clone(),legacy[7].clone()];
    for step in 0..3 {
        if step!=1 { click(&mut b,&p,"[data-action=ov-cards]")?; }
        b.wait(&p,"#ov-dialog[open] [data-action=ov-toggle-4]")?;
        assert_eq!(saved(&mut b,&p,&host.url(),ORDER)?,json!(expected));
        for (i,item) in expected.iter().enumerate() {
            let selector = format!("#ov-dialog [data-action=ov-toggle-{i}]:checked");
            assert_eq!(b.node(&p,&selector)?!=0,item["visible"]==true);
        }
        assert_eq!(b.storage(&p,&host.url())?[cards],raw);
        if step==0 {
            click(&mut b,&p,"[data-action=ov-toggle-0]")?;
            expected[0]["visible"] = json!(true);
        } else if step==1 {
            b.reload(&p)?;
            b.wait(&p,"#connection-status[data-phase=online]")?;
        }
    }
    done(b)
}

#[test]
#[ignore = "one registered Chrome launch"]
fn immediate_submit() -> Result<()> {
    fn submit(browser: &mut Browser, host: &Server, enter: bool) -> Result<()> {
        let mut state = mock::State::default();
        state.token = Some("synthetic-test".into());
        let backend = mock::Mock::start(state, None)?;
        let page = browser.page()?;
        browser.goto(&page, &host.url())?;
        browser.wait(&page, "#be-start #be-port")?;
        browser.clear(&page, "#be-port")?;
        browser.fill(&page, "#token", "synthetic-test")?;
        browser.fill(&page, "#be-host", "127.0.0.1")?;
        let start = Instant::now();
        browser.fill(&page, "#be-port", &backend.server.port.to_string())?;
        let marked = browser.node(&page, "#be-save[aria-disabled=true]")? != 0;
        assert_ne!(browser.node(&page, "#be-save:not([disabled])")?, 0);
        if enter {
            browser.key(&page, "Enter", 13)?;
        } else {
            browser.click_selector(&page, "#be-save")?;
        }
        let elapsed = start.elapsed();
        println!("enter={enter} marked={marked} edit_to_action_upper_bound={elapsed:?}");
        if elapsed >= Duration::from_millis(400) {
            return Err(bad("missed immediate submit window"));
        }
        wait_for(Duration::from_secs(5), Duration::from_millis(50), || {
            Ok(browser.node(&page, "#connection-status[data-phase=online]")? != 0)
        })?;
        assert!(!marked);
        assert!(backend.state.lock().unwrap().requests.iter()
            .any(|r| r.authorized && r.status == Some(0)));
        browser.close_page(page)
    }

    // Keep both origins alive so a saved login cannot affect the second page.
    let serve = || {
        let site = package("base")?;
        Server::serve(None, move |r| site.file(&r.path, false))
    };
    let first = serve()?;
    let second = serve()?;
    assert_ne!(first.port, second.port);
    println!("enter origin={} click origin={}", first.url(), second.url());
    let mut browser = Browser::launch()?;
    let result = submit(&mut browser, &first, true)
        .and_then(|_| submit(&mut browser, &second, false));
    let dropped = browser.dropped_events();
    browser.close()?;
    assert_eq!(dropped, 0);
    result
}

#[path="display.rs"]
mod display;

#[path="pages.rs"]
mod pages;

fn globe_site()->Result<Site>{
    let dir=PathBuf::from(std::env::var_os("NODEKEEP_GLOBE_DIST").ok_or_else(||bad("NODEKEEP_GLOBE_DIST"))?);
    Site::checked(&dir)
}

#[test]
#[ignore="local package only, no browser"]
fn globe_assets()->Result<()>{
    let site=globe_site()?;
    let prefix=format!("/assets/{}/lazy/",site.release()?);
    let js=site.file(&(prefix.clone()+"globe.js"),false);
    let code=std::str::from_utf8(&js.body).map_err(|_|bad("binding encoding"))?;
    assert!(code.contains("export function mount(")&&code.contains("initSync"));
    assert!(!code.lines().any(|l|l.trim_start().starts_with("import ")));
    assert!(!code.contains("snippets/"));
    assert!(site.file(&(prefix+"earth.wasm"),false).body.starts_with(b"\0asm"));
    Ok(())
}

#[test]
#[ignore="one approved synthetic SwiftShader globe launch only"]
fn globe_card()->Result<()>{
    check_window()?;
    let site=globe_site()?;
    let server=Server::serve(None,move|r|if r.path=="/seed"{
        Response::new(200,"text/html","<title>Seed</title>")
    }else{site.file(&r.path,false)})?;
    let mut state=mock::State::default();
    state.token=Some("synthetic-test".into());
    let backend=mock::Mock::mounted(state,None,"/edge")?;
    let mut b=Browser::launch_webgl()?;
    let p=b.page()?;
    let origin=server.url();
    b.viewport(&p,1280,800,false,1)?;
    b.goto(&p,&format!("{origin}/seed"))?;
    b.wait(&p,"title")?;
    assert!(b.storage(&p,&origin)?.is_empty());
    let cards=["ChartsCard","NetworkCard","EarthGlobeCard","TopologyCharts","ConnectionHistory"]
        .map(|card|json!({"card":card,"visible":card=="EarthGlobeCard"}));
    for (key,value) in [
        ("overview-card-order",json!(cards).to_string()),("split-overview-page","true".into()),
        ("auto-theme","false".into()),("default-theme","light".into()),("auto-ip-check","false".into()),
        ("auto-connection-check","false".into()),("language","en-US".into())
    ]{b.store(&p,&origin,&format!("config/{key}"),&value)?;}
    b.goto(&p,&format!("{origin}/?type=singbox&hostname=127.0.0.1&port={}&secondaryPath=%2Fedge&label=Globe&secret=synthetic-test",backend.server.port))?;
    b.wait(&p,"#connection-status[data-phase=online]")?;
    b.goto(&p,&format!("{origin}/#/overview"))?;
    let consent="#earth-center button[data-city=download]";
    b.wait(&p,consent)?;
    assert_eq!(b.text(&p,"#earth-center strong")?.as_deref(),Some("Download the local city database?"));
    for mode in ["2d","3d"]{
        b.click_selector(&p,&format!("#ov-earth-{mode}"))?;
        b.wait(&p,&format!("#ov-earth[data-map='{mode}']"))?;
        thread::sleep(Duration::from_millis(1100));
    }
    b.goto(&p,&format!("{origin}/#/connections"))?;
    b.wait(&p,"body:not(:has(#ov-earth))")?;
    b.goto(&p,&format!("{origin}/#/overview"))?;
    b.wait(&p,consent)?;
    assert_eq!(b.dropped_events(),0);
    b.close_page(p)?;
    b.close()
}

#[test]
#[ignore = "requires a local Rust worker package, no browser"]
fn offline_manifest() -> Result<()> {
    let dir=std::env::var_os("NODEKEEP_OFFLINE_PACKAGE").ok_or_else(||bad("missing offline package"))?;
    let dist=PathBuf::from(dir).join("dist");
    let site=Site::checked(&dist)?;
    let worker=std::fs::read_to_string(dist.join("sw.js"))?;
    let field=|name:&str|worker.lines().find_map(|s|s.strip_prefix(name)).unwrap();
    let optional=field("const optionalFiles = ");
    let sums=field("const checksums = ");
    for (needle,replacement) in [
        ("\\x00asm","\\x00asx"), ("exports.setup = setup;","exports.setup = null;"),
        ("function discard","function altered"), ("/*offline ","/*missing "),
    ] {
        let corrupt=worker.replacen(needle,replacement,1);
        assert_ne!(corrupt,worker);
        assert!(server::check_worker(&corrupt,site.release()?,optional,sums).is_err());
    }
    Ok(())
}
