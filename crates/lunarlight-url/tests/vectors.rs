//! The shared vectors of `vectors/url/`, run through this crate.
//!
//! # The shape
//!
//! A case's directory says what it asks, and its input is a list, each of
//! whose items is answered in turn:
//!
//! - `wpt/parse/…`: `input` is `{ "cases": [{ "input": <text>, "base":
//!   <text or null>, "origin": <bool> }, …] }`, and each text is read as a
//!   URL, against its base where it has one. It is answered with the parts
//!   a `URL` shows, `{ "href", "protocol", "username", "password", "host",
//!   "hostname", "port", "pathname", "search", "hash" }`, each a text as
//!   the URL Standard's API writes it, and `"origin"` beside them where the
//!   case asks for it; or with `null` where the text is no URL. The login
//!   is answered whole here, as the standard writes it.
//! - `parse/…`: as `wpt/parse/`, of texts the web-platform-tests ask
//!   nothing of, each held to the standard.
//! - `wpt/host/…`: `input` is `{ "hosts": [<text>, …] }`, and each is read
//!   as the host of `https://<text>/x`, which is answered with its `href`,
//!   or `null` where it is no URL.
//! - `shown/…`: `input` is `{ "urls": [<text>, …] }`, and each URL is
//!   answered as it is shown, its login, its query, a fragment of
//!   parameters and a key in its path, where it has one, as `[REDACTED]`,
//!   or `null` where the text is no URL.
//! - `long/…`: `input` is `{ "urls": [{ "head": <text>, "run": <text>,
//!   "times": <count>, "tail": <text> }, …] }`, and each is the text of
//!   its head, its run written so many times and its tail, which is kept
//!   out of the file for its length. It is answered with the length in
//!   bytes of the URL's `href`, with `"too_long"` where the text is
//!   refused for its length, or with `null` where it is refused otherwise.
//! - `slice/…`: `input` is `{ "url": <text>, "runs": [{ "from": <place or
//!   null>, "to": <place or null> }, …] }`, a place the name of a
//!   `Position` in `snake_case`, as `before_host`, and `null` the start or
//!   the end of the URL. Each run is answered with `{ "slice", "exposed" }`,
//!   the run of the URL's text as `slice` and as `expose_slice` give it, each
//!   `null` where it gives none.
//! - `origin/…`: `input` is `{ "pairs": [[<text>, <text>], …] }`, two URLs
//!   each, answered with `{ "tuples": [<bool>, <bool>], "same": <bool> }`:
//!   whether the origin of each is a tuple, and whether the two are the same
//!   origin.
//!
//! `expect` is `{ "ok": [<answer>, …] }`, an answer for each item in turn.
//! The cases of `wpt/` are the web-platform-tests', written into vectors
//! by `vectors/url/wpt/convert.py`, which says which were left out and why.

#[cfg(test)]
mod runner {
    use std::ops::Bound;

    use lunarlight_testkit::vectors::Vector;
    use lunarlight_url::{Error, Position, Url};
    use serde_json::{Map, Value as Json, json};

    /// A part the standard's API writes with its mark, `?` or `#`, where it
    /// is not empty.
    fn marked(mark: &str, part: Option<&str>) -> String {
        part.filter(|part| !part.is_empty())
            .map_or_else(String::new, |part| format!("{mark}{part}"))
    }

    /// The parts a `URL` shows, as the standard's API writes them.
    fn parts(url: &Url, origin: bool) -> Json {
        let hostname = url.host_str().unwrap_or_default().to_owned();
        let port = url.port().map_or_else(String::new, |port| port.to_string());
        let host = if port.is_empty() {
            hostname.clone()
        } else {
            format!("{hostname}:{port}")
        };
        let login = url.userinfo();
        let mut parts = Map::new();
        for (name, value) in [
            ("href", url.expose_href().to_owned()),
            ("protocol", format!("{}:", url.scheme())),
            (
                "username",
                login
                    .map(|login| login.expose_username().to_owned())
                    .unwrap_or_default(),
            ),
            (
                "password",
                login
                    .and_then(|login| login.expose_password())
                    .unwrap_or_default()
                    .to_owned(),
            ),
            ("host", host),
            ("hostname", hostname),
            ("port", port),
            ("pathname", url.path().to_owned()),
            ("search", marked("?", url.query())),
            ("hash", marked("#", url.fragment())),
        ] {
            parts.insert(name.to_owned(), json!(value));
        }
        if origin {
            parts.insert("origin".to_owned(), json!(url.origin().to_string()));
        }
        Json::Object(parts)
    }

