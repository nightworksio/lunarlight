//! One client's session, the work of its requests, and what is written back.

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use lunarlight_mcp::{
    Ask, Asked, Content, Error, Outcome, Phase, Server, Session, Step, Ticket, ToolResult, stdio,
};
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, Id, JoinError, JoinSet};

use crate::caller::{Caller, Offered, Told};
use crate::note::{Note, Noting, named};
use crate::out::Out;

/// How many notes of progress may wait to be written: a few of each request
/// of many, and one more is passed over, as the next says more.
const TOLD: usize = 64;

/// What an assistant reads of a tool that panicked, or gave what is no answer.
const FAILED: &str = "The tool failed.";

/// What a task ended with: which it is, and its answer.
pub(crate) type Done = Result<(Id, Outcome), JoinError>;

/// A request the application is answering.
struct Open {
    ticket: Ticket,
    /// The server it was asked of, whose tools the answer is held to, whatever
    /// is offered since.
    server: Arc<Server>,
    /// What was asked for, as a note names it.
    what: String,
    /// What its client is told where it fails.
    failure: Outcome,
    stop: AbortHandle,
}

/// One client: its session, the work of its requests, and what is to be
/// written to it. It does no reading and no writing of its own.
pub(crate) struct Talk {
    session: Session,
    pub(crate) offered: Arc<Offered>,
    telling: mpsc::Sender<Told>,
    pub(crate) told: mpsc::Receiver<Told>,
    pub(crate) running: JoinSet<Outcome>,
    /// The requests under way, each by its task. One that was cancelled is
    /// not among them, though its task may not have ended yet.
    open: HashMap<Id, Open>,
    pub(crate) out: Out,
    /// How many cancelled tasks may be yet to end before no line is taken.
    most: usize,
    noting: Noting,
}

impl Talk {
    /// A client of `server` that has said nothing yet, what goes wrong told
    /// to `noting`.
    pub(crate) fn new(server: Server, noting: Noting) -> Self {
        let (telling, told) = mpsc::channel(TOLD);
        Self {
            session: Session::new(),
            most: server.limits().most_pending(),
            offered: Arc::new(Offered::new(server)),
            telling,
            told,
            running: JoinSet::new(),
            open: HashMap::new(),
            out: Out::default(),
            noting,
        }
    }

    /// Whether nothing is under way and everything was written.
    pub(crate) fn is_done(&self) -> bool {
        self.running.is_empty() && self.out.is_empty()
    }

    /// Whether one more line is taken: there is room for its answer, and the
    /// work that was cancelled has mostly ended. A client that asks and
    /// cancels without end would otherwise leave more and more of it, where
    /// it never waits.
    fn takes(&self) -> bool {
        let ending = self.running.len().saturating_sub(self.open.len());
        self.out.has_room() && ending <= self.most
    }

    /// Takes each of `read` there is room for, a question among them asked of
    /// `answer`, and then tells of the lists that changed.
    pub(crate) fn take<F, A>(&mut self, read: &mut VecDeque<Result<String, Error>>, answer: &Arc<F>)
    where
        F: Fn(Ask, Caller) -> A + Send + Sync + 'static,
        A: Future<Output = Outcome> + Send + 'static,
    {
        while self.takes() {
            let Some(line) = read.pop_front() else {
                break;
            };
            match line {
                Ok(message) => self.receive(&message, answer),
                Err(refused) => self.out.push(&stdio::refused(&refused)),
            }
        }
        // A client is told of a change once it said it is ready, so one that
        // came before is kept until then.
        if self.out.has_room() && self.session.phase() == Phase::Ready {
            let server = self.offered.server();
            for list in self.offered.lists() {
                self.out.extend(self.session.list_changed(&server, list));
            }
        }
    }

    /// Carries out what the session makes of `message`.
    fn receive<F, A>(&mut self, message: &str, answer: &Arc<F>)
    where
        F: Fn(Ask, Caller) -> A + Send + Sync + 'static,
        A: Future<Output = Outcome> + Send + 'static,
    {
        let server = self.offered.server();
        for step in self.session.receive(&server, message) {
            match step {
                Step::Reply(reply) => self.out.push(&reply),
                Step::Ask(asked) => self.ask(&server, &asked, answer),
                Step::Cancelled(ticket) => self.cancel(ticket),
            }
        }
    }

    /// Runs `answer` on what `server` was `asked`, as a task of its own, so that one
    /// that panics, as it is called or later, ends alone.
    fn ask<F, A>(&mut self, server: &Arc<Server>, asked: &Asked, answer: &Arc<F>)
    where
        F: Fn(Ask, Caller) -> A + Send + Sync + 'static,
        A: Future<Output = Outcome> + Send + 'static,
    {
        let (telling, offered) = (self.telling.clone(), Arc::clone(&self.offered));
        let caller = Caller::new(asked.ticket(), asked.wants_progress(), telling, offered);
        let (ask, answer) = (asked.ask().clone(), Arc::clone(answer));
        let open = Open {
            ticket: asked.ticket(),
            server: Arc::clone(server),
            what: named(&ask),
            failure: failure(&ask),
            stop: self.running.spawn(async move { answer(ask, caller).await }),
        };
        self.open.insert(open.stop.id(), open);
    }

