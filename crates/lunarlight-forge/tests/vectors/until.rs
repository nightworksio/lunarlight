//! The `until/` cases: a listing read until the caller's rule stops it,
//! as the head of `vectors.rs` describes them.

use lunarlight_forge::{Error, Go, Repository, Sought};
use lunarlight_http::Response;
use lunarlight_testkit::exchange::driven;
use serde_json::{Value as Json, json};

use crate::call::{Call, Made, flow, url};

/// What a read found, as a case writes it, with how many items each page
/// `handed` the rule, each item written by `key`.
pub(crate) fn written<T>(
    found: Option<&Sought<T>>,
    handed: &[usize],
    key: &dyn Fn(&T) -> Json,
) -> Json {
    let Some(found) = found else {
        return json!({
            "found": null, "handed": handed, "whole": null, "stopped": null, "cut": null,
        });
    };
    json!({
        "found": found.items().iter().map(key).collect::<Vec<_>>(),
        "handed": handed,
        "whole": found.whole(),
        "stopped": found.stopped(),
        "cut": found.cut(),
    })
}

/// The rule's answers a case writes, `on` or `stop`, one for each page.
fn rule(written: &[String]) -> Vec<Go> {
    written
        .iter()
        .map(|said| match said.as_str() {
            "on" => Go::On,
            "stop" => Go::Stop,
            other => panic!("a rule answers on or stop, not {other}"),
        })
        .collect()
}

/// The answer to a case below `until/`: what the call's listing, read up
/// to `most` pages until a rule that answers as `answered` stops it, finds
/// in `answers`, with the URL of each page it asked for.
pub(crate) fn answer(
    repository: &Repository,
    call: Call,
    most: usize,
    answered: &[String],
    answers: Vec<Response>,
) -> Result<Json, Error> {
    let Made::Polled(listing) = flow(repository, call)? else {
        panic!("a rule reads a listing that is made to be polled");
    };
    let mut read = listing.until(most, rule(answered));
    let ran = driven(&mut read, &mut answers.into_iter());
    let urls: Vec<String> = ran.sent.iter().map(url).collect();
    let Some(came) = ran.came else {
        panic!("the read asked for more than was answered: {urls:?}");
    };
    let mut written = came?;
    written["asked"] = json!(urls);
    Ok(written)
}
