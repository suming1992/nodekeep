use crate::{browser::Listener, logs::Logs, settings::{self, Backend}, transport::{self, Connection}, wire};
use crate::envelope::{Failure, Retry, Startup};
use js_sys::ArrayBuffer;
use prost::Message;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{AbortController, BinaryType, MessageEvent, WebSocket, Window};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase { Idle, Connecting, Online, Retrying, Rejected }

use crate::metrics::Metrics;
use crate::network::Network;

#[derive(Default)]
pub struct Data {
    pub connections: crate::connections::Connections,
    pub logs: Logs,
    pub probe_ms:f64,
    pub version:Option<wire::Version>,
    pub proxies: crate::proxies::State,
    pub metrics: Metrics,
    pub traffic_at: Option<i64>,
    pub offline_update: bool,
    pub history: crate::history::Shared,
    pub revisions: [u64; 5],
}

fn decode<T: Message + Default>(bytes: &[u8]) -> Result<T, JsValue> {
    T::decode(bytes).map_err(|_| JsValue::from_str("Invalid sing-box response"))
}

impl Data {
    fn accept(&mut self, stream: Stream, bytes: &[u8], reconnect: bool) -> Result<(), JsValue> {
        match stream {
            Stream::Logs => {
                let batch: wire::Log = decode(bytes)?;
                self.logs.accept(batch, reconnect)?;
            }
            Stream::Connections => {
                let batch: wire::ConnectionEvents = decode(bytes)?;
                let closed=self.connections.apply(batch, reconnect);
                if !closed.is_empty(){
                    let mut history=self.history.borrow_mut();
                    for row in closed { history.append(&row); }
                    history.data.trim(crate::suffix::ready());
                    drop(history);
                    crate::history::closed_batch(&self.history);
                }
            }
            Stream::Groups => self.proxies.groups(decode::<wire::Groups>(bytes)?.groups, crate::browser::monotonic_ms()),
            Stream::Outbounds => self.proxies.outbounds(decode::<wire::Outbounds>(bytes)?.items, crate::browser::monotonic_ms()),
            Stream::Status => {
                let status: wire::Status = decode(bytes)?;
                let now = js_sys::Date::now() as i64;
                self.traffic_at = Some(now);
                if reconnect { self.metrics.reconnect(now); }
                self.metrics.accept(status, self.connections.live.active.len(), now);
            }
        }
        self.revisions[stream as usize] = self.revisions[stream as usize].wrapping_add(1);
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stream { Groups, Status, Connections, Logs, Outbounds }

impl Stream {
    const ALL: [Self; 4] = [Self::Groups, Self::Status, Self::Connections, Self::Logs];
    fn method(self) -> &'static str {
        match self {
            Self::Outbounds => "SubscribeOutbounds", Self::Groups => "SubscribeGroups", Self::Status => "SubscribeStatus",
            Self::Connections => "SubscribeConnections", Self::Logs => "SubscribeLog",
        }
    }
}

struct Active {
    stream: Stream,
    transport: Connection,
    _listeners: [Listener; 2],
    seen: bool,
    bad: bool,
    oversize: bool,
}

pub struct Session {
    pub phase: Phase,
    pub network: Network,
    pub silence: crate::network::Silence,
    recovery_deadline: Option<f64>,
    pub data: Data,
    pub connection_filters: crate::connection_page::Filters,
    pub attempts: u32,
    pub wanted: bool,
    pub(crate) profile: Option<Backend>,
    streams: Vec<Active>,
    closing: Vec<WebSocket>,
    probe: Option<AbortController>,
    pub(crate) generation: u64,
    in_flight:Rc<RefCell<std::collections::BTreeMap<(String,i64),js_sys::Promise>>>,
    pub proxy_epoch:u64,
    outbound_retry: f64,
    outbound_delay: f64,
    retry_at: f64,
    startup: Startup,
    delay: f64,
    pub log_retry: Retry,
    subscribed: bool,
    foreground: Option<AbortController>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            phase: Phase::Idle, network: Network::Ready, silence: Default::default(), recovery_deadline: None, data: Data::default(), connection_filters: Default::default(), attempts: 0, wanted: false,
            in_flight:Default::default(),profile: None, streams: Vec::new(), closing: Vec::new(), probe: None,
            proxy_epoch:0, outbound_retry: 0., outbound_delay: 1000., foreground: None, subscribed: false, log_retry: Retry::default(), generation: 0, retry_at: 0.0, startup: Startup::default(), delay: 500.0,
        }
    }
}

