// Standalone WASM. All coordinates are radians, camera looking down -Z.
// WebGL and DOM handles remain in the browser.
#![no_std]
use core::f64::consts::PI;
#[panic_handler] fn fail(_: &core::panic::PanicInfo)->! { core::arch::wasm32::unreachable() }
extern "C" { fn floor(x:f64)->f64; fn pow(x:f64,y:f64)->f64; fn sin(x:f64)->f64; fn cos(x:f64)->f64; fn acos(x:f64)->f64; }
static mut MASK:[u8;2048*1024]=[0;2048*1024];
const K:f64=0.24932800284318068;
const VERT:&str=include_str!("earth.vert");
const FRAG:&str=include_str!("earth.frag");
#[no_mangle] pub extern "C" fn shader(i:u32)->*const u8{if i==0{VERT.as_ptr()}else{FRAG.as_ptr()}}
#[no_mangle] pub extern "C" fn length(i:u32)->usize{if i==0{VERT.len()}else{FRAG.len()}}
#[no_mangle] pub extern "C" fn distance(w:f64,h:f64)->f64{1.05*(2.*h/w).max(1.)/K}
#[no_mangle] pub extern "C" fn ease(t:f64)->f64{if t<0.5{4.*t*t*t}else{1.-4.*(1.-t)*(1.-t)*(1.-t)}}
#[no_mangle] pub extern "C" fn zoom(d:f64,delta:f64,base:f64)->f64{
    let r=d*unsafe{pow(0.9623,-delta/100.)};
    if base==0.{r.clamp(2.65,7.5)}else{r.clamp(0.35*base,1.15*base)}
}
#[no_mangle] pub extern "C" fn angle(t:f64)->f64{t-2.*PI*unsafe{floor((t+PI)/(2.*PI))}}
#[no_mangle] pub extern "C" fn step(t:f64,dt:f64)->f64{angle(t+0.025*dt.min(0.05))}
#[no_mangle] pub extern "C" fn expand(){
    let bytes=unsafe{&mut *(&raw mut MASK)};
    for i in 256..262144{bytes[i]^=bytes[i-256]}
    for i in (0..bytes.len()).rev(){bytes[i]=if bytes[i>>3]&(128>>(i%8))!=0{255}else{0}}
}
#[no_mangle] pub extern "C" fn reserve()->*mut u8{(&raw mut MASK).cast()}
// CPU projection matches the shader. The result includes hidden-side clipping.
static mut POINT:[f64;4]=[0.;4];
#[no_mangle]
pub unsafe extern "C" fn project(lng:f64,lat:f64,src:f64,t:f64,flat:bool,yaw:f64,pitch:f64,d:f64,w:f64,h:f64,tx:f64,ty:f64)->*const f64{
    let (x,y,z,visible)=if flat{
        let dx=lng*2./PI;let dy=(lat-src)*2./PI;
        let arch=(unsafe{pow(dx*dx+dy*dy,0.5)}*0.14).min(0.45);
        (dx*t+tx,src*2./PI+dy*t+2.*arch*t*(1.-t)+ty,0.006+0.02*sin(PI*t),true)
    }else{
        let a=[0.,sin(src),cos(src)];
        let b=[cos(lat)*sin(lng),sin(lat),cos(lat)*cos(lng)];
        let theta=acos((a[1]*b[1]+a[2]*b[2]).clamp(-1.,1.));
        let radius=1.005+(0.075+(theta*0.095).min(0.22))*sin(PI*t);
        let v=|i:usize|if theta<1e-7{b[i]*radius}else{radius*(a[i]*sin(theta*(1.-t))+b[i]*sin(theta*t))/sin(theta)};
        let x=v(0)*cos(yaw)+v(2)*sin(yaw);let z=v(2)*cos(yaw)-v(0)*sin(yaw);
        let y=v(1)*cos(pitch)-z*sin(pitch);let z=v(1)*sin(pitch)+z*cos(pitch);
        (x,y,z,z*d>=1.||(x*x+y*y)*(d*d-1.)>=(d-z)*(d-z))
    };
    let scale=h/(2.*K*(d-z));
    POINT=[w*0.5+x*scale,h*0.5-y*scale,scale,if visible{1.}else{0.}];
    (&raw const POINT).cast()
}
