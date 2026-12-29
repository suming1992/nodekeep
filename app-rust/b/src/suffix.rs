use std::collections::HashSet;
use std::cell::RefCell;
thread_local!{static RULES:RefCell<HashSet<String>>=RefCell::new(HashSet::new());}

pub fn ready()->bool{RULES.with_borrow(|r|!r.is_empty())}
pub fn install(text:&str)->bool{
    let rules:HashSet<_>=text.lines().map(str::to_owned).collect();
    if rules.len()!=10784||!rules.contains("com")||!rules.contains("!www.ck"){return false}
    RULES.with_borrow_mut(|r|*r=rules);
    true
}
pub fn domain(raw:&str)->String{
    if raw.parse::<std::net::IpAddr>().is_ok()||!ready(){return raw.into()}
    let h=raw.strip_suffix('.').unwrap_or(raw).to_lowercase();
    let labels:Vec<_>=h.split('.').collect();
    if h.len()>253||labels.len()<2||labels.iter().any(|x|x.is_empty()||x.len()>63||x.starts_with('-')||x.ends_with('-')||
        !x.chars().all(|c|c.is_alphanumeric()||matches!(c,'-'|'_'))){return raw.into()}
    RULES.with_borrow(|rules|{
        let mut boundary=labels.len()-1;
        for i in (0..labels.len()).rev(){
            let suffix=labels[i..].join(".");
            if rules.contains(&format!("!{suffix}")){boundary=i+1;break}
            if rules.contains(&suffix)||(i+1<labels.len()&&rules.contains(&format!("*.{}",labels[i+1..].join(".")))){
                boundary=i;
            }
        }
        if boundary==0{raw.into()}else{labels[boundary-1..].join(".")}
    })
}

#[cfg(target_arch="wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(catch,js_name=nkAsset)]
    pub async fn asset(name:&str)->Result<wasm_bindgen::JsValue,wasm_bindgen::JsValue>;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=nkAbortAssets)]
    pub fn abort();
}
#[test]
fn reference_cases(){
    assert!(install(include_str!("../web/lazy/public-suffix.txt")));
    for (input,expected) in include!("suffix_cases.in"){
        println!("{input} -> {}",domain(input));
        assert_eq!(domain(input),expected);
        assert_eq!(domain(expected),expected);
    }
}

#[cfg(target_arch="wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn asset_digest(bytes:&[u8])->Vec<u8>{
    use sha2::{Digest,Sha256};
    Sha256::digest(bytes).to_vec()
}
