//! The `poll/` cases: a feed read back by a poll, as the head of
//! `vectors.rs` describes them.

use lunarlight_feed::{Entry, Found, Head, Options, Poll, PollError};
use lunarlight_http::{Flow, Headers, Request, Response, Step};
use lunarlight_testkit::vectors::{PollCursor, conditional_headers};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::{counted, text};

/// One page a feed's server answers with: `body` `null` where it is
/// longer than the request reads, of which `most_bytes` were read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    status: u16,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
    most_bytes: Option<usize>,
}

/// What a `poll/` case reads.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    address: String,
    cursor: PollCursor,
    most_pages: usize,
    limits: Option<lunarlight_testkit::vectors::Bounds>,
    entries: Option<usize>,
    answers: Vec<Page>,
}

fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

/// What a poll found, as a case writes it: each entry by its identifier
/// and its link as written, the feed's head and the first page's date.
fn written(found: &Found) -> Json {
    let entry = |entry: &Entry| json!([entry.id(), entry.written_link()]);
    let head = |head: &Head| {
        json!({
            "format": head.format().name(),
            "title": text(head.title()),
            "link": head.link(),
        })
    };
    let polled = found.polled();
    let shown = json!({
        "found": polled.items().iter().map(entry).collect::<Vec<_>>(),
        "cut": polled.cut(),
        "changed": polled.changed(),
        "cursor": PollCursor::written(polled.cursor()),
        "head": found.head().map(head),
        "date": found.date().map(|date| date.to_string()),
    });
    counted(shown, found.unreadable())
}

/// The answer to a case below `poll/`.
pub(crate) fn answer(input: Json) -> Json {
    let input: Input = serde_json::from_value(input).unwrap();
    let cursor = input.cursor.cursor();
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
    let conditional = conditional_headers(&first);
    let mut asked = vec![url(&first)];
    for page in input.answers {
        let headers = Headers::received(page.headers);
        let response = match page.body {
            Some(body) => Response::new(page.status, headers, body),
            None => Response {
                body: None,
                most: page.most_bytes.unwrap(),
                ..Response::new(page.status, headers, "")
            },
        };
        match poll.answer(response) {
            Err(error) => return refused(&error),
            Ok(Step::Send(next)) => asked.push(url(&next)),
            Ok(Step::Done(found)) => {
                let mut found = written(&found);
                found["asked"] = json!(asked);
                found["conditional"] = conditional;
                return json!({ "ok": found });
            }
        }
    }
    panic!("the poll asked for more than was answered: {asked:?}");
}

/// A poll's error as a vector expects it.
fn refused(error: &PollError) -> Json {
    match error {
        PollError::Unread(error) => crate::runner::refused(error.reason()),
        other => json!({ "error": other.kind() }),
    }
}
