//! The calls of a Function app's triggers that are no HTTP request: each
//! the invocation of one function, `POST /<name>`, whose body names what
//! fired it, and whose answer names what the function outputs.

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use http::header::CONTENT_TYPE;
use http::{HeaderValue, Method, Request, Response, StatusCode};
use jiff::Timestamp;
use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_json::{New, Node, Options, Step, parse_unique};
use lunarlight_log::Level;
use lunarlight_moth::{App, Hold};
use lunarlight_moth_hyper::{Ahead, Notes, Wakes};
use lunarlight_port::Boxed;
use lunarlight_queue::{DeadLetter, MessageId, QueueName, Queues, Verdict};

/// The name of the input binding a queue's function hands the handler its
/// message through, `Data.message` of each invocation.
pub const MESSAGE: &str = "message";

/// The name of the output binding a queue's function sets a message aside
/// through: a queue of its dead letters, which the handler names in its
/// answer's `Outputs`.
pub const ASIDE: &str = "aside";

/// How long before the instant a timer's function was invoked at the
/// instant it was due at is looked for, in the job's own schedule: a run
/// later than this is handed the instant it was invoked at.
pub const DUE_BEFORE: Duration = Duration::from_secs(3_600);

/// How long after that instant it is looked for: a timer the Functions
/// host fires a moment early is still the one of its instant.
pub const DUE_AFTER: Duration = Duration::from_secs(1);

/// What a function of the application is: one of its jobs, which a timer
/// fires, or a queue it consumes, whose messages a queue's trigger hands
/// over.
enum Function<'a> {
    /// The job of the name.
    Job(&'a str),
    /// The job of a moment of the name, which a timer has looked at.
    Moment(&'a str),
    /// The queue, and the consumers of each queue of the application.
    Queue(&'a Queues, QueueName),
}

/// What an invocation says, read out of its body.
struct Invocation {
    /// The instant the Functions host invoked it at, `Metadata.sys.UtcNow`.
    at: Option<SystemTime>,
    /// The message a queue's trigger hands over, `Data.message`: the text
    /// of a string, and the JSON of any other value.
    message: Option<String>,
    /// How many times the message was handed over, `Metadata.DequeueCount`,
    /// the first counted as one.
    attempt: u32,
    /// The queue's id of the message, `Metadata.Id`.
    id: Option<String>,
}

/// The invocations of an application's functions: what takes them ahead of
/// the application, on the port the Functions host forwards to.
///
/// A request is an invocation where it is a `POST` to the path of one
/// function's name, a job of the application or a queue it consumes, and
/// is the application's otherwise. The Functions host forwards a client's
/// request under its route prefix, `api` unless `host.json` says otherwise,
/// so no client's request reaches the path of an invocation: the handler
/// serves no function where the prefix is empty or a function's name.
pub(crate) struct Invocations<C, K: Hold> {
    app: Arc<App<C, K>>,
    queues: Option<Queues>,
    /// Where the jobs its jobs wake are left.
    wakes: Wakes,
    notes: Notes,
}

/// The application and the queues it consumes.
impl<C, K: Hold> fmt::Debug for Invocations<C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invocations")
            .field("queues", &self.queues)
            .finish_non_exhaustive()
    }
}

