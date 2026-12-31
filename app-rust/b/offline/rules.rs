pub fn version(v: &str) -> bool {
    v.len() == 20 && v.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}
pub fn prefix(encoded: &str) -> String { "nodekeep-rust-b:".to_owned()+encoded+":" }
pub fn owned(key: &str, prefix: &str) -> bool {
    key.strip_prefix(prefix).is_some_and(|v| version(v.strip_prefix("verified:").unwrap_or(v)))
}
pub fn mime_ok(path: &str, mime: &str) -> bool {
    match path.rsplit('.').next() {
        Some("html") => mime=="text/html",
        Some("css") => mime=="text/css",
        Some("js") => matches!(mime,"application/javascript"|"text/javascript"|"application/x-javascript"),
        _ => true,
    }
}
pub fn hold(others: usize, marker: bool) -> bool { others >= 3 || marker }
pub fn blocked(waiting: bool, known: bool) -> bool { waiting && known }

#[derive(Debug, PartialEq)]
pub enum Route<'a> { Pass, Page, Asset(&'a str), Legacy }
pub fn route<'a>(get:bool, same:bool, home:bool, asset:Option<&'a str>) -> Route<'a> {
    if !get || !same { return Route::Pass }
    if home { return Route::Page }
    let Some(path)=asset else { return Route::Pass };
    let Some((id,file))=path.split_once('/') else { return Route::Legacy };
    if !version(id) || file.is_empty() { return Route::Legacy }
    if file.starts_with("lazy/") || file.strip_prefix("fonts/").is_some_and(|f|
        !f.contains('/') && f.rsplit_once('.').is_some_and(|(base,ext)|
            !base.is_empty() && matches!(ext,"css"|"woff"|"woff2"|"ttf"))) { return Route::Pass }
    Route::Asset(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    const V:&str="0123456789abcdefabcd";
    #[test]
    fn only_this_scope() {
        let p=prefix("https%3A%2F%2Fa%2Fb%2F");
        assert_eq!(p,"nodekeep-rust-b:https%3A%2F%2Fa%2Fb%2F:");
        assert!(owned(&(p.clone()+V),&p));
        assert!(owned(&(p.clone()+"verified:"+V),&p));
        assert!(!owned(&(p.clone()+"verified:verified:"+V),&p));
        assert!(!owned(&(p+"verified:"+V),&prefix("https%3A%2F%2Fa%2F")));
    }
    #[test]
    fn release_handshake() {
        assert!(version(V));
        for bad in ["",&V[1..],&V.to_uppercase(),&(V.to_owned()+"f"),"0123456789abcdefabcg"] {
            assert!(!version(bad));
        }
    }
    #[test]
    fn essential_types() {
        for (file,valid) in [
            ("a.js",&["text/javascript","application/javascript","application/x-javascript"][..]),
            ("a.css",&["text/css"]),("index.html",&["text/html"]),
        ] {
            for mime in ["text/html","text/css","text/javascript","application/javascript",
                "application/x-javascript","application/octet-stream",""] {
                assert_eq!(mime_ok(file,mime),valid.contains(&mime));
            }
        }
        assert!(mime_ok("dashboard_bg.wasm","application/octet-stream"));
    }
    #[test]
    fn sync_route() {
        use Route::*;
        assert_eq!(route(false,true,true,None),Pass);
        assert_eq!(route(true,false,true,None),Pass);
        assert_eq!(route(true,true,true,None),Page);
        assert_eq!(route(true,true,false,None),Pass);
        for legacy in ["","old.js","123/a","0123456789abcdefabcd/"] {
            assert_eq!(route(true,true,false,Some(legacy)),Legacy);
        }
        for (path,want) in [("lazy/",Pass),("lazy/a",Pass),("fonts/f.css",Pass),
            ("fonts/f.woff",Pass),("fonts/f.woff2",Pass),("fonts/f.ttf",Pass),
            ("fonts/.css",Asset(V)),("fonts/f.js",Asset(V)),("fonts/x/f.ttf",Asset(V)),
            ("dashboard.js",Asset(V)),("lazy",Asset(V))] {
            let key=V.to_owned()+"/"+path;
            assert_eq!(route(true,true,false,Some(&key)),want);
        }
    }
    #[test]
    fn rollover_and_replacement() {
        for n in 0..=5 {
            assert_eq!(hold(n,false),n>=3);
            assert!(hold(n,true));
        }
        assert!(!blocked(false,false));
        assert!(!blocked(true,false));
        assert!(blocked(true,true));
    }
}
