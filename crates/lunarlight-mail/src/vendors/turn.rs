//! A message sent through a list of providers in turn: the next asked
//! where one refuses it for a reason another may not share.
//!
//! A host with an account at two providers sends through the second when
//! the first is down, limits its rate, refuses its key or cannot carry the
//! message, so that one provider's trouble is not the message's. Nothing
//! here sends: each step hands out the request to send and is handed what
//! came of it, as [`Dialogue`](crate::Dialogue) is for SMTP, so the same
//! turn runs over any client.
//!
//! ```
//! # use lunarlight_mail::vendors::{Api, Extras, InTurn, Next};
//! # fn turned(
//! #     apis: &[Api],
//! #     message: &lunarlight_mail::Message,
//! #     send: impl Fn(lunarlight_http::Request) -> Result<lunarlight_http::Response, lunarlight_http::UnansweredKind>,
//! # ) {
//! let extras = Extras::new();
//! let mut next = InTurn::new(apis, message, &extras).first();
//! let outcome = loop {
//!     next = match next {
//!         Next::Send(request, waiting) => match send(request) {
//!             Ok(response) => waiting.answered(&response),
//!             Err(how) => waiting.unanswered(how),
//!         },
//!         Next::Done(outcome) => break outcome,
//!     };
//! };
//! # let _ = outcome.sent();
//! # }
//! ```

use lunarlight_http::{Request, Response, UnansweredKind};

use super::{Api, Error, Extras, Sent};
use crate::message::Message;

/// A message, the extras sent beside it, and the providers it is sent
/// through, the first first, before any is asked.
///
/// A provider is passed over where it refuses the message for a reason
/// [`Error::elsewhere`] says another may not share: where the request it
/// would be sent cannot be written, such as one over its bounds or with
/// extras it does not take, and where its answer refuses it. A refusal of
/// a recipient, and an inline part with no HTML, end the turn, since every
/// provider refuses them alike. A request that goes unanswered after its
/// connection was made may have been taken, so it ends the turn too, unless
/// the caller would rather the message arrive twice than not at all
/// ([`risking_twice`](Self::risking_twice)).
#[derive(Debug, Clone, Copy)]
pub struct InTurn<'a> {
    apis: &'a [Api],
    message: &'a Message,
    extras: &'a Extras,
    twice: bool,
}

impl<'a> InTurn<'a> {
    /// `message` with `extras`, sent through `apis` in their order. With no
    /// API at all, the turn is over before it starts, the message unsent.
    #[must_use]
    pub const fn new(apis: &'a [Api], message: &'a Message, extras: &'a Extras) -> Self {
        Self {
            apis,
            message,
            extras,
            twice: false,
        }
    }

    /// The same, asking the next provider after a request that went
    /// unanswered once its connection was made: the message may then
    /// arrive twice, where otherwise it may not arrive at all.
    #[must_use]
    pub const fn risking_twice(mut self) -> Self {
        self.twice = true;
        self
    }

    /// The first step: the request for the first provider that can carry
    /// the message, or the end, where none can.
    #[must_use]
    pub fn first(self) -> Next<'a> {
        Progress {
            turn: self,
            refusals: Vec::new(),
        }
        .from(0)
    }
}

/// What to do next.
#[derive(Debug)]
pub enum Next<'a> {
    /// Send the request, which [`Waiting::api`] wrote, and hand what came of
    /// it to the [`Waiting`]: an Amazon SES request is signed first.
    Send(Request, Waiting<'a>),
    /// The turn is over.
    Done(Outcome),
}

/// A turn, and the refusals of the providers asked so far.
#[derive(Debug)]
struct Progress<'a> {
    turn: InTurn<'a>,
    refusals: Vec<Error>,
}

impl<'a> Progress<'a> {
    /// The request for the first provider from the one at `at` on that can
    /// carry the message, each that cannot refusing it in turn.
    fn from(mut self, at: usize) -> Next<'a> {
        let InTurn {
            apis,
            message,
            extras,
            ..
        } = self.turn;
        for (place, api) in apis.iter().enumerate().skip(at) {
            match api.request(message, extras) {
                Ok(request) => {
                    let waiting = Waiting {
                        progress: self,
                        at: place,
                        api,
                    };
                    return Next::Send(request, waiting);
                }
                Err(refused) if refused.elsewhere() => self.refusals.push(refused),
                Err(refused) => return self.unsent(refused),
            }
        }
        Next::Done(Outcome {
            sent: None,
            refusals: self.refusals,
        })
    }

    /// The end, the message unsent, `refused` the last refusal.
    fn unsent(mut self, refused: Error) -> Next<'a> {
        self.refusals.push(refused);
        Next::Done(Outcome {
            sent: None,
            refusals: self.refusals,
        })
    }
}

/// A turn waiting for the answer to the request it handed out.
#[derive(Debug)]
pub struct Waiting<'a> {
    progress: Progress<'a>,
    at: usize,
    api: &'a Api,
}

impl<'a> Waiting<'a> {
    /// The API the request is for: its provider, and its base, whose region
    /// an Amazon SES request is signed for.
    #[must_use]
    pub const fn api(&self) -> &'a Api {
        self.api
    }

    /// The refusals of the providers asked before this one, in turn.
    #[must_use]
    pub fn refusals(&self) -> &[Error] {
        &self.progress.refusals
    }

    /// The next step, the request having been answered with `response`:
    /// the end where the provider took the message or refused it for a
    /// reason every provider shares, and otherwise the request for the next
    /// provider that can carry it.
    #[must_use]
    pub fn answered(self, response: &Response) -> Next<'a> {
        match self.api.read(response) {
            Ok(sent) => Next::Done(Outcome {
                sent: Some(sent),
                refusals: self.progress.refusals,
            }),
            Err(refused) => self.refused(refused),
        }
    }

    /// The next step, the request having gone unanswered as `how` says: the
    /// request for the next provider that can carry the message, unless the
    /// request may have been taken and the turn does not risk the message
    /// twice.
    #[must_use]
    pub fn unanswered(self, how: UnansweredKind) -> Next<'a> {
        let refused = Error::unanswered_as(self.api.provider(), how);
        if refused.perhaps_taken() && !self.progress.turn.twice {
            return self.progress.unsent(refused);
        }
        self.refused(refused)
    }

    /// The next step after the provider refused as `refused` says.
    fn refused(self, refused: Error) -> Next<'a> {
        let Self {
            mut progress, at, ..
        } = self;
        if !refused.elsewhere() {
            return progress.unsent(refused);
        }
        progress.refusals.push(refused);
        progress.from(at.saturating_add(1))
    }
}

/// What came of a turn: the message sent, and the refusals of the
/// providers asked before the one that took it; or every refusal, in turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    sent: Option<Sent>,
    refusals: Vec<Error>,
}

impl Outcome {
    /// The message as the provider that took it names it, where one did.
    #[must_use]
    pub const fn sent(&self) -> Option<&Sent> {
        self.sent.as_ref()
    }

    /// Why each provider asked before, or in place of, the one that took
    /// the message did not, in the order they were asked: the last is why
    /// the turn ended, where none took it.
    #[must_use]
    pub fn refusals(&self) -> &[Error] {
        &self.refusals
    }

    /// Whether the message may have arrived though no provider said it took
    /// it: a request went unanswered after its connection was made.
    #[must_use]
    pub fn perhaps_sent(&self) -> bool {
        self.sent.is_none() && self.refusals.iter().any(Error::perhaps_taken)
    }
}

#[cfg(test)]
mod tests;
