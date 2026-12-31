use super::*;

async fn recognized(worker:&J)->R<bool> {
    let channel=make("MessageChannel",&[])?;
    let port=get(&channel,"port1")?;
    let (answer,resolve,_)=deferred();
    let timer=call(&global(),"setTimeout",&[resolve.clone().into(),500.into(),false.into()])?;
    let reply=Closure::<dyn FnMut(J)>::new(move |event:J|{
        let valid=text(&event,"data").is_ok_and(|v|rules::version(&v));
        send(&resolve,valid.into());
    });
    set(&port,"onmessage",reply.as_ref())?;
    let data=object(&[("type","NODEKEEP_RELEASE".into())])?;
    let transfer=Array::of1(&get(&channel,"port2")?);
    let valid=call(worker,"postMessage",&[data,transfer.into()]).is_ok()
        && JsFuture::from(answer).await?.is_truthy();
    close(&port);
    call(&global(),"clearTimeout",&[timer])?;
    Ok(valid)
}

async fn verify(path:&str,response:&J,hash:&str)->R<()> {
    if get(response,"status")?.as_f64()!=Some(200.) || !rules::mime_ok(path,&mime(response)?) {
        return Err(J::NULL)
    }
    let bytes=run(&call(response,"clone",&[])?,"arrayBuffer",&[]).await?;
    if digest(bytes).await?!=hash { return Err(J::NULL) }
    Ok(())
}

struct Turn { reg:J, current:J, next:J, waiting:J }
impl Turn {
    fn check(&self,signal:&J)->R<()> {
        active(signal)?;
        let w=get(&self.reg,"waiting")?;
        if w.is_truthy() && w!=self.waiting
            || self.current.is_truthy() && text(&self.current,"state")?!="activated"
            || get(&self.reg,"active")?!=self.current || get(&self.reg,"installing")?!=self.next
            || !self.next.is_truthy() || text(&self.next,"state")?!="installing" {
            return Err(J::NULL)
        }
        Ok(())
    }
}

#[wasm_bindgen]
pub fn install(signal:J)->R<Promise> {
    // Snapshot synchronously, before future_to_promise schedules its first poll.
    let reg=get(&global(),"registration")?;
    let turn=Turn{ current:get(&reg,"active")?,next:get(&reg,"installing")?,waiting:get(&reg,"waiting")?,reg };
    let c=site()?;
    Ok(future_to_promise(async move {
        if rules::blocked(turn.waiting.is_truthy(),turn.waiting.is_truthy() && recognized(&turn.waiting).await?) {
            return Err(J::NULL)
        }
        turn.check(&signal)?;
        let mut abandoned=Vec::new();
        let mut existing=false;
        let mut others=0;
        let legacy=c.prefix.clone()+&c.id;
        let verified=c.prefix.clone()+"verified:";
        for item in keys().await?.iter() {
            let key=item.as_string().ok_or(J::NULL)?;
            if !rules::owned(&key,&c.prefix) { continue }
            if key==legacy { return Err(J::NULL) }
            if key.starts_with(&verified) && !hit(&key,&c.index).await?.is_truthy() {
                abandoned.push(key);
            } else if key==c.name { existing=true } else { others+=1 }
        }
        let jobs=Array::new();
        for entry in c.files.iter() {
            let path=text(&entry,"0")?;
            let hash=text(&entry,"1")?;
            let c=c.clone();
            let opts=options(&signal)?;
            jobs.push(&future_to_promise(async move {
                let key=url(&path,&c.scope)?;
                let source=if key==c.index { &c.scope } else { &key };
                let response=run(&global(),"fetch",&[source.as_str().into(),opts]).await?;
                verify(&path,&response,&hash).await?;
                if existing {
                    let old=hit(&c.name,&key).await?;
                    if old.is_truthy() {
                        verify(&path,&old,&hash).await?;
                        return Ok(J::NULL)
                    }
                }
                Ok(Array::of2(&key.into(),&response).into())
            }));
        }
        let files=JsFuture::from(Promise::all(&jobs)).await?.dyn_into::<Array>()?;
        let hold=rules::hold(others,existing && hit(&c.name,&c.marker).await?.is_truthy());
        turn.check(&signal)?;
        for key in abandoned { remove(&signal,&key).await? }
        let cache=run(&storage()?,"open",&[c.name.as_str().into()]).await?;
        let write=async {
            if hold {
                turn.check(&signal)?;
                run(&cache,"put",&[c.marker.as_str().into(),make("Response",&[])?]).await?;
            }
            // The entry is the commit record, including on a rollover.
            for last in [false,true] {
                for pair in files.iter().filter(J::is_truthy) {
                    let key=get(&pair,"0")?;
                    if (key.as_string().as_deref()==Some(&c.index))==last {
                        turn.check(&signal)?;
                        run(&cache,"put",&[key,get(&pair,"1")?]).await?;
                    }
                }
            }
            Ok::<_,J>(())
        }.await;
        if let Err(error)=write {
            if !existing { remove(&signal,&c.name).await? }
            return Err(error)
        }
        if !hold { turn.check(&signal)?; run(&global(),"skipWaiting",&[]).await?; }
        Ok(J::NULL)
    }))
}