impl<C: Send + Sync + 'static, K: Hold> Invocations<C, K> {
    /// The invocations of `app`'s functions, the consumers of its queues
    /// `queues`, the jobs its jobs wake left in `wakes`, and each line it says
    /// of them written to `notes`.
    pub(crate) const fn new(
        app: Arc<App<C, K>>,
        queues: Option<Queues>,
        wakes: Wakes,
        notes: Notes,
    ) -> Self {
        Self {
            app,
            queues,
            wakes,
            notes,
        }
    }

    /// The function whose name `path` writes, where the application has
    /// one.
    fn function(&self, path: &str) -> Option<Function<'_>> {
        let name = path.strip_prefix('/').filter(|name| !name.contains('/'))?;
        if let Some((job, _)) = self.app.jobs().find(|(job, _)| *job == name) {
            return Some(Function::Job(job));
        }
        if let Some(job) = self.app.moments().find(|job| *job == name) {
            return Some(Function::Moment(job));
        }
        let queues = self.queues.as_ref()?;
        let queue = queues.names().find(|queue| queue.as_str() == name)?;
        Some(Function::Queue(queues, queue.clone()))
    }

    /// The answer to `request`, an invocation of one of the functions.
    async fn answered(&self, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
        let Some(function) = self.function(request.uri().path()) else {
            return answer(StatusCode::NOT_FOUND, None, &["no function has the name"]);
        };
        let Some(invocation) = read(request.body()) else {
            let said = "the invocation is not a JSON object, or names a member twice";
            self.notes.write(Level::Warning, said);
            return answer(StatusCode::BAD_REQUEST, None, &[said]);
        };
        match function {
            Function::Job(name) => self.fired(name, false, &invocation).await,
            Function::Moment(name) => self.fired(name, true, &invocation).await,
            Function::Queue(queues, queue) => self.delivered(queues, queue, invocation).await,
        }
    }

    /// The answer to the invocation of the job `name`'s timer: the job run
    /// for the instant it was due at, as [`due`](Self::due) says, or, where it
    /// `looks`, for the moment the application names where that has come by the
    /// instant the timer was invoked at, and not at all otherwise. The job it
    /// wakes is left for the process to run.
    async fn fired(&self, name: &str, looks: bool, invocation: &Invocation) -> Response<Vec<u8>> {
        let Some(at) = invocation.at else {
            let said = "the invocation of a timer names no instant it was invoked at";
            self.notes.write(Level::Warning, said);
            return answer(StatusCode::BAD_REQUEST, None, &[said]);
        };
        let due = if looks {
            self.app.moment(name).await.filter(|moment| *moment <= at)
        } else {
            Some(self.due(name, at))
        };
        let Some(due) = due else {
            return answer(StatusCode::OK, None, &[]);
        };
        match self.app.fire(name, due).await {
            Ok(wake) => {
                if let Some(wake) = wake {
                    let now = SystemTime::try_from(SystemClock.now()).unwrap_or(at);
                    self.wakes.leave(&wake, now, &self.notes).await;
                }
                answer(StatusCode::OK, None, &[])
            }
            Err(failed) => answer(
                StatusCode::INTERNAL_SERVER_ERROR,
                None,
                &[&failed.to_string()],
            ),
        }
    }

    /// The instant the job `name` was due at, its timer invoked at `at`: the
    /// last one of its own schedule from [`DUE_BEFORE`] before `at` to
    /// [`DUE_AFTER`] after it, or `at` itself where it names none there.
    ///
    /// A job is handed the instant of its schedule and not the one it runs
    /// at, so that a run that is late, or invoked again, does the work of
    /// its own instant.
    fn due(&self, name: &str, at: SystemTime) -> SystemTime {
        let after = at.checked_sub(DUE_BEFORE).unwrap_or(SystemTime::UNIX_EPOCH);
        let until = at.checked_add(DUE_AFTER).unwrap_or(at);
        self.app
            .due(after, until)
            .into_iter()
            .filter(|(job, _)| *job == name)
            .map(|(_, due)| due)
            .max()
            .unwrap_or(at)
    }

    /// The answer to the invocation of `queue`'s trigger: its message handed
    /// to the queue's consumer, and answered as its verdict says.
    ///
    /// - **Done.** `200`, and the Functions host deletes the message.
    /// - **Tried again.** `500`, and the Functions host hands it over again
    ///   once the queue's visibility timeout is over, whatever wait the
    ///   consumer asked for: a handler cannot set one.
    /// - **Set aside.** `200`, with the letter [`DeadLetter::envelope`]
    ///   writes in the output [`ASIDE`], so that the Functions host sends it
    ///   to the dead letters' queue and deletes the message.
    ///
    /// A message that is no event is set aside at once, under the queue's id
    /// of it.
    async fn delivered(
        &self,
        queues: &Queues,
        queue: QueueName,
        invocation: Invocation,
    ) -> Response<Vec<u8>> {
        let Some(body) = invocation.message else {
            let said = "the invocation of a queue's trigger names no message";
            self.notes.write(Level::Warning, said);
            return answer(StatusCode::BAD_REQUEST, None, &[said]);
        };
        let attempt = invocation.attempt;
        let came = verdict(queues, &queue, &body, attempt, invocation.id).await;
        let Some((id, verdict)) = came else {
            let said = "a message that is no event has no id it can be set aside by";
            self.notes.write(Level::Error, said);
            return answer(StatusCode::INTERNAL_SERVER_ERROR, None, &[said]);
        };
        match verdict {
            Verdict::Done => answer(StatusCode::OK, None, &[]),
            Verdict::Again { .. } => {
                let said = "the message is to be tried again";
                answer(StatusCode::INTERNAL_SERVER_ERROR, None, &[said])
            }
            Verdict::Aside(aside) => {
                let letter = DeadLetter::new(queue, id, Some(body), attempt, aside);
                answer(StatusCode::OK, Some(&letter.envelope()), &[])
            }
        }
    }
}

