//! The connections a Durable Object holds: the WebSocket ones, held
//! through the runtime's hibernation API, and streams a response is
//! written to over time.

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use http::HeaderMap;
use http::request::Parts;
use js_sys::Uint8Array;
use lunarlight_secret::withheld::Quoted;
use lunarlight_store_durable_object::DurableObject;
use lunarlight_store_js::message;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use worker::web_sys::{WebSocket, WritableStreamDefaultWriter};
use worker::worker_sys::DurableObjectState;

/// What a handler of a connection does, which the object waits for before
/// it takes the connection's next event.
pub type Handled<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

/// What an application does with the connections its Durable Object holds:
/// which requests open one, and what it does with what a socket says.
///
/// Each method is handed the [`Object`] that holds the connection, which
/// finds the sockets and the streams of a tag, so that what one client
/// says reaches the others.
pub trait Connections: 'static {
    /// What the request `head`, sent on to the object, opens: a WebSocket,
    /// a stream, or neither, when the application answers it as it answers
    /// any request.
    fn opening(&self, head: &Parts) -> Opened;

    /// What is done with `said`, which `socket` sent.
    fn said<'a>(&'a self, object: &'a Object, socket: Socket, said: Said) -> Handled<'a>;

    /// What is done once `socket` is closed, by its client with `code` and
    /// `reason`, or broken off, with `1006` and no reason: nothing, unless
    /// the application says.
    fn closed<'a>(
        &'a self,
        object: &'a Object,
        socket: Socket,
        code: u16,
        reason: &'a str,
    ) -> Handled<'a> {
        let _ = (object, socket, code, reason);
        Box::pin(async {})
    }
}

/// What a request sent on to the object opens.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Opened {
    /// A WebSocket the object holds, found again by `tags`. A request that
    /// asks for no upgrade to one is answered `426`.
    Socket {
        /// What the socket is found by, as a room's name.
        tags: Vec<String>,
    },
    /// A stream answered `200` with `headers`, and written to over time,
    /// found again by `tags`, until its client goes.
    Stream {
        /// What the stream is found by.
        tags: Vec<String>,
        /// The headers it is answered with, as its type.
        headers: HeaderMap,
    },
    /// Nothing: the application answers the request.
    Answer,
}

/// What a socket sent.
#[derive(Clone, PartialEq, Eq)]
pub enum Said {
    /// A text frame.
    Text(String),
    /// A binary frame.
    Bytes(Vec<u8>),
}

/// The frame's kind and length alone: it is the client's, and may hold a
/// credential.
impl fmt::Debug for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Self::Bytes(bytes) => write!(f, "Bytes({} bytes)", bytes.len()),
        }
    }
}

impl Said {
    /// What the runtime handed over: a text, or the bytes of anything else.
    pub(crate) fn of(said: &JsValue) -> Self {
        said.as_string()
            .map_or_else(|| Self::Bytes(Uint8Array::new(said).to_vec()), Self::Text)
    }
}

/// The Durable Object that holds an application's connections: its
/// sockets, which the runtime keeps through the object's hibernation, and
/// its streams, which keep it awake while one is open.
pub struct Object {
    state: DurableObjectState,
    streams: RefCell<Vec<Stream>>,
}

impl fmt::Debug for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Object")
            .field("streams", &self.streams.borrow().len())
            .finish_non_exhaustive()
    }
}

impl Object {
    /// The object of `state`, holding no stream yet.
    pub(crate) fn new(state: DurableObjectState) -> Self {
        Self {
            state,
            streams: RefCell::new(Vec::new()),
        }
    }

    /// The runtime's state of the object, which accepts a socket.
    pub(crate) const fn state(&self) -> &DurableObjectState {
        &self.state
    }

    /// Each socket the object holds that has `tag`.
    #[must_use]
    pub fn sockets(&self, tag: &str) -> Vec<Socket> {
        let sockets = self.state.get_websockets_with_tag(tag).unwrap_or_default();
        sockets
            .into_iter()
            .map(|socket| self.socket(socket))
            .collect()
    }

    /// `socket`, with the tags the object accepted it with.
    pub(crate) fn socket(&self, socket: WebSocket) -> Socket {
        let tags = self.state.get_tags(&socket).unwrap_or_default();
        Socket { socket, tags }
    }

