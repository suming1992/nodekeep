// Two single-launch scenarios alongside a_login and immediate_submit.
use super::*;
use std::fs;

fn output() -> Result<PathBuf> {
    let dir=PathBuf::from(std::env::var_os("NODEKEEP_DISPLAY_OUT").ok_or_else(||bad("NODEKEEP_DISPLAY_OUT"))?);
    fs::create_dir(&dir)?;
    Ok(dir)
}

fn host(site:Arc<Site>) -> Result<Server> {
    Server::serve(None,move|r| match r.path.split('?').next().unwrap() {
        "/seed"=>Response::new(200,"text/html","<title>Seed</title>"),
        "/wall.png"=>site.file(&format!("/assets/{}/icons/pwa-192x192.png",site.release().unwrap()),false),
        _=>site.file(&r.path,false)
    })
}

fn overview(b:&mut Browser,p:&Page,server:&Server,backend:&mock::Mock,theme:&str) -> Result<()> {
    let origin=server.url();
    b.stable_display(p)?;
    b.goto(p,&format!("{origin}/seed"))?;
    b.wait(p,"title")?;
    // The dashboard only imports config/* on first use. Never clear or
    // overwrite an earlier page's settings to make this fixture pass.
    let initial=b.storage(p,&origin)?;
    println!("display origin={origin} theme={theme} initial_keys={}",initial.len());
    if !initial.is_empty(){return Err(bad("display origin already has local storage"))}
    let cards=["ChartsCard","NetworkCard","EarthGlobeCard","TopologyCharts","ConnectionHistory"]
        .map(|card| json!({"card":card,"visible":matches!(card,"ChartsCard"|"TopologyCharts")}));
    for (key,value) in [
        ("overview-card-order",json!(cards).to_string()),
        ("split-overview-page","true".into()),("auto-theme","false".into()),
        ("default-theme",theme.into()),("auto-ip-check","false".into()),
        ("auto-connection-check","false".into()),("custom-background-image","/wall.png".into()),
        ("dashboard-transparent","75".into()),("blur-intensity","2".into()),
        ("language","en-US".into())
    ] { b.store(p,&origin,&format!("config/{key}"),&value)?; }
    b.goto(p,&format!("{origin}/?type=singbox&hostname=127.0.0.1&port={}&secondaryPath=%2Fedge&label=Display&secret=synthetic-test",backend.server.port))?;
    b.wait(p,"#connection-status[data-phase=online]")?;
    assert_eq!(b.attr(p,"#reload","href")?,Some(format!("{origin}/#/setup")));
    b.goto(p,&format!("{origin}/#/overview"))?;
    b.wait(p,&format!("html[data-theme='{theme}'][data-wall] #ov-frame:not([data-empty]) #ov-sankey[width]"))?;
    b.wait(p,".ov-unit canvas[data-series='0'][width]")?;
    let style=b.attr(p,"html","style")?.unwrap_or_default();
    for s in ["wall.png?v=","--wall-opacity: 75%","--wall-blur: 2px"]{assert!(style.contains(s),"{style}")}
    until(||Ok(backend.state.lock().unwrap().active("SubscribeStatus")==1))?;
    let start=Instant::now();
    for (i,value) in [18000,50000,24000,35000,35000,35000,35000,35000].into_iter().enumerate() {
        thread::sleep(Duration::from_secs(i as u64).saturating_sub(start.elapsed()));
        let mut state=backend.state.lock().unwrap();
        let mut stats=state.stats.clone();
        stats.upload=value;
        stats.download=60000-value;
        assert_eq!(state.publish("SubscribeStatus",&stats),1);
    }
    thread::sleep(Duration::from_millis(350));
    assert_eq!(b.node(p,"#recovery[data-failure]")?,0);
    Ok(())
}

fn backend()->Result<mock::Mock>{
    let mut state=mock::State::default();
    state.token=Some("synthetic-test".into());
    mock::Mock::mounted(state,None,"/edge")
}

#[test]
#[ignore="one registered Chrome launch"]
fn restricted_and_recovery()->Result<()> {
    let site=Arc::new(package("base")?);
    let dir=output()?;
    let (failed,control)=Deployment::new(&site).serve(None,"",None)?;
    control.lock().unwrap().fault=Some(Fault::Missing);
    let server=host(site.clone())?;
    let backend=backend()?;
    let mut b=Browser::launch()?;
    let p=b.page()?;
    b.bypass_worker(&p,true)?;
    b.goto(&p,&format!("{}/?secret=synthetic-test",failed.url()))?;
    b.wait(&p,"#recovery[data-failure=load]:not([hidden]) #reload")?;
    assert_eq!(b.attr(&p,"#reload","href")?,Some(format!("{}/#/setup",failed.url())));
    fs::write(dir.join("load-failure.png"),b.screenshot(&p)?)?;
    {let mut d=control.lock().unwrap();assert_eq!(d.hits,1);d.fault=None;}
    b.click_selector(&p,"#reload")?;
    b.wait(&p,"#app[data-running]:not([hidden]) #be-start")?;
    check_release(&mut b,&p,&site)?;
    fs::write(dir.join("recovered.png"),b.screenshot(&p)?)?;
    b.close_page(p)?;
    let p=b.restricted_page()?;
    overview(&mut b,&p,&server,&backend,"dark")?;
    b.verify_restricted(&p,2)?;
    check_release(&mut b,&p,&site)?;
    for kind in ["curve","node","edge"] {
        let text=hover(&mut b,&p,kind)?;
        println!("restricted {kind} {text}");
        fs::write(dir.join(format!("restricted-{kind}.png")),b.screenshot(&p)?)?;
    }
    done(b)
}

