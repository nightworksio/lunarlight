//! The shared vectors of `vectors/yaml/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `input` is `{ "text", "limits", "tags", "merge_keys", "quoting" }`.
//! `limits` is `{ "bytes", "depth", "values" }` and may be left out, and
//! then the default limits hold. `tags`, `false` where it is left out, says
//! whether a tagged scalar is read. `merge_keys`, `refused` where it is left
//! out, is the name of the `MergeKeys` a plain `<<` key is read by, and
//! `quoting`, `core` where it is left out, that of the `Quoting` an edit
//! writes a text by. A vector's case says what is asked of the text.
//!
//! - `read/…`: the one document of the text. `expect` is `{ "ok": <value>
//!   }`, or the kind of the error.
//! - `stream/…`: every document of the text. `expect` is `{ "ok":
//!   [<value>, …] }`, or the kind of the error.
//! - `where/…`: a text that is refused, and where. `expect` is `{ "ok": {
//!   "error", "at", "line" } }`: the kind, the byte from 0 and the line
//!   from 1. Only what this reader refuses of YAML is asked here. Where a
//!   text that is not YAML is refused is the parser's own answer, and no
//!   vector holds it.
//! - `node/…`: where the value at `path` is written, and how. `input`
//!   also has `path`, a list of steps. `expect` is `{ "ok": { "at",
//!   "text_at", "style", "tag" } }`: where the value starts, where its own
//!   text starts, in bytes from 0, how a text is written, `plain`,
//!   `single`, `double`, `literal` or `folded`, or `null` for any other
//!   value, and its tag as it is written, or `null`.
//! - `edit/set/…` and `edit/put/…`: the text with the scalar at `path`
//!   written as `value`, by `Yaml::set` or by `Yaml::put`. `input` also
//!   has `path`, a list of steps, and `value`: `null`, a boolean, an
//!   integer or a tagged scalar as below, a string, an array of values, or a
//!   mapping as `{ "$mapping": [[<key>, <value>], …] }`, its members in
//!   their order. `expect` is `{ "ok": <text> }`, or the kind of the error.
//! - `edit/put_at/…`: the same by `Yaml::put_at`, with `index`, that of the
//!   member the first key added goes before.
//! - `edit/push/…`, `edit/insert_at/…` and `edit/remove_at/…`: the text
//!   with `value` added to the sequence at `path`, after its last item or
//!   as the one at `index`, or without the one at `index`. Each is made on
//!   a `Yaml` read from `input.text`, and the answer is its text.
//!
//! # The shape of a value
//!
//! A null is `null`, a boolean `true` or `false`, text a string, a sequence
//! an array and a mapping an object. The order of an object's members is
//! not part of the answer.
//!
//! An integer is a number, where every reader of JSON reads it exactly:
//! from -(2^53 - 1) to 2^53 - 1. Any other is `{ "$integer": "<decimal>" }`.
//!
//! A float is always `{ "$float": "<text>" }`, so that it is never taken
//! for an integer: `nan`, `inf`, `-inf`, or a decimal that reads as that
//! double. An answer is compared as the double it is, not as its text:
//! `1000.0` and `1e3` are the same answer, any two NaNs are, and `0.0` and
//! `-0.0` are not.
//!
//! A scalar read with its tag, where `input.tags` is `true`, is `{
//! "$tagged": [<tag>, <text>] }`, the tag as it is written.
//!
//! No document of a vector has a key that starts with `$`, so the
//! tagged forms are never taken for a mapping.

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_yaml::{
        Document, Error, Limits, MergeKeys, Node, Options, Quoting, Scalar, Style, Tree, Value,
        Yaml, read, read_all,
    };
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

    /// What a vector reads.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: String,
        limits: Option<Bounds>,
        /// The steps to the value an edit writes, or a case asks where it
        /// is.
        path: Option<Vec<String>>,
        /// The index of the item an edit adds or takes out.
        index: Option<usize>,
        /// Whether tags are taken.
        #[serde(default)]
        tags: bool,
        /// The name of what a plain `<<` key is read as.
        merge_keys: Option<String>,
        /// The name of the readers an edit quotes a text for.
        quoting: Option<String>,
        /// The value an edit writes, which may be `null`.
        #[serde(default)]
        value: Json,
    }

    /// The bounds a vector reads within.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: usize,
        depth: usize,
        values: usize,
    }

    impl Input {
        fn options(&self) -> Options {
            self.limits
                .map_or_else(Options::new, |bounds| {
                    Options::new()
                        .limits(Limits::default().bytes(bounds.bytes).depth(bounds.depth))
                        .values(bounds.values)
                })
                .tags(self.tags)
                .merge_keys(
                    self.merge_keys
                        .as_deref()
                        .map_or(MergeKeys::Refused, |name| {
                            MergeKeys::named(name).expect("`merge_keys` names a way to read one")
                        }),
                )
                .quoting(self.quoting.as_deref().map_or(Quoting::Core, |name| {
                    Quoting::named(name).expect("`quoting` names readers to quote for")
                }))
        }
    }

    /// The largest integer every reader of JSON reads exactly.
    const SAFE: i64 = (1 << 53) - 1;

    /// A float, as a vector writes one.
    fn float(value: f64) -> Json {
        let text = if value.is_nan() {
            "nan".to_owned()
        } else if value.is_infinite() {
            (if value > 0.0 { "inf" } else { "-inf" }).to_owned()
        } else {
            format!("{value:?}")
        };
        json!({ "$float": text })
    }

    /// The value of `root`, as a vector writes one. A walk of its own, with
    /// a list of what is still to write, as a caller that does not trust
    /// the depth would walk it.
    fn value(root: Node<'_>) -> Json {
        /// A step of the walk.
        enum Step<'d> {
            /// Write this value.
            Write(Node<'d>),
            /// The last `usize` values written are the items of a sequence.
            Sequence(usize),
            /// The last values written are the values of these keys.
            Mapping(Vec<&'d str>),
        }
        let mut steps = vec![Step::Write(root)];
        let mut written: Vec<Json> = Vec::new();
        while let Some(step) = steps.pop() {
            match step {
                Step::Write(node) => match node.value() {
                    Value::Null => written.push(Json::Null),
                    Value::Bool(value) => written.push(json!(value)),
                    Value::Integer(value) if (-SAFE..=SAFE).contains(&value) => {
                        written.push(json!(value));
                    }
                    Value::Integer(value) => {
                        written.push(json!({ "$integer": value.to_string() }));
                    }
                    Value::Float(value) => written.push(float(value)),
                    Value::String(text) => match node.tag() {
                        Some(tag) => written.push(json!({ "$tagged": [tag, text] })),
                        None => written.push(json!(text)),
                    },
                    Value::Sequence(sequence) => {
                        steps.push(Step::Sequence(sequence.len()));
                        steps.extend(sequence.items().rev().map(Step::Write));
                    }
                    Value::Mapping(mapping) => {
                        let keys: Vec<&str> =
                            mapping.members().map(|(key, _)| key.name()).collect();
                        assert!(
                            keys.iter().all(|key| !key.starts_with('$')),
                            "a vector's document has a key that starts with `$`"
                        );
                        steps.push(Step::Mapping(keys));
                        steps.extend(mapping.members().rev().map(|(_, value)| Step::Write(value)));
                    }
                },
                Step::Sequence(count) => {
                    let items = written.split_off(written.len().saturating_sub(count));
                    written.push(Json::Array(items));
                }
                Step::Mapping(keys) => {
                    let values = written.split_off(written.len().saturating_sub(keys.len()));
                    let members: Map<String, Json> =
                        keys.into_iter().map(str::to_owned).zip(values).collect();
                    written.push(Json::Object(members));
                }
            }
        }
        written.pop().expect("the walk writes the root")
    }

    /// What a vector expects, with each float written as this runner
    /// writes the double it reads as, so that two spellings of one double
    /// are one answer.
    fn expected(expect: &mut Json) {
        let mut pending = vec![expect];
        while let Some(json) = pending.pop() {
            match json {
                Json::Object(members) if members.len() == 1 && members.contains_key("$float") => {
                    let text = members["$float"]
                        .as_str()
                        .expect("a float is written as text");
                    let read = match text {
                        "nan" => f64::NAN,
                        "inf" => f64::INFINITY,
                        "-inf" => f64::NEG_INFINITY,
                        decimal => {
                            let read: f64 = decimal.parse().expect("a float is a decimal");
                            assert!(read.is_finite(), "{decimal} is written as `inf`");
                            read
                        }
                    };
                    *json = float(read);
                }
                Json::Object(members) => pending.extend(members.values_mut()),
                Json::Array(items) => pending.extend(items.iter_mut()),
                _ => {}
            }
        }
    }

    /// The value an edit writes, as a vector writes one.
    fn tree(written: &Json) -> Tree<'_> {
        match written {
            Json::Null => Scalar::Null.into(),
            Json::Bool(value) => Scalar::Bool(*value).into(),
            Json::String(text) => Scalar::Text(text).into(),
            Json::Number(number) => Scalar::Integer(number.as_i64().expect("an integer")).into(),
            Json::Array(items) => Tree::Sequence(items.iter().map(tree).collect()),
            Json::Object(held) => {
                if let Some(pair) = held.get("$tagged") {
                    Scalar::Tagged {
                        tag: pair[0].as_str().expect("a tag is text"),
                        text: pair[1].as_str().expect("what has a tag is text"),
                    }
                    .into()
                } else if let Some(members) = held.get("$mapping") {
                    let members = members.as_array().expect("a mapping is its members");
                    Tree::Mapping(members.iter().map(pair).collect())
                } else {
                    let decimal = held["$integer"].as_str().and_then(|text| text.parse().ok());
                    Scalar::Integer(decimal.expect("an integer written as text")).into()
                }
            }
        }
    }

    /// A member of a mapping an edit writes, as a vector writes one.
    fn pair(written: &Json) -> (&str, Tree<'_>) {
        let name = written[0].as_str().expect("a key is text");
        (name, tree(&written[1]))
    }

    fn answered(answer: Result<Json, Error>) -> Json {
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let options = input.options();
        if case.starts_with("read/") {
            let document = read(&input.text, &options);
            answered(document.map(|document| value(document.root())))
        } else if case.starts_with("stream/") || case.starts_with("suite/") {
            let documents = read_all(&input.text, &options);
            answered(documents.map(|documents| {
                let values: Vec<Json> = documents.iter().map(Document::root).map(value).collect();
                Json::Array(values)
            }))
        } else if let Some(how) = case.strip_prefix("edit/") {
            let path: Vec<&str> = input.path.iter().flatten().map(String::as_str).collect();
            let value = tree(&input.value);
            let edited = Yaml::read(&input.text, &options).and_then(|mut file| {
                match how.split('/').next() {
                    Some("put") => file.put(&path, value),
                    Some("set") => file.set(&path, value),
                    Some("put_at") => {
                        let index = input.index.expect("a key is put at an index");
                        file.put_at(&path, index, value)
                    }
                    Some("push") => file.push(&path, value),
                    Some("insert_at") => {
                        let index = input.index.expect("an item is added at an index");
                        file.insert_at(&path, index, value)
                    }
                    Some("remove_at") => {
                        let index = input.index.expect("an item is taken out by its index");
                        file.remove_at(&path, index)
                    }
                    _ => panic!("{case} is no kind of edit this runner knows"),
                }?;
                Ok(file.text().to_owned())
            });
            answered(edited.map(Json::String))
        } else if case.starts_with("node/") {
            let mut path = input.path.iter().flatten();
            answered(read(&input.text, &options).map(|document| {
                let node = path
                    .try_fold(document.root(), |node, step| {
                        node.get(step)
                            .or_else(|| step.parse().ok().and_then(|index| node.item(index)))
                    })
                    .unwrap_or_else(|| panic!("{case}: the path names a value"));
                let style = node.style().map(|style| match style {
                    Style::Plain => "plain",
                    Style::Single => "single",
                    Style::Double => "double",
                    Style::Literal => "literal",
                    Style::Folded => "folded",
                    _ => panic!("{case}: a style this runner does not know"),
                });
                json!({
                    "at": node.at(),
                    "text_at": node.text_at(&input.text),
                    "style": style,
                    "tag": node.tag(),
                })
            }))
        } else if case.starts_with("where/") {
            match read(&input.text, &options) {
                Ok(document) => json!({ "ok": { "read": value(document.root()) } }),
                Err(error) => json!({ "ok": {
                    "error": error.kind(),
                    "at": error.at(),
                    "line": error.line(),
                } }),
            }
        } else {
            panic!("{case} is no kind of case this runner knows");
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/yaml"),
            "yaml",
            |mut vector: Vector<Input>| {
                expected(&mut vector.expect);
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    #[test]
    fn a_float_is_written_so_that_it_is_never_taken_for_an_integer() {
        assert_eq!(float(1000.0), json!({ "$float": "1000.0" }));
        assert_eq!(float(-0.0), json!({ "$float": "-0.0" }));
        assert_eq!(float(f64::NAN), json!({ "$float": "nan" }));
        assert_eq!(float(f64::INFINITY), json!({ "$float": "inf" }));
        assert_eq!(float(f64::NEG_INFINITY), json!({ "$float": "-inf" }));
        let mut expect = json!({ "ok": [{ "$float": "1e3" }, { "a": { "$float": "nan" } }] });
        expected(&mut expect);
        assert_eq!(
            expect,
            json!({ "ok": [{ "$float": "1000.0" }, { "a": { "$float": "nan" } }] })
        );
    }
}
