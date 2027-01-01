//! One WebSocket, which a Worker's `fetch` opened, or which a Worker
//! answered a request's upgrade with, and hands over whole messages of.

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::rc::Rc;

use js_sys::{Array, ArrayBuffer, JsString, Object, Reflect, Uint8Array};
use lunarlight_egress::{Policy, as_judged};
use lunarlight_http::UnansweredKind;
use lunarlight_port::{Raced, first};
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Handshake, Received, SocketError, WebSocket};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use zeroize::Zeroizing;

use crate::inbox::{Answer, Inbox};
use crate::js::{Abort, Answered, Asked, Wait, WebSocket as Socket, fetch, said};
use crate::rules::{asked, unanswered};

#[wasm_bindgen]
extern "C" {
    type MessageEvent;

    #[wasm_bindgen(method, getter)]
    fn data(this: &MessageEvent) -> JsValue;

    type CloseEvent;

    #[wasm_bindgen(method, getter)]
    fn code(this: &CloseEvent) -> u16;
}

/// The code a socket that receives what is neither text nor bytes closes
/// with: data it cannot take.
const UNREADABLE: u16 = 1003;

/// The code a socket closes with as it is dropped open: this end goes
/// away.
const GOING_AWAY: u16 = 1001;

/// The code a socket closes with when its server broke the handshake's
/// terms.
const PROTOCOL: u16 = 1002;

/// A WebSocket a Worker opened.
///
/// It is used on the thread it was made on, which in a Worker is the only
/// one, and so it is `Send`, as the port asks.
pub(crate) struct WorkersSocket(SendWrapper<Open>);

/// The socket, what it received, and what listens to it.
struct Open {
    socket: Socket,
    inbox: Rc<RefCell<Inbox>>,
    heard: Closure<dyn FnMut(MessageEvent)>,
    ended: Closure<dyn FnMut(CloseEvent)>,
    failed: Closure<dyn FnMut(JsValue)>,
    place: SecretText,
    closed: bool,
}

/// Closes `socket` with `code`, or with none where the platform takes no
/// such code from a script: it is closed all the same.
fn shut(socket: &Socket, code: u16) {
    if socket.close_with(code).is_err() {
        let _ = socket.close_bare();
    }
}

/// The socket `handshake` asks for, within `within` milliseconds.
pub(crate) async fn open(handshake: &Handshake, within: i32) -> Result<WorkersSocket, SocketError> {
    let place = &handshake.url;
    let failed = |unanswered, why: &str| SocketError::new(unanswered, place, why);
    let web = asked(handshake).map_err(|why| failed(UnansweredKind::Refused, &why))?;
    let abort = Abort::new();
    // What the host says of a request it does not take quotes the header it
    // stumbled on, which may hold a credential.
    let asking = request(handshake, &web, &abort).map_err(|_| {
        let why = "its URL or one of its headers cannot be sent";
        failed(UnansweredKind::Refused, why)
    })?;
    // `fetch` reads the URL again, by a reader of the host's: what it
    // reads as leading elsewhere than the policy judged is not opened.
    as_judged(&web, asking.url()).map_err(|why| failed(UnansweredKind::Refused, why))?;
    drop(web);
    let fetched = fetch(&asking).map(JsFuture::from);
    let fetched =
        fetched.map_err(|thrown| failed(UnansweredKind::Broken, &unquoted(&thrown, &asking)))?;
    let answered: Answered = match first(fetched, Wait::new(within)).await {
        Raced::One(Ok(answered)) => answered.unchecked_into(),
        Raced::One(Err(thrown)) => {
            return Err(failed(UnansweredKind::Broken, &unquoted(&thrown, &asking)));
        }
        Raced::Other(()) => {
            abort.abort();
            return Err(failed(UnansweredKind::TimedOut, Policy::CONNECT_PASSED));
        }
    };
    if let Some(why) = unanswered(answered.status()) {
        return Err(failed(UnansweredKind::Refused, &why));
    }
    let Some(socket) = answered.web_socket() else {
        let why = "it did not upgrade the connection to a WebSocket";
        return Err(failed(UnansweredKind::Broken, why));
    };
    // A binary message is handed over as its bytes, whatever the Worker's
    // compatibility date makes the default.
    socket.set_binary_type("arraybuffer");
    socket.accept().map_err(|thrown| {
        failed(
            UnansweredKind::Broken,
            &said(&thrown, "it could not be taken"),
        )
    })?;
    let chosen = answered.headers().get("sec-websocket-protocol");
    let chosen: Vec<&str> = chosen.as_deref().into_iter().collect();
    if let Some(why) = handshake.unchosen(&chosen) {
        shut(&socket, PROTOCOL);
        return Err(failed(UnansweredKind::Broken, why));
    }
    Ok(WorkersSocket(SendWrapper::new(Open::listening(
        socket,
        handshake.most,
        handshake.url.clone(),
    ))))
}