impl Session {
    // A request belongs to this session and connection incarnation. Every
    // caller awaits the same result. The all-connections RPC is independent.
    pub fn disconnect(&self,w:&Window,id:Option<&str>)->Result<js_sys::Promise,JsValue>{
        let Some(id)=id else{return self.close_row(w,None)};
        let connections=&self.data.connections;
        let row=connections.published().active.get(id).ok_or(JsValue::NULL)?;
        self.close_row(w,Some((id,row.created_at)))
    }
    pub fn close_row(&self,w:&Window,target:Option<(&str,i64)>)->Result<js_sys::Promise,JsValue>{
        let b=self.profile.as_ref().ok_or(JsValue::NULL)?;
        if !self.wanted||self.phase!=Phase::Online{return Err(JsValue::NULL)}
        let Some((id,start))=target else{return transport::disconnect(w,b,None)};
        if self.data.connections.live.active.get(id).is_some_and(|v|v.created_at!=start){return Err(JsValue::NULL)}
        let key=(id.to_owned(),start);
        if let Some(call)=self.in_flight.borrow().get(&key){return Ok(call.clone())}
        let rpc=transport::disconnect(w,b,Some(id))?;
        let pending=self.in_flight.clone();
        let done=key.clone();
        let call=wasm_bindgen_futures::future_to_promise(async move{
            let result=wasm_bindgen_futures::JsFuture::from(rpc).await;
            pending.borrow_mut().remove(&done);
            result
        });
        self.in_flight.borrow_mut().insert(key,call.clone());
        Ok(call)
    }
    pub fn configure(&mut self, mut backend: Backend) {
        let Some(endpoint) = settings::endpoint(&backend.endpoint) else { self.forget(); return; };
        backend.endpoint = endpoint;
        self.data.logs.remember([backend.password.as_str()]);
        // Cancel the previous availability check, including on A-B-A switches.
        let same = crate::metrics::same_source(self.profile.as_ref().map(identity), identity(&backend));
        self.stop_inner(same && self.data.logs.paused);
        // stop detached all listeners and requested close. Old generations
        // need no close handshake before a new session starts.
        self.closing.clear();
        fn identity(b: &Backend) -> (&str, &str, &str) {
            (&b.id, &b.endpoint, &b.password)
        }
        if !same {
            self.reset_backend();
            self.data.history.borrow_mut().id=backend.id.clone();
        }
        let cfg = self.data.logs.cfg.clone();
        self.data.logs.configure(cfg, &backend.id);
        self.profile = Some(backend);
        self.wanted = true;
        self.phase = Phase::Connecting;
    }

    pub fn forget(&mut self) {
        self.stop();
        self.profile = None;
        self.reset_backend();
    }

    fn reset_backend(&mut self) {
        crate::history::finish(&self.data.history);
        let mut logs = std::mem::take(&mut self.data.logs);
        // Types belong to the active backend. A same-profile retry only calls stop().
        logs.selected.clear();
        logs.paused = false;
        self.data = Data { logs, ..Data::default() };
    }

    fn close_streams(&mut self) {
        self.silence = Default::default();
        self.outbound_retry = 0.;
        self.outbound_delay = 1000.;
        self.proxy_epoch+=1;
        self.data.proxies.invalidate();
        if let Some(host)=web_sys::window().and_then(|w|w.document()).and_then(|d|d.get_element_by_id("ui-messages")){
            host.set_text_content(None);
        }
        self.data.revisions[0] += 1;
        self.data.metrics.speed = [0; 2];
        self.data.connections.disconnected();
        self.data.revisions[Stream::Connections as usize] += 1;
        for active in self.streams.drain(..) {
            let socket = active.transport.socket.clone();
            drop(active);
            let _ = socket.close();
            self.closing.push(socket);
        }
    }

