//! What the unit tests share: a message of their own, SQS over a scripted
//! client, what each request asked of it, and Lambda's runtime API.

use lunarlight_aws::Credentials;
use lunarlight_aws_lambda::Runtime;
use lunarlight_http::{Headers, Http, Response};
use lunarlight_json::{New, Node, Step};
use lunarlight_queue::{Envelope, Message, Queue, QueueName, Unfit};
use lunarlight_secret::Secret;
use lunarlight_testkit::{ScriptedHttp, StoppedClock};

use crate::sqs::Sqs;

/// The region the tests run in.
pub(crate) const REGION: &str = "eu-west-1";

/// Where SQS is in it, which every action is sent to.
pub(crate) const SQS: &str = "https://sqs.eu-west-1.amazonaws.com/";

/// Where the tests' runtime API is, which each of its paths follows.
pub(crate) const RUNTIME: &str = "http://127.0.0.1:9002/2018-06-01/runtime";

/// The tests' runtime API.
pub(crate) fn runtime() -> Runtime {
    Runtime::new("127.0.0.1:9002").unwrap()
}

/// The runtime API's answer where it took an answer or a failure.
pub(crate) fn taken() -> Response {
    Response::new(202, Headers::new(), "")
}

/// What the runtime API hands over for the invocation `id`, of `event`.
pub(crate) fn handed(id: &str, event: &str) -> Response {
    let headers = Headers::received([
        ("Lambda-Runtime-Aws-Request-Id", id),
        (
            "Lambda-Runtime-Invoked-Function-Arn",
            "arn:aws:lambda:eu-west-1:1:function:app",
        ),
    ]);
    Response::new(200, headers, event)
}

/// The queue the tests' chores are sent to and delivered from.
pub(crate) fn mail() -> QueueName {
    QueueName::new("mail").unwrap()
}

/// A chore to do, written as an object of its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chore(pub(crate) String);

impl Message for Chore {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::Object(vec![("chore", New::String(&self.0))]))
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        let chore = node
            .get(Step::Key("chore"))
            .and_then(|chore| chore.as_str());
        let chore = chore.ok_or_else(|| Unfit::new("it names no chore"))?;
        Ok(Self(chore.to_owned()))
    }
}

/// The queue of the tests' chores.
pub(crate) fn chores() -> Queue<Chore> {
    let envelope = Envelope::new("/chores", "example.chore.asked").unwrap();
    Queue::new(mail(), envelope)
}

/// The event the chore `chore` is sent as under `id`.
pub(crate) fn event(id: &str, chore: &str) -> String {
    format!(
        r#"{{"specversion":"1.0","id":"{id}","source":"/chores","type":"example.chore.asked","data":{{"chore":"{chore}"}}}}"#
    )
}

/// [`event`], as a string of JSON holds it.
pub(crate) fn quoted_event(id: &str, chore: &str) -> String {
    event(id, chore).replace('"', r#"\""#)
}

/// Credentials of AWS's own examples.
pub(crate) fn credentials() -> Credentials {
    Credentials::new(
        Secret::new("AKIDEXAMPLE".to_owned()),
        Secret::new("wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_owned()),
    )
}

/// The clock every request is signed at.
pub(crate) fn clock() -> StoppedClock {
    StoppedClock::at("2026-12-14T03:00:00Z".parse().unwrap())
}

/// SQS in [`REGION`] over `http`, its queues named with `app-` first.
pub(crate) fn sqs<H: Http>(http: H) -> Sqs<H, StoppedClock> {
    Sqs::new(REGION, None, credentials(), http, clock())
        .unwrap()
        .prefixed("app-")
        .unwrap()
}

/// A success of SQS's, of `body`, written as its JSON protocol writes one.
pub(crate) fn answer(body: &str) -> Response {
    let json = Headers::received([("Content-Type", "application/x-amz-json-1.0")]);
    Response::new(200, json, body)
}

/// The action each request `http` was sent asked SQS for, and its
/// parameters.
pub(crate) fn asked(http: &ScriptedHttp) -> Vec<(String, String)> {
    http.sent()
        .iter()
        .map(|request| {
            let target = request.headers.get("X-Amz-Target").unwrap();
            let action = target.expose().as_str().to_owned();
            (action, String::from_utf8(request.body.clone()).unwrap())
        })
        .collect()
}
