//! The shared vectors of `vectors/jsonld/`, run through this crate.
//!
//! They hold where a page's JSON-LD blocks are and what each says, the
//! things the blocks describe, the types each node is of, ISO 8601
//! durations read and written, and JSON written into a script element.
//!
//! # The shapes
//!
//! - `read/…`: `input` is `{ "html", "options" }`, the page and, where it
//!   is given, any of `page_bytes`, `html_depth`, `depth`, `json` (`{
//!   "bytes", "depth" }`, the limits each block's JSON is read within) and
//!   `vocabularies` (a list of IRIs), each left out the reader's own (10
//!   MiB, 512, 6, `json`'s own and schema.org's two). `expect` is `{ "ok": {
//!   "blocks", "skipped", "stop", "nodes" } }`: each block as `{ "span",
//!   "text" }`, where its text is in the page in bytes and the text its JSON
//!   is read from; each block that is not JSON as `{ "block", "error",
//!   "at" }`, its index, `json`'s kind and the byte of its text the
//!   refusal is at; where reading the page stopped, `{ "error", "at",
//!   "line", "limit" }` with `too_large`, `too_deep` or `syntax`, the byte of
//!   the page, its line from 1 and the limit it passed, left out for
//!   `syntax`, or `null`; and each node, in order, as `{ "block", "depth", "path", "types" }`, the
//!   path a list of keys and indexes from its block's own value.
//! - `is/…`: `input` is `{ "html", "name", "options" }`, and `expect` is
//!   `{ "ok": [ { "block", "path" } ] }`, each node of that type, in order.
//! - `duration/read/…`: `input` is `{ "text" }`, and `expect` is `{ "ok":
//!   "<nanoseconds>" }`, the length in decimal, or `{ "error" }` with
//!   `syntax`, `calendar` or `too_long`.
//! - `duration/write/…`: `input` is `{ "nanoseconds" }`, a length in
//!   decimal, and `expect` is `{ "ok": <the duration written> }`.
//! - `script/…`: `input` is `{ "json", "limits" }`, a JSON text and, where
//!   they are given, `{ "bytes", "depth" }` of the limits it is read within,
//!   and `expect` is `{ "ok": { "text", "element" } }`, what `script_text`
//!   and `script` write, or `{ "error" }` with `json`'s kind.
//!
//! # Where the cases come from
//!
//! The pages are written as sites write them, with a recipe, a product, a
//! web page's graph and its breadcrumbs, and as careless and hostile pages
//! are: a block broken by a `</script` in a string, a `&quot;` in a
//! string and in place of its quotes, a raw line end or a comma too many,
//! a script in a comment, in raw text and in SVG, a page cut off in a tag,
//! one nested past the bound and one past its bytes, a byte past the bound
//! in the middle of a character. Each span was counted on the page as it
//! was built, each text taken as it is written where it is JSON and read by
//! Python's `html.unescape` where it is not, with the repair the crate
//! makes, and each node found by a walk of Python's own, written from what
//! the crate documents. Every
//! refusal of a block's JSON was worked out by hand from `json`'s rules, and
//! Python refuses each of those blocks too.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_json::{Limits as JsonLimits, Step};
    use lunarlight_jsonld::{
        Limits, Node, Options, Page, read, read_duration, script, script_text, write_duration,
    };
    use lunarlight_testkit::vectors::{Bounds, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Set {
        page_bytes: Option<usize>,
        html_depth: Option<usize>,
        depth: Option<usize>,
        json: Option<Bounds>,
        vocabularies: Option<Vec<String>>,
    }

    impl Set {
        fn options(self) -> Options {
            let mut limits = Limits::new();
            if let Some(bytes) = self.page_bytes {
                limits = limits.page_bytes(bytes);
            }
            if let Some(depth) = self.html_depth {
                limits = limits.html_depth(depth);
            }
            if let Some(depth) = self.depth {
                limits = limits.depth(depth);
            }
            limits = limits.json(Bounds::set(self.json, JsonLimits::bytes, JsonLimits::depth));
            let mut options = Options::new().limits(limits);
            if let Some(iris) = self.vocabularies {
                options = options.vocabularies(iris);
            }
            options
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        html: String,
        #[serde(default)]
        options: Set,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Is {
        html: String,
        name: String,
        #[serde(default)]
        options: Set,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Length {
        nanoseconds: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        json: String,
        limits: Option<Bounds>,
    }

    /// The path of `node` from its block's own value.
    fn path(node: &Node<'_>) -> Json {
        node.json()
            .path()
            .into_iter()
            .map(|step| match step {
                Step::Key(key) => json!(key),
                Step::Index(index) => json!(index),
            })
            .collect()
    }

    fn page(page: &Page) -> Json {
        let data = page.data();
        let blocks: Vec<Json> = page
            .blocks()
            .iter()
            .map(|block| {
                let span = block.span();
                json!({ "span": [span.start, span.end], "text": block.text() })
            })
            .collect();
        let skipped: Vec<Json> = data
            .skipped()
            .map(
                |(block, error)| json!({ "block": block, "error": error.kind(), "at": error.at() }),
            )
            .collect();
        let nodes: Vec<Json> = data
            .nodes()
            .iter()
            .map(|node| {
                json!({
                    "block": node.block(),
                    "depth": node.depth(),
                    "path": path(node),
                    "types": node.types(),
                })
            })
            .collect();
        let stop = page.stop().map(|stop| {
            let mut fields = json!({ "error": stop.kind(), "at": stop.at(), "line": stop.line() });
            if let Some(limit) = stop.reason().limit() {
                fields["limit"] = json!(limit);
            }
            fields
        });
        json!({ "ok": { "blocks": blocks, "skipped": skipped, "stop": stop, "nodes": nodes } })
    }

    fn answer(case: &str, given: Json) -> Json {
        let kind = case.rsplit_once('/').map_or(case, |(kind, _)| kind);
        let kind = ["read", "is", "duration/read", "duration/write", "script"]
            .into_iter()
            .find(|known| kind == *known || kind.starts_with(&format!("{known}/")))
            .unwrap_or_else(|| panic!("{case}: no such kind of case"));
        match kind {
            "read" => {
                let Read { html, options } = serde_json::from_value(given).unwrap();
                page(&read(&html, &options.options()))
            }
            "is" => {
                let Is {
                    html,
                    name,
                    options,
                } = serde_json::from_value(given).unwrap();
                let page = read(&html, &options.options());
                let data = page.data();
                let found: Vec<Json> = data
                    .nodes()
                    .iter()
                    .filter(|node| node.is(&name))
                    .map(|node| json!({ "block": node.block(), "path": path(node) }))
                    .collect();
                json!({ "ok": found })
            }
            "duration/read" => {
                let Text { text } = serde_json::from_value(given).unwrap();
                match read_duration(&text) {
                    Ok(duration) => json!({ "ok": duration.as_nanos().to_string() }),
                    Err(error) => json!({ "error": error.kind() }),
                }
            }
            "duration/write" => {
                let Length { nanoseconds } = serde_json::from_value(given).unwrap();
                let nanoseconds: u128 = nanoseconds.parse().unwrap();
                let duration = Duration::new(
                    u64::try_from(nanoseconds / 1_000_000_000).unwrap(),
                    u32::try_from(nanoseconds % 1_000_000_000).unwrap(),
                );
                json!({ "ok": write_duration(duration) })
            }
            _ => {
                let Written { json: text, limits } = serde_json::from_value(given).unwrap();
                let limits = Bounds::set(limits, JsonLimits::bytes, JsonLimits::depth);
                match (script_text(&text, limits), script(&text, limits)) {
                    (Ok(text), Ok(element)) => {
                        json!({ "ok": { "text": text, "element": element } })
                    }
                    (Err(error), Err(same)) => {
                        assert_eq!(error.at(), same.at(), "{case}: both refuse alike");
                        assert_eq!(error.kind(), same.kind(), "{case}: both refuse alike");
                        json!({ "error": error.kind() })
                    }
                    _ => panic!("{case}: one writes and the other refuses"),
                }
            }
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/jsonld"),
            "jsonld",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
