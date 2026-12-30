use super::{acos,angle,cos,floor,pow,sin,K,PI};

// Each renderer owns and reuses its input, dot and command buffers.
// Five doubles per input row (lng,lat,width,up,down) plus direct flag.
// Each output row holds x,y,r,label x/y. Commands are signed path id,x,y.
// <= 72 moves/lines and <= 8 flow vertices per direction per route.
const STRIDE:usize=6;
pub const COMMANDS:usize=3*(72+16);

// Per-view flat projection only. The two traffic slots depend on phase.
pub struct FlatPaths<T>(Option<([f64;10],[Option<T>;26])>);
impl<T> Default for FlatPaths<T>{
    fn default()->Self{Self(None)}
}
impl<T> FlatPaths<T>{
    pub fn clear(&mut self){self.0=None}
    pub fn take(&mut self,key:[f64;10])->Option<[Option<T>;26]>{
        self.0.take().filter(|(last,_)|*last==key).map(|(_,paths)|paths)
    }
    pub fn save(&mut self,key:[f64;10],mut paths:[Option<T>;26]){
        paths[12]=None;
        paths[25]=None;
        self.0=Some((key,paths));
    }
}

struct Scene{
    flat:bool,home:f64,src:f64,d:f64,w:f64,h:f64,tx:f64,ty:f64,
    yaw:[f64;2],pitch:[f64;2],base:f64,phase:f64,
}
#[derive(Clone,Copy,Default)]
struct Point{x:f64,y:f64,scale:f64,visible:bool}
impl Scene{
    // The angular basis is constant for all 36 segments and clipping samples.
    fn path(&self,lng:f64,lat:f64)->impl Fn(f64)->Point+'_{
        let lng=angle(lng* (PI/180.)-self.home);
        let lat=lat*(PI/180.);
        let dx=lng*2./PI;
        let dy=(lat-self.src)*2./PI;
        let arch=if self.flat{(pow(dx*dx+dy*dy,0.5)*0.14).min(0.45)}else{0.};
        let a=[0.,sin(self.src),cos(self.src)];
        let b=[cos(lat)*sin(lng),sin(lat),cos(lat)*cos(lng)];
        let theta=acos((a[1]*b[1]+a[2]*b[2]).clamp(-1.,1.));
        let total=sin(theta);
        let [sy,cy]=self.yaw;
        let [sp,cp]=self.pitch;
        let d=self.d;
        move|t|{
            let wave=sin(PI*t);
            let (x,y,z,visible)=if self.flat{
                (dx*t+self.tx,self.src*2./PI+dy*t+2.*arch*t*(1.-t)+self.ty,0.006+0.02*wave,true)
            }else{
                let radius=1.005+(0.075+(theta*0.095).min(0.22))*wave;
                let (u,v)=(sin(theta*(1.-t)),sin(theta*t));
                let at=|i:usize|if theta<1e-7{b[i]*radius}else{radius*(a[i]*u+b[i]*v)/total};
                let x=at(0)*cy+at(2)*sy;
                let z=at(2)*cy-at(0)*sy;
                let y=at(1)*cp-z*sp;
                let z=at(1)*sp+z*cp;
                (x,y,z,z*d>=1.||(x*x+y*y)*(d*d-1.)>=(d-z)*(d-z))
            };
            let scale=self.h/(2.*K*(d-z));
            Point{x:self.w*0.5+x*scale,y:self.h*0.5-y*scale,scale,visible}
        }
    }

    fn draw(&self,rows:&[f64],dots:&mut[f64],commands:&mut[f64])->usize{
        let scale=1.-if self.flat{(self.d/self.base-0.35)/0.8}else{(self.d-2.65)/4.85};
        let cap=floor(self.w*self.h/5500.).clamp(3.,64.);
        let limit=(3.5+(cap-3.)*scale*scale) as usize;
        let mut used=[[0.;3];64];let mut labels=0;
        let mut cursor=0;
        let mut put=|id:i32,x:f64,y:f64|{
            commands[cursor..cursor+3].copy_from_slice(&[id as f64,x,y]);
            cursor+=3;
        };
        let mut start=Point::default();
        for (i,row) in rows.chunks_exact(STRIDE).enumerate(){
            let path=self.path(row[0],row[1]);
            let p=path(if i==0{0.}else{1.});
            let at=i*5;
            let rest=&mut dots[at..];
            let dot=&mut rest[..5];
            dot[2]=0.;dot[3]=f64::NAN;
            if p.visible&&(0.0..=self.w).contains(&p.x)&&(0.0..=self.h).contains(&p.y){
                dot[0]=p.x;dot[1]=p.y;dot[2]=0.011*p.scale*if i==0{1.18}else{1.};
                if row[2]>0.&&labels<limit.min(64)&&(self.flat||(self.d-self.h/(0.498656*p.scale))*self.d>1.01){
                    let w=12.+row[2];
                    let x=p.x-w/2.;let y=p.y-27.;
                    if !used[..labels].iter().any(|&[bx,by,bw]|(by-y).abs()<22.&&bx<x+w+4.&&x<bx+bw+4.){
                        used[labels]=[x,y,w];dot[3]=x;dot[4]=y;labels+=1;
                    }
                }
            }
            if i==0{start=p;continue}
            let kind=if row[5]!=0.{13}else{0};
            let mut track=[start;37];
            let mut pen=0;
            for j in 1..=36{
                let last=track[j-1];
                let next=if j==36{p}else{path(j as f64/36.)};
                track[j]=next;
                if !last.visible&&!next.visible{pen=0;continue}
                let (mut a,mut b)=(last,next);
                if last.visible!=next.visible{
                    let (mut lo,mut hi)=((j-1) as f64/36.,j as f64/36.);
                    let mut edge=if last.visible{last}else{next};
                    for _ in 0..6{
                        let mid=(lo+hi)/2.;
                        let q=path(mid);
                        if q.visible==last.visible{lo=mid}else{hi=mid}
                        if q.visible{edge=q}
                    }
                    if last.visible{b=edge}else{a=edge}
                }
                let slot=kind+(j as i32-1)/3+1;
                if !last.visible||pen!=slot{put(-slot,a.x,a.y)}
                put(slot,b.x,b.y);
                pen=if next.visible{slot}else{0};
            }
            if !(0.0..1.).contains(&self.phase){continue}
            for dir in 0..2{
                if row[3+dir]==0.{continue}
                let progress=self.phase*1.14;
                let (from,to)=((progress-0.14).max(0.),progress.min(1.));
                let (lo,hi)=if dir==0{(from,to)}else{(1.-to,1.-from)};
                let mut on=false;
                let mut emit=|v:f64|{
                    let s=((v*36.) as usize).min(35);
                    let f=v*36.-s as f64;
                    let (a,b)=(track[s],track[s+1]);
                    if !a.visible||!b.visible{on=false;return}
                    put(if on{kind+13}else{-(kind+13)},a.x+(b.x-a.x)*f,a.y+(b.y-a.y)*f);
                    on=true;
                };
                emit(lo);
                let mut s=(lo*36.) as usize+1;
                while (s as f64)/36.<hi{emit(s as f64/36.);s+=1}
                emit(hi)
            }
        }
        cursor
    }
}
pub fn routes(rows:&[f64],dots:&mut[f64],commands:&mut[f64],home:f64,src:f64,flat:bool,yaw:f64,pitch:f64,d:f64,w:f64,h:f64,tx:f64,ty:f64,base:f64,phase:f64)->usize{
    let scene=Scene{flat,home,src,d,w,h,tx,ty,base,phase,yaw:[sin(yaw),cos(yaw)],pitch:[sin(pitch),cos(pitch)]};
    scene.draw(rows,dots,commands)
}

