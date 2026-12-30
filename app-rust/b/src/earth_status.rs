#[derive(Debug,PartialEq)]
pub enum Status { Busy, Disabled, Missing, Empty, Unlocated, Ready }

pub fn status(busy:bool, origin:bool, unchecked:bool, rows:u32, points:u32)->(Status,bool) {
    use Status::*;
    let state=if busy { Busy } else if !origin && unchecked { Disabled }
        else if points==0 { Missing } else if rows==0 { Empty }
        else if points==1 { Unlocated } else { Ready };
    (state,busy || origin && (rows==0 || points>1))
}

pub fn progress(bytes:u32)->String {
    if bytes==0 {return "0 B / 61.7 MB".into()}
    format!("{}.{:01} MB / 61.7 MB",(bytes as u64+50000)/1000000,((bytes as u64+50000)/100000)%10)
}

#[test]
fn retry_visibility_and_progress(){
    use Status::*;
    assert_eq!(status(true,false,true,0,0),(Busy,true));
    assert_eq!(status(false,false,true,0,0),(Disabled,false));
    assert_eq!(status(false,false,false,1,0),(Missing,false));
    assert_eq!(status(false,true,false,0,1),(Empty,true));
    assert_eq!(status(false,true,false,1,1),(Unlocated,false));
    assert_eq!(status(false,true,false,1,2),(Ready,true));
    assert_eq!(progress(0),"0 B / 61.7 MB");
    assert_eq!(progress(61_700_000),"61.7 MB / 61.7 MB");
}
