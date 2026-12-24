mod geometry;
mod gpu;

use gpu::{Gpu, View};
use js_sys::{Array, Reflect};
use scene::Scene;
use std::{cell::RefCell, f32::consts::{FRAC_PI_2, PI}, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortController, AbortSignal, Blob, Document, Element, Event, EventTarget, HtmlCanvasElement,
    HtmlElement, ImageBitmap, IntersectionObserver, IntersectionObserverEntry, KeyboardEvent,
    PointerEvent, RequestInit, ResizeObserver, Response, WebGl2RenderingContext as Gl,
    WebGlContextAttributes, WheelEvent, Window,
};

type Shared = Rc<RefCell<State>>;

struct Listener {
    target: EventTarget,
    event: &'static str,
    callback: Closure<dyn FnMut(Event)>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback(self.event, self.callback.as_ref().unchecked_ref());
    }
}

struct State {
    window: Window,
    document: Document,
    canvas: HtmlCanvasElement,
    status: Element,
    hover: Element,
    labels: Vec<HtmlElement>,
    projected: Vec<Option<[f32; 2]>>,
    gl: Gl,
    gpu: Option<Gpu>,
    bitmaps: Option<Bitmaps>,
    texture_request: AbortController,
    scene: Scene,
    listeners: Vec<Listener>,
    resize: Option<(ResizeObserver, Closure<dyn FnMut()>)>,
    intersection: Option<(IntersectionObserver, Closure<dyn FnMut(Array)>)>,
    tick: Option<(i32, Closure<dyn FnMut()>)>,
    frame: Option<Closure<dyn FnMut(f64)>>,
    frame_id: Option<i32>,
    frames: u32,
    last_frame: Option<f64>,
    slow_frames: u32,
    max_frame_ms: f64,
    pointers: Vec<(i32, [f32; 2])>,
    size: [f32; 2],
    center: [f32; 2],
    zoom: f32,
    flat: bool,
    simple: bool,
    dark: bool,
    spinning: bool,
    show_labels: bool,
    intersecting: bool,
    lost: bool,
    restores: u32,
}

impl State {
    fn visible(&self) -> bool {
        self.intersecting && !self.document.hidden() && !self.lost
    }

    fn rotate(&self) -> bool {
        self.spinning && !self.flat && self.pointers.is_empty()
    }

    fn schedule(&mut self) {
        if self.frame_id.is_none() && self.visible() && self.gpu.is_some()
            && let Some(frame) = &self.frame
        {
            self.frame_id = self.window.request_animation_frame(frame.as_ref().unchecked_ref()).ok();
        }
        self.count("loops", u32::from(self.frame_id.is_some()));
    }

    fn stop(&mut self) {
        if let Some(id) = self.frame_id.take() {
            let _ = self.window.cancel_animation_frame(id);
        }
        self.last_frame = None;
        self.count("loops", 0);
    }

    fn count(&self, name: &str, value: u32) {
        if let Some(root) = self.document.document_element() {
            let _ = root.set_attribute(&format!("data-globe-{name}"), &value.to_string());
        }
    }

    fn publish(&self) {
        let [textures, buffers, programs] = self.gpu.as_ref().map_or([0; 3], Gpu::counts);
        self.count("textures", textures as u32);
        self.count("buffers", buffers as u32);
        self.count("programs", programs as u32);
        self.count("bitmaps", self.bitmaps.as_ref().map_or(0, |bitmaps| bitmaps.0.len() as u32));
        self.count("listeners", self.listeners.len() as u32);
        self.count("observers", u32::from(self.resize.is_some()) + u32::from(self.intersection.is_some()));
        self.count("timers", u32::from(self.tick.is_some()));
        self.count("frames", self.frames);
        self.count("restores", self.restores);
        self.count("slow-frames", self.slow_frames);
        self.count("max-frame-us", (self.max_frame_ms * 1000.0) as u32);
    }

    fn rebuild(&mut self) {
        if self.lost {
            return;
        }
        let Some(bitmaps) = self.bitmaps.as_ref() else { return; };
        match Gpu::new(self.gl.clone(), &self.scene, &bitmaps.0) {
            Ok(gpu) => {
                self.gpu = Some(gpu);
                self.status.set_text_content(None);
                self.resize();
                self.schedule();
            }
            Err(error) => self.error("WebGL2 could not rebuild the globe", &error),
        }
        self.publish();
    }

