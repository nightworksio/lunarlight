//! The connections a Durable Object holds: the WebSocket ones, held
//! through the runtime's hibernation API, and streams of events, held open
//! for what is said in their room.

use std::cell::RefCell;
use std::error::Error;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, SystemTime};

use http::request::Parts;
use js_sys::{Date, Object as Dictionary, Promise, Uint8Array};
use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_moth::{Publisher, Refusal, Wiring};
use lunarlight_moth_fetch_handler::instant;
use lunarlight_store_durable_object::DurableObject;
use lunarlight_store_js::message;
use lunarlight_withheld::Quoted;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use worker::web_sys::WebSocket;
use worker::worker_sys::{DurableObjectState, DurableObjectStorage};

use crate::pure::alarm::{Unset, set_for};

/// What a handler of a connection does, which the object waits for before
/// it takes the connection's next event.
pub type Handled<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

/// What an application does with the connections its Durable Object holds:
/// which requests open one, and what it does with what a socket says.
///
/// Each method is handed the [`Object`] that holds the connection, which
/// finds the sockets and the publishers of the streams of a tag, so that
/// what one client says reaches the others.
pub trait Connections: 'static {
    /// What the request `head`, sent on to the object, opens: a WebSocket,
    /// a stream, or neither, when the application answers it as it answers
    /// any request.
    fn opening(&self, head: &Parts) -> Opened;

    /// What [`Connections::admits`] reads of a request that something else
    /// puts beside it, as the extractor of the same says it: a session is
    /// `<Session as Extract<()>>::wiring()`. Nothing, unless the application
    /// says.
    ///
    /// An application that lacks it does not start, and only what is said
    /// here is found of a request that opens a socket.
    fn wiring(&self) -> Wiring {
        Wiring::nothing()
    }

    /// Whether the request whose head it is handed may open the
    /// connection that [`Connections::opening`] says it opens, a socket or
    /// a stream alike, once the application's guards and admissions let it
    /// past. Who opened it is beside it in its extensions, as the bearer
    /// token or the session [`Connections::wiring`] names was found to say.
    ///
    /// A connection open to anyone answers `Ok`, which the application says
    /// itself, so none is open to anyone by being forgotten. It is asked of
    /// every connection the object holds, so a room a socket may not open is
    /// not read over its stream either.
    ///
    /// # Errors
    ///
    /// The refusal the request is answered with in the connection's place,
    /// through the application's pipeline, as a refusal of a route's is.
    fn admits(&self, head: &Parts) -> Result<(), Refusal>;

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
    /// The stream of events the application's route answers, as a route of
    /// `App::events` answers one wherever it runs, held open by the object
    /// and found again by `tags` until its client goes or the object lets
    /// go of it: a publisher [`Object::streams`] hands writes to it as the
    /// handler's own does. A route that answers no stream is answered as
    /// it says, and nothing is held.
    Stream {
        /// What the stream is found by.
        tags: Vec<String>,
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
    streams: RefCell<Vec<Kept>>,
    /// The servings of a bot's and an app's session the object holds, which
    /// an object let go of and made again holds none of.
    #[cfg(feature = "gateway")]
    lives: crate::pure::gateway::Lives,
}

