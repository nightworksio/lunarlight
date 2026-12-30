//! The shared vectors of `vectors/crawl/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is the directory its path begins with.
//!
//! - `robots/…`: `input` is `{ "text", "status", "agent", "grouping",
//!   "limits", "paths" }`: the text of a robots.txt, the status it was
//!   answered with, `200` where it is left out, and `null` for no answer at
//!   all; the crawler's product token or user agent; `"named"` or
//!   `"merged"`, `"named"` where it is left out; the limits, which may be
//!   left out; and the paths asked about. `expect` is `{ "ok": {
//!   "availability", "cut", "skipped", "sitemaps", "named", "crawl_delay_ms",
//!   "verdicts" } }`: `"read"`, `"unavailable"` or `"unreachable"`; whether
//!   the text went on past its bytes; how many rules were not read; the
//!   sitemaps it names; whether a group names the crawler; the crawl delay
//!   in milliseconds, or `null`; and for each path `{ "path", "allowed",
//!   "by", "rule" }`, `by` one of `"matched"`, `"unmatched"`,
//!   `"robots_txt"`, `"unavailable"`, `"unreachable"`, `"too_long"` and
//!   `"spent"`, and `rule` the rule that decided as `{ "allow", "pattern",
//!   "line" }`, or `null`.
//! - `sitemap/read/…`: `input` is `{ "text" }` or `{ "base64" }`, where the
//!   bytes are not UTF-8, with `"limits"`, which may be left out, and
//!   `"url"`, the URL the sitemap was read from, which may be left out too.
//!   `expect` is `{ "ok": { "index", "skipped", "entries" } }`, each entry
//!   `{ "loc", "lastmod", "changefreq", "priority", "images" }`, a text it
//!   does not say `null`, and with a `url`, `"within"`, whether its address
//!   is within the sitemap's site; or the kind of the refusal: `too_large`, `encoding`,
//!   `xml`, `too_deep`, `not_a_sitemap` or `too_many`, with `"line"`, the
//!   line its byte is on, for every kind but `xml`, whose byte each reader
//!   says for itself.
//! - `sitemap/write/…`: `input` is `{ "index", "entries" }`, `index`
//!   `false` where it is left out and each entry as read, where every key
//!   but `loc` may be left out. `expect` is `{ "ok": <the text written> }`,
//!   or the kind of the refusal: `unwritable`, `too_many` or `too_large`.
//!
//! The limits are `{ "bytes", "rules", "rule_bytes", "wildcards",
//! "path_bytes", "steps", "sitemap_bytes", "entries" }`, each the default
//! where it is left out.
//!
//! # Where the cases come from
//!
//! The cases of `robots/rfc-9309/` are RFC 9309's own: `simple-example-…`
//! is the file of its section 5.1 asked for each crawler it names,
//! `longest-match` its section 5.2, `groups-that-name-one-crawler-merge`
//! the example of section 2.2.1, the percent-encodings those of the table
//! in section 2.2.2, `comments-are-not-read`, the wildcards and the
//! encoded `$` and `*` the examples of section 2.2.3, and the statuses
//! those of section 2.3.1. The cases of `sitemap/read/urlset` and
//! `sitemap/read/sitemapindex` are the examples of the sitemap protocol,
//! version 0.9. `robots/bounds/rules-made-to-backtrack-…` count the steps a
//! question takes, which every implementation counts alike: one for each
//! turn of the matcher over a byte of the path, and one for each `*` left
//! at the end of a rule once the path is spent.

#[cfg(test)]
mod runner {
    use lunarlight_crawl::{Entry, Grouping, Limits, Robots, Sitemap, Verdict};
    use lunarlight_testkit::vectors::described::unbase64;
    use lunarlight_testkit::vectors::{Vector, error_on_line};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// `vectors/crawl/`, read when each test runs.
    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/crawl");

