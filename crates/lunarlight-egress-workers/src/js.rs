//! The JavaScript a connection is made with: a Worker's sockets, the
//! WebSocket its `fetch` opens, and its timers.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use js_sys::{Function, Promise, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    /// A socket `connect()` opened.
    pub(crate) type Socket;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn opened(this: &Socket) -> JsValue;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn readable(this: &Socket) -> Readable;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn writable(this: &Socket) -> Writable;

    #[wasm_bindgen(method, catch, js_name = startTls)]
    pub(crate) fn start_tls(this: &Socket) -> Result<Socket, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn close(this: &Socket) -> Result<JsValue, JsValue>;

    pub(crate) type Readable;

    #[wasm_bindgen(method, catch, js_name = getReader)]
    pub(crate) fn reader(this: &Readable) -> Result<Reader, JsValue>;

    pub(crate) type Reader;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn read(this: &Reader) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = releaseLock)]
    pub(crate) fn release(this: &Reader) -> Result<(), JsValue>;

    /// What a read answered.
    pub(crate) type Part;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn done(this: &Part) -> bool;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn value(this: &Part) -> Option<Uint8Array>;

    pub(crate) type Writable;

    #[wasm_bindgen(method, catch, js_name = getWriter)]
    pub(crate) fn writer(this: &Writable) -> Result<Writer, JsValue>;

    pub(crate) type Writer;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn write(this: &Writer, chunk: &Uint8Array) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = releaseLock)]
    pub(crate) fn release(this: &Writer) -> Result<(), JsValue>;

    #[wasm_bindgen(js_name = AbortController)]
    pub(crate) type Abort;

    #[wasm_bindgen(constructor, js_class = "AbortController")]
    pub(crate) fn new() -> Abort;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn signal(this: &Abort) -> JsValue;

    #[wasm_bindgen(method)]
    pub(crate) fn abort(this: &Abort);

    #[wasm_bindgen(js_name = Request)]
    pub(crate) type Asked;

    #[wasm_bindgen(constructor, js_class = "Request", catch)]
    pub(crate) fn new(url: &str, with: &JsValue) -> Result<Asked, JsValue>;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn url(this: &Asked) -> String;

    #[wasm_bindgen(catch, js_name = fetch)]
    pub(crate) fn fetch(asked: &Asked) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_name = Response)]
    pub(crate) type Answered;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn status(this: &Answered) -> u16;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn headers(this: &Answered) -> Headers;

    #[wasm_bindgen(method, getter, js_name = webSocket)]
    pub(crate) fn web_socket(this: &Answered) -> Option<WebSocket>;

    pub(crate) type Headers;

    #[wasm_bindgen(method)]
    pub(crate) fn get(this: &Headers, name: &str) -> Option<String>;

    /// The socket a Worker's `fetch` hands over, accepted before it is used.
    #[derive(Clone)]
    pub(crate) type WebSocket;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn accept(this: &WebSocket) -> Result<(), JsValue>;

    /// How a binary message is handed over: as a `Blob` by the standard,
    /// and so by a Worker from its compatibility date 2026-03-17 on, whose
    /// bytes are only read by waiting for them; as an `ArrayBuffer` where
    /// it is `"arraybuffer"`.
    #[wasm_bindgen(method, setter = binaryType)]
    pub(crate) fn set_binary_type(this: &WebSocket, kind: &str);

    #[wasm_bindgen(method, catch, js_name = send)]
    pub(crate) fn send_text(this: &WebSocket, text: &str) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch, js_name = send)]
    pub(crate) fn send_bytes(this: &WebSocket, bytes: &Uint8Array) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch, js_name = close)]
    pub(crate) fn close_with(this: &WebSocket, code: u16) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch, js_name = close)]
    pub(crate) fn close_bare(this: &WebSocket) -> Result<(), JsValue>;

    #[wasm_bindgen(method, js_name = addEventListener)]
    pub(crate) fn listen(this: &WebSocket, kind: &str, listener: &Function);

    #[wasm_bindgen(method, js_name = removeEventListener)]
    pub(crate) fn unlisten(this: &WebSocket, kind: &str, listener: &Function);

    #[wasm_bindgen(js_name = setTimeout)]
    fn set_timeout(handler: &Function, milliseconds: i32) -> JsValue;

    #[wasm_bindgen(js_name = clearTimeout)]
    fn clear_timeout(id: &JsValue);
}

/// What `thrown` says of itself, or `otherwise` where it says nothing:
/// the platform throws errors, and the odd value that is none.
pub(crate) fn said(thrown: &JsValue, otherwise: &str) -> String {
    Reflect::get(thrown, &"message".into())
        .ok()
        .and_then(|message| message.as_string())
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| otherwise.to_owned())
}

/// `value` as the promise it is, or one that is already done with it, as
/// `await` takes either.
pub(crate) fn awaited(value: &JsValue) -> JsFuture {
    JsFuture::from(Promise::resolve(value))
}

/// A wait of `milliseconds`, done when they have passed. Its timer is
/// cleared when it is dropped, so a race it lost leaves nothing to go off.
pub(crate) struct Wait {
    timer: JsValue,
    done: JsFuture,
}

impl Wait {
    pub(crate) fn new(milliseconds: i32) -> Self {
        let mut timer = JsValue::UNDEFINED;
        let promise = Promise::new(&mut |done, _| {
            timer = set_timeout(&done, milliseconds);
        });
        Self {
            timer,
            done: JsFuture::from(promise),
        }
    }
}

impl Future for Wait {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        Pin::new(&mut self.done).poll(context).map(|_| ())
    }
}

impl Drop for Wait {
    fn drop(&mut self) {
        clear_timeout(&self.timer);
    }
}
