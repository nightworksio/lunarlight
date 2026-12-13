//! The `poll/` cases: a listing read back by a poll, as the head of
//! `vectors.rs` describes them.

use lunarlight_forge::{
    Commit, Error, Flow, Issue, List, Pollable, Polled, PullRequest, Release, Repository, Step,
};
use lunarlight_http::{Request, Response};
use lunarlight_testkit::vectors::{PollCursor, conditional_headers};
use serde_json::{Value as Json, json};

use crate::call::{Call, Flowing, flow, url};

/// What `list`, read back from `before` up to `most` pages, finds in
/// `answers`, each item written by `key`.
fn read_back<T: Pollable>(
    list: List<T>,
    before: &PollCursor,
    most: usize,
    answers: Vec<Response>,
    key: fn(&T) -> Json,
) -> Result<Json, Error> {
    let mut poll = list.read_back(before.cursor(), most);
    let first = poll.start();
    let conditional = conditional_headers(&first);
    let mut asked: Vec<Request> = vec![first];
    for answer in answers {
        match poll.answer(answer)? {
            Step::Send(next) => asked.push(next),
            Step::Done(found) => {
                let mut written = written(found.as_ref(), key);
                written["asked"] = json!(asked.iter().map(url).collect::<Vec<_>>());
                written["conditional"] = conditional;
                return Ok(written);
            }
        }
    }
    let urls: Vec<String> = asked.iter().map(url).collect();
    panic!("the poll asked for more than was answered: {urls:?}");
}

/// What a poll found, as a case writes it.
fn written<T>(found: Option<&Polled<T>>, key: fn(&T) -> Json) -> Json {
    let Some(found) = found else {
        return json!({ "found": null, "cut": null, "changed": null, "cursor": null });
    };
    json!({
        "found": found.items().iter().map(key).collect::<Vec<_>>(),
        "cut": found.cut(),
        "changed": found.changed(),
        "cursor": PollCursor::written(found.cursor()),
    })
}

/// The answer to a case below `poll/`.
pub(crate) fn answer(
    repository: &Repository,
    call: Call,
    before: &PollCursor,
    most: usize,
    answers: Vec<Response>,
) -> Result<Json, Error> {
    match flow(repository, call)? {
        Flowing::Issues(list) => {
            read_back(list, before, most, answers, |i: &Issue| json!(i.number()))
        }
        Flowing::Pulls(list) => read_back(list, before, most, answers, |p: &PullRequest| {
            json!(p.number())
        }),
        Flowing::Commits(list) => {
            read_back(list, before, most, answers, |c: &Commit| json!(c.sha()))
        }
        Flowing::Releases(list) => {
            read_back(list, before, most, answers, |r: &Release| json!(r.tag()))
        }
        _ => panic!("a poll reads back issues, pull requests, commits or releases"),
    }
}