    pub fn stop(&mut self) { self.stop_inner(false); }

    fn stop_inner(&mut self, preserve_logs: bool) {
        self.log_retry = Retry::default();
        self.subscribed = false;
        if !preserve_logs { self.data.logs.start(); }
        self.generation += 1;
        self.in_flight=Default::default();
        self.recovery_deadline = None;
        self.wanted = false;
        self.phase = Phase::Idle;
        if let Some(probe) = self.foreground.take() { probe.abort(); }
        if let Some(probe) = self.probe.take() { probe.abort(); }
        self.close_streams();
        self.retry_at = 0.0;
        self.delay = 500.0;
    }

    fn retry(&mut self, now: f64) {
        self.close_streams();
        self.phase = Phase::Retrying;
        if self.network != Network::Offline { self.network = Network::Ready; }
        self.retry_at = now + self.delay;
        self.delay = (self.delay * 2.0).min(8_000.0);
    }

    pub fn change_level(&mut self) {
        self.data.logs.start();
        self.subscribed = false;
        self.retry_logs();
    }

    pub fn retry_logs(&mut self) {
        if let Some(i) = self.streams.iter().position(|s| s.stream == Stream::Logs) {
            let active = self.streams.remove(i);
            let _ = active.transport.socket.close();
        }
        self.log_retry.restart();
    }

    // Browser connectivity affects presentation only. Leave local streams and
    // their commands usable, even when the system has no Internet route.
    pub fn network_changed(handle: &Rc<RefCell<Self>>, window: &Window, online: bool) {
        let mut state = handle.borrow_mut();
        let connected = state.wanted;
        let check = state.network.change(online, connected);
        if !online { state.data.offline_update = false; state.recovery_deadline = None; }
        if (!online || check) && let Some(old) = state.foreground.take() { old.abort(); }
        if check && state.streams.is_empty() {
            state.retry_at = 0.;
            if let Some(old) = state.probe.take() { old.abort(); }
            drop(state);
            Self::tick(handle, window);
        } else if check {
            drop(state);
            Self::foreground(handle, window.clone());
        }
    }

    pub fn foreground(handle: &Rc<RefCell<Self>>, window: Window) {
        let mut state = handle.borrow_mut();
        if !state.wanted || state.probe.is_some() { return; }
        if state.network.checking() && state.foreground.is_some() { return; }
        let Some(profile) = state.profile.clone() else { return; };
        let Ok(controller) = AbortController::new() else { return; };
        if let Some(old) = state.foreground.replace(controller.clone()) { old.abort(); }
        let started = crate::browser::monotonic_ms();
        let generation = state.generation;
        let weak = Rc::downgrade(handle);
        spawn_local(async move {
            let result = transport::probe(&window, &profile.endpoint, &profile.password, controller.clone()).await;
            if let Some(handle) = weak.upgrade() {
                let mut state = handle.borrow_mut();
                if state.foreground.as_ref() != Some(&controller) { return; }
                state.foreground = None;
                if state.generation != generation { return; }
                if state.network == Network::Offline { return; }
                if result.is_ok() {
                    let now = crate::browser::monotonic_ms();
                    state.data.probe_ms = now - started;
                    if state.network.checking() && !state.streams.is_empty() {
                        state.recovery_deadline = Some(now + 5000.);
                    }
                    state.network.confirm();
                }
                if result.is_err() && state.wanted
                    && let Some(current) = state.profile.clone().filter(|p| p.id == profile.id) {
                    state.configure(current);
                    drop(state);
                    Self::tick(&handle, &window);
                }
            }
        });
    }