pub fn sun(day:f64,minutes:f64,home:f64,az:f64,tilt:f64)->[f64;3]{
    let g=2.*PI/365.*(day-1.5);
    let eq=229.18*(0.000075+0.001868*cos(g)-0.032077*sin(g)-0.014615*cos(2.*g)-0.040849*sin(2.*g));
    let dec=0.006918-0.399912*cos(g)+0.070257*sin(g)-0.006758*cos(2.*g)+0.000907*sin(2.*g)-0.002697*cos(3.*g)+0.00148*sin(3.*g);
    let lon=PI-(minutes+eq)*PI/720.-home+az;
    let y=sin(dec);let z=cos(dec)*cos(lon);
    [cos(dec)*sin(lon),y*cos(tilt)-z*sin(tilt),y*sin(tilt)+z*cos(tilt)]
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn flat_paths_expire_and_exclude_both_traffic_slots(){
        let mut cache=FlatPaths::default();
        let key=[1.;10];
        let paths=std::array::from_fn(Some);
        cache.save(key,paths);
        let reused=cache.take(key).unwrap();
        for i in 0..26{assert_eq!(reused[i],(i!=12&&i!=25).then_some(i));}
        for i in 0..key.len(){
            cache.save(key,paths);
            let mut changed=key;
            changed[i]+=1.;
            assert!(cache.take(changed).is_none());
            assert!(cache.take(key).is_none());
        }
        cache.save(key,paths);
        cache.clear();
        assert!(cache.take(key).is_none());
    }
    #[test]
    fn flat_overlap_and_directions(){
        let mut s=Scene{flat:true,home:0.,src:0.,d:5.,w:800.,h:400.,tx:0.,ty:0.,yaw:[0.,1.],pitch:[0.,1.],base:5.,phase:0.5};
        let input=[0.,0.,20.,0.,0.,0., 0.,0.,15.,1.,1.,1., 45.,0.,15.,1.,1.,0.];
        let mut dots=[0.;15];let mut cmd=[0.;COMMANDS*3];
        let n=s.draw(&input,&mut dots,&mut cmd);
        assert_eq!(&dots[3..5],&[384.,173.]);
        assert!(dots[8].is_nan());
        assert!(dots[13].is_finite());
        for id in [13.,26.]{
            assert_eq!(cmd[..n].chunks_exact(3).filter(|v|v[0]==-id).count(),2);
        }
        s.phase=-1.;
        assert_eq!(s.draw(&input,&mut dots,&mut cmd),2*(12+36)*3);
    }
    #[test]
    fn hundred_destinations(){
        let mut s=Scene{flat:false,home:179.*PI/180.,src:0.,d:5.,w:800.,h:400.,tx:0.,ty:0.,yaw:[0.,1.],pitch:[0.,1.],base:5.,phase:0.};
        let mut input=std::vec![179.,0.,35.,0.,0.,0.];
        for i in 0..100{input.extend([i as f64*3.58-179.,(i%60) as f64-30.,50.,1.,1.,(i%2) as f64]);}
        let mut dots=[0.;505];let mut cmd=[0.;COMMANDS*101];
        for i in 0..120{
            s.phase=i as f64/120.;
            let a=2.*PI*s.phase;s.yaw=[a.sin(),a.cos()];
            let n=s.draw(&input,&mut dots,&mut cmd);
            assert!(n>0&&cmd[..n].iter().all(|v|v.is_finite()));
            assert!(cmd[..n].chunks_exact(3).all(|v|(1.0..=26.).contains(&v[0].abs())));
        }
    }
    #[test]
    fn unit_sun(){
        for day in [1.,91.,182.,275.,366.]{
            let xyz=sun(day,720.,0.3,0.2,0.1);
            assert!((xyz.iter().map(|x|x*x).sum::<f64>()-1.).abs()<1e-12);
        }
    }
}
