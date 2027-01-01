//! The shared vectors of `vectors/feed/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `input` is `{ "text", "address", "limits", "entries" }`, of which only
//! `text` is required, or `text_base64` in its place where the feed's
//! bytes are not UTF-8: the feed as it was fetched, the address it was
//! fetched from, the limits as `{ "bytes", "depth" }`, and the most entries
//! it may hold. Without them, there is no address and the default limits
//! hold.
//!
//! `expect` is `{ "ok": { "format", "title", "link", "next", "entries" }
//! }`, `next` the address of the feed's next page, with each entry as `{
//! "id", "link", "written_link", "title", "summary", "content",
//! "published", "updated" }`, `written_link` the link as the feed writes
//! it, trimmed, read against no base and whatever its scheme. A text is `{
//! "markup", "value" }`, a time is RFC 3339 in UTC with a `Z` and with as
//! many digits of a second as it has, and a field that is missing is
//! `null`. `unreadable` beside the entries is how many nest too deep and
//! are passed over, and is left out where none does. An error is its kind,
//! beside it its place, `at` in the bytes given from 0 and `line` from 1,
//! and for `too_large` `most_bytes`, the most bytes that were read: the
//! limit that held.
//!
//! A case whose `input` holds `answers` in place of `text`, each below
//! `poll/`, is a feed read back by a poll. `input` is `{
//! "address", "cursor", "most_pages", "limits", "entries", "answers" }`:
//! the feed's address, what the poll before left, `{ "etag",
//! "last_modified", "mark", "seen" }`, each validator `null` where there
//! is none, the mark an RFC 3339 time or `null`, and the ids seen, newest
//! first; the most pages the poll reads, the limits and the most entries
//! of each page as above, which may be left out; and each page the server
//! answers in turn, `{ "status", "headers", "body" }`, `headers` `[name,
//! value]` pairs, which may be left out, and `body` `null` where it is
//! longer than the request reads, beside `most_bytes`, the most bytes of
//! it that were read. `expect` is `{ "ok": { "found", "cut",
//! "changed", "cursor", "head", "date", "asked", "conditional" } }`: each
//! entry found as `[id, written_link]`, whether the read was cut, whether
//! the feed changed, the cursor the next poll reads with, its mark in
//! nanoseconds since 1970 in decimal, what the first page says of the feed
//! as `{ "format", "title", "link" }`, read as a feed's are, or `null`
//! where it answered that nothing changed, when the first page was
//! answered by its `Date`, an RFC 3339 time as `Timestamp` writes it, or
//! `null`, the URL of every page asked for, and the headers the address is
//! asked only for a change with, `[name, value]` pairs, with `unreadable`
//! as a feed has it, of every page read. An error is the kind of a page
//! that is no feed, without its place, or `refused`. A page too long
//! names the least of the most bytes read of it and the limits' bytes.

#[cfg(test)]
#[path = "vectors/poll.rs"]
mod poll;

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_feed::{Entry, Feed, Kind, Limits, Options, Text, read};
    use lunarlight_testkit::vectors::described::bytes;
    use lunarlight_testkit::vectors::{Bounds, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// `vectors/feed/`, read when each test runs.
    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/feed");

    /// What a vector reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: Option<String>,
        text_base64: Option<String>,
        address: Option<String>,
        limits: Option<Bounds>,
        entries: Option<usize>,
    }

    impl Input {
        /// The feed's bytes: its text, or what its base64 says.
        fn bytes(&self) -> Vec<u8> {
            let written = json!({ "text": self.text, "text_base64": self.text_base64 });
            bytes(&written, "text").unwrap()
        }

        fn options(&self) -> Options {
            let mut options =
                Options::new().limits(Bounds::set(self.limits, Limits::bytes, Limits::depth));
            if let Some(most) = self.entries {
                options = options.entries(most);
            }
            if let Some(address) = &self.address {
                options = options.address(address.as_str());
            }
            options
        }
    }

    /// The answer to `input`, as a vector holds it.
    fn answer(input: &Input) -> Json {
        match read(&input.bytes(), &input.options()) {
            Ok(feed) => json!({ "ok": shown(&feed) }),
            Err(error) => {
                let mut answer = refused(error.reason());
                answer["at"] = json!(error.at());
                answer["line"] = json!(error.line());
                answer
            }
        }
    }

    /// An error as a vector expects it: its kind, and for a text too long
    /// the most bytes that were read.
    pub(crate) fn refused(kind: Kind) -> Json {
        match kind {
            Kind::TooLarge { limit } => json!({ "error": kind.name(), "most_bytes": limit }),
            kind => json!({ "error": kind.name() }),
        }
    }

    fn shown(feed: &Feed) -> Json {
        let shown = json!({
            "format": feed.format().name(),
            "title": text(feed.title()),
            "link": feed.link(),
            "next": feed.next(),
            "entries": feed.entries().iter().map(entry).collect::<Vec<_>>(),
        });
        counted(shown, feed.unreadable())
    }

    /// `shown`, with how many entries are passed over where any is.
    pub(crate) fn counted(mut shown: Json, unreadable: usize) -> Json {
        if unreadable > 0 {
            shown["unreadable"] = json!(unreadable);
        }
        shown
    }

    fn entry(entry: &Entry) -> Json {
        json!({
            "id": entry.id(),
            "link": entry.link(),
            "written_link": entry.written_link(),
            "title": text(entry.title()),
            "summary": text(entry.summary()),
            "content": text(entry.content()),
            "published": entry.published().map(time),
            "updated": entry.updated().map(time),
        })
    }

    /// A text of a feed, as a case writes it, or `null` where there is none.
    pub(crate) fn text(text: Option<&Text>) -> Json {
        text.map_or(
            Json::Null,
            |text| json!({ "markup": text.markup().name(), "value": text.as_str() }),
        )
    }

    fn time(time: Timestamp) -> String {
        time.to_string()
    }

    /// The input of a case that reads a feed, one that holds `text` or
    /// `text_base64`, or nothing for one that polls it, which holds
    /// `answers` in its place.
    fn reading(vector: &Vector) -> Option<Input> {
        let given = vector.input.get("text").is_some() || vector.input.get("text_base64").is_some();
        let read = given && vector.input.get("answers").is_none();
        read.then(|| serde_json::from_value(vector.input.clone()).unwrap())
    }

    /// A feed cut short on its way, at any byte, is read or refused at a
    /// place within what arrived, and never stops the process.
    #[test]
    fn every_start_of_every_vector_is_read_or_refused_within_it() {
        lunarlight_testkit::vectors::answer_vectors(VECTORS, "feed", |vector: Vector| {
            let Some(input) = reading(&vector) else {
                return (json!([]), json!([]));
            };
            let options = input.options();
            let whole = input.bytes();
            let mut past = Vec::new();
            for at in 0..whole.len() {
                let start = &whole[..at];
                if let Err(error) = read(start, &options)
                    && error.at() > start.len()
                {
                    past.push(json!({ "cut": at, "at": error.at() }));
                }
            }
            (json!([]), Json::Array(past))
        })
        .unwrap();
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(VECTORS, "feed", |vector: Vector| {
            let answer = match reading(&vector) {
                Some(input) => answer(&input),
                None => crate::poll::answer(vector.input),
            };
            (vector.expect, answer)
        })
        .unwrap();
    }
}
