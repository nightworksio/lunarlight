//! One stream over a socket `connect()` opened: bytes both ways, and TLS
//! turned on in place.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::Poll;

use js_sys::Uint8Array;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_port::{Raced, first};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Stream};
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;

use crate::js::{Part, Reader, Socket, Wait, Writer, awaited, said};

/// Why TLS does not begin where bytes are held that were not read.
const AHEAD: &str = "more was received than was read before TLS began";

/// A stream over a Worker's socket.
///
/// It is used on the thread it was made on, which in a Worker is the only
/// one, and so it is `Send`, as the port asks.
pub(crate) struct WorkersStream(SendWrapper<Open>);

/// The socket and what is held of it.
struct Open {
    socket: Socket,
    reader: Reader,
    writer: Writer,
    /// A read begun and not yet answered, kept for the next read, so a read
    /// given up on loses nothing.
    pending: Option<JsFuture>,
    /// What a chunk held beyond the buffer it was read into.
    rest: Option<Uint8Array>,
    /// The other side ended the stream.
    ended: bool,
    secured: bool,
    closed: bool,
    place: SecretText,
    /// How long TLS turned on in place may take to begin, in milliseconds.
    within: i32,
}

impl WorkersStream {
    /// The stream over `socket`, opened as `dial` says.
    pub(crate) fn new(socket: Socket, dial: &Dial, within: i32) -> Result<Self, HttpError> {
        let place = dial.place();
        let (reader, writer) = ends(&socket).map_err(|why| broken(&place, &why))?;
        Ok(Self(SendWrapper::new(Open {
            socket,
            reader,
            writer,
            pending: None,
            rest: None,
            ended: false,
            secured: dial.opens_secured(),
            closed: false,
            place,
            within,
        })))
    }
}

/// The reader and the writer of `socket`, which this stream holds alone.
fn ends(socket: &Socket) -> Result<(Reader, Writer), String> {
    let reader = socket.readable().reader();
    let writer = socket.writable().writer();
    match (reader, writer) {
        (Ok(reader), Ok(writer)) => Ok((reader, writer)),
        (Err(thrown), _) | (_, Err(thrown)) => {
            Err(said(&thrown, "it could not be read or written"))
        }
    }
}

fn broken(place: &SecretText, why: &str) -> HttpError {
    HttpError::new(UnansweredKind::Broken, place, why)
}

impl Open {
    fn failed(&self, unanswered: UnansweredKind, why: &str) -> HttpError {
        HttpError::new(unanswered, &self.place, why)
    }

    fn usable(&self) -> Result<(), HttpError> {
        if self.closed {
            Err(self.failed(UnansweredKind::Broken, "it is closed"))
        } else {
            Ok(())
        }
    }

    /// Copies what fits of `chunk` into `buffer`, keeps the rest, and
    /// answers how much it copied.
    fn hand_out(&mut self, chunk: &Uint8Array, buffer: &mut [u8]) -> usize {
        let length = chunk.length();
        let room = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let taken = length.min(room);
        // `taken` is no more than the buffer holds, so the part is there.
        let Some(into) = usize::try_from(taken)
            .ok()
            .and_then(|taken| buffer.get_mut(..taken))
        else {
            self.rest = Some(chunk.clone());
            return 0;
        };
        chunk.subarray(0, taken).copy_to(into);
        self.rest = (taken < length).then(|| chunk.subarray(taken, length));
        into.len()
    }

    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, HttpError> {
        self.usable()?;
        if buffer.is_empty() {
            return Ok(0);
        }
        if let Some(rest) = self.rest.take() {
            return Ok(self.hand_out(&rest, buffer));
        }
        loop {
            if self.ended {
                return Ok(0);
            }
            if self.pending.is_none() {
                let read = self.reader.read().map(JsFuture::from);
                let read = read.map_err(|thrown| self.thrown(&thrown))?;
                self.pending = Some(read);
            }
            let answered = poll_fn(|context| match self.pending.as_mut() {
                Some(pending) => Pin::new(pending).poll(context),
                None => Poll::Ready(Err(JsValue::UNDEFINED)),
            })
            .await;
            self.pending = None;
            let part: Part = answered
                .map_err(|thrown| self.thrown(&thrown))?
                .unchecked_into();
            match part.value() {
                _ if part.done() => self.ended = true,
                Some(chunk) if chunk.length() > 0 => return Ok(self.hand_out(&chunk, buffer)),
                // A chunk of nothing says nothing: the next is read.
                _ => {}
            }
        }
    }

    fn thrown(&self, thrown: &JsValue) -> HttpError {
        self.failed(UnansweredKind::Broken, &said(thrown, "it broke off"))
    }

