//! What the tests of several flows share.

use lunarlight_http::{Flow, Request, Response};
use lunarlight_testkit::exchange::{driven, response};
use serde_json::Value;

use crate::Error;
use crate::api::{Api, Limits};
use crate::list::Weighed;
use crate::repository::Repository;

/// The repository `a/b` on GitHub, listed within `limits`.
pub(crate) fn github(limits: Limits) -> Repository {
    Api::github().limits(limits).repository("a/b").unwrap()
}

/// The id and the time, written, that an item listed is weighed by.
/// A page of releases as GitHub writes it, one for each tag.
pub(crate) fn released(tags: &[&str]) -> String {
    let releases: Vec<String> = tags
        .iter()
        .map(|tag| {
            format!(r#"{{"tag_name":"{tag}","html_url":"https://github.com/a/b/releases/{tag}"}}"#)
        })
        .collect();
    format!("[{}]", releases.join(","))
}

pub(crate) type Stamp = (String, Option<String>);

/// The items a page asks for, of those `weighed`, and how many it lists,
/// with the id and the time each is weighed by.
pub(crate) fn split<T>(weighed: Vec<Weighed<T>>) -> (Vec<T>, usize, Vec<Stamp>) {
    let listed = weighed.len();
    let stamps = weighed
        .iter()
        .map(|(stamp, _)| (stamp.id().to_owned(), stamp.at().map(|at| at.to_string())))
        .collect();
    let items = weighed.into_iter().filter_map(|(_, item)| item).collect();
    (items, listed, stamps)
}

/// The one item a page that lists it alone holds, as its page is `read`.
pub(crate) fn only<T>(read: Result<Vec<Weighed<T>>, Error>) -> T {
    split(read.unwrap()).0.remove(0)
}

/// The URL a request is sent to, and its body read as JSON, which is the
/// same whatever order its keys are written in; `null` where it has none.
pub(crate) fn shown(request: &Request) -> (String, Value) {
    let body = match request.body.as_slice() {
        [] => Value::Null,
        body => serde_json::from_slice(body).unwrap(),
    };
    (request.url.expose().to_string(), body)
}

/// The first request `flow` asks for.
pub(crate) fn first<F: Flow>(mut flow: F) -> Request {
    flow.start()
}

/// What `flow` finds once it is started and handed `answer`, where it then
/// asks for nothing more.
pub(crate) fn found<F: Flow<Error = Error>>(
    mut flow: F,
    answer: Response,
) -> Result<F::Output, Error> {
    let ran = driven(&mut flow, &mut std::iter::once(answer));
    ran.came.expect("the flow asks for more")
}

/// What `flow` finds once it is handed an answer of `status` with `body`
/// and no header.
pub(crate) fn answered<F: Flow<Error = Error>>(
    flow: F,
    status: u16,
    body: &str,
) -> Result<F::Output, Error> {
    found(flow, response(status, &[], body))
}

/// The method and the URL of each request `flow` asks for, each handed the
/// next of `answers`, a status and a body, and what it found.
pub(crate) fn asked<F: Flow<Error = Error>>(
    mut flow: F,
    answers: &[(u16, &str)],
) -> (Vec<String>, Result<F::Output, Error>) {
    let mut given = answers
        .iter()
        .map(|(status, body)| response(*status, &[], *body));
    let ran = driven(&mut flow, &mut given);
    let asked: Vec<String> = ran.sent.iter().map(described).collect();
    match ran.came {
        Some(came) => (asked, came),
        None => panic!("the flow asks for more: {asked:?}"),
    }
}

/// A request's method and URL, as `GET https://…`.
fn described(request: &Request) -> String {
    format!(
        "{} {}",
        request.method.as_str(),
        request.url.expose().as_str()
    )
}

/// A flow that asks for more than a test answers is the test's mistake,
/// and says what it asked.
#[test]
#[should_panic(
    expected = "the flow asks for more: [\"GET https://api.github.com/repos/a/b/issues/1/comments?per_page=100\"]"
)]
fn a_flow_that_asks_for_more_than_is_answered_says_so() {
    let github = crate::Api::github().repository("a/b").unwrap();
    let keep = github
        .keep_comment(crate::On::Issue(1), "bot", "report", "x")
        .unwrap();
    let _ = asked(keep, &[]);
}
