// Standalone WASM. All coordinates are radians, camera looking down -Z.
// WebGL and DOM handles remain in the browser.
#![cfg_attr(not(test), no_std)]
mod batch;
mod colors;
use core::f64::consts::PI;
#[cfg(not(test))]
#[panic_handler] fn fail(_: &core::panic::PanicInfo)->! { core::arch::wasm32::unreachable() }
extern "C" { fn floor(x:f64)->f64; fn pow(x:f64,y:f64)->f64; fn sin(x:f64)->f64; fn cos(x:f64)->f64; fn acos(x:f64)->f64; }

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
