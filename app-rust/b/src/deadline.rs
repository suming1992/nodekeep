// Deadlines only advance in a visible document. The waiting future owns all
// handlers. Late fetch completions belong to their original job, never its key.
use crate::display_math::Clock;
use js_sys::{Function,Promise};
use std::{cell::RefCell,rc::{Rc,Weak},collections::HashMap};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture,spawn_local};
use web_sys::{AbortController,HtmlImageElement,RequestInit,RequestCache,RequestCredentials,RequestRedirect,ReferrerPolicy,Response};
type Reply = Result<JsValue, JsValue>;
thread_local!{static JOBS:RefCell<HashMap<usize,Weak<Job>>>=RefCell::new(HashMap::new());}

struct Job {
    controller: AbortController, image: Option<HtmlImageElement>, url: String,
    state: RefCell<State>, timeout: Closure<dyn Fn()>
}

#[derive(Default)]
struct State {
    clock: Clock, timer: Option<i32>, sent: bool, pending: Option<Reply>, wake: Option<(Function, Function)>
}

fn now() -> f64 {
    web_sys::window().unwrap().performance().map_or_else(js_sys::Date::now, |p|p.now())
}

fn hidden() -> bool {
    web_sys::window().unwrap().document().unwrap().hidden()
}
pub(super) fn cancel(key: usize) {
    if let Some(job) = JOBS.with_borrow(|m|m.get(&key).and_then(Weak::upgrade)){job.finish(Err(JsValue::NULL))}
}

impl Job {
    fn finish(&self, value: Reply) {
        let mut s = self.state.borrow_mut();
        let Some((resolve, reject)) = s.wake.take() else{return};
        if let Some(t) = s.timer.take() {
            web_sys::window().unwrap().clear_timeout_with_handle(t)
        }
        drop(s);
        if let Some(img) = &self.image {
            img.set_onload(None);
            img.set_onerror(None);
            let _ = img.remove_attribute("src");
        }
        self.controller.abort();
        let _ = match value {
            Ok(v) => resolve.call1(&JsValue::NULL, &v), Err(_) => reject.call1(&JsValue::NULL, &JsValue::NULL)
        };
    }
    fn receive(&self, r: Reply) {
        if hidden(){self.state.borrow_mut().pending=Some(r)}else{self.finish(r)}
    }
    fn visible(self: &Rc<Self>) {
        let w = web_sys::window().unwrap();
        let mut s = self.state.borrow_mut();
        if s.wake.is_none(){return}
        if let Some(t) = s.timer.take() {
            w.clear_timeout_with_handle(t);
            s.clock.pause(now())
        }
        if hidden(){return}
        if let Some(r) = s.pending.take() {
            drop(s);
            return self.finish(r)
        }
        s.clock.start = Some(now());
        let Ok(timer) = w.set_timeout_with_callback_and_timeout_and_arguments_0(self.timeout.as_ref().unchecked_ref(), (5000.-s.clock.elapsed).max(0.) as i32)else {
            drop(s);
            return self.finish(Err(JsValue::NULL))
        };
        s.timer = Some(timer);
        if s.sent{return}
        s.sent = true;
        drop(s);
        if let Some(img) = &self.image{img.set_src(&self.url)}else {
            let job = self.clone();
            spawn_local(async move {
                let result = job.fetch().await;
                job.receive(result)
            });
        }
    }
    async fn fetch(&self) -> Reply {
        let init = RequestInit::new();
        init.set_cache(RequestCache::NoStore);
        init.set_credentials(RequestCredentials::Omit);
        init.set_redirect(RequestRedirect::Error);
        init.set_referrer_policy(ReferrerPolicy::NoReferrer);
        init.set_signal(Some(&self.controller.signal()));
        let r: Response = JsFuture::from(web_sys::window().unwrap().fetch_with_str_and_init(&self.url, &init)).await?.dyn_into()?;
        if !r.ok(){return Err(JsValue::NULL)}
        JsFuture::from(r.text()?).await
    }
}
pub(super) async fn request(key: usize, url: &str, image: bool) -> Reply {
    let doc = web_sys::window().unwrap().document().unwrap();
    let controller = AbortController::new()?;
    let image = image.then(HtmlImageElement::new).transpose()?;
    let job = Rc::new_cyclic(|weak: &Weak<Job>| {
        let weak = weak.clone();
        Job {
            controller, image, url: url.into(), state: Default::default(), timeout: Closure::new(move||if let Some(job) = weak.upgrade(){job.finish(Err(JsValue::NULL))})
        }
    });
    let visibility = Closure::<dyn Fn()>::new( {
        let j = job.clone();
        move||j.visible()
    });
    let load = Closure::<dyn Fn()>::new( {
        let j = job.clone();
        move|| {
            let s = j.state.borrow();
            let elapsed = if hidden(){s.clock.elapsed}else{s.clock.at(now())};
            drop(s);
            j.receive(Ok(elapsed.into()))
        }
    });
    let error = Closure::<dyn Fn()>::new( {
        let j = job.clone();
        move||j.receive(Err(JsValue::NULL))
    });
    doc.add_event_listener_with_callback("visibilitychange", visibility.as_ref().unchecked_ref())?;
    if let Some(img) = &job.image {
        img.set_referrer_policy("no-referrer");
        img.set_onload(Some(load.as_ref().unchecked_ref()));
        img.set_onerror(Some(error.as_ref().unchecked_ref()))
    }
    JOBS.with_borrow_mut(|m|m.insert(key, Rc::downgrade(&job)));
    let promise = Promise::new(&mut |ok, err|job.state.borrow_mut().wake = Some((ok, err)));
    job.visible();
    let result = JsFuture::from(promise).await;
    let _ = doc.remove_event_listener_with_callback("visibilitychange", visibility.as_ref().unchecked_ref());
    JOBS.with_borrow_mut(|m| {
        if m.get(&key).is_some_and(|w|w.ptr_eq(&Rc::downgrade(&job))) {
            m.remove(&key);
        }
    });
    result
}
