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
//! `expect` is `{ "ok": { "format", "title", "link", "entries" } }`, with
//! each entry as `{ "id", "link", "title", "summary", "content",
//! "published", "updated" }`. A text is `{ "markup", "value" }`, a time is
//! RFC 3339 in UTC with a `Z` and with as many digits of a second as it
//! has, and a field that is missing is `null`. An error is its kind.

#[cfg(test)]
mod embedded {
    //! `vectors/feed/`, as it was when the test was built.

    use include_dir::{Dir, DirEntry, include_dir};

    static DIRECTORY: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/feed");

    /// Every `.json` file under `directory`, as its case and its text.
    fn files(directory: &'static Dir) -> Vec<(String, &'static str)> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file) => vec![(
                    file.path().with_extension("").display().to_string(),
                    file.contents_utf8().unwrap(),
                )],
            })
            .collect()
    }

    /// Every vector of `vectors/feed/`.
    pub(crate) fn vectors() -> Vec<(String, &'static str)> {
        files(&DIRECTORY)
    }
}

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_feed::{Entry, Feed, Limits, Options, Text, read};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::embedded;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Input,
        expect: Json,
    }

    /// What a vector reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: String,
        address: Option<String>,
        limits: Option<Bounds>,
        entries: Option<usize>,
    }

    /// The limits a vector reads within.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: usize,
        depth: usize,
    }

    impl Input {
        fn options(&self) -> Options {
            let mut options = Options::new();
            if let Some(bounds) = self.limits {
                options = options.limits(Limits::new(bounds.bytes, bounds.depth));
            }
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
            Err(error) => json!({ "error": error.kind().name() }),
        }
    }

    fn shown(feed: &Feed) -> Json {
        json!({
            "format": feed.format().name(),
            "title": text(feed.title()),
            "link": feed.link(),
            "entries": feed.entries().iter().map(entry).collect::<Vec<_>>(),
        })
    }

    fn entry(entry: &Entry) -> Json {
        json!({
            "id": entry.id(),
            "link": entry.link(),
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
        for (path, text) in embedded::vectors() {
            let vector: Vector = serde_json::from_str(text).unwrap();
            let options = vector.input.options();
            let whole = vector.input.text.as_str();
            for (at, _) in whole.char_indices() {
                let start = whole.get(..at).unwrap();
                if let Err(error) = read(start.as_bytes(), &options) {
                    assert!(error.at() <= start.len(), "{path} cut at {at}: {error:?}");
                }
            }
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = embedded::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(text).unwrap();
            assert_eq!(vector.component, "feed");
            assert_eq!(vector.case, path);
            (vector.expect, answer(&vector.input))
        })
        .unwrap();
    }
}
