//! What a server tells a client unasked: how far a request has come, and
//! that a list changed.

use lunarlight_json::rpc::{Call, Params, Version};
use lunarlight_json::{New, number};

use super::{Held, Phase, Session, Ticket};
use crate::error::{Error, Reason};
use crate::method;
use crate::server::Server;

/// A list a server keeps, which may change while a session is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum List {
    /// The tools.
    Tools,
    /// The resources and their templates.
    Resources,
    /// The prompts.
    Prompts,
}

impl List {
    /// Every list.
    pub const ALL: [Self; 3] = [Self::Tools, Self::Resources, Self::Prompts];

    /// The list's name, in `snake_case`: the word a vector names it by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::Resources => "resources",
            Self::Prompts => "prompts",
        }
    }

    /// The notification that says the list changed.
    const fn method(self) -> &'static str {
        match self {
            Self::Tools => method::TOOLS_CHANGED,
            Self::Resources => method::RESOURCES_CHANGED,
            Self::Prompts => method::PROMPTS_CHANGED,
        }
    }
}

impl Session {
    /// The notification that `list` of `server` changed, where the client
    /// is to be told: it said it is ready, and the server said in its
    /// greeting that its lists change.
    #[must_use]
    pub fn list_changed(&self, server: &Server, list: List) -> Option<String> {
        let told = self.phase == Phase::Ready && server.changes();
        told.then(|| Call::new(Version::Two, list.method()).compact())
    }

    /// The notification that the request of `ticket` has come as far as
    /// `progress`, of `total` where that is known, with `message` said of
    /// it. None where the client did not ask to be told.
    ///
    /// # Errors
    ///
    /// [`Reason::Unasked`] where the ticket names no open question, and
    /// [`Reason::Progress`] where `progress` or `total` is no finite
    /// number, or `progress` is not above the last reported for the
    /// request, as the protocol has it rise.
    pub fn progress(
        &mut self,
        ticket: Ticket,
        progress: f64,
        total: Option<f64>,
        message: Option<&str>,
    ) -> Result<Option<String>, Error> {
        let found = self.pending.iter_mut().find(|held| held.ticket == ticket.0);
        let pending = found.ok_or_else(|| Error::new(Reason::Unasked))?;
        pending.report.come(progress, total, message)
    }
}

/// How far a request has come, as its client is told of it.
#[derive(Clone)]
pub(super) struct Report {
    /// The token the client wants it told by, where it wants to be.
    token: Option<Held>,
    /// The last progress reported, which the next is above.
    last: Option<f64>,
}

impl Report {
    /// Nothing reported yet, to be told by `token` where there is one.
    pub(super) const fn new(token: Option<Held>) -> Self {
        Self { token, last: None }
    }

    /// Whether the client wants to be told.
    pub(super) const fn is_wanted(&self) -> bool {
        self.token.is_some()
    }

    /// The notification that the request has come as far as `progress`, as
    /// [`Session::progress`] has it.
    pub(super) fn come(
        &mut self,
        progress: f64,
        total: Option<f64>,
        message: Option<&str>,
    ) -> Result<Option<String>, Error> {
        let bad = || Error::new(Reason::Progress);
        let came = number(progress).ok_or_else(bad)?;
        let of = total
            .map(|total| number(total).ok_or_else(bad))
            .transpose()?;
        if self.last.is_some_and(|last| progress <= last) {
            return Err(bad());
        }
        self.last = Some(progress);
        let Some(token) = &self.token else {
            return Ok(None);
        };
        let mut members = vec![
            ("progressToken", token.id().value()),
            ("progress", New::number(&came).map_err(|_| bad())?),
        ];
        if let Some(of) = &of {
            members.push(("total", New::number(of).map_err(|_| bad())?));
        }
        if let Some(message) = message {
            members.push(("message", New::String(message)));
        }
        let call = Call::new(Version::Two, method::PROGRESS).params(Params::Named(members));
        Ok(Some(call.compact()))
    }
}
