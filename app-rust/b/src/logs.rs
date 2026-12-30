use crate::{wire::Log, log_settings::Options};
use js_sys::{Array, Date, Function, JsString, Reflect, RegExp};
use std::{borrow::Cow, collections::VecDeque};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Blob, BlobPropertyBag, Document, HtmlElement, Url};

pub const LEVELS: [&str; 7] = ["panic","fatal","error","warning","info","debug","trace"];

pub struct Row {
    pub seq: u64,
    pub level: &'static str,
    pub time: String,
    pub body: Cow<'static,str>,
    masked: bool,
}

pub fn regex(text: &str, flags: &str) -> Option<RegExp> {
    let ctor: Function = Reflect::get(&js_sys::global(), &"RegExp".into()).ok()?.dyn_into().ok()?;
    Reflect::construct(&ctor, &Array::of2(&text.into(), &flags.into())).ok()?.dyn_into().ok()
}

pub fn words(text: &str, flags: &str) -> Vec<RegExp> {
    JsString::from(text).trim().split_by_pattern(&RegExp::new(r"\s+", "")).iter()
        .filter_map(|s| s.as_string()).filter(|s| !s.is_empty())
        .map(|s| regex(&s, flags)).collect::<Option<Vec<_>>>().unwrap_or_default()
}

impl Row {
    pub fn matches(&self, filter: &[RegExp]) -> bool {
        filter.iter().all(|re| re.test(&self.body) || re.test(&self.time) || re.test(self.level))
    }
}

struct Tail {
    id: i32,
    _callback: Closure<dyn FnMut()>,
}

impl Drop for Tail {
    fn drop(&mut self) {
        if let Some(window) = web_sys::window() { window.clear_timeout_with_handle(self.id); }
    }
}

#[derive(Default)]
pub struct Logs {
    pub cfg: Options,
    pub sequence: u64,
    pub generation: u64,
    pub received: u64,
    pub revision: u64,
    pub paused: bool,
    pub search: String,
    pub selected: String,
    redactor: crate::redaction::Redactor,
    pending: VecDeque<Row>,
    pub retained: VecDeque<Row>,
    labels: Vec<(RegExp, String)>,
    tail: Option<Tail>,
    deadline: f64,
    scheduled: bool,
}