    /// Stops the work of `ticket`, which its client wants no answer to.
    fn cancel(&mut self, ticket: Ticket) {
        self.open.retain(|_, open| {
            let named = open.ticket == ticket;
            if named {
                open.stop.abort();
            }
            !named
        });
    }

    /// Answers the request whose work is `done`. Work that was cancelled is
    /// answered with nothing.
    pub(crate) fn done(&mut self, done: Done) {
        // What the work told before it was done goes before its answer.
        while let Ok(told) = self.told.try_recv() {
            self.tell(&told);
        }
        let (id, outcome) = match done {
            Ok((id, outcome)) => (id, Some(outcome)),
            Err(ended) => (ended.id(), None),
        };
        let Some(open) = self.open.remove(&id) else {
            return;
        };
        let noted = match outcome {
            Some(outcome) => match self.session.answer(&open.server, open.ticket, &outcome) {
                Ok(reply) => {
                    self.out.extend(reply);
                    return;
                }
                Err(why) => Note::Unanswered {
                    what: open.what,
                    why,
                },
            },
            None => Note::Panicked { what: open.what },
        };
        self.note(&noted);
        let failed = self
            .session
            .answer(&open.server, open.ticket, &open.failure);
        self.out.extend(failed.ok().flatten());
    }

    /// Writes how far a request has come, where its client is to be told: a
    /// request that was answered, and a progress that does not rise, are not
    /// told of.
    pub(crate) fn tell(&mut self, told: &Told) {
        let message = told.message.as_deref();
        let said = self
            .session
            .progress(told.ticket, told.progress, told.total, message);
        self.out.extend(said.ok().flatten());
    }

    /// Stops what is under way, and notes how many requests that was.
    pub(crate) fn cut(&mut self) {
        self.running.abort_all();
        let requests = self.open.len();
        if requests > 0 {
            self.note(&Note::Cut { requests });
        }
    }

    /// Hands `note` to the program. Where the program panics on it the note is
    /// lost and nothing else, as a request waits for its answer after it.
    fn note(&self, note: &Note) {
        catch_unwind(AssertUnwindSafe(|| (self.noting)(note))).ok();
    }
}

/// What the client is told of `ask` where it fails: of a tool, a result that
/// says it failed, which an assistant reads and may act on, and of anything
/// else an error of the protocol's.
fn failure(ask: &Ask) -> Outcome {
    match ask {
        Ask::Tool { .. } => Outcome::Tool(ToolResult::new(vec![Content::text(FAILED)]).failed()),
        _ => Outcome::Failed,
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use lunarlight_mcp::{Info, Limits, List, Tool};

    use super::*;

    const GREETING: &str = concat!(
        r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"#,
        r#""protocolVersion":"2025-11-25","capabilities":{},"#,
        r#""clientInfo":{"name":"host","version":"1"}}}"#,
    );

    #[tokio::test]
    async fn a_list_that_changed_is_kept_until_the_client_is_ready() {
        let server = || Server::new(Info::new("acme", "1"), Limits::new()).changing();
        let mut talk = Talk::new(server(), Arc::new(|_: &Note| {}));
        let answer = Arc::new(|_: Ask, _: Caller| pending::<Outcome>());
        talk.offered.change(List::Tools, server());
        talk.take(&mut VecDeque::from([Ok(GREETING.to_owned())]), &answer);
        assert_eq!(talk.offered.lists(), [List::Tools]);
        talk.offered.change(List::Tools, server());
        let ready = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        talk.take(&mut VecDeque::from([Ok(ready.to_owned())]), &answer);
        assert_eq!(talk.offered.lists(), [], "the client was told");
    }

    #[tokio::test]
    async fn no_line_is_taken_while_more_work_was_cancelled_than_may_be_yet_to_end() {
        let server = Server::new(Info::new("acme", "1"), Limits::new().pending(1))
            .tool(Tool::new("echo", r#"{"type":"object"}"#))
            .unwrap();
        let mut talk = Talk::new(server, Arc::new(|_: &Note| {}));
        let mut read = VecDeque::from([Ok(GREETING.to_owned())]);
        for id in 1..=4 {
            read.push_back(Ok(format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"echo"}}}}"#
            )));
            read.push_back(Ok(format!(
                r#"{{"jsonrpc":"2.0","method":"notifications/cancelled","params":{{"requestId":{id}}}}}"#
            )));
        }
        let answer = Arc::new(|_: Ask, _: Caller| pending::<Outcome>());
        // No task runs before this test waits, so each that was cancelled is
        // yet to end.
        talk.take(&mut read, &answer);
        assert_eq!(talk.running.len(), 2);
        assert_eq!(read.len(), 4, "the third and the fourth wait");
        for _ in 0..2 {
            let done = talk.running.join_next_with_id().await.unwrap();
            talk.done(done);
        }
        talk.take(&mut read, &answer);
        assert!(read.is_empty(), "they are taken as the first two ended");
    }
}
