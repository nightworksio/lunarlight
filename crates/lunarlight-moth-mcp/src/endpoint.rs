//! The route a server is mounted at: a post held to where the server
//! listens and to the application's guard, read as the protocol has it, and
//! answered by the tools it calls.

use std::marker::PhantomData;
use std::sync::{Arc, Mutex};

use http::header::ORIGIN;
use lunarlight_http::local::Listening;
use lunarlight_http::{Headers, Method, Response};
use lunarlight_mcp::http::Gate;
use lunarlight_mcp::{Content, Outcome, Server, Ticket, ToolResult};
use lunarlight_moth::{
    Answer, Answered, Answering, EventStream, Events, Extract, Handler, Incoming, Logger,
    MOST_WAITING, Publisher, Refusal, Unsent, Wiring, exception, field,
};
use lunarlight_port::Boxed;
use lunarlight_sse::Frame;

use crate::call::Reached;
use crate::gives::ToolError;
use crate::post::{Engine, Post, Question, engine, written};
use crate::progress::Progress;
use crate::server::{Listed, Mcp};

/// What a client reads of a tool that failed, where the application does
/// not say what.
const FAILED: &str = "The tool failed.";

/// What the log says where the protocol, or an event, does not take what a
/// tool gave.
const UNANSWERED: &str = "what a tool gave could not be answered with";

/// What answers a post, once the guard `G` lets it past.
pub(crate) struct Endpoint<C, G> {
    server: Arc<Server>,
    tools: Vec<Listed<C>>,
    listening: Listening,
    origins: Vec<String>,
    /// Whether the route may answer with a stream of events.
    streams: bool,
    guard: PhantomData<fn() -> G>,
}

impl<C, G> Endpoint<C, G> {
    /// What answers a post to `mcp`, and what its tools are wired to.
    pub(crate) fn of(mcp: Mcp<C>) -> (Self, Wiring) {
        let Mcp {
            server,
            tools,
            wiring,
            listening,
            origins,
        } = mcp;
        let endpoint = Self {
            server: Arc::new(server),
            tools,
            listening,
            origins,
            streams: false,
            guard: PhantomData,
        };
        (endpoint, wiring)
    }

    /// The same, which answers with a stream where a client asks to be told
    /// of a tool's progress.
    pub(crate) const fn streaming(mut self) -> Self {
        self.streams = true;
        self
    }

    /// Whether a request with `headers` was sent to where the server
    /// listens, from no page, from one of its own or from one of an origin
    /// it was given.
    fn here(&self, headers: &Headers) -> Result<(), Refusal> {
        if self.listening.admits_host(headers).is_err() {
            return Err(Refusal::Misdirected);
        }
        let mut origins = headers.all("origin");
        let given = match (origins.next(), origins.next()) {
            (Some(origin), None) => {
                let origin = origin.expose();
                self.origins
                    .iter()
                    .any(|given| given.as_str() == origin.as_str())
            }
            _ => false,
        };
        if given || self.listening.admits_origin(headers).is_ok() {
            Ok(())
        } else {
            Err(Refusal::CrossOrigin)
        }
    }
}

/// A tool that runs, by its name, for the call `ticket` names, and what it
/// gives.
struct Running {
    ticket: Ticket,
    name: String,
    given: Boxed<'static, Result<ToolResult, ToolError>>,
}

/// The tools a post calls, each called once the one before it is done.
struct Run {
    server: Arc<Server>,
    engine: Arc<Mutex<Engine>>,
    /// What read the post, as it was before any call was answered.
    unanswered: Engine,
    logger: Logger,
    tickets: Vec<Ticket>,
    calls: Vec<Running>,
}

impl Run {
    /// The messages that answer the post, once each tool is done: one, that
    /// of its request or of its batch.
    async fn done(&mut self) -> Vec<String> {
        let mut replies = Vec::new();
        for call in std::mem::take(&mut self.calls) {
            let logger = self.logger.with([field("gen_ai.tool.name", call.name)]);
            let given = call.given.await;
            let outcome = outcome(&logger, given);
            let mut engine = engine(&self.engine);
            let said = match engine.answer(&self.server, call.ticket, &outcome) {
                Ok(said) => said,
                Err(error) => {
                    logger.with([exception(&error)]).error(UNANSWERED);
                    engine.fail(&self.server, call.ticket)
                }
            };
            replies.extend(said);
        }
        replies
    }

    /// Tells `publisher` the reply, once each tool is done, or, where no
    /// event takes it, that each request of the post failed.
    async fn told(mut self, publisher: Arc<Publisher>) {
        for reply in self.done().await {
            let sent = publisher.send(&Frame::message(&reply)).await;
            if let Err(unsent @ Unsent::TooLong { .. }) = sent {
                self.logger.with([exception(&unsent)]).error(UNANSWERED);
                for failed in self.failed() {
                    publisher.send(&Frame::message(&failed)).await.ok();
                }
            }
        }
    }

    /// The messages that say each request of the post failed.
    fn failed(&self) -> Vec<String> {
        let mut engine = self.unanswered.clone();
        let tickets = self.tickets.iter();
        tickets
            .filter_map(|ticket| engine.fail(&self.server, *ticket))
            .collect()
    }
}

/// What a tool that gave `given` is answered as. A failure whose words are
/// not the client's goes to `logger`, whose redactor each line passes.
fn outcome(logger: &Logger, given: Result<ToolResult, ToolError>) -> Outcome {
    let error = match given {
        Ok(result) => return Outcome::Tool(result),
        Err(error) => error,
    };
    if let Some(error) = error.error() {
        logger.with([exception(error)]).error("a tool failed");
    }
    let text = error.text().unwrap_or(FAILED);
    Outcome::Tool(ToolResult::new(vec![Content::text(text)]).failed())
}