    /// The limits a vector sets, each the default where it is left out.
    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: Option<usize>,
        rules: Option<usize>,
        rule_bytes: Option<usize>,
        wildcards: Option<usize>,
        path_bytes: Option<usize>,
        steps: Option<usize>,
        sitemap_bytes: Option<usize>,
        entries: Option<usize>,
    }

    impl Bounds {
        fn limits(&self) -> Limits {
            let default = Limits::new();
            default
                .bytes(self.bytes.unwrap_or(default.most_bytes()))
                .rules(self.rules.unwrap_or(default.most_rules()))
                .rule_bytes(self.rule_bytes.unwrap_or(default.most_rule_bytes()))
                .wildcards(self.wildcards.unwrap_or(default.most_wildcards()))
                .path_bytes(self.path_bytes.unwrap_or(default.most_path_bytes()))
                .steps(self.steps.unwrap_or(default.most_steps()))
                .sitemap_bytes(self.sitemap_bytes.unwrap_or(default.most_sitemap_bytes()))
                .entries(self.entries.unwrap_or(default.most_entries()))
        }
    }

    /// What a vector of `robots/` reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        text: String,
        #[serde(default)]
        status: Status,
        agent: String,
        #[serde(default)]
        grouping: Option<String>,
        #[serde(default)]
        limits: Bounds,
        paths: Vec<String>,
    }

    /// The status the file was answered with, `null` where it could not be
    /// reached, and `200` where a vector names none.
    #[derive(Deserialize)]
    #[serde(transparent)]
    struct Status(Option<u16>);

    impl Default for Status {
        fn default() -> Self {
            Self(Some(200))
        }
    }

    /// What a vector of `sitemap/read/` reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fetched {
        text: Option<String>,
        base64: Option<String>,
        #[serde(default)]
        limits: Bounds,
        url: Option<String>,
    }

    /// An entry as a vector writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        loc: String,
        lastmod: Option<String>,
        changefreq: Option<String>,
        priority: Option<String>,
        #[serde(default)]
        images: Vec<String>,
    }

    /// What a vector of `sitemap/write/` reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ToWrite {
        #[serde(default)]
        index: bool,
        entries: Vec<Written>,
    }

    fn input<T: for<'de> Deserialize<'de>>(input: Json) -> T {
        serde_json::from_value(input).expect("the input is of its kind's shape")
    }

    fn robots(asked: &Asked) -> Json {
        let limits = asked.limits.limits();
        let robots = match asked.status.0 {
            Some(status) => Robots::answered(status, &asked.text, limits),
            None => Robots::unreachable(),
        };
        let grouping = match asked.grouping.as_deref() {
            None | Some("named") => Grouping::Named,
            Some("merged") => Grouping::Merged,
            Some(other) => panic!("no grouping is called {other}"),
        };
        let agent = robots.agent(&asked.agent, grouping);
        let verdicts: Vec<Json> = asked
            .paths
            .iter()
            .map(|path| {
                let verdict: Verdict<'_> = agent.check(path);
                let rule = verdict.rule().map(|rule| {
                    json!({ "allow": rule.allows(), "pattern": rule.pattern(), "line": rule.line() })
                });
                json!({ "path": path, "allowed": verdict.allowed(), "by": verdict.name(), "rule": rule })
            })
            .collect();
        let delay = agent
            .crawl_delay()
            .map(|delay| u64::try_from(delay.as_millis()).expect("a delay is within u64"));
        json!({ "ok": {
            "availability": robots.availability().name(),
            "cut": robots.cut(),
            "skipped": robots.skipped(),
            "sitemaps": robots.sitemaps(),
            "named": agent.named(),
            "crawl_delay_ms": delay,
            "verdicts": verdicts,
        } })
    }

    fn entry(entry: &Entry) -> Json {
        json!({
            "loc": entry.loc(),
            "lastmod": entry.lastmod(),
            "changefreq": entry.changefreq(),
            "priority": entry.priority(),
            "images": entry.images(),
        })
    }

    fn read(fetched: Fetched) -> Json {
        let bytes = match (fetched.text, fetched.base64) {
            (Some(text), None) => text.into_bytes(),
            (None, Some(written)) => unbase64(&written).expect("the base64 is base64"),
            _ => panic!("a sitemap is a text or base64"),
        };
        match Sitemap::read(&bytes, fetched.limits.limits()) {
            Ok(sitemap) => {
                let entries = sitemap.entries().iter().map(|listed| {
                    let mut said = entry(listed);
                    if let (Some(url), Json::Object(fields)) = (&fetched.url, &mut said) {
                        fields.insert("within".to_owned(), json!(sitemap.within(url, listed)));
                    }
                    said
                });
                json!({ "ok": {
                    "index": sitemap.is_index(),
                    "skipped": sitemap.skipped(),
                    "entries": entries.collect::<Vec<_>>(),
                } })
            }
            Err(error) => {
                error_on_line(error.kind(), (error.kind() != "xml").then(|| error.line()))
            }
        }
    }

    fn write(asked: ToWrite) -> Json {
        let entries = asked
            .entries
            .into_iter()
            .map(|written| {
                let mut entry = Entry::new(written.loc);
                if let Some(lastmod) = written.lastmod {
                    entry = entry.with_lastmod(lastmod);
                }
                if let Some(changefreq) = written.changefreq {
                    entry = entry.with_changefreq(changefreq);
                }
                if let Some(priority) = written.priority {
                    entry = entry.with_priority(priority);
                }
                written.images.into_iter().fold(entry, Entry::with_image)
            })
            .collect();
        let sitemap = if asked.index {
            Sitemap::index(entries)
        } else {
            Sitemap::urls(entries)
        };
        match sitemap.write() {
            Ok(text) => json!({ "ok": text }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The answer to the vector of `case`, as a vector holds it.
    fn answer(case: &str, given: Json) -> Json {
        if case.starts_with("robots/") {
            robots(&input(given))
        } else if case.starts_with("sitemap/read/") {
            read(input(given))
        } else if case.starts_with("sitemap/write/") {
            write(input(given))
        } else {
            panic!("no kind of case is {case}")
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(VECTORS, "crawl", |vector: Vector| {
            let answered = answer(&vector.case, vector.input);
            (vector.expect, answered)
        })
        .unwrap();
    }
}
