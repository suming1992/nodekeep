pub const STORAGE_MESSAGE:&str="无法将城市数据库保存到浏览器存储";

// Date.now() followed by four Uint32 values, all in canonical decimal.
pub fn generation(s:&str)->bool{
    let mut parts=s.split('-');
    let mut number=|max:u64|parts.next().is_some_and(|p|{
        !p.is_empty()&&(p=="0"||!p.starts_with('0'))&&p.bytes().all(|b|b.is_ascii_digit())
            &&p.parse::<u64>().is_ok_and(|n|n<=max)
    });
    number(8_640_000_000_000_000)&&(0..4).all(|_|number(u32::MAX as u64))&&parts.next().is_none()
}

pub fn legal_prior(id:Option<String>)->Option<String>{id.filter(|s|generation(s))}

#[test]
fn prior_is_filtered_only_for_storage(){
    let number=serde_json::json!(123);
    let valid=serde_json::json!("1798678585536-0-1-2-4294967295");
    let clean=|id:&serde_json::Value|legal_prior(id.as_str().map(str::to_owned));
    assert_eq!(clean(&number),None);
    assert_eq!(clean(&valid).as_deref(),valid.as_str());
    for bad in ["123","+1-2-3-4-5","1-02-3-4-5","1-2-3-4-4294967296","1-2-3-4-5-6"]{
        assert!(!generation(bad));
    }
    assert_eq!(decide(&number,&number,&valid),Decision::Publish);
    assert_eq!(decide(&serde_json::json!(456),&number,&valid),Decision::Lost);
    assert_eq!(decide(&serde_json::json!("123"),&number,&valid),Decision::Lost);
    assert_eq!(decide(&serde_json::json!("1-2-3-4-5"),&number,&valid),Decision::Lost);
}

pub fn download_kind<'a>(quota:bool,message:&'a str,phase:&'a str)->&'a str{
    match message{
        _ if quota=>"storage",
        "space"|"network"|"invalid"|"decompress"|"storage"|"unsupported"|"unknown"=>message,
        _=>phase
    }
}

// Once a write has failed, aborting the decompressor cannot change the cause.
pub fn finish<T,E>(blocks:Result<T,E>,active:Result<(),E>)->Result<T,E>{
    let n=blocks?;
    active?;
    Ok(n)
}

pub fn usable_size(size:Option<f64>)->Option<u32>{
    size.filter(|n|(1.0..=536870912.).contains(n)&&n.fract()==0.).map(|n|n as u32)
}

#[derive(Debug,PartialEq)]
pub enum Decision{Publish,AlreadyPublished,Lost}

pub fn decide<T:PartialEq>(current:&T,prior:&T,new:&T)->Decision{
    if current==new{Decision::AlreadyPublished}
    else if current==prior{Decision::Publish}
    else{Decision::Lost}
}

#[test]
fn original_stream_error_survives_shutdown(){
    for cause in ["storage","network","decompress","cancel"]{
        assert_eq!(finish::<u32,_>(Err(cause),Err("decompress")),Err(cause));
    }
    assert_eq!(finish(Ok(42),Err("cancel")),Err("cancel"));
    assert_eq!(finish(Ok(42),Ok::<_,&str>(())),Ok(42));
    assert_eq!(download_kind(true,"decompress","network"),"storage");
    assert_eq!(download_kind(false,"space","network"),"space");
    assert_eq!(download_kind(false,"network","invalid"),"network");
    assert_eq!(download_kind(false,"decompress","network"),"decompress");
    assert_eq!(STORAGE_MESSAGE,"无法将城市数据库保存到浏览器存储");
}

#[test]
fn partial_registration_and_racing_publishers(){
    use Decision::*;
    for n in [None,Some(f64::NAN),Some(0.),Some(1.5),Some(536870913.)]{
        assert_eq!(usable_size(n),None);
    }
    assert_eq!(usable_size(Some(262145.)),Some(262145));
    let old=Some("old");let new=Some("new");
    assert_eq!(decide(&None,&None,&new),Publish);
    assert_eq!(decide(&old,&old,&new),Publish);
    assert_eq!(decide(&new,&old,&new),AlreadyPublished);
    assert_eq!(decide(&Some("winner"),&old,&new),Lost);
    assert_eq!(decide(&None,&old,&new),Lost);
    assert_eq!(decide(&old,&None,&new),Lost);
}
