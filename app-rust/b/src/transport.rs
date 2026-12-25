use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, Request, RequestInit, Response, WebSocket, Window};

use crate::{settings, wire, envelope::{Reader, Failure}};

pub struct Connection {
    pub socket: WebSocket,
    pub terminal: Option<u16>,
    headers_seen: bool,
    buffer: Reader,
}

impl Connection {
    pub fn new(socket: WebSocket) -> Self {
        Self {
            socket, terminal: None,
            headers_seen: false,
            buffer: Reader::default(),
        }
    }

    pub fn send_request(&self, password: &str) -> Result<(), JsValue> {
        let mut headers = format!("content-type: {}\r\nx-grpc-web: 1\r\n", wire::CONTENT_TYPE);
        if !password.is_empty() {
            headers.push_str("authorization: Bearer ");
            headers.push_str(password);
            headers.push_str("\r\n");
        }
        self.socket.send_with_u8_array(headers.as_bytes())?;
        // The first zero is the websocket client-side data marker. The next five bytes
        // are the gRPC-Web envelope for an empty subscription request.
        self.socket.send_with_u8_array(&[0; 6])?;
        self.socket.send_with_u8_array(&[1])
    }

    pub fn receive(&mut self, bytes: ArrayBuffer, mut on_message: impl FnMut(&[u8]) -> Result<(), JsValue>) -> Result<(), Failure> {
        if self.terminal.is_some() { return Ok(()); }
        feed(&mut self.buffer, &Uint8Array::new(&bytes), |metadata, payload| {
            if metadata {
                self.terminal = wire::status(payload).or(self.headers_seen.then_some(2));
                self.headers_seen = true;
            } else {
                on_message(payload).map_err(|_| Failure::Invalid)?;
            }
            Ok(self.terminal.is_none())
        })
    }
}

fn feed(reader: &mut Reader, bytes: &Uint8Array, deliver: impl FnMut(bool, &[u8]) -> Result<bool, Failure>) -> Result<(), Failure> {
    reader.feed(bytes.length() as usize, |start, dst| {
        bytes.subarray(start as u32, (start + dst.len()) as u32).copy_to(dst);
    }, deliver)
}

pub async fn probe(window: &Window, endpoint: &str, password: &str, controller: AbortController) -> Result<(), String> {
    let canceller = controller.clone();
    let abort = Closure::once(move || canceller.abort());
    let timer = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        abort.as_ref().unchecked_ref(), 10_000,
    ).map_err(|_| "GetVersion timeout setup failed")?;
    let result = probe_inner(window, endpoint, password, &controller).await;
    window.clear_timeout_with_handle(timer);
    result
}

async fn probe_inner(
    window: &Window,
    endpoint: &str,
    password: &str,
    controller: &AbortController,
) -> Result<(), String> {
    let endpoint = settings::endpoint(endpoint).ok_or("Invalid backend URL")?;
    let url = format!("{endpoint}{}/GetVersion", wire::SERVICE);
    let body = Uint8Array::from(&wire::EMPTY_REQUEST[..]);
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_body(&body);
    init.set_signal(Some(&controller.signal()));
    init.set_redirect(web_sys::RequestRedirect::Error);
    let request = Request::new_with_str_and_init(&url, &init).map_err(|_| "GetVersion request setup failed")?;
    let headers = request.headers();
    for (key, value) in [("content-type", wire::CONTENT_TYPE), ("x-grpc-web", "1")] {
        headers.set(key, value).map_err(|_| "GetVersion header setup failed")?;
    }
    if !password.is_empty() {
        headers.set("authorization", &format!("Bearer {password}"))
            .map_err(|_| "GetVersion authorization header setup failed")?;
    }
    let response: Response = JsFuture::from(window.fetch_with_request(&request)).await
        .map_err(|_| "GetVersion request failed or timed out")?.unchecked_into();
    if !response.ok() {
        return Err(format!("GetVersion HTTP status {}", response.status()));
    }
    let header_status = response.headers().get("grpc-status").ok().flatten()
        .map(|value| value.parse().unwrap_or(2));
    use prost::Message;
    use js_sys::Reflect;
    let input: web_sys::ReadableStreamDefaultReader = response.body().ok_or("Missing response")?.get_reader().unchecked_into();
    let mut reader = Reader::default();
    let mut status = header_status;
    let mut valid = false;
    let failed = "GetVersion response read failed";
    loop {
        let item = JsFuture::from(input.read()).await.map_err(|_| failed)?;
        if Reflect::get(&item, &"done".into()).map_err(|_| failed)?.is_truthy() { break; }
        let chunk = Reflect::get(&item, &"value".into()).map_err(|_| failed)?.unchecked_into();
        if feed(&mut reader, &chunk, |metadata, payload| {
            if metadata {
                status = wire::status(payload).or(status);
            } else {
                valid = !wire::Version::decode(payload).map_err(|_| Failure::Invalid)?.version.trim().is_empty();
            }
            Ok(true)
        }).is_err() {
            controller.abort();
            return Err(failed.into());
        }
    }
    match (status, valid, reader.partial()) {
        (Some(0), true, false) => Ok(()),
        (Some(code), _, _) if code != 0 => Err(format!("GetVersion gRPC status {code}")),
        _ => Err("invalid GetVersion response".into()),
    }
}
