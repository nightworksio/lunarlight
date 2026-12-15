//! The `poll/` cases: a listing read back by a poll, as the head of
//! `vectors.rs` describes them.

use lunarlight_forge::{Error, Polled, Repository};
use lunarlight_http::Response;
use lunarlight_testkit::exchange::driven;
use lunarlight_testkit::vectors::{PollCursor, conditional_headers};
use serde_json::{Value as Json, json};

use crate::call::{Call, Made, flow, url};

/// How a case reads a listing back: up to `most` pages after the poll that
/// left `before`, handing back `every` item listed, or the fresh alone.
pub(crate) struct Reading<'a> {
    pub(crate) before: &'a PollCursor,
    pub(crate) most: usize,
    pub(crate) every: bool,
}

/// What a poll found, as a case writes it, each item written by `key`.
pub(crate) fn written<T>(found: Option<&Polled<T>>, key: &dyn Fn(&T) -> Json) -> Json {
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

/// The answer to a case below `poll/`: what the call's listing, read back
/// as `reading` says, finds in `answers`, with the URL of each page it
/// asked for and the headers it asked the first only for a change with.
pub(crate) fn answer(
    repository: &Repository,
    call: Call,
    reading: &Reading<'_>,
    answers: Vec<Response>,
) -> Result<Json, Error> {
    let Made::Polled(listing) = flow(repository, call)? else {
        panic!("a poll reads back a listing that is made to be polled");
    };
    let mut poll = listing.read_back(reading.before.cursor(), reading.most, reading.every);
    let ran = driven(&mut poll, &mut answers.into_iter());
    let urls: Vec<String> = ran.sent.iter().map(url).collect();
    let Some(came) = ran.came else {
        panic!("the poll asked for more than was answered: {urls:?}");
    };
    let mut written = came?;
    written["asked"] = json!(urls);
    written["conditional"] = ran.sent.first().map_or(Json::Null, conditional_headers);
    Ok(written)
}
