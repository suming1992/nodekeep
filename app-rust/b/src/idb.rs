// Browser handles stay on the JS side. Reflect and Function::apply both catch
// exceptions, including throwing getters and unavailable platform methods.
use js_sys::{Array,Function,Promise,Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
pub type J=JsValue;
pub type R<T=J>=Result<T,J>;
pub fn global()->J{js_sys::global().into()}
pub fn get(o:&J,k:&str)->R{Reflect::get(o,&k.into())}
pub fn set(o:&J,k:&str,v:&J)->R<()>{Reflect::set(o,&k.into(),v)?.then_some(()).ok_or(J::NULL)}
pub fn call(o:&J,k:&str,args:&[J])->R{
    get(o,k)?.dyn_into::<Function>().map_err(|_|J::NULL)?.apply(o,&args.iter().collect::<Array>())
}
pub fn close(db:&J){let _=call(db,"close",&[]);}
#[derive(Default)]
pub struct Events(Vec<(J,&'static str,Closure<dyn FnMut()>)>);
impl Events{
    pub fn on(&mut self,o:&J,k:&'static str,f:impl FnMut()+'static)->R<()>{
        let cb=Closure::wrap(Box::new(f) as Box<dyn FnMut()>);
        set(o,k,cb.as_ref())?;
        self.0.push((o.clone(),k,cb));Ok(())
    }
}
impl Drop for Events{
    fn drop(&mut self){for(o,k,_)in &self.0{let _=set(o,k,&J::NULL);}}
}
pub fn deferred()->(Promise,Function,Function){
    let mut pair=None;
    let p=Promise::new(&mut |ok,no|pair=Some((ok,no)));
    let (ok,no)=pair.unwrap();(p,ok,no)
}
pub fn send(f:&Function,v:J){let _=f.call1(&J::NULL,&v);}
fn error(o:&J)->J{get(o,"error").unwrap_or_default()}

// Issue open before returning the future.
pub fn open(name:&'static str,version:bool,stores:&'static [&'static str])->impl Future<Output=R>{
    let mut events=Events(vec![]);
    let setup=(||->R<Promise>{
        let mut args=vec![name.into()];if version{args.push(1.into())}
        let req=call(&get(&global(),"indexedDB")?,"open",&args)?;
        let(p,ok,no)=deferred();
        let r=req.clone();
        events.on(&req,"onupgradeneeded",move||{
            if stores.is_empty()||stores.iter().any(|s|get(&r,"result").and_then(|db|call(&db,"createObjectStore",&[(*s).into()])).is_err()){
                if let Ok(tx)=get(&r,"transaction"){let _=call(&tx,"abort",&[]);}
            }
        })?;
        let r=req.clone();let fail=no.clone();
        events.on(&req,"onerror",move||send(&fail,error(&r)))?;
        let r=req.clone();
        events.on(&req,"onsuccess",move||match get(&r,"result"){Ok(db)=>send(&ok,db),Err(e)=>send(&no,e)})?;
        Ok(p)
    })();
    async move{let result=JsFuture::from(setup?).await;drop(events);result}
}
pub struct Tx{tx:J,events:Events}
impl Tx{
    // Cursor success can fire repeatedly. Never yield between the read and
    // the dependent requests. Abort also rolls back earlier cursor updates.
    pub fn then(&mut self,req:J,mut f:impl FnMut(J)->R<()>+'static)->R<()>{
        let tx=self.tx.clone();let r=req.clone();
        self.events.on(&req,"onsuccess",move||{
            if get(&r,"result").and_then(&mut f).is_err(){let _=call(&tx,"abort",&[]);}
        })
    }
}
pub async fn transaction(db:&J,name:&str,write:bool,action:impl FnOnce(&mut Tx,J)->R)->R{
    begin(db,name,write,action)?.await
}
// Start the transaction AND enqueue its first request in the caller's stack.
// Only the completion path may be deferred to another task.
pub fn begin<F:FnOnce(&mut Tx,J)->R>(db:&J,name:&str,write:bool,action:F)
    ->R<impl Future<Output=R>+use<F>>{
    let tx=call(db,"transaction",&[name.into(),J::from_str(if write{"readwrite"}else{"readonly"})])?;
    let mut scope=Tx{tx:tx.clone(),events:Events(vec![])};
    let(p,ok,no)=deferred();
    let t=tx.clone();
    scope.events.on(&tx,"onabort",move||send(&no,error(&t)))?;
    scope.events.on(&tx,"oncomplete",move||send(&ok,J::UNDEFINED))?;
    let req=call(&tx,"objectStore",&[name.into()]).and_then(|store|action(&mut scope,store));
    if req.is_err(){let _=call(&tx,"abort",&[]);}
    let completion=JsFuture::from(p);
    Ok(async move{
        let done=completion.await;
        drop(scope);
        let req=req?;done?;
        if req.is_undefined(){Ok(req)}else{get(&req,"result")}
    })
}
pub async fn run(o:&J,k:&str,args:&[J])->R{
    JsFuture::from(Promise::resolve(&call(o,k,args)?)).await
}
pub fn object(fields:&[(&str,J)])->R{
    let o:J=js_sys::Object::new().into();
    for(k,v)in fields{set(&o,k,v)?}
    Ok(o)
}