    fn error(&self, message: &str, error: &JsValue) {
        let detail = error.as_string().unwrap_or_default();
        self.status.set_text_content(Some(&format!("{message}. {detail}")));
    }

    fn resize(&mut self) {
        self.size = [self.canvas.client_width().max(1) as f32, self.canvas.client_height().max(1) as f32];
        self.schedule();
    }

    fn view(&self) -> View {
        let [width, height] = self.size;
        let basis = (if self.flat { width * 0.5 } else { width }).min(height) * self.zoom * 0.92;
        View {
            center: self.center,
            scale: [basis / width, basis / height],
            flat: self.flat,
            simple: self.simple,
            dark: self.dark,
            pixel_ratio: self.window.device_pixel_ratio().clamp(1.0, 3.0) as f32,
        }
    }

    fn draw(&mut self, now: f64) {
        self.frame_id = None;
        if !self.visible() || self.gpu.is_none() {
            self.stop();
            return;
        }
        if self.rotate() {
            if let Some(previous) = self.last_frame {
                let elapsed = now - previous;
                self.slow_frames += u32::from(elapsed > 33.0);
                self.max_frame_ms = self.max_frame_ms.max(elapsed);
                self.center[0] = geometry::wrap(self.center[0] + elapsed.min(50.0) as f32 * 0.00014);
            }
            self.last_frame = Some(now);
        } else {
            self.last_frame = None;
        }
        let view = self.view();
        let [width, height] = self.size.map(|side| (side * view.pixel_ratio).round() as u32);
        if self.canvas.width() != width || self.canvas.height() != height {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
        }
        if let Some(gpu) = &mut self.gpu {
            gpu.draw(width as i32, height as i32, view, &self.scene);
        }
        self.draw_labels(view);
        self.frames += 1;
        self.count("frames", self.frames);
        self.count("slow-frames", self.slow_frames);
        self.count("max-frame-us", (self.max_frame_ms * 1000.0) as u32);
        if self.rotate() {
            self.schedule();
        } else {
            self.count("loops", 0);
        }
    }

    fn draw_labels(&mut self, view: View) {
        let [yaw, pitch] = view.center;
        let (s, c) = pitch.sin_cos();
        let [width, height] = self.size;
        let mut placed = Vec::<[f32; 2]>::with_capacity(self.labels.len());
        for (index, (marker, label)) in self.scene.markers.iter().zip(&self.labels).enumerate() {
            let [lon, lat, radius] = geometry::marker_position(marker);
            let local = geometry::wrap(lon - yaw);
            let [x, y, z] = geometry::normal(local, lat);
            let (x, y, front) = if view.flat {
                (local / FRAC_PI_2, (lat - pitch) / FRAC_PI_2, true)
            } else {
                (x * radius, (y * c - z * s) * radius, y * s + z * c > 0.06)
            };
            let [nx, ny] = [x * view.scale[0], y * view.scale[1]];
            let position = [(nx + 1.0) * width * 0.5, (1.0 - ny) * height * 0.5];
            self.projected[index] = (front && nx.abs() < 1.0 && ny.abs() < 1.0).then_some(position);
            let label_visible = self.show_labels && self.projected[index].is_some()
                && position[0] < width - 62.0 && position[1] > 20.0
                && placed.iter().all(|other| (other[0] - position[0]).abs() > 80.0 || (other[1] - position[1]).abs() > 18.0);
            label.set_hidden(!label_visible);
            if label_visible {
                placed.push(position);
                let _ = label.style().set_property("transform", &format!("translate({:.1}px, {:.1}px)", position[0] + 7.0, position[1] - 16.0));
            }
        }
    }

    fn pan(&mut self, dx: f32, dy: f32) {
        let rate = if self.flat { PI / self.size[0] } else { 2.0 / self.size[1] } / self.zoom;
        self.center[0] = geometry::wrap(self.center[0] - dx * rate);
        let vertical = if self.flat { -dy } else { dy };
        self.center[1] = (self.center[1] + vertical * rate).clamp(-1.35, 1.35);
    }