    pub fn tick(handle: &Rc<RefCell<Self>>, window: &Window) {
        let now = crate::browser::monotonic_ms();
        let mut state = handle.borrow_mut();
        state.closing.retain(|socket| socket.ready_state() != WebSocket::CLOSED);
        if !state.wanted || !state.closing.is_empty() { return; }

        // Only the streams which survived the outage get this one-shot check.
        // Newly opened streams already have a startup deadline of their own.
        if !state.network.awaiting() || state.streams.is_empty() {
            state.recovery_deadline = None;
        } else if state.recovery_deadline.is_some_and(|deadline| now >= deadline) {
            state.recovery_deadline = None;
            if let Some(profile) = state.profile.clone() { state.configure(profile); }
            return;
        }

        if !state.streams.is_empty() {
            if state.data.proxies.publish(now) { state.data.revisions[0] += 1; }
            // Outbounds are optional. Never tear down the other streams on a missing service.
            if let Some(i) = state.streams.iter().position(|a| a.stream == Stream::Outbounds) {
                let a = &state.streams[i];
                if a.seen { state.outbound_delay = 1000.; }
                let a = &state.streams[i];
                if a.bad || a.transport.terminal.is_some() || a.transport.socket.ready_state() >= WebSocket::CLOSING {
                    let removed=state.streams.remove(i);
                    let _ = removed.transport.socket.close();
                    state.outbound_retry = if matches!(removed.transport.terminal,Some(7|12|16)){
                        f64::INFINITY
                    }else{now+state.outbound_delay};
                    state.outbound_delay = (state.outbound_delay * 2.).min(15000.);
                }
            } else if now >= state.outbound_retry {
                match open_stream(handle, state.profile.as_ref().unwrap(), Stream::Outbounds, state.generation) {
                    Ok(a) => state.streams.push(a),
                    Err(_) => state.outbound_retry = now + state.outbound_delay,
                }
            }
            if let Some(index) = state.streams.iter().position(|s| s.stream == Stream::Logs) {
                let log = &state.streams[index];
                if log.bad || log.transport.terminal.is_some() || log.transport.socket.ready_state() >= WebSocket::CLOSING {
                    let active = state.streams.remove(index);
                    let _ = active.transport.socket.close();
                    if !active.oversize && !matches!(active.transport.terminal, Some(7 | 12 | 16)) {
                        state.log_retry.failed(now, false);
                    }
                }
            } else if state.log_retry.take(now) {
                let profile = state.profile.as_ref().expect("active profile");
                match open_stream(handle, profile, Stream::Logs, state.generation) {
                    Ok(socket) => state.streams.push(socket),
                    Err(_) => state.log_retry.failed(now, false),
                }
            }
            let rejected = state.streams.iter().any(|stream| matches!(stream.transport.terminal, Some(7 | 16)));
            let failed = state.streams.iter().any(|stream| {
                stream.bad || stream.transport.terminal.is_some() || stream.transport.socket.ready_state() >= WebSocket::CLOSING
            });
            if rejected {
                state.stop();
                state.phase = Phase::Rejected;
            } else if failed {
                state.retry(now);
            } else if state.streams.iter().all(|stream| {
                stream.stream == Stream::Outbounds || stream.transport.socket.ready_state() == WebSocket::OPEN && (stream.seen || stream.stream == Stream::Logs)
            }) {
                if state.phase!=Phase::Online && state.data.proxies.refresh(){state.data.revisions[0]+=1;}
                if let Some(b)=&state.profile {crate::history::open(&state.data.history,&b.id);}
                state.phase = Phase::Online;
                let watching = state.network == Network::Ready
                    && window.document().is_some_and(|doc| !doc.hidden());
                let last = state.data.traffic_at;
                if state.silence.expired(js_sys::Date::now() as i64, last, watching) {
                    state.network = Network::SilentChecking;
                    drop(state);
                    Self::foreground(handle, window.clone());
                    return;
                }
                state.delay = 500.0;
            } else if state.phase != Phase::Online && state.startup.expired(now) {
                state.retry(now);
            }
            return;
        }

        if state.probe.is_some() || now < state.retry_at { return; }
        let Some(profile) = &state.profile else { return; };
        let endpoint = profile.endpoint.clone();
        let password = profile.password.clone();
        let Ok(controller) = AbortController::new() else { state.retry(now); return; };
        let weak = Rc::downgrade(handle);
        let generation = state.generation;
        let window = window.clone();
        state.attempts += 1;
        state.probe = Some(controller.clone());
        spawn_local(async move {
            let started=crate::browser::monotonic_ms();
            let result = transport::probe(&window, &endpoint, &password, controller.clone()).await;
            let Some(handle) = weak.upgrade() else { return; };
            let mut state = handle.borrow_mut();
            if !state.wanted || state.generation != generation
                || !crate::envelope::take_probe(&mut state.probe, &controller) { return; }
            let now = crate::browser::monotonic_ms();
            match result {
                Ok(version) => {
                    state.network.confirm();
                    state.data.probe_ms=now-started;
                    state.data.version=Some(version);
                    state.startup = Startup::new(now);
                    for kind in Stream::ALL {
                        if kind == Stream::Logs && state.log_retry.pending() { continue; }
                        let profile = state.profile.as_ref().expect("active profile");
                        match open_stream(&handle, profile, kind, state.generation) {
                            Ok(socket) => state.streams.push(socket),
                            Err(_) => { state.retry(now); break; }
                        }
                    }
                }
                Err(error) if matches!(error.as_str(), "GetVersion gRPC status 16" | "GetVersion gRPC status 7" | "GetVersion HTTP status 401" | "GetVersion HTTP status 403") => {
                    state.wanted = false;
                    state.phase = Phase::Rejected;
                }
                Err(_) => state.retry(now),
            }
        });
    }
}