fn hover(b:&mut Browser,p:&Page,kind:&str)->Result<String>{
    let selector=if kind=="curve"{".ov-unit .ov-hint:not(.gone)"}else{"#ov-frame>div:not([hidden])"};
    b.chart_hover(p,kind)?;
    b.wait(p,selector)?;
    thread::sleep(Duration::from_millis(350));
    let text=b.text(p,selector)?.ok_or_else(||bad("missing hover text"))?;
    match kind{
        "curve"=>{
            let (name,rest)=text.split_once(" (").ok_or_else(||bad("curve title"))?;
            let (time,value)=rest.split_once("): ").ok_or_else(||bad("curve value"))?;
            assert_eq!(time.len(),8);
            assert_eq!(value,"35 kB/s");
            println!("curve original {text}");
            Ok(format!("{name} {value}"))
        }
        "node"=>{assert!(text.contains("192.0.2.10")&&!text.contains('→'));Ok(text)}
        _=>{assert!(text.contains('→')&&text.ends_with(": 1"));Ok(text)}
    }
}

fn speed(b:&mut Browser,sites:&[Arc<Site>;2],hosts:&mut Vec<Server>)->Result<bool> {
    let mut samples=[vec![],vec![]];
    for round in 1..=5 {
        for (i,site) in sites.iter().enumerate(){
            let server=host(site.clone())?;
            let p=b.page()?;
            let url=format!("{}/#/setup",server.url());
            let start=Instant::now();
            b.goto(&p,&url)?;
            wait_for(Duration::from_secs(10),Duration::from_millis(1),||{
                match b.node(&p,"#app[data-running]:not([hidden])"){
                    Err(e) if e.to_string().contains("Could not find node")=>Ok(false),
                    result=>result.map(|id|id!=0)
                }
            })?;
            let us=start.elapsed().as_micros();
            samples[i].push(us);
            println!("round {round} {} {us} us",["old","new"][i]);
            println!("timed origin={}",server.url());
            check_release(b,&p,site)?;
            b.close_page(p)?;
            hosts.push(server);
        }
    }
    println!("old/new raw us {samples:?}");
    let [old,new]=samples.map(|mut v|{v.sort();v[2]});
    println!("median us old={old} new={new} pass={}",new<=old);
    Ok(new<=old)
}

#[test]
#[ignore="one registered Chrome launch"]
fn comparison()->Result<()> {
    compare(true)
}

#[test]
#[ignore="one registered Chrome launch, paired screenshots only"]
fn visual_only()->Result<()> {
    compare(false)
}

fn compare(measure:bool)->Result<()> {
    let sites=[Arc::new(package("old")?),Arc::new(package("base")?)];
    assert_ne!(sites[0].release()?,sites[1].release()?);
    let dir=output()?;
    let mut b=Browser::launch()?;
    // Keep every dashboard origin bound through both themes. Closing a
    // target does not clear local storage or its service worker registration.
    let mut hosts=vec![];
    let timing=if measure { Some(speed(&mut b,&sites,&mut hosts)?) } else { None };
    let mut html=String::from("<!doctype html><meta charset=utf-8><title>Display comparison</title><style>img{width:50%}body{margin:0}h2{font:18px system-ui}</style>");
    for theme in ["light","dark"] {
        let mut rows=BTreeMap::<String,Vec<String>>::new();
        let mut tips=[vec![],vec![]];
        for (i,site) in sites.iter().enumerate() {
            let server=host(site.clone())?;
            let backend=backend()?;
            let p=b.page()?;
            let side=["old","new"][i];
            println!("display side={side} release={}",site.release()?);
            if let Err(error)=overview(&mut b,&p,&server,&backend,theme) {
                // Keep the original joint wait and deadline. Inspect individual
                // conditions only after failure, without dumping storage or URLs.
                for selector in ["#connection-status[data-phase=online]", "#recovery[data-failure]",
                    "html[data-wall]", "#overview", "#ov-frame", "#ov-frame[data-empty]",
                    "#ov-sankey[width]", ".ov-unit canvas[data-series='0'][width]"] {
                    eprintln!("{selector} present={:?}",b.node(&p,selector).map(|id|id!=0));
                }
                eprintln!("actual theme={:?}",b.attr(&p,"html","data-theme"));
                if let Ok(png)=b.screenshot(&p) {
                    if let Err(e)=fs::write(dir.join(format!("{theme}-{side}-failure.png")),png) {
                        eprintln!("failure screenshot write: {e}");
                    }
                }
                return Err(error);
            }
            check_release(&mut b,&p,site)?;
            for kind in ["overview","curve","node","edge"]{
                if kind!="overview" {tips[i].push(hover(&mut b,&p,kind)?);}
                let png=b.screenshot(&p)?;
                fs::write(dir.join(format!("{theme}-{kind}-{}.png",["old","new"][i])),&png)?;
                rows.entry(kind.into()).or_default().push(websocket::base64(&png));
            }
            b.close_page(p)?;
            hosts.push(server);
        }
        for (kind,pair) in rows{
            html+=&format!("<h2>{theme} {kind} — old left / new right</h2>");
            for image in pair{html+=&format!("<img src='data:image/png;base64,{image}'>")}
        }
        fs::write(dir.join("pairs.html"),&html)?;
        println!("{theme} normalized tips {tips:?}");
        assert_eq!(tips[0],tips[1]);
    }
    done(b)?;
    if timing==Some(false){return Err(bad("slower opening median"))}
    Ok(())
}
