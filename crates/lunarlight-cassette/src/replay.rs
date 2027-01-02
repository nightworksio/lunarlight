//! Answering from a cassette.

use std::fmt;
use std::future::{Future, poll_fn};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::Poll;

use lunarlight_http::{Headers, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_said::Message;
use lunarlight_withheld::without_credentials;

use crate::cassette::{Answered, Cassette, Exchange};
use crate::leak::listed;
use crate::marker::marked;
use crate::matching::{Matching, Sent};
use crate::messages;

/// An [`Http`] that answers from a cassette.
///
/// Each exchange answers once, and the first that matches and has not answered
/// does, so a status that is polled can change. With
/// [`in_order`](Self::in_order) only the next exchange may. A request that
/// matches none is refused, and the code under test may well carry on after
/// that. So a test ends with [`finish`](Self::finish), which fails on it, or
/// builds the replay [`strays_answered`](Self::strays_answered) where the
/// refusal is what it tests.
///
/// A request no client sends, as [`Request::unsendable`] says, is refused as
/// every client refuses it, before the cassette is asked: a header that
/// cannot be written fails in a test where it would fail in production.
#[derive(Debug)]
pub struct Replay {
    cassette: Cassette,
    matching: Matching,
    repeating: bool,
    in_order: bool,
    strays_answered: bool,
    played: Mutex<Played>,
}

#[derive(Debug, Default)]
struct Played {
    /// Which exchanges answered, by their place in the cassette.
    answered: Vec<bool>,
    unmatched: Vec<String>,
}

/// Where what was asked and what the cassette holds differ.
#[derive(Clone, PartialEq, Eq)]
pub struct ReplayError {
    unmatched: Vec<String>,
    unused: Vec<(usize, String)>,
}

impl ReplayError {
    /// Each request the cassette holds no answer to, in a line.
    #[must_use]
    pub fn unmatched(&self) -> &[String] {
        &self.unmatched
    }

    /// Each exchange nothing asked for, by its place in the cassette and in a
    /// line.
    #[must_use]
    pub fn unused(&self) -> &[(usize, String)] {
        &self.unused
    }

    /// Each request the cassette holds no answer to and then each exchange
    /// nothing asked for, as a message of its own, for a page that says them
    /// in the reader's language.
    pub fn lines(&self) -> impl Iterator<Item = Message<'_>> {
        let unmatched = self.unmatched.iter();
        let unmatched = unmatched.map(|request| messages::strayed_unmatched(request));
        let unused = self.unused.iter();
        unmatched.chain(unused.map(|(index, request)| messages::strayed_unused(request, *index)))
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "strayed"
    }
}

impl ReplayError {
    fn message(&self) -> Message<'static> {
        messages::strayed_differs(&listed(self.lines())).into_owned()
    }
}

lunarlight_said::says!(ReplayError);

/// The list as it reads, for the test that unwraps it.
impl fmt::Debug for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for ReplayError {}

impl Replay {
    /// A replay of `cassette`, strict: each exchange answers once, and each has
    /// to be asked for.
    #[must_use]
    pub fn new(cassette: Cassette) -> Self {
        Self {
            played: Mutex::new(Played {
                answered: vec![false; cassette.exchanges.len()],
                unmatched: Vec::new(),
            }),
            cassette,
            matching: Matching::default(),
            repeating: false,
            in_order: false,
            strays_answered: false,
        }
    }

    /// The replay, taking for the same what `matching` does.
    #[must_use]
    pub fn matching(mut self, matching: Matching) -> Self {
        self.matching = matching;
        self
    }

    /// The replay, not strict: the last exchange that matches answers again,
    /// and none has to be asked for. For a server that stands in for the real
    /// one, which does not know what it will be asked.
    #[must_use]
    pub const fn repeating(mut self) -> Self {
        self.repeating = true;
        self
    }

    /// The replay, holding to the order the exchanges were recorded in: a
    /// request is answered only by the first exchange that has not answered,
    /// and with [`repeating`](Self::repeating) also by the last that has. A
    /// request asked out of turn is refused as one the cassette holds no
    /// answer to, and the exchange it skipped still waits. For a flow whose
    /// order is part of what is tested.
    #[must_use]
    pub const fn in_order(mut self) -> Self {
        self.in_order = true;
        self
    }