    fn parsed(case: &Json) -> Json {
        let input = case["input"].as_str().unwrap();
        let url = match case["base"].as_str() {
            Some(base) => Url::parse(base).and_then(|base| base.join(input)),
            None => Url::parse(input),
        };
        url.map_or(Json::Null, |url| parts(&url, case["origin"] == true))
    }

    /// The text of an item of `long/`: its head, its run written so many
    /// times, and its tail.
    fn written(item: &Json) -> String {
        let times = usize::try_from(item["times"].as_u64().unwrap()).unwrap();
        let run = item["run"].as_str().unwrap().repeat(times);
        let (head, tail) = (
            item["head"].as_str().unwrap(),
            item["tail"].as_str().unwrap(),
        );
        format!("{head}{run}{tail}")
    }

    fn long(item: &Json) -> Json {
        match Url::parse(&written(item)) {
            Ok(url) => json!(url.expose_href().len()),
            Err(Error::TooLong) => json!("too_long"),
            Err(_) => Json::Null,
        }
    }

    /// Every place, by the name the vectors give it.
    const PLACES: [(&str, Position); 16] = [
        ("before_scheme", Position::BeforeScheme),
        ("after_scheme", Position::AfterScheme),
        ("before_username", Position::BeforeUsername),
        ("after_username", Position::AfterUsername),
        ("before_password", Position::BeforePassword),
        ("after_password", Position::AfterPassword),
        ("before_host", Position::BeforeHost),
        ("after_host", Position::AfterHost),
        ("before_port", Position::BeforePort),
        ("after_port", Position::AfterPort),
        ("before_path", Position::BeforePath),
        ("after_path", Position::AfterPath),
        ("before_query", Position::BeforeQuery),
        ("after_query", Position::AfterQuery),
        ("before_fragment", Position::BeforeFragment),
        ("after_fragment", Position::AfterFragment),
    ];

    /// The place `named` names, or none where it is `null`.
    fn place(named: &Json) -> Option<Position> {
        let named = named.as_str()?;
        let found = PLACES.iter().find(|(name, _)| *name == named);
        let (_, position) = found.unwrap_or_else(|| panic!("{named} is no place"));
        Some(*position)
    }

    fn sliced(url: &Url, run: &Json) -> Json {
        let from = place(&run["from"]).map_or(Bound::Unbounded, Bound::Included);
        let to = place(&run["to"]).map_or(Bound::Unbounded, Bound::Excluded);
        json!({ "slice": url.slice((from, to)), "exposed": url.expose_slice((from, to)) })
    }

    fn origins(pair: &Json) -> Json {
        let [one, other] =
            [0, 1].map(|at: usize| Url::parse(pair[at].as_str().unwrap()).unwrap().origin());
        json!({
            "tuples": [one.is_tuple(), other.is_tuple()],
            "same": one.same_origin(&other),
        })
    }

    fn texts(input: &Json, key: &str) -> Vec<String> {
        serde_json::from_value(input[key].clone()).unwrap()
    }

    fn answer_case(case: &str, input: &Json) -> Json {
        let answers: Vec<Json> = if case.starts_with("wpt/parse/") || case.starts_with("parse/") {
            input["cases"]
                .as_array()
                .unwrap()
                .iter()
                .map(parsed)
                .collect()
        } else if case.starts_with("wpt/host/") {
            texts(input, "hosts")
                .iter()
                .map(|host| {
                    Url::parse(&format!("https://{host}/x"))
                        .map_or(Json::Null, |url| json!(url.expose_href()))
                })
                .collect()
        } else if case.starts_with("long/") {
            input["urls"].as_array().unwrap().iter().map(long).collect()
        } else if case.starts_with("slice/") {
            let url = Url::parse(input["url"].as_str().unwrap()).unwrap();
            let runs = input["runs"].as_array().unwrap();
            runs.iter().map(|run| sliced(&url, run)).collect()
        } else if case.starts_with("origin/") {
            let pairs = input["pairs"].as_array().unwrap();
            pairs.iter().map(origins).collect()
        } else if case.starts_with("shown/") {
            texts(input, "urls")
                .iter()
                .map(|text| Url::parse(text).map_or(Json::Null, |url| json!(url.to_string())))
                .collect()
        } else {
            panic!("{case}: no such kind of case")
        };
        json!({ "ok": answers })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/url"),
            "url",
            |vector: Vector| {
                let answer = answer_case(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered >= 57);
    }
}