fn open_stream(handle: &Rc<RefCell<Session>>, profile: &Backend, stream: Stream, generation: u64) -> Result<Active, JsValue> {
    let address = settings::endpoint(&profile.endpoint).ok_or("Invalid backend URL")?;
    let rest = address.strip_prefix("http").ok_or("Invalid backend URL")?;
    let url = format!("ws{rest}{}/{}", wire::SERVICE, stream.method());
    let socket = WebSocket::new_with_str(&url, "grpc-websockets")?;
    socket.set_binary_type(BinaryType::Arraybuffer);
    let callbacks = (|| {
        let weak = Rc::downgrade(handle);
        let open = Listener::new(&socket, "open", move |_| {
            if let Some(session) = weak.upgrade() {
                let mut session = session.borrow_mut();
                if session.generation != generation { return; }
                let Session { streams, profile, .. } = &mut *session;
                if let Some(active) = streams.iter_mut().find(|item| item.stream == stream)
                    && let Some(profile) = profile
                {
                    active.bad = active.transport.send_request(&profile.password, matches!(stream, Stream::Status | Stream::Connections)).is_err();
                }
            }
        })?;
        let weak = Rc::downgrade(handle);
        let message = Listener::new(&socket, "message", move |event| {
            if let Some(session) = weak.upgrade() {
                let mut session = session.borrow_mut();
                if session.generation != generation { return; }
                let Session { data, streams, subscribed, log_retry, network, .. } = &mut *session;
                if let Some(active) = streams.iter_mut().find(|item| item.stream == stream) {
                    let event: MessageEvent = event.unchecked_into();
                    if active.bad { return; }
                    let result = match event.data().dyn_into::<ArrayBuffer>() {
                        Ok(bytes) => active.transport.receive(bytes, |payload| {
                            let reset = !active.seen && (matches!(stream, Stream::Connections | Stream::Status) || *subscribed);
                            data.accept(stream, payload, reset)?;
                            if stream == Stream::Status {
                                if *network == Network::Offline { data.offline_update = true; }
                                network.traffic();
                            }
                            if stream == Stream::Logs { *subscribed = true; log_retry.received(); }
                            active.seen = true;
                            Ok(())
                        }),
                        Err(_) => Err(Failure::Invalid),
                    };
                    if let Err(failure) = result {
                        active.bad = true;
                        let _ = active.transport.socket.close();
                        if stream == Stream::Logs && matches!(failure, Failure::Oversize | Failure::Allocation) {
                            active.oversize = true;
                            log_retry.failed(crate::browser::monotonic_ms(), true);
                        }
                    }
                }
                drop(session);
                if stream == Stream::Logs { crate::browser::publish_logs(false); }
            }
        })?;
        Ok([open, message])
    })();
    match callbacks {
        Ok(_listeners) => Ok(Active { stream, transport: Connection::new(socket), _listeners, seen: false, bad: false, oversize: false }),
        Err(error) => { let _ = socket.close(); Err(error) }
    }
}