    fn zoom(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.8, 4.0);
    }

    fn pointer_move(&mut self, event: &PointerEvent) {
        let coordinates = [event.client_x() as f32, event.client_y() as f32];
        if let Some(index) = self.pointers.iter().position(|(id, _)| *id == event.pointer_id()) {
            let (_, previous) = self.pointers[index];
            self.pointers[index].1 = coordinates;
            if let [(a, first), (b, second)] = self.pointers.as_slice() {
                let other = if *a == event.pointer_id() && a != b { *second } else { *first };
                let distance = |point: [f32; 2]| (point[0] - other[0]).hypot(point[1] - other[1]);
                self.zoom(distance(coordinates) / distance(previous).max(1.0));
            } else {
                self.pan(coordinates[0] - previous[0], coordinates[1] - previous[1]);
            }
            self.schedule();
            return;
        }
        let rect = self.canvas.get_bounding_client_rect();
        let point = [coordinates[0] - rect.left() as f32, coordinates[1] - rect.top() as f32];
        let hit = self.projected.iter().enumerate().find(|(_, p)| {
            p.is_some_and(|p| (p[0] - point[0]).hypot(p[1] - point[1]) <= 12.0)
        });
        let message = hit.map(|(index, _)| {
            let marker = &self.scene.markers[index];
            format!("{} · {} connections", marker.city, marker.connections)
        });
        self.hover.set_text_content(message.as_deref());
    }

    fn listen(state: &Shared, target: &EventTarget, event: &'static str, handler: impl Fn(&mut State, Event) + 'static) -> Result<(), JsValue> {
        let weak = Rc::downgrade(state);
        let callback = Closure::<dyn FnMut(Event)>::new(move |e| {
            if let Some(state) = weak.upgrade() {
                handler(&mut state.borrow_mut(), e);
            }
        });
        target.add_event_listener_with_callback(event, callback.as_ref().unchecked_ref())?;
        state.borrow_mut().listeners.push(Listener { target: target.clone(), event, callback });
        Ok(())
    }
}

#[wasm_bindgen]
pub struct Globe(Shared);

#[wasm_bindgen]
impl Globe {
    pub fn theme(&self, dark: bool) {
        let mut state = self.0.borrow_mut();
        state.dark = dark;
        state.schedule();
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.stop();
        self.texture_request.abort();
        self.listeners.clear();
        if let Some((observer, _)) = self.resize.take() { observer.disconnect(); }
        if let Some((observer, _)) = self.intersection.take() { observer.disconnect(); }
        if let Some((timer, _)) = self.tick.take() { self.window.clear_interval_with_handle(timer); }
        self.gpu.take();
        self.bitmaps.take();
        if let Ok(Some(extension)) = self.gl.get_extension("WEBGL_lose_context")
            && let Ok(method) = Reflect::get(&extension, &"loseContext".into())
            && let Ok(lose) = method.dyn_into::<js_sys::Function>()
        {
            let _ = lose.call0(&extension);
        }
        self.canvas.set_width(1);
        self.canvas.set_height(1);
        self.publish();
    }
}

