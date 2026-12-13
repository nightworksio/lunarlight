//! The `poll/` cases: a feed read back by a poll, as the head of
//! `vectors.rs` describes them.

use lunarlight_feed::{Entry, Options, Poll, PollError, Polled};
use lunarlight_http::{Cursor, Flow, Headers, Request, Response, Step, Validators};
use serde::Deserialize;
use serde_json::{Value as Json, json};

/// What the poll before a read left, as a case writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    etag: Option<String>,
    last_modified: Option<String>,
    mark: Option<String>,
    seen: Vec<String>,
}

/// One page a feed's server answers with: `body` `null` where it is
/// longer than the request reads.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    status: u16,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// What a `poll/` case reads.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    address: String,
    cursor: Before,
    most_pages: usize,
    limits: Option<lunarlight_testkit::vectors::Bounds>,
    entries: Option<usize>,
    answers: Vec<Page>,
}

fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

/// A time as a case writes one in `expect`: its nanoseconds since 1970.
fn nanos(time: Option<jiff::Timestamp>) -> Option<String> {
    time.map(|time| time.as_nanosecond().to_string())
}

/// What a poll found, as a case writes it: each entry by its identifier
/// and its link as written.
fn written(found: &Polled) -> Json {
    let cursor = found.cursor();
    let entry = |entry: &Entry| json!([entry.id(), entry.written_link()]);
    json!({
        "found": found.entries().iter().map(entry).collect::<Vec<_>>(),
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
pub(crate) fn answer(input: Json) -> Json {
    let input: Input = serde_json::from_value(input).unwrap();
    let before = &input.cursor;
    let validators = Validators::given(before.etag.as_deref(), before.last_modified.as_deref());
    let mark = before.mark.as_deref().map(|mark| mark.parse().unwrap());
    let cursor = Cursor::new(validators, mark, before.seen.clone());
    let limits = lunarlight_testkit::vectors::Bounds::set(
        input.limits,
        lunarlight_feed::Limits::bytes,
        lunarlight_feed::Limits::depth,
    );
    let mut options = Options::new().limits(limits);
    if let Some(most) = input.entries {
        options = options.entries(most);
    }
    let mut poll = Poll::new(input.address.as_str(), cursor, input.most_pages).options(options);
    let first = poll.start();
    let conditional: Vec<Json> = ["If-None-Match", "If-Modified-Since"]
        .into_iter()
        .filter_map(|name| {
            let value = first.headers.get(name)?;
            Some(json!([name, value.expose().as_str()]))
        })
        .collect();
    let mut asked = vec![url(&first)];
    for page in input.answers {
        let headers = Headers::received(page.headers);
        let response = match page.body {
            Some(body) => Response::new(page.status, headers, body),
            None => Response::new(page.status, headers, " ").within(0),
        };
        match poll.answer(response) {
            Err(error) => return json!({ "error": name(&error) }),
            Ok(Step::Send(next)) => asked.push(url(&next)),
            Ok(Step::Done(found)) => {
                let mut found = written(&found);
                found["asked"] = json!(asked);
                found["conditional"] = Json::Array(conditional);
                return json!({ "ok": found });
            }
        }
    }
    panic!("the poll asked for more than was answered: {asked:?}");
}

fn name(error: &PollError) -> &'static str {
    error.name()
}
