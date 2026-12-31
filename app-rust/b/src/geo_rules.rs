pub const STORAGE_MESSAGE:&str="无法将城市数据库保存到浏览器存储";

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