fn hook(state: &Shared, host: &Element) -> Result<(), JsValue> {
    let (canvas, document, window) = {
        let state = state.borrow();
        (state.canvas.clone(), state.document.clone(), state.window.clone())
    };
    State::listen(state, &canvas, "pointerdown", |s, event| {
        let event = event.unchecked_into::<PointerEvent>();
        if event.button() == 0 && s.pointers.len() < 2 && !s.lost {
            let _ = s.canvas.set_pointer_capture(event.pointer_id());
            s.pointers.push((event.pointer_id(), [event.client_x() as f32, event.client_y() as f32]));
            s.hover.set_text_content(None);
        }
    })?;
    State::listen(state, &canvas, "pointermove", |s, event| s.pointer_move(&event.unchecked_into()))?;
    for name in ["pointerup", "pointercancel", "lostpointercapture"] {
        State::listen(state, &canvas, name, |s, event| {
            let id = event.unchecked_into::<PointerEvent>().pointer_id();
            s.pointers.retain(|(pointer, _)| *pointer != id);
            s.schedule();
        })?;
    }
    State::listen(state, &canvas, "pointerleave", |s, _| s.hover.set_text_content(None))?;
    State::listen(state, &canvas, "wheel", |s, event| {
        let event = event.unchecked_into::<WheelEvent>();
        if event.ctrl_key() || event.meta_key() {
            event.prevent_default();
            s.zoom((-event.delta_y() as f32 * 0.002).exp());
            s.schedule();
        }
    })?;
    State::listen(state, &canvas, "keydown", |s, event| {
        let event = event.unchecked_into::<KeyboardEvent>();
        match event.key().as_str() {
            "ArrowLeft" => s.pan(16.0, 0.0), "ArrowRight" => s.pan(-16.0, 0.0),
            "ArrowUp" => s.pan(0.0, 16.0), "ArrowDown" => s.pan(0.0, -16.0),
            "+" | "=" => s.zoom(1.2), "-" => s.zoom(1.0 / 1.2),
            _ => return,
        }
        event.prevent_default();
        s.schedule();
    })?;
    State::listen(state, &canvas, "webglcontextlost", |s, event| {
        event.prevent_default();
        s.lost = true;
        s.gpu.take();
        s.pointers.clear();
        s.stop();
        s.status.set_text_content(Some("WebGL2 context lost. Waiting for the browser to restore it."));
        s.publish();
    })?;
    State::listen(state, &canvas, "webglcontextrestored", |s, _| {
        s.lost = false;
        s.restores += 1;
        s.rebuild();
    })?;
    State::listen(state, &document, "visibilitychange", |s, _| {
        if s.visible() { s.schedule(); } else { s.stop(); }
    })?;

    for id in ["projection", "material", "labels", "rotation"] {
        let button = host.query_selector(&format!("[data-action={id}]"))?.ok_or("Missing globe control")?;
        let target = button.clone();
        State::listen(state, &button, "click", move |s, _| {
            let (pressed, text) = match id {
                "projection" => {
                    s.flat = !s.flat;
                    (s.flat, if s.flat { "Projection 2D" } else { "Projection 3D" })
                }
                "material" => { s.simple = !s.simple; (s.simple, "Simple material") }
                "labels" => { s.show_labels = !s.show_labels; (s.show_labels, "City labels") }
                _ => { s.spinning = !s.spinning; (s.spinning, "Auto rotate") }
            };
            let _ = target.set_attribute("aria-pressed", if pressed { "true" } else { "false" });
            target.set_text_content(Some(text));
            if let Ok(Some(material)) = host_control(&s.document, "material") {
                let _ = material.toggle_attribute_with_force("hidden", s.flat);
            }
            if let Ok(Some(rotation)) = host_control(&s.document, "rotation") {
                let _ = rotation.toggle_attribute_with_force("hidden", s.flat);
            }
            s.last_frame = None;
            s.schedule();
        })?;
    }

    let weak = Rc::downgrade(state);
    let resize = Closure::<dyn FnMut()>::new(move || {
        if let Some(s) = weak.upgrade() { s.borrow_mut().resize(); }
    });
    let observer = ResizeObserver::new(resize.as_ref().unchecked_ref())?;
    observer.observe(&canvas);
    state.borrow_mut().resize = Some((observer, resize));

    let weak = Rc::downgrade(state);
    let intersection = Closure::<dyn FnMut(Array)>::new(move |entries: Array| {
        if let Some(s) = weak.upgrade() {
            let mut s = s.borrow_mut();
            s.intersecting = entries.get(0).unchecked_into::<IntersectionObserverEntry>().is_intersecting();
            if s.visible() { s.schedule(); } else { s.stop(); }
        }
    });
    let observer = IntersectionObserver::new(intersection.as_ref().unchecked_ref())?;
    observer.observe(&canvas);
    state.borrow_mut().intersection = Some((observer, intersection));

    let weak = Rc::downgrade(state);
    let timer = Closure::<dyn FnMut()>::new(move || {
        if let Some(s) = weak.upgrade() { s.borrow_mut().schedule(); }
    });
    let timer_id = window.set_interval_with_callback_and_timeout_and_arguments_0(timer.as_ref().unchecked_ref(), 60_000)?;
    state.borrow_mut().tick = Some((timer_id, timer));
    Ok(())
}

fn host_control(document: &Document, action: &str) -> Result<Option<Element>, JsValue> {
    document.query_selector(&format!("[data-globe] [data-action={action}]"))
}

struct Bitmaps(Vec<ImageBitmap>);

impl Drop for Bitmaps {
    fn drop(&mut self) {
        for image in &self.0 { image.close(); }
    }
}

