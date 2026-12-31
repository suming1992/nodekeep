use super::*;

#[wasm_bindgen]
pub fn message(event:J,signal:J)->R<Option<Promise>> {
    let c=site()?;
    let data=get(&event,"data")?;
    match text(&data,"type").as_deref() {
        Ok("NODEKEEP_RELEASE") => {
            let port=get(&get(&event,"ports")?,"0")?;
            if port.is_truthy() { call(&port,"postMessage",&[c.id.as_str().into()])?; }
        }
        Ok("NODEKEEP_STARTED") if text(&data,"release")?==c.id => {
            let client=get(&event,"source")?;
            return Ok(Some(future_to_promise(async move {
                let opts=object(&[("type","window".into()),("includeUncontrolled",true.into())])?;
                let list=run(&get(&global(),"clients")?,"matchAll",&[opts]).await?.dyn_into::<Array>()?;
                if list.length()==1 && text(&list.get(0),"id")?==text(&client,"id")? {
                    let u=make("URL",&[get(&client,"url")?])?;
                    let page=text(&u,"origin")?+&text(&u,"pathname")?;
                    if page==c.scope || page==c.index {
                        for name in &c.legacy { remove(&signal,name).await? }
                    }
                }
                Ok(J::NULL)
            })))
        }
        _=>{}
    }
    Ok(None)
}

async fn carry(c:&Site,key:&str,signal:&J)->R<()> {
    let from=key.strip_prefix(&c.lazy).ok_or(J::NULL)?;
    let dest=run(&storage()?,"open",&[(c.lazy.clone()+&c.id).into()]).await?;
    for pair in c.optional.iter() {
        active(signal)?;
        let file=text(&pair,"0")?;
        let info=get(&pair,"1")?;
        let path=|v:&str|url(&("./assets/".to_owned()+v+"/lazy/"+&file),&c.scope);
        let old=hit(key,&path(from)?).await?;
        if !old.is_truthy() || get(&old,"status")?.as_f64()!=Some(200.) { continue }
        let bytes=run(&old,"arrayBuffer",&[]).await?;
        if get(&bytes,"byteLength")?==get(&info,"0")? && digest(bytes.clone()).await?==text(&info,"1")? {
            active(signal)?;
            run(&dest,"put",&[path(&c.id)?.into(),make("Response",&[bytes])?]).await?;
        }
    }
    Ok(())
}

async fn migrate(c:Rc<Site>,key:String,signal:J)->R<()> {
    let locks=get(&get(&global(),"navigator")?,"locks")?;
    if !locks.is_truthy() { return carry(&c,&key,&signal).await }
    let name=J::from(key.as_str());
    let borrow=Closure::<dyn FnMut(J)->Promise>::new(move |lock:J| {
        let (c,key,signal)=(c.clone(),key.clone(),signal.clone());
        future_to_promise(async move {
            carry(&c,&key,&signal).await?;
            if lock.is_truthy() { remove(&signal,&key).await? }
            Ok(J::NULL)
        })
    });
    let opts=object(&[("ifAvailable",true.into())])?;
    run(&locks,"request",&[name,opts,borrow.as_ref().clone()]).await.map(drop)
}

#[wasm_bindgen]
pub async fn activate(signal:J)->R<()> {
    let c=site()?;
    for item in keys().await?.iter() {
        active(&signal)?;
        let key=item.as_string().ok_or(J::NULL)?;
        if key.strip_prefix(&c.lazy).is_some_and(|v|rules::version(v) && v!=c.id) {
            let _=migrate(c.clone(),key,signal.clone()).await;
        }
    }
    if hit(&c.name,&c.marker).await?.is_truthy() {
        for item in keys().await?.iter() {
            let key=item.as_string().ok_or(J::NULL)?;
            if key!=c.name && rules::owned(&key,&c.prefix) { remove(&signal,&key).await? }
        }
        let cache=run(&storage()?,"open",&[c.name.as_str().into()]).await?;
        active(&signal)?;
        run(&cache,"delete",&[c.marker.as_str().into()]).await?;
    } else {
        active(&signal)?;
        run(&get(&global(),"clients")?,"claim",&[]).await?;
    }
    Ok(())
}
