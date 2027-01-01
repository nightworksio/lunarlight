//! Connections held to the policy, as requests are.
//!
//! A connection to an address inside the network is the same risk as a
//! request to one: a mail server's host taken from a form is a way to scan
//! the network one port at a time. So a dial and a WebSocket's handshake
//! pass the checks a request passes, in the same order: the list of hosts
//! before anything is looked up, then the name, looked up once and refused
//! where any address it stands for is internal, and the addresses that
//! passed written onto the dial for the adapter to connect to and nothing
//! else, none of them one of the host's own. Before all of that, the secrets
//! either carries are held to the hosts they are bound to. Every connection
//! handed out
//! writes no secret before it is secured, unless what opened it allowed
//! cleartext.
//!
//! The lookup and the opening are held to the policy's `connect` once,
//! together, on the resolver's timer: an adapter holds its own opening to
//! `connect` as well, which a lookup that took most of it would otherwise
//! begin afresh.

use std::pin::pin;

use lunarlight_clock::{Timeout, Timer};
use lunarlight_http::{HttpError, Method, Request, UnansweredKind, UnconnectedKind};
use lunarlight_port::{Raced, first};
use lunarlight_secret::SecretText;
use lunarlight_socket::{
    Dial, Dialer, DynStream, DynWebSocket, Guarded, Handshake, NotASocket, WebSockets,
};

use super::Egress;
use crate::outward::{self, Inward, Names};
use crate::policy::{Outward, Policy, SpecialUse};
use crate::resolver::Resolver;

impl<C, R: Resolver> Egress<C, R> {
    /// `dial`, as the policy lets it be made, or why it may not be: held to
    /// the addresses its host was checked against, where the policy checks
    /// names.
    ///
    /// Every dial passes here. It is public for an application that judges
    /// a place before it keeps it, as a mail server's host given in a form,
    /// by the rule the dial will be held to.
    ///
    /// A secret the dial is [`writing`](Dial::writing) is held to its hosts
    /// before anything else is asked, so a host that makes the connection
    /// itself has nothing of a binding left to ask.
    ///
    /// # Errors
    ///
    /// Where the policy does not let it be made, as [`Inward`] says.
    pub async fn dialing(&self, mut dial: Dial) -> Result<Dial, Inward> {
        if let Some(refusal) = dial.misdirects() {
            return Err(Inward::Misdirected(refusal));
        }
        // Before anything is looked up: a host that is not listed is not
        // asked about.
        if let Some(hosts) = &self.policy.hosts {
            hosts.admit_host(dial.host())?;
        }
        let held = dial.addresses.take();
        let host = dial.host();
        let names = self.policy.names();
        dial.addresses = match self.policy.outward {
            // Where names go unchecked the host is judged as it is written,
            // and a dial held to addresses is judged by them.
            Outward::NamesUnchecked if held.is_none() => {
                outward::as_written(host, names.one_label)?;
                None
            }
            Outward::NamesUnchecked => {
                let special_use = SpecialUse::Refused;
                let names = Names {
                    special_use,
                    ..names
                };
                Some(outward::held_to(&self.resolver, host, held, names).await?)
            }
            Outward::Only => Some(outward::held_to(&self.resolver, host, held, names).await?),
            Outward::InternalAllowed => held,
        };
        // Wherever else it may lead, it does not lead back here.
        outward::elsewhere(&self.policy, dial.host(), dial.addresses.as_deref())?;
        Ok(dial)
    }
}

impl<D: Dialer, R: Resolver + Timer> Dialer for Egress<D, R> {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, HttpError> {
        let place = dial.place();
        let dialing = pin!(async {
            let dial = self
                .dialing(dial)
                .await
                .map_err(|why| unsent(&place, why))?;
            let stream = self.client.dial(dial.clone()).await?;
            Ok(Box::new(Guarded::stream(stream, &dial)) as Box<dyn DynStream>)
        });
        let dialed = self.in_time(dialing).await;
        dialed.unwrap_or_else(|| Err(unopened(&place)))
    }
}

