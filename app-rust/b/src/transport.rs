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

    pub fn send_request(&self, password: &str, timed: bool) -> Result<(), JsValue> {
        let mut headers = format!("content-type: {}\r\nx-grpc-web: 1\r\n", wire::CONTENT_TYPE);
        if !password.is_empty() {
            headers.push_str("authorization: Bearer ");
            headers.push_str(password);
            headers.push_str("\r\n");
        }
        self.socket.send_with_u8_array(headers.as_bytes())?;
        use prost::Message;
        let mut frame = vec![0; 6];
        if timed {
            let request = wire::Interval { interval: 1_000_000_000 };
            frame[2..6].copy_from_slice(&(request.encoded_len() as u32).to_be_bytes());
            request.encode_raw(&mut frame);
        }
        self.socket.send_with_u8_array(&frame)?;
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

pub async fn probe(window: &Window, endpoint: &str, password: &str, controller: AbortController) -> Result<wire::Version, String> {
    check_version(window,endpoint,Some(password),controller).await
}

pub async fn check_version(window:&Window,endpoint:&str,password:Option<&str>,controller:AbortController)->Result<wire::Version,String>{
    let canceller = controller.clone();
    let abort = Closure::once(move || canceller.abort());
    let timer = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        abort.as_ref().unchecked_ref(), 8_000,
    ).map_err(|_| "GetVersion timeout setup failed")?;
    let result = probe_inner(window, endpoint, password, &controller).await;
    window.clear_timeout_with_handle(timer);
    result
}

async fn probe_inner(
    window: &Window,
    endpoint: &str,
    password: Option<&str>,
    controller: &AbortController,
) -> Result<wire::Version, String> {
    let endpoint = settings::endpoint(endpoint).ok_or("Invalid backend URL")?;
    let url = format!("{endpoint}{}/GetVersion", wire::SERVICE);
    let body = Uint8Array::from(&wire::EMPTY_REQUEST[..]);
    let init = RequestInit::new();
    init.set_method("POST");
    if password.is_none(){init.set_credentials(web_sys::RequestCredentials::Omit)}
    let password=password.unwrap_or_default();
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
    let mut version = None;
    let failed = "GetVersion response read failed";
    loop {
        let item = JsFuture::from(input.read()).await.map_err(|_| failed)?;
        if Reflect::get(&item, &"done".into()).map_err(|_| failed)?.is_truthy() { break; }
        let chunk = Reflect::get(&item, &"value".into()).map_err(|_| failed)?.unchecked_into();
        if feed(&mut reader, &chunk, |metadata, payload| {
            if metadata {
                status = wire::status(payload).or(status);
            } else {
                version = Some(wire::Version::decode(payload).map_err(|_| Failure::Invalid)?);
            }
            Ok(true)
        }).is_err() {
            controller.abort();
            return Err("invalid GetVersion response".into());
        }
    }
    match (status, version, reader.partial()) {
        (Some(0), Some(v), false) if !v.version.trim().is_empty() => Ok(v),
        (Some(code), _, _) if code != 0 => Err(format!("GetVersion gRPC status {code}")),
        _ => Err("invalid GetVersion response".into()),
    }
}

// Start each unary call in selection order. Awaiting completion is separate, so a
// slow or failed request cannot delay the remaining targets or turn into a retry.
pub fn disconnect(window: &Window, backend: &settings::Backend, id: Option<&str>) -> Result<js_sys::Promise, JsValue> {
    use prost::Message;

    if let Some(id) = id {
        if id.is_empty() { return Err(JsValue::NULL); }
        let payload = wire::CloseConnectionRequest { id: id.into() }.encode_to_vec();
        unary(window, backend, "CloseConnection", &payload)
    } else { unary(window, backend, "CloseAllConnections", &[]) }
}

pub(crate) fn unary(window: &Window, backend: &settings::Backend, method: &str, payload: &[u8]) -> Result<js_sys::Promise, JsValue> {
    let endpoint = settings::endpoint(&backend.endpoint).ok_or(JsValue::NULL)?;
    let mut body = wire::EMPTY_REQUEST.to_vec();
    body[1..5].copy_from_slice(&(payload.len() as u32).to_be_bytes());
    body.extend_from_slice(payload);
    let controller = AbortController::new()?;
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_redirect(web_sys::RequestRedirect::Error);
    init.set_signal(Some(&controller.signal()));
    init.set_body(&Uint8Array::from(body.as_slice()));
    let req = Request::new_with_str_and_init(&format!("{endpoint}{}/{method}",wire::SERVICE), &init)?;
    req.headers().set("content-type", wire::CONTENT_TYPE)?;
    req.headers().set("x-grpc-web","1")?;
    if !backend.password.is_empty() { req.headers().set("authorization",&format!("Bearer {}",backend.password))?; }
    let abort = Closure::once(move || controller.abort());
    let timer = window.set_timeout_with_callback_and_timeout_and_arguments_0(abort.as_ref().unchecked_ref(),10_000)?;
    let response = window.fetch_with_request(&req);
    let window = window.clone();
    Ok(wasm_bindgen_futures::future_to_promise(async move {
        let result = close_result(response).await;
        window.clear_timeout_with_handle(timer);
        drop(abort);
        result
    }))
}

async fn close_result(promise: js_sys::Promise) -> Result<JsValue,JsValue> {
    let res: Response = JsFuture::from(promise).await?.dyn_into()?;
    if !res.ok() { return Err(JsValue::NULL); }
    let mut message=res.headers().get("grpc-message")?;
    let mut status = res.headers().get("grpc-status")?.map(|v| v.parse::<u16>().unwrap_or(2));
    let mut reader = Reader::default();
    let input: web_sys::ReadableStreamDefaultReader = res.body().ok_or(JsValue::NULL)?.get_reader().unchecked_into();
    loop {
        let item = JsFuture::from(input.read()).await?;
        if js_sys::Reflect::get(&item,&"done".into())?.is_truthy(){break}
        let bytes = js_sys::Reflect::get(&item,&"value".into())?.unchecked_into();
        if feed(&mut reader,&bytes,|meta,data|{
            if meta {
                status = wire::status(data).or(status);
                if let Ok(text)=std::str::from_utf8(data){
                    for line in text.lines(){
                        if let Some((key,value))=line.split_once(':') && key.eq_ignore_ascii_case("grpc-message"){
                            message=Some(value.trim().to_string());
                        }
                    }
                }
            }
            Ok(true)
        }).is_err(){let _=input.cancel();return Err(JsValue::NULL)}
    }
    if status==Some(0)&&!reader.partial(){return Ok(JsValue::TRUE)}
    if let Some(raw)=message && let Ok(text)=js_sys::decode_uri_component(&raw){return Err(text.into())}
    Err(JsValue::NULL)
}
