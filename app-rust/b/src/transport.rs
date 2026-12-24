use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, Request, RequestInit, Response, WebSocket, Window};

use crate::{settings, wire::{self, Frame}};

pub struct Connection {
    pub socket: WebSocket,
    pub terminal: Option<u16>,
    headers_seen: bool,
    buffer: Vec<u8>,
}

impl Connection {
    pub fn new(socket: WebSocket) -> Self {
        Self {
            socket, terminal: None,
            headers_seen: false,
            buffer: Vec::new(),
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

    pub fn receive(&mut self, bytes: ArrayBuffer, mut on_message: impl FnMut(&[u8]) -> Result<(), JsValue>) -> Result<(), JsValue> {
        if self.terminal.is_some() {
            return Ok(());
        }
        let bytes = Uint8Array::new(&bytes);
        let existing = self.buffer.len();
        self.buffer.resize(existing + bytes.length() as usize, 0);
        bytes.copy_to(&mut self.buffer[existing..]);
        let mut offset = 0;
        while let Some((part, size)) = wire::frame(&self.buffer[offset..]).map_err(JsError::new)? {
            offset += size;
            match part {
                Frame::Message(payload) => on_message(payload)?,
                Frame::Metadata(payload) => {
                    let status = wire::status(payload);
                    if let Some(code) = status.or(self.headers_seen.then_some(2)) {
                        self.terminal = Some(code);
                        break;
                    }
                    self.headers_seen = true;
                }
            }
        }
        self.buffer.drain(..offset);
        Ok(())
    }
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
    let promise = response.array_buffer().map_err(|_| "GetVersion response read failed")?;
    let bytes: ArrayBuffer = JsFuture::from(promise).await.map_err(|_| "GetVersion response read failed")?
        .unchecked_into();
    wire::version_response(&Uint8Array::new(&bytes).to_vec(), header_status)
}