    /// Each stream the object holds that has `tag` and whose client has
    /// not gone; the streams whose client went are let go of.
    #[must_use]
    pub fn streams(&self, tag: &str) -> Vec<Stream> {
        let mut streams = self.streams.borrow_mut();
        streams.retain(|stream| !stream.gone.get());
        streams
            .iter()
            .filter(|stream| stream.tags.iter().any(|one| one == tag))
            .cloned()
            .collect()
    }

    /// Holds `stream`.
    pub(crate) fn hold(&self, stream: Stream) {
        self.streams.borrow_mut().push(stream);
    }

    /// The object's own SQLite database, where its storage can be reached.
    #[must_use]
    pub fn sql(&self) -> Option<DurableObject> {
        let storage = self.state.storage().ok()?;
        Some(DurableObject::new(storage.into()))
    }
}

/// A WebSocket the object holds.
#[derive(Clone)]
pub struct Socket {
    socket: WebSocket,
    tags: Vec<String>,
}

impl fmt::Debug for Socket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Socket")
            .field("tags", &self.tags)
            .finish_non_exhaustive()
    }
}

impl Socket {
    /// The tags it was accepted with.
    #[must_use]
    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// Sends `text` as a text frame.
    ///
    /// # Errors
    ///
    /// [`Unsent`] where the socket took nothing, as one that is closing.
    pub fn send_text(&self, text: &str) -> Result<(), Unsent> {
        self.socket
            .send_with_str(text)
            .map_err(|thrown| Unsent::of(&thrown))
    }

    /// Sends `bytes` as a binary frame.
    ///
    /// # Errors
    ///
    /// [`Unsent`] where the socket took nothing, as one that is closing.
    pub fn send_bytes(&self, bytes: &[u8]) -> Result<(), Unsent> {
        self.socket
            .send_with_js_u8_array(&Uint8Array::from(bytes))
            .map_err(|thrown| Unsent::of(&thrown))
    }

    /// Closes it with `code` and `reason`.
    ///
    /// # Errors
    ///
    /// [`Unsent`] where it was closed already, or the code is one no
    /// endpoint sends.
    pub fn close(&self, code: u16, reason: &str) -> Result<(), Unsent> {
        self.socket
            .close_with_code_and_reason(code, reason)
            .map_err(|thrown| Unsent::of(&thrown))
    }
}

/// A stream a response is written to over time.
#[derive(Clone)]
pub struct Stream {
    writer: WritableStreamDefaultWriter,
    tags: Rc<[String]>,
    gone: Rc<Cell<bool>>,
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("tags", &self.tags)
            .field("gone", &self.gone.get())
            .finish_non_exhaustive()
    }
}

impl Stream {
    /// A stream written through `writer`, found by `tags`.
    pub(crate) fn new(writer: WritableStreamDefaultWriter, tags: Vec<String>) -> Self {
        Self {
            writer,
            tags: tags.into(),
            gone: Rc::default(),
        }
    }

    /// The tags it was opened with.
    #[must_use]
    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// Writes `bytes` to it, and waits until the stream took them.
    ///
    /// # Errors
    ///
    /// [`Unsent`] where its client went, after which the object lets go of
    /// it.
    pub async fn write(&self, bytes: &[u8]) -> Result<(), Unsent> {
        if self.gone.get() {
            return Err(Unsent::gone());
        }
        let written = self.writer.write_with_chunk(&Uint8Array::from(bytes));
        JsFuture::from(written).await.map(drop).map_err(|thrown| {
            self.gone.set(true);
            Unsent::of(&thrown)
        })
    }

    /// Ends it, and lets go of it.
    ///
    /// # Errors
    ///
    /// [`Unsent`] where its client went first.
    pub async fn close(&self) -> Result<(), Unsent> {
        if self.gone.replace(true) {
            return Err(Unsent::gone());
        }
        JsFuture::from(self.writer.close())
            .await
            .map(drop)
            .map_err(|thrown| Unsent::of(&thrown))
    }
}

/// Why a connection took nothing, as the runtime said, with every
/// credential in its words withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsent(Quoted);

impl Unsent {
    /// What the runtime threw.
    fn of(thrown: &JsValue) -> Self {
        Self(Quoted::new(message(thrown)))
    }

    /// A stream whose client went before.
    fn gone() -> Self {
        Self(Quoted::new("its client went"))
    }

    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unsent"
    }
}

impl fmt::Display for Unsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the connection took nothing: {}", self.0)
    }
}

impl Error for Unsent {}
