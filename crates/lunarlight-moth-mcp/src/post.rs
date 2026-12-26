//! What a post comes to, in whichever revision of the protocol its client
//! speaks: one of `2026-07-28` by itself, and one before it as a request of
//! a session that keeps nothing.

use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_http::Response;
use lunarlight_mcp::http::{Entry, accepted, answered, begins, replied};
use lunarlight_mcp::{Ask, Error, Exchange, Opened, Outcome, Phase, Server, Session, Step, Ticket};

use crate::server::Listed;

/// What a post comes to, `C` being the application's context.
pub(crate) enum Post<'t, C> {
    /// It is answered at once.
    Settled(Response),
    /// It calls tools: more than one in a batch, which `2025-03-26` alone
    /// takes.
    Asking(Engine, Vec<Question<'t, C>>),
}

/// A call of a tool that a post makes.
pub(crate) struct Question<'t, C> {
    pub(crate) ticket: Ticket,
    /// The tool it calls.
    pub(crate) tool: &'t Listed<C>,
    /// Its arguments, a JSON object that meets the tool's schema.
    pub(crate) arguments: String,
    /// Whether the client asked to be told how far it has come.
    pub(crate) progress: bool,
}

/// What reads a post and writes its answer.
#[derive(Clone)]
pub(crate) enum Engine {
    /// One request of a revision with no session, and whether it was
    /// answered.
    Exchange(Box<Exchange>, bool),
    /// The requests of a post of a revision before it.
    ///
    /// The protocol lets a server give no session id, and what this server
    /// offers never changes while it runs, so a session has nothing to keep
    /// between two posts: any instance answers any of them, by the revision
    /// its header names.
    Session(Session),
}

/// The calls the question `ask`, of `ticket`, makes of `tools`: that of the
/// tool it names. Each name is listed once, and the server lists `tools`
/// alone, so it is one call.
fn calls<'t, C>(
    tools: &'t [Listed<C>],
    ticket: Ticket,
    ask: &Ask,
    progress: bool,
) -> impl Iterator<Item = Question<'t, C>> {
    tools.iter().filter_map(move |tool| match ask {
        Ask::Tool { name, arguments } if *name == tool.name => Some(Question {
            ticket,
            tool,
            arguments: arguments.clone(),
            progress,
        }),
        _ => None,
    })
}

/// The answer to a post whose message is `reply`: one that has none, as each
/// of its requests was cancelled or it made none, is accepted.
pub(crate) fn written(reply: Option<String>) -> Response {
    reply.map_or_else(accepted, |reply| answered(&reply, None))
}

impl<'t, C> Post<'t, C> {
    /// What the post of `body`, taken as `entry`, comes to for `server`,
    /// which lists `tools`.
    pub(crate) fn of(server: &Server, tools: &'t [Listed<C>], entry: &Entry, body: &str) -> Self {
        if let Some(mirrored) = entry.exchange(body, server.limits()) {
            return match Exchange::open(server, mirrored, body) {
                Opened::Reply { status, reply } => Self::Settled(replied(status, &reply)),
                Opened::Ask(exchange) => {
                    let (ask, progress) = (exchange.ask(), exchange.wants_progress());
                    let asked = calls(tools, Ticket::of(0), ask, progress).collect();
                    Self::Asking(Engine::Exchange(Box::new(exchange), false), asked)
                }
                _ => Self::Settled(accepted()),
            };
        }
        // A post that is no `initialize` is of a client that was greeted.
        let mut session = match entry {
            Entry::Post(named) if !begins(body, server.limits()) => {
                Session::resumed(named.revision(), Phase::Ready)
            }
            _ => Session::new(),
        };
        let mut reply = None;
        let mut asked: Vec<Question<'t, C>> = Vec::new();
        for step in session.receive(server, body) {
            if let Step::Ask(one) = &step {
                let progress = one.wants_progress();
                asked.extend(calls(tools, one.ticket(), one.ask(), progress));
            } else if let Step::Cancelled(ticket) = &step {
                asked.retain(|question| question.ticket != *ticket);
            } else if let Step::Reply(said) = step {
                reply = Some(said);
            }
        }
        if asked.is_empty() {
            Self::Settled(written(reply))
        } else {
            Self::Asking(Engine::Session(session), asked)
        }
    }
}

impl Engine {
    /// The message that answers the question of `ticket` with `outcome`:
    /// none where others of its batch are open.
    pub(crate) fn answer(
        &mut self,
        server: &Server,
        ticket: Ticket,
        outcome: &Outcome,
    ) -> Result<Option<String>, Error> {
        match self {
            Self::Exchange(exchange, done) => {
                let reply = exchange.answer(server, outcome)?;
                *done = true;
                Ok(Some(reply))
            }
            Self::Session(session) => session.answer(server, ticket, outcome),
        }
    }

    /// The message that says the request of `ticket` failed, by a fault that
    /// is not its client's to know: none where others of its batch are open.
    pub(crate) fn fail(&mut self, server: &Server, ticket: Ticket) -> Option<String> {
        self.answer(server, ticket, &Outcome::Failed).ok().flatten()
    }

    /// The notification that the call of `ticket` has come as far as
    /// `progress`: none where its client did not ask for it, where it is not
    /// above the last, and where the call was answered, after which the
    /// protocol takes none.
    pub(crate) fn progress(
        &mut self,
        ticket: Ticket,
        progress: f64,
        total: Option<f64>,
        message: Option<&str>,
    ) -> Option<String> {
        let told = match self {
            Self::Exchange(_, true) => return None,
            Self::Exchange(exchange, false) => exchange.progress(progress, total, message),
            Self::Session(session) => session.progress(ticket, progress, total, message),
        };
        told.ok().flatten()
    }
}

/// The engine `held` holds, which a panic elsewhere leaves as it was.
pub(crate) fn engine(held: &Mutex<Engine>) -> MutexGuard<'_, Engine> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}