/// A stream of events the object holds open: the publisher it keeps of
/// it, and the tags it is found by.
struct Kept {
    tags: Vec<String>,
    publisher: Publisher,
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
            #[cfg(feature = "gateway")]
            lives: crate::pure::gateway::Lives::default(),
        }
    }

    /// The servings of a bot's and an app's session the object holds.
    #[cfg(feature = "gateway")]
    pub(crate) const fn lives(&self) -> &crate::pure::gateway::Lives {
        &self.lives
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

    /// A publisher of each stream the object holds that has `tag` and
    /// whose client has not gone, which publishes to it as any stream's
    /// publisher does; the streams whose client went are let go of.
    #[must_use]
    pub fn streams(&self, tag: &str) -> Vec<Publisher> {
        let mut streams = self.streams.borrow_mut();
        streams.retain(|kept| !kept.publisher.is_gone());
        streams
            .iter()
            .filter(|kept| kept.tags.iter().any(|one| one == tag))
            .map(|kept| kept.publisher.clone())
            .collect()
    }

    /// Lets go of each stream the object holds that has `tag`: each ends
    /// once what was published to it is written and every other publisher
    /// of it is dropped.
    pub fn let_go(&self, tag: &str) {
        self.streams
            .borrow_mut()
            .retain(|kept| !kept.tags.iter().any(|one| one == tag));
    }

    /// Holds the stream `publisher` publishes to, found by `tags`.
    pub(crate) fn hold(&self, tags: Vec<String>, publisher: Publisher) {
        self.streams.borrow_mut().push(Kept { tags, publisher });
    }

    /// Sets the object's alarm for `at`, and moves the one it has: an object
    /// has one. It fires at that instant or later, and a millisecond from now
    /// where the instant is past, and its work is what
    /// [`Worker::alarm`](crate::Worker::alarm) names.
    ///
    /// For an instant counted from now there is
    /// [`wake_after`](Self::wake_after): `SystemTime::now` panics in a Worker.
    ///
    /// It is kept with the object's storage, so it fires in an object that was
    /// let go of since.
    ///
    /// # Errors
    ///
    /// [`Unset`] where the storage did not keep it, or the instant is past the
    /// last there is.
    pub async fn wake_at(&self, at: SystemTime) -> Result<(), Unset> {
        let at = set_for(at, now()).ok_or(Unset::Untimed)?;
        let at = Date::new(&JsValue::from(at));
        let setting = self.storage()?.set_alarm(at, Dictionary::new());
        done(setting).await.map(drop)
    }

    /// Sets the object's alarm for `wait` from now, as
    /// [`wake_at`](Self::wake_at) does for an instant.
    ///
    /// # Errors
    ///
    /// As [`wake_at`](Self::wake_at).
    pub async fn wake_after(&self, wait: Duration) -> Result<(), Unset> {
        let at = now().checked_add(wait).ok_or(Unset::Untimed)?;
        self.wake_at(at).await
    }

    /// Sets the object's alarm for `wait` from now, unless it is set for
    /// sooner: what work that comes round sets its next by, where the one
    /// alarm an object has is other work's too. [`wake_after`](Self::wake_after)
    /// would put that off.
    ///
    /// # Errors
    ///
    /// As [`wake_at`](Self::wake_at), and where the storage did not say when
    /// it is set for.
    pub async fn wake_within(&self, wait: Duration) -> Result<(), Unset> {
        let at = now().checked_add(wait).ok_or(Unset::Untimed)?;
        match self.wakes_at().await? {
            Some(set) if set <= at => Ok(()),
            _ => self.wake_at(at).await,
        }
    }

    /// The instant the object's alarm is set for, or none where it has none:
    /// as while its work is done, until that sets the next.
    ///
    /// # Errors
    ///
    /// [`Unset`] where the storage did not say.
    pub async fn wakes_at(&self) -> Result<Option<SystemTime>, Unset> {
        let at = done(self.storage()?.get_alarm(Dictionary::new())).await?;
        Ok(at.as_f64().and_then(instant))
    }

    /// Clears the object's alarm, so that it does not fire. One it does not
    /// have is cleared as well.
    ///
    /// # Errors
    ///
    /// [`Unset`] where the storage did not clear it.
    pub async fn wake_never(&self) -> Result<(), Unset> {
        done(self.storage()?.delete_alarm(Dictionary::new()))
            .await
            .map(drop)
    }

    /// The object's storage, which keeps its alarm.
    fn storage(&self) -> Result<DurableObjectStorage, Unset> {
        self.reached().map_err(Unset::Storage)
    }

    /// The object's storage, or what the runtime said where it cannot be
    /// reached, every credential in its words withheld: for the parts of
    /// the object that keep something other than its alarm, which say why
    /// in words of their own.
    pub(crate) fn reached(&self) -> Result<DurableObjectStorage, Quoted> {
        self.state.storage().map_err(|thrown| withheld(&thrown))
    }

    /// The object's own SQLite database, where its storage can be reached.
    #[must_use]
    pub fn sql(&self) -> Option<DurableObject> {
        let storage = self.state.storage().ok()?;
        Some(DurableObject::new(storage.into()))
    }
}

/// What the storage answered `asked` of the alarm, a promise of it or what
/// was thrown.
async fn done(asked: Result<Promise, JsValue>) -> Result<JsValue, Unset> {
    answered(asked).await.map_err(Unset::Storage)
}

/// What the storage answered `asked`, a promise of it, or the words of
/// what was thrown, every credential in them withheld.
pub(crate) async fn answered(asked: Result<Promise, JsValue>) -> Result<JsValue, Quoted> {
    let promise = asked.map_err(|thrown| withheld(&thrown))?;
    JsFuture::from(promise)
        .await
        .map_err(|thrown| withheld(&thrown))
}

/// What the storage threw, its credentials withheld.
fn withheld(thrown: &JsValue) -> Quoted {
    Quoted::new(message(thrown))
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

/// Why a socket took nothing, as the runtime said, with every
/// credential in its words withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsent(Quoted);

impl Unsent {
    /// What the runtime threw.
    fn of(thrown: &JsValue) -> Self {
        Self(Quoted::new(message(thrown)))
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

/// Now, by the clock of the runtime: a Worker has no other.
fn now() -> SystemTime {
    let now = u64::try_from(SystemClock.now().as_millisecond()).unwrap_or(0);
    let now = SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(now));
    now.unwrap_or(SystemTime::UNIX_EPOCH)
}
