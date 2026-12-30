// Built as a separate cdylib. Only the lazy module owns rendering resources.
mod batch;
mod colors;
#[cfg(target_arch="wasm32")] mod render;
use std::f64::consts::PI;
#[cfg(target_arch="wasm32")]
use js_sys::Math::{sin,cos,acos,pow,floor};
#[cfg(not(target_arch="wasm32"))]
mod native {pub fn sin(x:f64)->f64{x.sin()}pub fn cos(x:f64)->f64{x.cos()}pub fn acos(x:f64)->f64{x.acos()}pub fn pow(x:f64,y:f64)->f64{x.powf(y)}pub fn floor(x:f64)->f64{x.floor()}}
#[cfg(not(target_arch="wasm32"))] use native::*;
const K:f64=0.24932800284318068;
fn distance(w:f64,h:f64)->f64{1.05*(2.*h/w).max(1.)/K}
fn ease(t:f64)->f64{if t<0.5{4.*t*t*t}else{1.-4.*(1.-t)*(1.-t)*(1.-t)}}
fn zoom(d:f64,delta:f64,base:f64)->f64{
    let r=d*pow(0.9623,-delta/100.);
    if base==0.{r.clamp(2.65,7.5)}else{r.clamp(0.35*base,1.15*base)}
}
fn angle(t:f64)->f64{t-2.*PI*floor((t+PI)/(2.*PI))}
fn step(t:f64,dt:f64)->f64{angle(t+0.025*dt.min(0.05))}
