//! The `poll/` cases: a listing read back by a poll, as the head of
//! `vectors.rs` describes them.

use lunarlight_forge::{
    Commit, Error, Flow, Issue, Judged, List, Pollable, Polled, PullRequest, Release, Repository,
    Step,
};
use lunarlight_http::{Request, Response};
use lunarlight_testkit::vectors::{PollCursor, conditional_headers};
use serde_json::{Value as Json, json};

use crate::call::{Call, Flowing, flow, url};
use crate::rest::{activity, alert};

/// How a case reads a listing back: up to `most` pages after the poll that
/// left `before`, handing back `every` item listed, or the fresh alone.
pub(crate) struct Reading<'a> {
    pub(crate) before: &'a PollCursor,
    pub(crate) most: usize,
    pub(crate) every: bool,
}

/// What `list`, read back as `reading` says, finds in `answers`, each item
/// written by `key`: where it hands back every item, each as `[key,
/// fresh]`.
fn read_back<T: Pollable>(
    list: List<T>,
    reading: &Reading<'_>,
    answers: Vec<Response>,
    key: fn(&T) -> Json,
) -> Result<Json, Error> {
    let poll = list.read_back(reading.before.cursor(), reading.most);
    if reading.every {
        let judged = |judged: &Judged<T>| json!([key(judged.item()), judged.fresh()]);
        let key: &dyn Fn(&Judged<T>) -> Json = &judged;
        return polled(poll.every(), answers, key);
    }
    polled(poll, answers, &key)
}

/// What `poll` finds in `answers`, each item written by `key`.
fn polled<T, F>(
    mut poll: F,
    answers: Vec<Response>,
    key: &dyn Fn(&T) -> Json,
) -> Result<Json, Error>
where
    F: Flow<Output = Option<Polled<T>>, Error = Error>,
{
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
fn written<T>(found: Option<&Polled<T>>, key: &dyn Fn(&T) -> Json) -> Json {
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
    reading: &Reading<'_>,
    answers: Vec<Response>,
) -> Result<Json, Error> {
    match flow(repository, call)? {
        Flowing::Issues(list) => read_back(list, reading, answers, |i: &Issue| json!(i.number())),
        Flowing::Pulls(list) => {
            read_back(list, reading, answers, |p: &PullRequest| json!(p.number()))
        }
        Flowing::Commits(list) => read_back(list, reading, answers, |c: &Commit| json!(c.sha())),
        Flowing::Releases(list) => read_back(list, reading, answers, |r: &Release| json!(r.tag())),
        Flowing::Activity(list) => read_back(list, reading, answers, activity),
        Flowing::Alerts(list) => read_back(list, reading, answers, alert),
        _ => panic!(
            "a poll reads back issues, pull requests, commits, releases, activity or alerts"
        ),
    }
}
