//! How far a tool has come, told to its client as the tool runs.

use std::fmt;
use std::sync::{Arc, Mutex, Weak};

use lunarlight_mcp::Ticket;
use lunarlight_moth::{Extract, Incoming, Need, Publisher, Refusal, Wiring};
use lunarlight_sse::Frame;

use crate::post::{Engine, engine};

/// What a tool tells its client how far it has come through: an argument
/// of a tool of a server mounted with
/// [`Mounted::mcp_streamed`](crate::Mounted::mcp_streamed).
///
/// An application whose tool takes one and whose server is mounted
/// otherwise does not start: such a server answers with JSON, which has no
/// room for anything but the answer.
///
/// A client that asks for no progress is told none, and the tool runs the
/// same.
#[derive(Clone)]
pub struct Progress(Option<Telling>);

/// The call told of, and the stream it is told on.
#[derive(Clone)]
struct Telling {
    engine: Arc<Mutex<Engine>>,
    ticket: Ticket,
    /// The stream, which the call holds open and this does not: a clone kept
    /// past the call holds no connection.
    publisher: Weak<Publisher>,
}

/// Whether its client is told.
impl fmt::Debug for Progress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Progress")
            .field("told", &self.0.is_some())
            .finish()
    }
}

impl Progress {
    /// Progress nobody asked for.
    pub(crate) const fn untold() -> Self {
        Self(None)
    }

    /// The progress of the call `ticket` that `engine` reads, told on the
    /// stream of `publisher`.
    pub(crate) fn told(
        engine: &Arc<Mutex<Engine>>,
        ticket: Ticket,
        publisher: &Arc<Publisher>,
    ) -> Self {
        Self(Some(Telling {
            engine: Arc::clone(engine),
            ticket,
            publisher: Arc::downgrade(publisher),
        }))
    }

    /// Tells the client that the tool has come as far as `progress`, of
    /// `total` where that is known, with `message` for a person to read.
    ///
    /// It never waits. What is not above the last told is passed over, as
    /// the protocol has it rise, and so is one a client reads too slowly to
    /// be sent: the next says more.
    pub fn come(&self, progress: f64, total: Option<f64>, message: Option<&str>) {
        let Some(telling) = &self.0 else {
            return;
        };
        let said = engine(&telling.engine).progress(telling.ticket, progress, total, message);
        if let (Some(said), Some(publisher)) = (said, telling.publisher.upgrade()) {
            publisher.try_send(&Frame::message(&said)).ok();
        }
    }

    /// What gives a tool its progress.
    fn need() -> Need {
        Need::given::<Self>("a tool's progress to tell", "`Mounted::mcp_streamed`")
    }
}

impl<C> Extract<C> for Progress {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        incoming.given(Self::need)
    }
}
