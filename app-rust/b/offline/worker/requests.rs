use super::*;
use js_sys::RegExp;

async fn probe(c:&Site,signal:&J)->R {
    let timer=call(&get(&global(),"AbortSignal")?,"timeout",&[2000.into()])?;
    let opts=options(&timer)?;
    let response=run(&global(),"fetch",&[c.scope.as_str().into(),opts.clone()]).await?;
    if get(&response,"status")?.as_f64()!=Some(200.) || mime(&response)?!="text/html" { return Err(J::NULL) }
    let copy=call(&response,"clone",&[])?;
    let html=run(&copy,"text",&[]).await?.as_string().ok_or(J::NULL)?;
    if RegExp::new(r"\bdata-release\b","i").test(&html) || !RegExp::new("<title>NodeKeep</title>","").test(&html) {
        return Err(J::NULL)
    }
    let pattern=RegExp::new(r#"[<]script\b[^>]*\btype="module"[^>]*\ssrc="(\./assets/[\w.-]+\.js)""#,"i");
    let tag=pattern.exec(&html).ok_or(J::NULL)?;
    active(signal)?;
    let script=url(&text(&tag,"1")?,&c.scope)?;
    let main=run(&global(),"fetch",&[script.into(),opts]).await?;
    if get(&main,"status")?.as_f64()!=Some(200.) || !rules::mime_ok("main.js",&mime(&main)?) {
        return Err(J::NULL)
    }
    let reader=call(&get(&main,"body")?,"getReader",&[])?;
    let chunk=run(&reader,"read",&[]).await?;
    wasm_bindgen_futures::spawn_local(async move { let _=run(&reader,"cancel",&[]).await; });
    if get(&get(&chunk,"value")?,"length")?.as_f64().unwrap_or_default()<=0. { return Err(J::NULL) }
    active(signal)?;
    let waiting=get(&get(&global(),"registration")?,"waiting")?;
    if waiting.is_truthy() {
        call(&waiting,"postMessage",&[object(&[("type","SKIP_WAITING".into())])?])?;
    }
    Ok(response)
}

async fn page(c:&Site,signal:&J)->R {
    if get(&get(&global(),"navigator")?,"onLine")?.is_truthy()
        && let Ok(old)=probe(c,signal).await { return Ok(old) }
    let result=hit(&c.name,&c.index).await?;
    if result.is_truthy() { return Ok(result) }
    let headers=object(&[("content-type","text/plain; charset=utf-8".into())])?;
    make("Response",&["The installed NodeKeep files are unavailable. / 已安装的 NodeKeep 文件不可用。".into(),
        object(&[("status",503.into()),("headers",headers)])?])
}

async fn legacy(c:&Site,request:J,signal:J)->R {
    active(&signal)?;
    let options=object(&[("referrerPolicy","no-referrer".into()),("signal",signal)])?;
    let response=run(&global(),"fetch",&[request.clone(),options]).await;
    if let Ok(r)=&response && get(r,"ok")?.is_truthy()
        && !call(&get(r,"headers")?,"get",&["content-type".into()])?.as_string()
            .is_some_and(|v|v.starts_with("text/html")) { return Ok(r.clone()) }
    for name in &c.legacy {
        let opts=object(&[("cacheName",name.as_str().into()),("ignoreSearch",true.into())])?;
        let cached=run(&storage()?,"match",&[request.clone(),opts]).await?;
        if cached.is_truthy() { return Ok(cached) }
    }
    response.or_else(|_|call(&get(&global(),"Response")?,"error",&[]))
}

#[wasm_bindgen]
pub fn route(request:J,signal:J)->R<Option<Promise>> {
    use rules::Route;
    let c=site()?;
    let u=make("URL",&[get(&request,"url")?])?;
    let origin=text(&u,"origin")?;
    let path=text(&u,"pathname")?;
    let key=origin.clone()+&path;
    let home=text(&request,"mode")?=="navigate" && (key==c.scope || key==c.index);
    let route=rules::route(text(&request,"method")?=="GET",origin==c.origin,home,path.strip_prefix(&c.assets));
    let version=match route {
        Route::Pass=>return Ok(None),
        Route::Page=>return Ok(Some(future_to_promise(async move { page(&c,&signal).await }))),
        Route::Legacy=>None,
        Route::Asset(v)=>Some(v.to_owned()),
    };
    Ok(Some(future_to_promise(async move {
        if let Some(v)=version {
            let name=c.prefix.clone()+"verified:"+&v;
            if v==c.id || hit(&name,&c.index).await?.is_truthy() {
                let response=hit(&name,&key).await?;
                if response.is_truthy() { return Ok(response) }
                return make("Response",&[J::NULL,object(&[("status",404.into())])?])
            }
            let old=hit(&(c.prefix.clone()+&v),&key).await?;
            if old.is_truthy() { return Ok(old) }
        }
        legacy(&c,request,signal).await
    })))
}
