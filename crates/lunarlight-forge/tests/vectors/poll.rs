//! The `poll/` cases: a listing read back by a poll, as the head of
//! `vectors.rs` describes them.

use lunarlight_forge::{
    Commit, Cursor, Error, Flow, Issue, List, Pollable, Polled, PullRequest, Release, Repository,
    Step, Validators,
};
use lunarlight_http::{Request, Response};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::call::{Call, Flowing, flow, url};

/// What the poll before a read left, as a case writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Before {
    etag: Option<String>,
    last_modified: Option<String>,
    mark: Option<String>,
    seen: Vec<String>,
}

impl Before {
    fn cursor(&self) -> Cursor {
        let validators = Validators::given(self.etag.as_deref(), self.last_modified.as_deref());
        let mark = self.mark.as_deref().map(|mark| mark.parse().unwrap());
        Cursor::new(validators, mark, self.seen.clone())
    }
}

/// A time as a case writes one in `expect`: its nanoseconds since 1970.
fn nanos(time: Option<jiff::Timestamp>) -> Option<String> {
    time.map(|time| time.as_nanosecond().to_string())
}

/// What `list`, read back from `before` up to `most` pages, finds in
/// `answers`, each item written by `key`.
fn read_back<T: Pollable>(
    list: List<T>,
    before: &Before,
    most: usize,
    answers: Vec<Response>,
    key: fn(&T) -> Json,
) -> Result<Json, Error> {
    let mut poll = list.read_back(before.cursor(), most);
    let first = poll.start();
    let conditional: Vec<Json> = ["If-None-Match", "If-Modified-Since"]
        .into_iter()
        .filter_map(|name| {
            let value = first.headers.get(name)?;
            Some(json!([name, value.expose().as_str()]))
        })
        .collect();
    let mut asked: Vec<Request> = vec![first];
    for answer in answers {
        match poll.answer(answer)? {
            Step::Send(next) => asked.push(next),
            Step::Done(found) => {
                let mut written = written(found.as_ref(), key);
                written["asked"] = json!(asked.iter().map(url).collect::<Vec<_>>());
                written["conditional"] = Json::Array(conditional);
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
    let cursor = found.cursor();
    json!({
        "found": found.items().iter().map(key).collect::<Vec<_>>(),
        "cut": found.cut(),
        "changed": found.changed(),
        "cursor": {
            "etag": cursor.validators().etag(),
            "last_modified": cursor.validators().last_modified(),
            "mark": nanos(cursor.mark()),
            "seen": cursor.seen(),
        },
    })
}

/// The answer to a case below `poll/`.
pub(crate) fn answer(
    repository: &Repository,
    call: Call,
    before: &Before,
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
