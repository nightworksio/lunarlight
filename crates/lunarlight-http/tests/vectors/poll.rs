//! The `poll/read/` cases: a listing read back by one poll, page by page,
//! as the head of `vectors.rs` describes them.

use lunarlight_http::{After, Headers, Method, ReadBack, Request, Response, Stamped};
use lunarlight_secret::SecretText;
use lunarlight_testkit::vectors::PollCursor;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// One page a listing answers a read with.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Page {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) items: Vec<(String, Option<String>)>,
    pub(crate) after: String,
}

/// The answer to a vector below `poll/read/`.
pub(crate) fn answer(input: &Input) -> Json {
    let before = input.cursor.as_ref().expect("the vector names a cursor");
    let cursor = before.cursor();
    let most = input.most_pages.expect("the vector names the most pages");
    let pages = input.pages.as_deref().expect("the vector names pages");
    let mut read = match (input.whole, input.conditional) {
        (Some(true), Some(true)) => ReadBack::whole(cursor, most).conditional(),
        (Some(true), _) => ReadBack::whole(cursor, most),
        _ => ReadBack::new(cursor, most),
    };
    let asked = read.asked(Request::new(
        Method::Get,
        SecretText::plain("https://api.example/items"),
    ));
    let asked = asked.headers.iter();
    let asked = asked.map(|(name, value)| json!([name, value.expose().as_str()]));
    let asked: Vec<Json> = asked.collect();
    let mut found = Vec::new();
    let mut at = 0;
    loop {
        let page = pages.get(at).expect("the vector names the page asked for");
        let headers = Headers::received(page.headers.clone());
        let items = page.items.iter().map(|(id, time)| match time {
            Some(time) => Stamped::written(id, time),
            None => Stamped::new(id, None),
        });
        let items: Vec<Stamped> = items.collect();
        let response = Response::new(page.status, headers, "");
        let onward = read.page(&response, &items);
        if response.succeeded() {
            let fresh = items.iter().filter(|item| read.fresh(item));
            found.extend(fresh.map(|item| item.id().to_owned()).collect::<Vec<_>>());
        }
        if !onward {
            break;
        }
        let after = match page.after.as_str() {
            "page" => After::Page(at + 1),
            "unfollowed" => After::Unfollowed,
            "end" => After::End,
            other => panic!("{other} is no page after one"),
        };
        match read.onward(after) {
            Some(next) => at = next,
            None => break,
        }
    }
    let nanos = |time: Option<jiff::Timestamp>| time.map(|time| time.as_nanosecond().to_string());
    let remembered = input
        .remembered
        .expect("the vector names how many ids are kept");
    let cursor = read.cursor(remembered);
    json!({ "ok": {
        "asked": asked,
        "pages": read.pages(),
        "changed": read.changed(),
        "cut": read.cut(),
        "newest": nanos(read.newest()),
        "found": found,
        "cursor": PollCursor::written(&cursor),
    } })
}