/// The server's end of a WebSocket a Worker answers a request's upgrade
/// with, the one of a `WebSocketPair` it keeps, taken and listened to as a
/// socket the Worker opened is: whole messages of at most `most` bytes
/// waiting in all, a close answered with its code, and nothing more
/// waiting where the client sends faster than the socket is received from
/// than that bound, past which it closes with `1009`. `place` is what its
/// errors name, the path it was opened at.
///
/// No policy holds it, as nothing is dialled: the client opened it.
///
/// # Errors
///
/// [`UnansweredKind::Broken`] where `socket` is no WebSocket the runtime
/// lets the Worker take.
pub fn accepted(
    socket: JsValue,
    most: usize,
    place: SecretText,
) -> Result<Box<dyn DynWebSocket>, SocketError> {
    let socket: Socket = socket.unchecked_into();
    socket.set_binary_type("arraybuffer");
    socket.accept().map_err(|thrown| {
        let why = said(&thrown, "it could not be taken");
        SocketError::new(UnansweredKind::Broken, &place, why)
    })?;
    let open = Open::listening(socket, most, place);
    Ok(Box::new(WorkersSocket(SendWrapper::new(open))))
}

/// What `thrown` says, without the URL as the host spells it: a secret in
/// it may be percent-encoded there, and would not be recognised as the one
/// to take out.
fn unquoted(thrown: &JsValue, asking: &Asked) -> String {
    said(thrown, "it broke off").replace(&asking.url(), "the URL")
}

/// The request that asks `web` to be upgraded, with the handshake's
/// sub-protocols and headers, which follows no redirect and is given up
/// on through `abort`.
fn request(handshake: &Handshake, web: &str, abort: &Abort) -> Result<Asked, JsValue> {
    let pair = |name: &str, value: &str| Array::of2(&name.into(), &value.into());
    let headers = Array::new();
    headers.push(&pair("upgrade", "websocket"));
    if !handshake.protocols.is_empty() {
        let offered = handshake.protocols.join(", ");
        headers.push(&pair("sec-websocket-protocol", &offered));
    }
    for (name, value) in &handshake.headers {
        headers.push(&pair(name, &value.expose()));
    }
    let with = Object::new();
    for (name, value) in [
        ("method", "GET".into()),
        ("headers", headers.into()),
        ("redirect", "manual".into()),
        ("signal", abort.signal()),
    ] {
        Reflect::set(&with, &name.into(), &value)?;
    }
    Asked::new(web, &with)
}

impl Open {
    /// `socket`, whose messages wait up to `most` bytes in all, with every
    /// message, close and failure it is told of kept for a receive; its
    /// errors name `place`.
    fn listening(socket: Socket, most: usize, place: SecretText) -> Self {
        let inbox = Rc::new(RefCell::new(Inbox::new(most)));
        let (kept, on) = (Rc::clone(&inbox), socket.clone());
        let heard = Closure::new(move |event: MessageEvent| {
            let close = arrived(&mut kept.borrow_mut(), &event.data());
            if let Some(code) = close {
                shut(&on, code);
            }
        });
        let (kept, on) = (Rc::clone(&inbox), socket.clone());
        let ended = Closure::new(move |event: CloseEvent| {
            // A close is answered with the code it carried, as RFC 6455 has
            // it; the platform may have answered it already, and then
            // refuses a second, which is nothing to anyone.
            let answer = kept.borrow_mut().closed(event.code());
            match answer {
                Answer::Close(Some(code)) => shut(&on, code),
                Answer::Close(None) => {
                    let _ = on.close_bare();
                }
                Answer::Unanswered => {}
            }
        });
        let kept = Rc::clone(&inbox);
        let failed = Closure::new(move |event: JsValue| {
            kept.borrow_mut().broke(said(&event, "it broke off"));
        });
        socket.listen("message", heard.as_ref().unchecked_ref());
        socket.listen("close", ended.as_ref().unchecked_ref());
        socket.listen("error", failed.as_ref().unchecked_ref());
        Self {
            socket,
            inbox,
            heard,
            ended,
            failed,
            place,
            closed: false,
        }
    }

