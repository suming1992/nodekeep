use crate::idb::*;

const OWN:&str="nodekeep-rust-b/base64";
const PREFIX:&str="local-image-rust-";

pub async fn picture(key:&str,value:&J)->R {
    let local=key.starts_with(PREFIX);
    let (name,key)=if local {
        (OWN,key)
    }else{
        if !value.is_undefined(){return Err(J::NULL)}
        let old=call(&get(&global(),"localStorage")?,"getItem",
            &["nodekeep-beta/config/custom-background-image".into()])?;
        (if old.is_null(){"base64"}else{"nodekeep-beta/base64"},"background-image")
    };
    // No version argument. Never upgrade or create an inherited store.
    let db=open(name,false,if local{&[OWN]}else{&[]}).await?;
    let result=transaction(&db,name,!value.is_undefined(),|tx,store|{
        let k=J::from_str(key);
        if value.is_undefined(){return call(&store,"get",&[k])}
        if value.is_null(){
            tx.then(call(&store,"get",std::slice::from_ref(&k))?,move|old|{
                if old.is_undefined(){return Ok(())}
                let raw=old.as_string().ok_or(J::NULL)?;
                if !raw.starts_with("data:image/")||!raw.contains(";base64,"){return Err(J::NULL)}
                call(&store,"delete",std::slice::from_ref(&k))?;
                Ok(())
            })?;
            return Ok(J::UNDEFINED)
        }
        // A second upload in the same millisecond must not replace the first.
        call(&store,"add",&[value.clone(),k])
    }).await;
    close(&db);
    if local{result}else{get(&result?,"value")}
}

pub async fn remove(key:&str){
    if key.starts_with(PREFIX){let _=picture(key,&J::NULL).await;}
}