    async fn write(&mut self, text: SecretText) -> Result<(), HttpError> {
        self.usable()?;
        // The only place the secrets in `text` are written out: into a
        // buffer that is wiped when it is dropped, and from there into the
        // platform's, which is wiped once the platform took it.
        let exposed = text.expose();
        let chunk = Uint8Array::from(exposed.as_bytes());
        drop(exposed);
        let written = self.writer.write(&chunk).map(JsFuture::from);
        let written = match written {
            Ok(written) => written.await,
            Err(thrown) => Err(thrown),
        };
        chunk.fill(0, 0, chunk.length());
        written.map(|_| ()).map_err(|thrown| self.thrown(&thrown))
    }

    /// Whether a read was begun and answered with bytes nobody took, which
    /// are then kept; or whether one waits that might yet be.
    fn held_ahead(&mut self) -> Option<&'static str> {
        if self.rest.is_some() {
            return Some(AHEAD);
        }
        let pending = self.pending.as_mut()?;
        let waker = std::task::Waker::noop();
        let answered = Pin::new(pending).poll(&mut std::task::Context::from_waker(waker));
        match answered {
            Poll::Ready(Ok(part)) => {
                self.pending = None;
                let part: Part = part.unchecked_into();
                match part.value() {
                    _ if part.done() => self.ended = true,
                    Some(chunk) if chunk.length() > 0 => {
                        self.rest = Some(chunk);
                        return Some(AHEAD);
                    }
                    _ => {}
                }
                None
            }
            Poll::Ready(Err(_)) => {
                self.pending = None;
                Some("it broke off before TLS began")
            }
            Poll::Pending => Some(
                "a read was still waiting as TLS began, and what it brought could not be told from what came over TLS",
            ),
        }
    }

    async fn start_tls(&mut self) -> Result<(), HttpError> {
        self.usable()?;
        if self.secured {
            return Err(self.failed(UnansweredKind::Refused, "it is secured already"));
        }
        // What the other side sent beyond what was read would be read as
        // if it came over TLS (RFC 3207 §6), so none may be held.
        if let Some(why) = self.held_ahead() {
            return Err(self.failed(UnansweredKind::Broken, why));
        }
        if self.ended {
            return Err(self.failed(UnansweredKind::Broken, "it was closed before TLS began"));
        }
        // The platform turns a socket whose streams are its own: this one
        // lets them go, and is answered with a socket of TLS in its place.
        let _ = self.reader.release();
        let _ = self.writer.release();
        match self.turned().await {
            // Secured once the platform says TLS began and not before, so
            // nothing written while it is begun, or after it failed to,
            // counts as secured. workerd agrees TLS at the first read or
            // write over it, and says it began as soon as it is asked: a
            // handshake that fails then fails that read or write, and
            // nothing goes out but over TLS.
            Ok(()) => {
                self.secured = true;
                Ok(())
            }
            // Its streams were let go, so it is of no use to anyone, and
            // one left open stays open as long as the Worker that made it.
            Err(error) => {
                drop(self.close());
                Err(error)
            }
        }
    }

    /// The socket turned to TLS in place, its streams taken anew, and TLS
    /// begun within the time it may take.
    async fn turned(&mut self) -> Result<(), HttpError> {
        let secured = self.socket.start_tls().map_err(|thrown| {
            let why = said(&thrown, "TLS could not begin");
            self.failed(UnansweredKind::Broken, &why)
        })?;
        self.socket = secured;
        let (reader, writer) = ends(&self.socket).map_err(|why| broken(&self.place, &why))?;
        self.reader = reader;
        self.writer = writer;
        match first(awaited(&self.socket.opened()), Wait::new(self.within)).await {
            Raced::One(Ok(_)) => Ok(()),
            Raced::One(Err(thrown)) => {
                let why = said(&thrown, "TLS could not be agreed");
                Err(self.failed(UnansweredKind::Broken, &why))
            }
            Raced::Other(()) => {
                Err(self.failed(UnansweredKind::TimedOut, "TLS did not begin in time"))
            }
        }
    }

    fn close(&mut self) -> Option<JsFuture> {
        if self.closed {
            return None;
        }
        self.closed = true;
        self.pending = None;
        self.rest = None;
        self.socket.close().ok().map(|closing| awaited(&closing))
    }
}

impl Stream for WorkersStream {
    fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = Result<usize, HttpError>> + Send {
        SendWrapper::new(self.0.read(buffer))
    }

    fn write(&mut self, text: SecretText) -> impl Future<Output = Result<(), HttpError>> + Send {
        SendWrapper::new(self.0.write(text))
    }

    fn start_tls(&mut self) -> impl Future<Output = Result<(), HttpError>> + Send {
        SendWrapper::new(self.0.start_tls())
    }

    fn secured(&self) -> bool {
        self.0.secured
    }

    /// The platform closes TLS and then the socket. How that went is not
    /// asked: nothing is left to do about it.
    fn close(&mut self) -> impl Future<Output = ()> + Send {
        let closing = self.0.close();
        SendWrapper::new(async move {
            if let Some(closing) = closing {
                let _ = closing.await;
            }
        })
    }
}

/// A stream dropped open is closed, so its socket does not stay open as
/// long as the Worker that made it.
impl Drop for WorkersStream {
    fn drop(&mut self) {
        drop(self.0.close());
    }
}
