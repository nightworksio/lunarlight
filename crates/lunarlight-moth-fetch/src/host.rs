//! What an application is served with over Fetch, and what a host reads of
//! it.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_clock::SystemClock;
use lunarlight_moth::handover::TrustedHeaders;
use lunarlight_moth::{App, Hold, StartError, Unheld, Wake};
use lunarlight_rand::SystemRandom;

use lunarlight_moth_fetch_handler::{Answering, runs};

/// What a host keeps to of the requests it hands over, which the JavaScript
/// that serves them reads before it hands one over: Node times a request and
/// holds a connection by these, and any runtime may cap a body by them.
///
/// Each is in the units JavaScript counts in where it reaches it: bytes, a
/// number of connections, and milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct HostLimits {
    /// The most bytes of a body the application reads, where its body
    /// limit is on: a host that reads one byte more, or none of a body whose
    /// `Content-Length` announces more, hands the request over for the
    /// application to refuse, `413`.
    pub body: Option<usize>,
    /// How many connections are served at a time: 512 unless it is set, for
    /// a process that may have 1,024 files open.
    pub connections: u32,
    /// How long a request's head, and then its body, may take to arrive:
    /// thirty seconds unless it is set, as a native process gives each. The
    /// application's default limit of a mebibyte asks for 35 kilobytes a
    /// second; one that raises its body limit raises this with it.
    pub read: Duration,
    /// How long a connection is held at most, a stream of events among them:
    /// five minutes unless it is set, as long as `StreamBounds::usual` gives
    /// a body that goes by in pieces and a native process holds a
    /// connection, so that no client holds one for ever.
    pub held: Duration,
}

/// How many connections are served at a time where nothing says otherwise.
const CONNECTIONS: u32 = 512;

/// How long a request has to arrive where nothing says otherwise.
const READ: Duration = Duration::from_secs(30);

/// How long a connection is held where nothing says otherwise.
const HELD: Duration = Duration::from_secs(300);

/// An application as a host over Fetch serves it: the application, the
/// limits the JavaScript in front of it keeps to, and the headers whose word
/// on a request's client it takes.
///
/// The function a crate hands `serve!` builds one, with the ports handed in.
pub struct Fetch<C, K: Hold = Unheld> {
    app: App<C, K>,
    connections: u32,
    read: Duration,
    held: Duration,
    trusted: TrustedHeaders,
}

impl<C, K: Hold> fmt::Debug for Fetch<C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fetch")
            .field("connections", &self.connections)
            .field("read", &self.read)
            .field("held", &self.held)
            .field("trusted", &self.trusted)
            .finish_non_exhaustive()
    }
}

impl<C: Send + Sync + 'static, K: Hold> Fetch<C, K> {
    /// `app`, served with each request's id drawn from the runtime's random
    /// bytes, its log timed by the runtime's clock, the limits
    /// [`HostLimits`] names unless they are set, and no header's word on a
    /// client taken.
    #[must_use]
    pub fn new(app: App<C, K>) -> Self {
        Self {
            app: app.random(SystemRandom).clock(SystemClock),
            connections: CONNECTIONS,
            read: READ,
            held: HELD,
            trusted: TrustedHeaders::none(),
        }
    }

    /// The same, `connections` served at a time.
    #[must_use]
    pub const fn connections(mut self, connections: u32) -> Self {
        self.connections = connections;
        self
    }

    /// The same, a request's head and then its body each given `read` to
    /// arrive.
    #[must_use]
    pub const fn read(mut self, read: Duration) -> Self {
        self.read = read;
        self
    }

    /// The same, a connection held `held` at most.
    #[must_use]
    pub const fn held(mut self, held: Duration) -> Self {
        self.held = held;
        self
    }

    /// The same, the word of the headers `trusted` names taken on who sent a
    /// request: on a Worker, `CF-Connecting-IP`, which Cloudflare's edge
    /// writes over whatever the client sent. Anywhere else the runtime says
    /// who connected, and the JavaScript hands that in with the request.
    #[must_use]
    pub fn trusting(mut self, trusted: TrustedHeaders) -> Self {
        self.trusted = trusted;
        self
    }

    /// The limits it keeps to.
    #[must_use]
    pub fn limits(&self) -> HostLimits {
        HostLimits {
            body: self.app.most_body(),
            connections: self.connections,
            read: self.read,
            held: self.held,
        }
    }

    /// The same, started: its start steps run, for a runtime that packs
    /// nothing it sends.
    ///
    /// # Errors
    ///
    /// The [`StartError`] of a start step that failed, or of a part of the
    /// application this host does not run.
    pub async fn start(self) -> Result<Host, StartError> {
        self.started(false, |_| {}).await
    }

    /// The same, started, packing nothing where the runtime `packs`, and `noted`
    /// once it is: what has the module's panics pass through its rules.
    pub(crate) async fn started(
        self,
        packs: bool,
        noted: impl FnOnce(&App<C, K>),
    ) -> Result<Host, StartError> {
        let limits = self.limits();
        let app = self.app.start(runs(packs)).await?;
        noted(&app);
        let left = Arc::new(Mutex::new(Vec::new()));
        let keeps = Arc::clone(&left);
        app.waking_left(move |wake| {
            let mut keeps = keeps.lock().unwrap_or_else(PoisonError::into_inner);
            keeps.push(wake);
            Box::pin(std::future::ready(()))
        });
        Ok(Host {
            app: Box::new(app),
            left,
            limits,
            trusted: self.trusted,
        })
    }
}

/// A started application, as a host over Fetch keeps it.
pub struct Host {
    pub(crate) app: Box<dyn Answering>,
    /// The jobs the work its handlers left wakes, which no event took yet.
    left: Arc<Mutex<Vec<Wake>>>,
    pub(crate) limits: HostLimits,
    pub(crate) trusted: TrustedHeaders,
}

/// What it keeps to, how many jobs left work woke and no event took yet, and
/// nothing of the application.
impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let left = self.left.lock().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("Host")
            .field("left", &left.len())
            .field("limits", &self.limits)
            .field("trusted", &self.trusted)
            .finish_non_exhaustive()
    }
}

impl Host {
    /// The application it serves.
    #[must_use]
    pub fn app(&self) -> &dyn Answering {
        self.app.as_ref()
    }

    /// The limits it keeps to.
    #[must_use]
    pub const fn limits(&self) -> HostLimits {
        self.limits
    }

    /// Takes the jobs the work its handlers left wakes, as the work is done: for
    /// the event that did it to have each run.
    #[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
    pub(crate) fn woken(&self) -> Vec<Wake> {
        std::mem::take(&mut *self.left.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod tests;
