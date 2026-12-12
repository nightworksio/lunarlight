//! The `poll/read/` cases: a listing read back by one poll, page by page,
//! as the head of `vectors.rs` describes them.

use lunarlight_http::{After, Cursor, Headers, Method, ReadBack, Request, Response};
use lunarlight_http::{Stamped, Validators};
use lunarlight_secret::SecretText;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// What the poll before a read left, as a vector writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Before {
    pub(crate) etag: Option<String>,
    pub(crate) last_modified: Option<String>,
    pub(crate) mark: Option<String>,
    pub(crate) seen: Vec<String>,
}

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
    let mark = before.mark.as_deref().map(|mark| {
        mark.parse::<jiff::Timestamp>()
            .expect("the vector's mark is a timestamp")
    });
    let validators = Validators::given(before.etag.as_deref(), before.last_modified.as_deref());
    let cursor = Cursor::new(validators, mark, before.seen.clone());
    let most = input.most_pages.expect("the vector names the most pages");
    let pages = input.pages.as_deref().expect("the vector names pages");
    let mut read = ReadBack::new(cursor, most);
    let asked = read.asked(Request::new(
        Method::Get,
        SecretText::plain("https://api.example/items"),
    ));
    let asked = asked.headers.iter();
    let asked = asked.map(|(name, value)| json!([name, value.expose().as_str()]));
    let asked: Vec<Json> = asked.collect();
    let mut at = 0;
    loop {
        let page = pages.get(at).expect("the vector names the page asked for");
        let headers = Headers::received(page.headers.clone());
        let items = page.items.iter().map(|(id, time)| match time {
            Some(time) => Stamped::written(id, time),
            None => Stamped::new(id, None),
        });
        let items: Vec<Stamped> = items.collect();
        if !read.page(&Response::new(page.status, headers, ""), &items) {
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
        "cursor": {
            "etag": cursor.validators().etag(),
            "last_modified": cursor.validators().last_modified(),
            "mark": nanos(cursor.mark()),
            "seen": cursor.seen(),
        },
    } })
}