impl<C, R: Timer> Egress<C, R> {
    /// What `work` came to within the policy's `connect`, on the resolver's
    /// timer, or nothing where the time passed first.
    pub(super) async fn in_time<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        self.within(self.policy.connect, work).await
    }

    /// What `work` came to within `time`, on the resolver's timer, or nothing
    /// where the time passed first. The work is asked first, so work that is
    /// done as the time passes is taken, and is dropped where it is not done.
    ///
    /// Work that may be large is handed over pinned, and goes with its
    /// caller: each call it is passed through holds what it is handed, so a
    /// future handed over itself is held once more for each.
    pub(super) async fn within<T>(
        &self,
        time: Timeout,
        work: impl Future<Output = T>,
    ) -> Option<T> {
        match first(work, self.resolver.sleep(time.get())).await {
            Raced::One(done) => Some(done),
            Raced::Other(()) => None,
        }
    }
}

/// That a connection to `place` did not open within the policy's `connect`,
/// so nothing of what it was for left.
pub(super) fn unopened(place: &SecretText) -> HttpError {
    HttpError::unconnecting(place, UnconnectedKind::TimedOut, Policy::CONNECT_PASSED)
}

/// That nothing was sent to `place`, for the reason `why`: a misdirected
/// secret's refusal is kept for the caller that asks the error for it.
pub(super) fn unsent(place: &SecretText, why: Inward) -> HttpError {
    match why {
        Inward::Misdirected(refusal) => HttpError::misdirecting(place, refusal),
        why => HttpError::new(why.unanswered(), place, why),
    }
}

impl<C, R: Resolver> Egress<C, R> {
    /// `handshake`, as the policy lets it be sent, or why it may not be:
    /// held to the addresses its host was checked against, where the policy
    /// checks names.
    ///
    /// Its URL is read as every adapter reads it, `socket`'s
    /// `Handshake::place`, and refused where no socket is opened to it;
    /// then the web URL it shares a host and a port with is judged as a
    /// request to it is, and spelled back. A message is read no further
    /// than the policy reads a body, whatever the handshake asks. A socket
    /// that is not secured sends no secret in its handshake, unless the
    /// handshake allows cleartext. Every handshake passes here; it is public as
    /// [`dialing`](Self::dialing) is.
    ///
    /// A secret of its URL or of a header is held to the hosts it is bound to
    /// before anything is looked up, whatever the handshake allows, so a host
    /// that opens the socket itself need not ask
    /// [`unsendable`](Handshake::unsendable) for that. A socket is not led
    /// elsewhere, so no redirect is judged after it.
    ///
    /// # Errors
    ///
    /// Where the policy does not let it be sent, as [`Inward`] says.
    pub async fn opening(&self, handshake: Handshake) -> Result<Handshake, Inward> {
        let url = handshake.web().map_err(unplaced)?;
        let request = Request {
            headers: handshake.headers.clone(),
            addresses: handshake.addresses.clone(),
            ..Request::new(Method::Get, url)
        };
        let judged = self.judged(request.within(self.policy.reads())).await?;
        // The policy spells a URL with a web scheme, so it reads back. A
        // message is read no further than a body is.
        let handshake = Handshake {
            addresses: judged.addresses,
            most: handshake.most.min(self.policy.reads()),
            ..handshake
        }
        .at_web(&judged.url)
        .map_err(unplaced)?;
        if handshake.exposes_secret() {
            return Err(Inward::Cleartext);
        }
        Ok(handshake)
    }
}

/// Why a handshake is refused whose URL no socket is opened to: one that
/// names a user is refused as a request's URL is, and any other names no
/// host a socket reaches.
const fn unplaced(why: NotASocket) -> Inward {
    match why {
        NotASocket::User => Inward::Addressed,
        _ => Inward::Nameless,
    }
}

impl<W: WebSockets, R: Resolver + Timer> WebSockets for Egress<W, R> {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        let url = handshake.url.clone();
        let opening = pin!(async {
            let handshake = self
                .opening(handshake)
                .await
                .map_err(|why| unsent(&url, why))?;
            let socket = self.client.open(handshake.clone()).await?;
            Ok(Box::new(Guarded::socket(socket, &handshake)) as Box<dyn DynWebSocket>)
        });
        let opened = self.in_time(opening).await;
        // The handshake may have been sent and never answered, which is not
        // told apart here from a connection that never opened.
        opened.unwrap_or_else(|| {
            let passed = Policy::CONNECT_PASSED;
            Err(HttpError::new(UnansweredKind::TimedOut, &url, passed))
        })
    }
}