/// `response` as Moth answers with one.
fn sent(response: Response) -> Answered {
    let response = response.expose_http();
    response.map_err(|_| Refusal::Unwritten).answer()
}

impl<C, G> Endpoint<C, G>
where
    C: Send + Sync + 'static,
    G: Extract<C>,
{
    /// The answer to `incoming`, or what it is refused with before a tool
    /// runs.
    fn answering(&self, incoming: Incoming, context: &Arc<C>) -> Result<Answering, Answered> {
        let headers = Headers::from(incoming.headers());
        self.here(&headers).map_err(Answer::answer)?;
        G::extract(&incoming, context).map_err(Answer::answer)?;
        // The origin was held to where the server listens, so the gate, which
        // knows none, is not asked of it.
        let mut past = incoming.headers().clone();
        past.remove(ORIGIN);
        let gate = Gate::new().stateless();
        let entry = gate
            .judge(Method::Post, &Headers::from(&past))
            .map_err(|error| sent(gate.refused(&error)))?;
        let body = std::str::from_utf8(incoming.body()).map_err(|_| Refusal::Text.answer())?;
        let (engine, asked) = match Post::of(&self.server, &self.tools, &entry, body) {
            Post::Settled(response) => return Ok(Answering::ready(sent(response))),
            Post::Asking(engine, asked) => (Arc::new(Mutex::new(engine)), asked),
        };
        // The post was counted as one request, which its first call is.
        let more = u32::try_from(asked.len().saturating_sub(1)).unwrap_or(u32::MAX);
        let counted = incoming.costing(more);
        if self.streams && asked.iter().any(|question| question.progress) {
            let events = self.streamed(engine, asked, incoming, context)?;
            return Ok(Answering::new(async move {
                match counted.await {
                    Ok(()) => events.answer(),
                    Err(refused) => refused.answer(),
                }
            }));
        }
        let mut run = self.run(engine, asked, incoming, context, |_| Progress::untold())?;
        Ok(Answering::new(async move {
            match counted.await {
                Ok(()) => sent(written(run.done().await.pop())),
                Err(refused) => refused.answer(),
            }
        }))
    }

    /// Each tool of `asked`, to be called for `incoming` in turn, which tells
    /// how far it has come through what `progress` makes for its ticket.
    ///
    /// # Errors
    ///
    /// The answer of an extractor that refused one, and none of them runs.
    fn run(
        &self,
        reading: Arc<Mutex<Engine>>,
        asked: Vec<Question<'_, C>>,
        mut incoming: Incoming,
        context: &Arc<C>,
        progress: impl Fn(Ticket) -> Progress,
    ) -> Result<Run, Answered> {
        let unanswered = engine(&reading).clone();
        let (mut tickets, mut calls) = (Vec::new(), Vec::new());
        for Question {
            ticket,
            tool,
            arguments,
            ..
        } in asked
        {
            incoming = incoming.beside(progress(ticket));
            match (tool.call)(&arguments, &incoming, context).0 {
                Reached::Running(given) => {
                    let name = tool.name.clone();
                    tickets.push(ticket);
                    calls.push(Running {
                        ticket,
                        name,
                        given,
                    });
                }
                Reached::Refused(refused) => return Err(refused),
            }
        }
        Ok(Run {
            server: Arc::clone(&self.server),
            engine: reading,
            unanswered,
            logger: incoming.logger().clone(),
            tickets,
            calls,
        })
    }

    /// The stream that answers `incoming`: each progress a tool tells, and then
    /// the reply. No tool is called before it is read. A client that goes
    /// drops the stream and the tools with it, which is how the protocol has
    /// it cancel its request.
    fn streamed(
        &self,
        engine: Arc<Mutex<Engine>>,
        asked: Vec<Question<'_, C>>,
        incoming: Incoming,
        context: &Arc<C>,
    ) -> Result<Events, Answered> {
        let stream = <EventStream as Extract<C>>::extract(&incoming, context);
        let stream = stream.map_err(Answer::answer)?;
        let mut refused = None;
        let events = stream.produced(MOST_WAITING, |publisher| {
            let publisher = Arc::new(publisher);
            let told = Arc::clone(&engine);
            let run = self.run(engine, asked, incoming, context, |ticket| {
                Progress::told(&told, ticket, &publisher)
            });
            let run = run.map_err(|answered| refused = Some(answered)).ok();
            async move {
                // Where an extractor refused one, the stream is not answered
                // with, and this is dropped.
                let Some(run) = run else { return };
                run.told(publisher).await;
            }
        });
        match refused {
            Some(answered) => Err(answered),
            None => Ok(events),
        }
    }
}

/// It answers a request the guard lets past, as a handler of one extractor.
///
/// Moth implements `Handler` for whatever is called as a function, and the two
/// never meet: `Fn` is a fundamental trait, so the compiler takes a type that
/// does not implement it as one that never will.
impl<C, G> Handler<C, (G,)> for Endpoint<C, G>
where
    C: Send + Sync + 'static,
    G: Extract<C> + 'static,
{
    fn wiring() -> Wiring {
        G::wiring().and(Wiring::whole_body("a message of the protocol"))
    }

    fn call(&self, incoming: Incoming, context: &Arc<C>) -> Answering {
        self.answering(incoming, context)
            .unwrap_or_else(Answering::ready)
    }
}

#[cfg(test)]
mod tests;