impl Logs {
    pub fn remember<'a>(&mut self, passwords: impl IntoIterator<Item=&'a str>) {
        let mut changed = false;
        for password in passwords { changed |= self.redactor.remember(password); }
        if !changed { return; }
        // Previously published text cannot be unmasked. Invalidate every derived
        // type and mounted node, including queued rows awaiting the next flush.
        for row in self.pending.iter_mut().chain(&mut self.retained) {
            self.redactor.apply(&mut row.body,&mut row.masked);
        }
        self.selected.clear();
        self.generation += 1;
        self.revision += 1;
    }

    pub fn configure(&mut self, cfg: Options, id: &str) {
        self.labels = cfg.labels.iter().flatten().filter_map(|rule| {
            if rule.key.starts_with('/') || rule.scope.as_ref().is_some_and(|s| !s.iter().any(|v| v == id)) {
                return None;
            }
            let mut key = rule.key.clone();
            if key.contains(':') { key.push(']'); }
            Some((regex(&format!("{key}:"), "ig")?, format!("{key} ({}) :", rule.label)))
        }).collect();
        self.cfg = cfg;
        self.revision += 1;
    }

    pub fn clear(&mut self) {
        self.pending.clear();
        self.retained.clear();
        self.tail = None;
        self.deadline = 0.;
        self.scheduled = false;
        self.revision += 1;
    }

    pub fn start(&mut self) {
        self.clear();
        self.generation += 1;
        self.sequence = 0;
        self.received = 0;
    }

    // A single frame is one transaction. All fallible work precedes reset,
    // sequence assignment and publication, including JS label replacement.
    pub fn accept(&mut self, batch: Log, reconnect: bool) -> Result<(), JsValue> {
        // Paused snapshots survive replay, including an empty reset frame.
        let reset = !self.paused && (reconnect || batch.reset);
        let received = batch.messages.len();
        let threshold = self.cfg.threshold();
        let mut sequence = self.sequence;
        let date = Date::new_0();
        let time = format!("{:02}:{:02}:{:02}",date.get_hours(), date.get_minutes(), date.get_seconds());
        let no_space = |_| JsValue::from_str("Insufficient log buffer space");
        let mut admitted = Vec::new();
        let mut scheduled = false;
        let replace = if self.labels.is_empty() || self.paused { None } else {
            let string = Reflect::get(&js_sys::global(), &"String".into())?;
            let prototype = Reflect::get(&string, &"prototype".into())?;
            Some(Reflect::get(&prototype, &"replace".into())?.dyn_into::<Function>()?)
        };
        for message in batch.messages {
            if !threshold.is_some_and(|limit| message.level <= limit) { continue; }
            sequence = (sequence + 1).min((1 << 53) - 1);
            scheduled = true;
            if self.paused { continue; }
            let mut body = Cow::Owned(crate::terminal::clean(message.message));
            let mut masked = false;
            self.redactor.apply(&mut body,&mut masked);
            if let Some(replace) = &replace && matches!(body,Cow::Owned(_)) {
                let mut text = JsValue::from_str(&body);
                for (re, label) in &self.labels {
                    text = replace.call2(&text, re, &JsValue::from_str(label))?;
                }
                body = Cow::Owned(text.as_string().ok_or("Invalid label replacement")?);
                self.redactor.apply(&mut body,&mut masked);
            }
            admitted.try_reserve(1).map_err(no_space)?;
            admitted.push(Row {
                seq: sequence, time: time.clone(), body, masked,
                level: LEVELS.get(message.level as usize).copied().unwrap_or("info"),
            });
        }
        self.pending.try_reserve(admitted.len()).map_err(no_space)?;
        let pending = if reset { 0 } else { self.pending.len() };
        let required = pending.checked_add(admitted.len()).ok_or("Log count overflow")?;
        self.retained.try_reserve(required).map_err(no_space)?;

        if reset { self.clear(); }
        self.received = self.received.saturating_add(received as u64);
        self.sequence = sequence;
        self.scheduled |= scheduled;
        for row in admitted { self.pending.push_front(row); }
        self.flush(false);
        Ok(())
    }

    pub fn arm(&mut self) {
        if self.paused || !self.scheduled || self.tail.is_some() { return; }
        let Some(window) = web_sys::window() else { return; };
        let delay = (self.deadline - crate::browser::monotonic_ms()).ceil().max(1.) as i32;
        let callback = Closure::new(|| crate::browser::publish_logs(true));
        if let Ok(id) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            callback.as_ref().unchecked_ref(), delay,
        ) {
            self.tail = Some(Tail { id, _callback: callback });
        }
    }

    pub fn on_timeout(&mut self) {
        self.tail = None;
        self.flush(false);
    }

    pub fn flush(&mut self, force: bool) {
        let now = crate::browser::monotonic_ms();
        if self.paused || (!force && (!self.scheduled || now < self.deadline)) { return; }
        self.scheduled = false;
        self.tail = None;
        self.deadline = if force { 0. } else { now + 500. };
        let n = self.cfg.limit.unwrap_or(1000.).trunc();
        let total = self.pending.len() + self.retained.len();
        let keep = if n < 0. { total.saturating_sub((-n) as usize) } else { n as usize };
        self.pending.truncate(keep);
        self.retained.truncate(keep.saturating_sub(self.pending.len()));
        while let Some(row) = self.pending.pop_back() { self.retained.push_front(row); }
        self.revision += 1;
    }

    pub fn export(&self, doc: &Document) -> Result<(), JsValue> {
        use std::fmt::Write;
        let parts = Array::new();
        let mut buf = String::new();
        for (i, row) in self.retained.iter().enumerate() {
            if i != 0 { buf.push('\n'); }
            write!(buf, "{:<5}\t{}\t{:<7}\t{}", row.seq, row.time, row.level, row.body).unwrap();
            if buf.len() >= 32768 { parts.push(&buf.as_str().into()); buf.clear(); }
        }
        if !buf.is_empty() { parts.push(&buf.into()); }
        let opts = BlobPropertyBag::new();
        opts.set_type("text/plain");
        let blob = Blob::new_with_str_sequence_and_options(&parts, &opts)?;
        let a = doc.create_element("a")?.dyn_into::<HtmlElement>()?;
        let d = Date::new_0();
        a.set_attribute("download", &format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}.log",
            d.get_full_year(), d.get_month()+1, d.get_date(), d.get_hours(), d.get_minutes(), d.get_seconds()))?;
        let href = Url::create_object_url_with_blob(&blob)?;
        a.set_attribute("href", &href)?;
        a.click();
        Url::revoke_object_url(&href)
    }
}