/// The id of the message `body` of `queue`, on its try numbered `attempt`,
/// and what came of it as its consumer in `queues` says: set aside at once
/// where it is no event, under `id`, the queue's id of it. None where it
/// is none and has no id, or the queue has no consumer.
async fn verdict(
    queues: &Queues,
    queue: &QueueName,
    body: &str,
    attempt: u32,
    id: Option<String>,
) -> Option<(MessageId, Verdict)> {
    match queues.open(queue, body, attempt).ok()? {
        Ok(delivery) => {
            let id = delivery.id().clone();
            Some((id, queues.deliver(queue, delivery).await.ok()?))
        }
        Err(aside) => Some((MessageId::new(&id?).ok()?, Verdict::Aside(aside))),
    }
}

impl<C: Send + Sync + 'static, K: Hold> Ahead for Invocations<C, K> {
    fn takes(&self, method: &Method, path: &str) -> bool {
        method == Method::POST && self.function(path).is_some()
    }

    fn answer(&self, request: Request<Vec<u8>>) -> Boxed<'_, Response<Vec<u8>>> {
        Box::pin(self.answered(request))
    }
}

/// What the invocation of `body` says, where it is a JSON object that names
/// no member twice: a member named twice is read as the first by some
/// readers and the last by others.
fn read(body: &[u8]) -> Option<Invocation> {
    let text = std::str::from_utf8(body).ok()?;
    let document = parse_unique(text, &Options::new()).ok()?;
    let root = document.root();
    let data = root.get(Step::Key("Data"))?;
    let metadata = root.get(Step::Key("Metadata"));
    let told = |name: &str| metadata.as_ref().and_then(|node| node.get(Step::Key(name)));
    let at = told("sys")
        .and_then(|sys| sys.get(Step::Key("UtcNow")))
        .and_then(|now| now.as_str()?.parse::<Timestamp>().ok())
        .and_then(|now| SystemTime::try_from(now).ok());
    let message = data
        .get(Step::Key(MESSAGE))
        .map(|message| text_of(&message));
    Some(Invocation {
        at,
        message,
        attempt: told("DequeueCount")
            .and_then(|count| count_of(&count))
            .unwrap_or(1),
        id: told("Id").and_then(|id| id.as_str().map(str::to_owned)),
    })
}

/// What `message` says: the text of a string, and the JSON of any other
/// value, as a queue's trigger hands over a message that is JSON read.
fn text_of(message: &Node<'_>) -> String {
    message
        .as_str()
        .map_or_else(|| message.raw().to_owned(), str::to_owned)
}

/// The count `count` says, written as a number or as the digits of one,
/// and none where it is none a try is counted by: the first is one.
fn count_of(count: &Node<'_>) -> Option<u32> {
    let written = count.as_u64().or_else(|| count.as_str()?.parse().ok())?;
    u32::try_from(written).ok().filter(|count| *count > 0)
}

/// An invocation's answer, as the Functions host reads one: `status`, the
/// letter `aside` in the output [`ASIDE`] where there is one, and `logs`,
/// which it keeps with the invocation.
fn answer(status: StatusCode, aside: Option<&str>, logs: &[&str]) -> Response<Vec<u8>> {
    let outputs = aside.map_or_else(Vec::new, |letter| vec![(ASIDE, New::String(letter))]);
    let logs = logs.iter().copied().map(New::String).collect();
    let body = New::Object(vec![
        ("Outputs", New::Object(outputs)),
        ("Logs", New::Array(logs)),
        ("ReturnValue", New::Null),
    ])
    .compact();
    let mut response = Response::new(body.into_bytes());
    *response.status_mut() = status;
    let json = HeaderValue::from_static("application/json");
    response.headers_mut().insert(CONTENT_TYPE, json);
    response
}

#[cfg(test)]
mod tests;