    fn broken(&self, why: &str) -> SocketError {
        SocketError::new(UnansweredKind::Broken, &self.place, why)
    }

    fn usable(&self) -> Result<(), SocketError> {
        if self.closed {
            Err(self.broken("it is closed"))
        } else {
            Ok(())
        }
    }

    fn send(&self, text: &SecretText) -> Result<(), SocketError> {
        self.usable()?;
        // The only place the secrets in `text` are written out, into a
        // buffer that is wiped, and from there to the platform.
        let exposed = text.expose();
        let sent = self.socket.send_text(&exposed);
        sent.map_err(|thrown| self.broken(&said(&thrown, "it could not be sent")))
    }

    fn send_binary(&self, bytes: Vec<u8>) -> Result<(), SocketError> {
        self.usable()?;
        let bytes = Zeroizing::new(bytes);
        let chunk = Uint8Array::from(bytes.as_slice());
        let sent = self.socket.send_bytes(&chunk);
        // The platform takes a copy of what is sent as it is called, so the
        // one handed over is wiped as well.
        chunk.fill(0, 0, chunk.length());
        sent.map_err(|thrown| self.broken(&said(&thrown, "it could not be sent")))
    }

    async fn receive(&self) -> Result<Received, SocketError> {
        let received = poll_fn(|context| self.inbox.borrow_mut().receive(context)).await;
        received.map_err(|why| self.broken(&why))
    }

    fn close(&mut self, code: u16) {
        if !self.closed {
            self.closed = true;
            self.inbox.borrow_mut().over(code);
            shut(&self.socket, code);
        }
    }
}

/// `data`, a message that arrived, kept in `inbox`: measured before it is
/// copied where that can be done, and refused where it is neither text nor
/// bytes. Answers the code the socket is to close with now, where it is
/// to be.
fn arrived(inbox: &mut Inbox, data: &JsValue) -> Option<u16> {
    if let Some(text) = data.dyn_ref::<JsString>() {
        // A UTF-16 unit is one byte of UTF-8 at least, so text of more units
        // than fit is too long before it is copied.
        let units = usize::try_from(text.length()).unwrap_or(usize::MAX);
        if !inbox.fits(units) {
            return inbox.too_big();
        }
        if let Some(text) = text.as_string() {
            return inbox.text(text);
        }
    } else if let Some(bytes) = data.dyn_ref::<ArrayBuffer>() {
        let length = usize::try_from(bytes.byte_length()).unwrap_or(usize::MAX);
        if !inbox.fits(length) {
            return inbox.too_big();
        }
        return inbox.bytes(Uint8Array::new(bytes).to_vec());
    }
    inbox.broke("it received a message that is neither text nor bytes".to_owned());
    Some(UNREADABLE)
}

impl WebSocket for WorkersSocket {
    fn send(&mut self, text: SecretText) -> impl Future<Output = Result<(), SocketError>> + Send {
        let sent = self.0.send(&text);
        std::future::ready(sent)
    }

    fn send_binary(
        &mut self,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<(), SocketError>> + Send {
        let sent = self.0.send_binary(bytes);
        std::future::ready(sent)
    }

    fn receive(&mut self) -> impl Future<Output = Result<Received, SocketError>> + Send {
        SendWrapper::new(self.0.receive())
    }

    /// A Worker's socket has no pings to send: the platform keeps the
    /// connection and answers the other side's pings itself.
    fn ping(&mut self) -> impl Future<Output = Result<bool, SocketError>> + Send {
        std::future::ready(self.0.usable().map(|()| false))
    }

    fn close(&mut self, code: u16) -> impl Future<Output = ()> + Send {
        self.0.close(code);
        std::future::ready(())
    }
}

/// A socket dropped open is closed as one that goes away, and nothing more
/// it is told of reaches what listened.
impl Drop for Open {
    fn drop(&mut self) {
        self.close(GOING_AWAY);
        self.socket
            .unlisten("message", self.heard.as_ref().unchecked_ref());
        self.socket
            .unlisten("close", self.ended.as_ref().unchecked_ref());
        self.socket
            .unlisten("error", self.failed.as_ref().unchecked_ref());
    }
}
