//! The shared vectors of `vectors/feed/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `input` is `{ "text", "address", "limits", "entries" }`, of which only
//! `text` is required: the feed as it was fetched, the address it was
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
//! `null`. An error is its kind.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_feed::{Entry, Feed, Limits, Options, Text, read};
    use lunarlight_testkit::vectors::{Bounds, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// `vectors/feed/`, read when each test runs.
    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/feed");

    /// What a vector reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: String,
        address: Option<String>,
        limits: Option<Bounds>,
        entries: Option<usize>,
    }

    impl Input {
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
        match read(input.text.as_bytes(), &input.options()) {
            Ok(feed) => json!({ "ok": shown(&feed) }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn shown(feed: &Feed) -> Json {
        json!({
            "format": feed.format().name(),
            "title": text(feed.title()),
            "link": feed.link(),
            "next": feed.next(),
            "entries": feed.entries().iter().map(entry).collect::<Vec<_>>(),
        })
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

    fn text(text: Option<&Text>) -> Json {
        text.map_or(
            Json::Null,
            |text| json!({ "markup": text.markup().name(), "value": text.as_str() }),
        )
    }

    fn time(time: Timestamp) -> String {
        time.to_string()
    }

    /// A feed cut short on its way, at any character, is read or refused
    /// at a place within what arrived, and never stops the process.
    #[test]
    fn every_start_of_every_vector_is_read_or_refused_within_it() {
        lunarlight_testkit::vectors::answer_vectors(VECTORS, "feed", |vector: Vector<Input>| {
            let options = vector.input.options();
            let whole = vector.input.text.as_str();
            let mut past = Vec::new();
            for (at, _) in whole.char_indices() {
                let start = whole.get(..at).unwrap();
                if let Err(error) = read(start.as_bytes(), &options)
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
        lunarlight_testkit::vectors::answer_vectors(VECTORS, "feed", |vector: Vector<Input>| {
            (vector.expect, answer(&vector.input))
        })
        .unwrap();
    }
}
