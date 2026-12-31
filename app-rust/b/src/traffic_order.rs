// Keep the marker inside settings-v2 so a failed write cannot split it from the layout.
use serde_json::Value;
#[cfg(test)] use serde_json::json;
use std::collections::BTreeMap;

pub const MARK:&str="nodekeep-rust-b/traffic-order-v1";
pub const TABLE:[&str;10]=["close","host","type","rule","chains","ul","dl","upload","download","time"];
pub const CARD:[&str;3]=["host time","type upload download","chains dl close"];

fn reorder(value:&mut Value,table:bool,external:bool)->bool{
    let (old,new)=match(table,external){
        (true,false)=>(r#"["close","host","type","rule","chains","dl","ul","download","upload","time"]"#,r#"["close","host","type","rule","chains","ul","dl","upload","download","time"]"#),
        (true,true)=>(r#"["close","host","type","rule","chains","dlSpeed","ulSpeed","dl","ul","connectTime"]"#,r#"["close","host","type","rule","chains","ulSpeed","dlSpeed","ul","dl","connectTime"]"#),
        (false,false)=>(r#"[["host","time"],["type","download","upload"],["chains","dl","close"]]"#,r#"[["host","time"],["type","upload","download"],["chains","dl","close"]]"#),
        (false,true)=>(r#"[["host","connectTime"],["type","dl","ul"],["chains","dlSpeed","close"]]"#,r#"[["host","connectTime"],["type","ul","dl"],["chains","dlSpeed","close"]]"#),
    };
    if value.to_string()!=old{return false}
    let Ok(next)=serde_json::from_str(new)else{return false};
    *value=next;true
}

pub fn once(map:&mut BTreeMap<String,String>,key:&str)->bool{
    if map.contains_key(MARK){return false}
    if let Some(raw)=map.get_mut(key){
        let Ok(mut cfg)=serde_json::from_str::<Value>(raw)else{return false};
        let mut changed=false;
        for (field,table) in [("columns",true),("lines",false)]{
            if let Some(v)=cfg.get_mut(field){changed|=reorder(v,table,false)}
        }
        if changed{*raw=cfg.to_string()}
    }
    map.insert(MARK.into(),"1".into());
    true
}

// Compare before normal import validation, including before dropping unknown fields.
pub fn imported(key:&str,raw:String)->String{
    let table=match key{"connection-table-columns"=>true,"connection-card-lines"=>false,_=>return raw};
    if let Ok(mut v)=serde_json::from_str(&raw)&&reorder(&mut v,table,true){v.to_string()}else{raw}
}

#[cfg(test)]
mod tests{
    use super::*;
    const OLD:&str=r#"{"columns":["close","host","type","rule","chains","dl","ul","download","upload","time"],"lines":[["host","time"],["type","download","upload"],["chains","dl","close"]]}"#;
    fn saved()->BTreeMap<String,String>{BTreeMap::from([("c".into(),OLD.into())])}
    #[test] fn absent(){
        let mut m=BTreeMap::new();assert!(once(&mut m,"c"));assert!(!m.contains_key("c"));
        m.insert("c".into(),OLD.into());assert!(!once(&mut m,"c"));assert_eq!(m["c"],OLD);
    }
    #[test] fn defaults(){
        let mut m=saved();assert!(once(&mut m,"c"));
        let v:Value=serde_json::from_str(&m["c"]).unwrap();
        assert_eq!(v["columns"],json!(TABLE));
        assert_eq!(v["lines"],json!(CARD.map(|s|s.split_whitespace().collect::<Vec<_>>())));
    }
    #[test] fn custom(){
        let mut m=saved();let mut v:Value=serde_json::from_str(OLD).unwrap();
        v["columns"].as_array_mut().unwrap().swap(0,1);
        m.insert("c".into(),v.to_string());once(&mut m,"c");
        let out:Value=serde_json::from_str(&m["c"]).unwrap();
        assert_eq!(out["columns"],v["columns"]);assert_eq!(out["lines"][1][1],"upload");
    }
    #[test] fn partial(){
        let mut m=saved();let raw=r#"{"columns":["dl","ul"],"lines":[["host","time"],[],["type","download","upload"],["chains","dl","close"]]}"#;
        m.insert("c".into(),raw.into());once(&mut m,"c");assert_eq!(m["c"],raw);
    }
    #[test] fn failed_write_then_save(){
        let disk=saved();
        let mut first=disk.clone();
        once(&mut first,"c");
        // The initial write failed. A later save reads the old snapshot again.
        let mut retry=disk.clone();
        once(&mut retry,"c");
        assert_eq!(retry,first);
        retry.insert("c".into(),OLD.into());
        assert!(!once(&mut retry,"c"));
        assert_eq!(retry["c"],OLD);
    }
    #[test] fn manual_restore(){
        let mut m=saved();once(&mut m,"c");m.insert("c".into(),OLD.into());
        let mut reopened=serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert!(!once(&mut reopened,"c"));assert_eq!(reopened["c"],OLD);
    }
    #[test] fn import(){
        let k="connection-card-lines";
        let raw=r#"[["host","connectTime"],["type","dl","ul"],["chains","dlSpeed","close"]]"#;
        assert_eq!(imported(k,raw.into()),raw.replace("\"dl\",\"ul\"","\"ul\",\"dl\""));
        let extra=raw.replace("],[","],[],[");assert_eq!(imported(k,extra.clone()),extra);
        let cols=r#"["close","host","type","rule","chains","dlSpeed","ulSpeed","dl","ul","connectTime"]"#;
        assert_eq!(imported("connection-table-columns",cols.into()),r#"["close","host","type","rule","chains","ulSpeed","dlSpeed","ul","dl","connectTime"]"#);
    }
}