async fn textures(window: Window, signal: AbortSignal) -> Result<Bitmaps, JsValue> {
    let options = RequestInit::new();
    options.set_signal(Some(&signal));
    let pending = Array::new();
    for name in ["earth-day.webp", "earth-night.webp", "earth-surface.webp"] {
        pending.push(&window.fetch_with_str_and_init(&format!("./globe/{name}"), &options));
    }
    let responses = JsFuture::from(js_sys::Promise::all(&pending)).await?.dyn_into::<Array>()?;
    let mut bitmaps = Bitmaps(Vec::with_capacity(3));
    for response in responses.iter() {
        let response = response.dyn_into::<Response>()?;
        if !response.ok() {
            return Err(format!("Texture request returned HTTP {}", response.status()).into());
        }
        let blob = JsFuture::from(response.blob()?).await?.dyn_into::<Blob>()?;
        let bitmap = JsFuture::from(window.create_image_bitmap_with_blob(&blob)?).await?;
        bitmaps.0.push(bitmap.dyn_into::<ImageBitmap>()?);
    }
    Ok(bitmaps)
}

#[wasm_bindgen]
pub fn measure_receive(bytes: &[u8], parse: bool) -> Result<f64, JsValue> {
    let performance = web_sys::window().and_then(|w| w.performance()).ok_or("Performance API unavailable")?;
    let start = performance.now();
    if parse {
        std::hint::black_box(Scene::decode(bytes)?);
    } else {
        std::hint::black_box(bytes);
    }
    Ok(performance.now() - start)
}

#[wasm_bindgen]
pub fn mount(host: Element, bytes: &[u8], dark: bool) -> Result<Globe, JsValue> {
    let scene = Scene::decode(bytes)?;
    let window = web_sys::window().ok_or("Missing browser window")?;
    let document = window.document().ok_or("Missing browser document")?;
    host.set_attribute("data-globe", "")?;
    host.set_inner_html(include_str!("panel.html"));
    let find = |selector| host.query_selector(selector)?.ok_or(JsValue::from_str("Missing globe element"));
    let status = find("[role=status]")?;
    let canvas: HtmlCanvasElement = find("canvas")?.dyn_into()?;
    let options = WebGlContextAttributes::new();
    options.set_alpha(true);
    options.set_antialias(true);
    let context = canvas.get_context_with_context_options("webgl2", options.as_ref())?
        .ok_or("WebGL2 is unavailable. This browser cannot display the globe.")?;
    let gl = context.dyn_into::<Gl>()?;
    let layer = find(".city-labels")?;
    let mut labels = Vec::with_capacity(scene.markers.len());
    for marker in &scene.markers {
        let label = document.create_element("span")?.dyn_into::<HtmlElement>()?;
        label.set_text_content(Some(&marker.city));
        label.set_hidden(true);
        layer.append_child(&label)?;
        labels.push(label);
    }
    let reduced_motion = window.match_media("(prefers-reduced-motion: reduce)")?.is_some_and(|q| q.matches());
    if reduced_motion && let Some(button) = host_control(&document, "rotation")? {
        button.set_attribute("aria-pressed", "false")?;
    }
    let center = scene.markers.first().map_or([0.0, 0.0], |marker| [marker.longitude.to_radians(), marker.latitude.to_radians()]);
    let texture_request = AbortController::new()?;
    let signal = texture_request.signal();
    let state = Rc::new(RefCell::new(State {
        window: window.clone(), document, status, hover: find(".globe-hover")?, canvas, projected: vec![None; labels.len()], labels,
        gl, gpu: None, bitmaps: None, texture_request, scene,
        listeners: Vec::new(), resize: None, intersection: None, tick: None,
        frame: None, frame_id: None, frames: 0, last_frame: None, slow_frames: 0, max_frame_ms: 0.0, pointers: Vec::new(),
        size: [1.0; 2], center, zoom: 1.0, flat: false, simple: false, dark, spinning: !reduced_motion,
        show_labels: true, intersecting: true, lost: false, restores: 0,
    }));
    let weak = Rc::downgrade(&state);
    state.borrow_mut().frame = Some(Closure::new(move |now| {
        if let Some(s) = weak.upgrade() { s.borrow_mut().draw(now); }
    }));
    hook(&state, &host)?;
    state.borrow().publish();

    // The decoder never retains the suspended panel while its textures are in flight.
    let weak = Rc::downgrade(&state);
    spawn_local(async move {
        let loaded = textures(window, signal).await;
        if let Some(state) = weak.upgrade() {
            let mut state = state.borrow_mut();
            match loaded {
                Ok(bitmaps) => { state.bitmaps = Some(bitmaps); state.rebuild(); }
                Err(error) => {
                    let error = Reflect::get(&error, &"message".into()).unwrap_or(error);
                    state.error("Earth textures could not be decoded. Reopen the globe to retry", &error);
                }
            }
        }
    });
    Ok(Globe(state))
}