    /// The replay, which refuses a request the cassette holds no answer to
    /// as it always does, and lets it pass at [`finish`](Self::finish): for
    /// a test of what the code does with that refusal, which looks at what
    /// came of it. An exchange that was not asked for still fails it.
    #[must_use]
    pub const fn strays_answered(mut self) -> Self {
        self.strays_answered = true;
        self
    }

    /// Whether each request was one the cassette holds, and each exchange was
    /// asked for.
    ///
    /// # Errors
    ///
    /// Each request and each exchange that was not, without their credentials.
    pub fn finish(&self) -> Result<(), ReplayError> {
        let played = self.played();
        let exchanges = self.cassette.exchanges.iter().enumerate();
        let unused: Vec<(usize, String)> = exchanges
            .zip(&played.answered)
            .filter(|(_, answered)| !**answered && !self.repeating)
            .map(|((index, exchange), _)| (index, exchange.request.shown()))
            .collect();
        let unmatched = if self.strays_answered {
            Vec::new()
        } else {
            played.unmatched.clone()
        };
        if unused.is_empty() && unmatched.is_empty() {
            return Ok(());
        }
        Err(ReplayError { unmatched, unused })
    }

    /// What was played. A test that panicked while it asked has asked.
    fn played(&self) -> MutexGuard<'_, Played> {
        self.played.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The exchange that answers `request`.
    fn answering(&self, request: &Request) -> Option<&Exchange> {
        let mut played = self.played();
        let found = if self.in_order {
            self.next(&mut played.answered, &Sent::new(request))
        } else {
            self.any(&mut played.answered, &Sent::new(request))
        };
        if found.is_none() {
            let url = marked(&request.url, false);
            let shown = format!("{} {}", request.method, without_credentials(&url));
            played.unmatched.push(shown);
        }
        found
    }

    /// The first exchange that matches and has not answered, or the last that
    /// matches when exchanges repeat. One that answered is compared again only
    /// for that, so a request costs no more the later it is asked.
    fn any(&self, answered: &mut [bool], request: &Sent<'_>) -> Option<&Exchange> {
        let matches = |exchange: &&Exchange| self.matching.same(&exchange.request, request);
        let exchanges = self.cassette.exchanges.iter();
        for (exchange, answered) in exchanges.clone().zip(answered) {
            if !*answered && matches(&exchange) {
                *answered = true;
                return Some(exchange);
            }
        }
        if !self.repeating {
            return None;
        }
        exchanges.rev().find(matches)
    }

    /// The next exchange, if it matches, or the one before it when exchanges
    /// repeat. Exchanges answer in turn, so the next is the first that has not
    /// answered.
    fn next(&self, answered: &mut [bool], request: &Sent<'_>) -> Option<&Exchange> {
        let mut before = None;
        for (exchange, answered) in self.cassette.exchanges.iter().zip(answered) {
            if *answered {
                before = Some(exchange);
                continue;
            }
            if self.matching.same(&exchange.request, request) {
                *answered = true;
                return Some(exchange);
            }
            break;
        }
        before.filter(|exchange| self.repeating && self.matching.same(&exchange.request, request))
    }

    fn answer(&self, request: &Request) -> Result<Response, HttpError> {
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let unanswered = |why, reason| Err(HttpError::new(why, &request.url, reason));
        let Some(exchange) = self.answering(request) else {
            return unanswered(
                UnansweredKind::Refused,
                "the cassette holds no answer to it",
            );
        };
        match &exchange.answer {
            Ok(response) => Ok(played_back(response).within(request.reads())),
            Err(how) => match exchange.why() {
                Some(why) => Err(HttpError::unconnecting(&request.url, why, RECORDED)),
                None => unanswered(*how, RECORDED),
            },
        }
    }
}

/// The reason of a failure that is played back.
const RECORDED: &str = "it was recorded as unanswered";

impl Http for Replay {
    /// Asks nothing of the cassette before someone waits for the answer, as no
    /// client sends before that.
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        poll_fn(move |_| Poll::Ready(self.answer(&request)))
    }
}

/// The response `recorded` holds, held to no limit until the request it
/// answers reads it within its own.
fn played_back(recorded: &Answered) -> Response {
    Response {
        status: recorded.status,
        headers: Headers::received(recorded.headers.iter().cloned()),
        body: recorded.body.bytes().map(<[u8]>::to_vec),
        most: usize::MAX,
    }
}

#[cfg(test)]
mod tests;
