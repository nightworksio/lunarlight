//! The shared vectors of `vectors/glob/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `match/…`: `input` is `{ "glob", "deep", "confined", "classes",
//!   "questions", "escapes", "segments", "strict", "slots", "most_bytes", "most_slot",
//!   "paths" }`. `deep` says whether a `**` segment crosses directories,
//!   and `segments` whether the glob is read over paths parted by `/` or
//!   over a name, in which `/` is a character like any other, each `true`
//!   where it is left out; `confined` whether the glob is kept below its
//!   root, `classes` whether `[...]` is a class, `questions` whether `?` is
//!   any one character, `true` where it is left out, `escapes` whether `\`
//!   escapes, `strict` whether a class written wrongly is refused and
//!   `slots` whether `{name}` is a named slot, each `false` where it is
//!   left out; `most_bytes` the most bytes of a glob, 4096 where it is left
//!   out, and `most_slot` the most bytes of a path a slot takes, 255 where
//!   it is left out.
//!   `expect` is `{ "ok": { "base", "depth", "literal", "matched" } }`:
//!   the glob's base, the number of segments of every path it matches or
//!   `null` where that is not fixed, whether it holds no wildcard, and
//!   those of `paths` it matches, in their order.
//! - `characters/…`: `input` is `{ "glob" }` and the options of `match/`.
//!   `expect` is `{ "ok": <how many characters every path it matches holds
//!   as the glob writes them> }`: each that stands for itself, an escaped
//!   one as what it escapes, and each `/` that parts two segments but the
//!   one after a deep `**`.
//! - `overlap/…`: `input` is `{ "globs" }`, two globs, the options of
//!   `match/`, which read both, and `most_product`, the largest product of
//!   their lengths in bytes, each one more, that is compared, 16785409
//!   where it is left out. `expect` is `{ "ok": true }` where a path
//!   matches both, or the product is past `most_product`, and
//!   `{ "ok": false }` where no path does, whatever its length; it is the
//!   same answer either way round.
//! - `begins/…`: `input` is `{ "glob", "texts" }` and the options of
//!   `match/`. `expect` is `{ "ok": [ … ] }`, those of `texts`, in their
//!   order, that some path the glob matches could begin with.
//! - `below/…`: `input` is `{ "path" }`. `expect` is `{ "ok": null }` where
//!   the path stays below its root.
//! - `kept/…`: `input` is `{ "path" }`. `expect` is `{ "ok": [ … ] }`, the
//!   segments the path keeps, its empty and `.` segments passed over, where
//!   it stays below its root both as it is written and as it is kept; none
//!   where it names the directory itself or is empty.
//! - `captures/…`: `input` is `{ "glob", "paths", "accepts" }` and the
//!   options of `match/`. `accepts` holds, for a slot's name,
//!   `{ "texts", "after" }`: the texts a slot of that name may take, and
//!   what the rest of the path after it may be, each any where it is left
//!   out. A slot whose name it leaves out, or a vector without it, takes
//!   any text a `*` would. `expect` is
//!   `{ "ok": { "<path>": … } }`, for each of `paths`: `null` where the
//!   glob does not match it, and otherwise what each wildcard took, in the
//!   order the glob writes them, each `{ "wildcard", "text" }`, with
//!   `"name"` beside a slot's. `wildcard` is `star` for `*` and for `**`
//!   where it is no deep segment, `one` for `?`, `class`, `deep` for a deep
//!   segment, whose text for `**/` holds the `/` after each segment it
//!   took, and `slot`. Each wildcard, the first first, takes as little as
//!   the rest of the glob lets it.
//! - `word/…`: as `captures/`, of globs that hold a word, `{name:word}`,
//!   which takes the whole run of one or more characters up to white
//!   space, a `/` over paths, or the end, is a `slot` to what is taken,
//!   and is never asked of `accepts`.
//!
//! - `fill/…`: `input` is `{ "glob", "path", "from", "values" }` and the
//!   options of `match/`, which read both globs. The path is captured by
//!   `from`, the glob itself where it is left out, and the glob is filled
//!   from what it took, each slot named in `values` given its value.
//!   `expect` is `{ "ok": <the path written> }`, `{ "ok": null }` where
//!   `from` does not match the path, or the error the glob is refused with
//!   or the filling is.
//!
//! An error is its kind: `too_long`, `absolute`, `parent` or `backslash`,
//! and, read strictly, `unclosed` for a class that never closes,
//! `backward` for a range whose end is below its start and, with slots,
//! `unknown_form` for a slot of a form other than `word`; and of a filling,
//! `unfilled` for a `?`, a class or a word no capture gives a text,
//! `slash` for a text with a `/` given a wildcard within a segment,
//! `slot_too_long` for one longer than a slot takes and `untaken` for any
//! other text a wildcard does not take.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_glob::{
        Candidate, Captures, Error, Glob, Limits, MOST_BYTES, MOST_PRODUCT, MOST_SLOT, Options,
        Wildcard, kept_below, stays_below,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        glob: Option<String>,
        deep: Option<bool>,
        confined: Option<bool>,
        classes: Option<bool>,
        questions: Option<bool>,
        escapes: Option<bool>,
        segments: Option<bool>,
        strict: Option<bool>,
        slots: Option<bool>,
        most_bytes: Option<usize>,
        most_slot: Option<usize>,
        accepts: Option<BTreeMap<String, Accepted>>,
        most_product: Option<usize>,
        paths: Option<Vec<String>>,
        texts: Option<Vec<String>>,
        globs: Option<Vec<String>>,
        path: Option<String>,
        from: Option<String>,
        values: Option<BTreeMap<String, String>>,
    }

    /// What a slot of one name may take, and what may follow it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Accepted {
        texts: Option<Vec<String>>,
        after: Option<Vec<String>>,
    }

    impl Accepted {
        /// Whether a slot of its name may take `candidate`.
        fn takes(&self, candidate: Candidate<'_>) -> bool {
            let among = |texts: &Option<Vec<String>>, text: &str| {
                texts
                    .as_ref()
                    .is_none_or(|texts| texts.iter().any(|held| held == text))
            };
            among(&self.texts, candidate.as_str()) && among(&self.after, candidate.after())
        }
    }

    /// The options a vector reads its globs with.
    fn options(input: &Input) -> Options {
        Options::new()
            .deep(input.deep.unwrap_or(true))
            .confined(input.confined.unwrap_or(false))
            .classes(input.classes.unwrap_or(false))
            .questions(input.questions.unwrap_or(true))
            .escapes(input.escapes.unwrap_or(false))
            .segments(input.segments.unwrap_or(true))
            .strict(input.strict.unwrap_or(false))
            .slots(input.slots.unwrap_or(false))
            .limits(
                Limits::new()
                    .bytes(input.most_bytes.unwrap_or(MOST_BYTES))
                    .product(input.most_product.unwrap_or(MOST_PRODUCT))
                    .slot(input.most_slot.unwrap_or(MOST_SLOT)),
            )
    }

    /// Whether the two globs of an `overlap/` vector overlap, the same
    /// either way round.
    fn overlap(input: &Input) -> Result<Json, Error> {
        let globs = input.globs.as_deref().expect("the vector names two globs");
        let [one, other] = globs else {
            panic!("an overlap is of two globs");
        };
        let (one, other) = (
            Glob::with(one, options(input))?,
            Glob::with(other, options(input))?,
        );
        assert_eq!(one.overlaps(&other), other.overlaps(&one));
        Ok(json!(one.overlaps(&other)))
    }

    /// What each wildcard of a glob took of each path, under the path.
    fn captures(input: &Input) -> Result<Json, Error> {
        let text = input.glob.as_deref().expect("the vector names a glob");
        let glob = Glob::with(text, options(input))?;
        let accepts = |candidate: Candidate<'_>| {
            let accepts = input.accepts.as_ref();
            let accepted = accepts.and_then(|accepts| accepts.get(candidate.name()));
            accepted.is_none_or(|accepted| accepted.takes(candidate))
        };
        let paths = input.paths.iter().flatten();
        let taken = paths.map(|path| {
            let captures = glob.captures_with(path, accepts);
            // A path the predicate lets match is one the glob matches, and
            // without a predicate the two are the same paths.
            let matched = glob.matches(path);
            assert!(captures.is_none() || matched, "{path}");
            assert!(
                input.accepts.is_some() || captures.is_some() == matched,
                "{path}"
            );
            (
                path.clone(),
                captures.map_or(Json::Null, |found| taken(&found)),
            )
        });
        Ok(Json::Object(taken.collect()))
    }

    /// What each wildcard took, as a vector writes it.
    fn taken(captures: &Captures<'_>) -> Json {
        let each = captures.iter().map(|capture| {
            let text = capture.as_str();
            match capture.wildcard() {
                Wildcard::Star => json!({ "wildcard": "star", "text": text }),
                Wildcard::One => json!({ "wildcard": "one", "text": text }),
                Wildcard::Class => json!({ "wildcard": "class", "text": text }),
                Wildcard::Deep => json!({ "wildcard": "deep", "text": text }),
                Wildcard::Slot(name) => json!({ "wildcard": "slot", "name": name, "text": text }),
                other => panic!("{other:?} has no word in a vector"),
            }
        });
        Json::Array(each.collect())
    }

    /// The path a glob writes back from what it, or the glob `from`, took
    /// of the vector's path.
    fn fill(input: &Input) -> Result<Json, Error> {
        let text = input.glob.as_deref().expect("the vector names a glob");
        let glob = Glob::with(text, options(input))?;
        let from = input
            .from
            .as_deref()
            .map_or(Ok(glob.clone()), |from| Glob::with(from, options(input)))?;
        let path = input.path.as_deref().expect("the vector names a path");
        let Some(captures) = from.captures(path) else {
            return Ok(Json::Null);
        };
        let values: Vec<(&str, &str)> = input
            .values
            .iter()
            .flatten()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let written = glob.fill(&captures, &values)?;
        // What is written is a path the glob matches.
        assert!(glob.matches(&written), "{written}");
        Ok(json!(written))
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let answered = if case.starts_with("match/") {
            let text = input.glob.as_deref().expect("the vector names a glob");
            Glob::with(text, options(input)).map(|glob| {
                let paths = input.paths.iter().flatten();
                let matched: Vec<&String> = paths.filter(|path| glob.matches(path)).collect();
                json!({
                    "base": glob.base(),
                    "depth": glob.depth(),
                    "literal": glob.is_literal(),
                    "matched": matched,
                })
            })
        } else if case.starts_with("characters/") {
            let text = input.glob.as_deref().expect("the vector names a glob");
            Glob::with(text, options(input)).map(|glob| json!(glob.literal_characters()))
        } else if case.starts_with("begins/") {
            let text = input.glob.as_deref().expect("the vector names a glob");
            Glob::with(text, options(input)).map(|glob| {
                let texts = input.texts.iter().flatten();
                json!(
                    texts
                        .filter(|text| glob.could_match(text))
                        .collect::<Vec<_>>()
                )
            })
        } else if case.starts_with("overlap/") {
            overlap(input)
        } else if case.starts_with("captures/") || case.starts_with("word/") {
            captures(input)
        } else if case.starts_with("fill/") {
            fill(input)
        } else if case.starts_with("below/") {
            let path = input.path.as_deref().expect("the vector names a path");
            stays_below(path).map(|()| Json::Null)
        } else if case.starts_with("kept/") {
            let path = input.path.as_deref().expect("the vector names a path");
            kept_below(path).map(|kept| {
                // What is kept, joined, is kept as itself.
                assert_eq!(kept_below(&kept.join("/")).as_ref(), Ok(&kept), "{path}");
                json!(kept)
            })
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/glob"),
            "glob",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
