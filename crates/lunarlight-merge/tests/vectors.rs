//! The shared vectors of `vectors/merge/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is its first directory.
//!
//! - `keyed/…`: `input` holds `base`, `ours` and `theirs`, each an object
//!   of keys and what the map holds for them, and may hold `judge`,
//!   `equal` unless it says `digest`. Under `equal` a value is any JSON
//!   value, and two are the same where they are equal as JSON, a number
//!   compared as it is written. So a number of such a case is an integer
//!   of at most 2^53 − 1 in size: a float, or an integer past that, is
//!   one value in one language and two in another (`1` and `1.0`), and
//!   the runner refuses a vector that holds one. Under
//!   `digest` a side's value is a text and the base holds the digest of
//!   each value as it was: a text's digest is the text up to its first
//!   `DIGEST_CUT` of the crate's `tables.json`, or all of it where it has
//!   none, a side changed a key where its value's digest is not the
//!   base's, and two values are the same where their digests are.
//!   `expect` is `{ "ok": { "merged", "conflicts" } }`: the object of every
//!   key that is settled, and every conflict in the order of the keys'
//!   bytes of UTF-8, as `{ "key", "kind" }` with `base`, `ours` and
//!   `theirs`, each only where its map holds the key, and `deleted`, `ours`
//!   or `theirs`, where the kind is `edited_and_deleted`. A kind is
//!   `both_edited`, `edited_and_deleted` or `both_added`.
//! - `text/…`: `input` holds `base`, `ours` and `theirs`, each a text, and
//!   may hold `limits`, either of `lines` and `edits`, each the most
//!   merged, the rest their defaults; and `markers`, `{ "ours", "theirs" }`
//!   with `base` where the base's lines are written, the labels of the
//!   markers, `ours` and `theirs` with no base where it holds none.
//!   `expect` is `{ "ok": { "clean", "hunks", "written" } }`: whether every
//!   part is settled, every part as `{ "clean" }`, its text, or as
//!   `{ "base", "ours", "theirs" }`, a conflict's lines in each text, and
//!   the merge written with its conflicts between markers.
//!
//! An error is its kind, `too_many_lines` or `too_many_edits`, and names
//! `version` beside it: `base`, `ours` or `theirs`, the text that has too
//! many lines or the side that differs from the base by too many.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_merge::{
        Conflict, Equal, Hunk, Judge, Limits, Markers, TextOptions, merge, merge_text,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        base: Json,
        ours: Json,
        theirs: Json,
        judge: Option<String>,
        limits: Option<Bounds>,
        markers: Option<Labels>,
    }

    /// The limits a vector sets, each its default where it sets none.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        lines: Option<usize>,
        edits: Option<usize>,
    }

    impl Bounds {
        fn limits(&self) -> Limits {
            let mut limits = Limits::new();
            if let Some(lines) = self.lines {
                limits = limits.lines(lines);
            }
            if let Some(edits) = self.edits {
                limits = limits.edits(edits);
            }
            limits
        }
    }

    /// The labels a vector writes its markers with.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Labels {
        ours: String,
        theirs: String,
        base: Option<String>,
    }

    /// A base that holds the digest of each value as it was, as the vectors
    /// of `keyed/digest/` are judged: a text's digest is the text up to the
    /// first `cut` in it.
    struct Digest {
        cut: String,
    }

    impl Digest {
        /// The digest the crate's `tables.json` names.
        fn named() -> Self {
            let tables: Json = serde_json::from_str(include_str!("../tables.json")).unwrap();
            assert_eq!(tables["DIGEST"], "first-word");
            let cut = tables["DIGEST_CUT"].as_str().unwrap().to_owned();
            Self { cut }
        }

        /// The digest of `text`.
        fn of<'t>(&self, text: &'t str) -> &'t str {
            text.split(self.cut.as_str()).next().unwrap()
        }
    }

    impl Judge<String, String, String> for Digest {
        fn changed(&self, _: &String, base: Option<&String>, side: Option<&String>) -> bool {
            base.map(String::as_str) != side.map(|side| self.of(side))
        }

        fn same(&self, a: &String, b: &String) -> bool {
            self.of(a) == self.of(b)
        }
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: Input) -> Json {
        if case.starts_with("keyed/") {
            keyed(input)
        } else if case.starts_with("text/") {
            text(&input)
        } else {
            panic!("{case} is no kind of case this runner knows");
        }
    }

    /// The vector's maps merged, as its judge tells a change.
    fn keyed(input: Input) -> Json {
        assert!(input.limits.is_none() && input.markers.is_none());
        let maps = [input.base, input.ours, input.theirs];
        match input.judge.as_deref() {
            None | Some("equal") => {
                maps.iter().for_each(as_written);
                let [base, ours, theirs] = maps.map(map::<Json>);
                merged(merge(&base, &ours, &theirs, &Equal))
            }
            Some("digest") => {
                let [base, ours, theirs] = maps.map(map::<String>);
                merged(merge(&base, &ours, &theirs, &Digest::named()))
            }
            Some(judge) => panic!("{judge} is no judge this runner knows"),
        }
    }

    /// The largest integer every language reads as itself.
    const EXACT: u64 = (1 << 53) - 1;

    /// Refuses a value of the `equal` judge that holds a number not every
    /// language reads as written: a float, which JavaScript reads as the
    /// integer it equals, or an integer past [`EXACT`], which it reads as
    /// a neighbour.
    fn as_written(value: &Json) {
        match value {
            Json::Number(number) => assert!(
                number.as_i64().is_some_and(|n| n.unsigned_abs() <= EXACT),
                "{number} is kept out of the corpus: only an integer of at most \
                 2^53 - 1 in size is compared alike in every language"
            ),
            Json::Array(items) => items.iter().for_each(as_written),
            Json::Object(members) => members.values().for_each(as_written),
            _ => {}
        }
    }

    /// The map `object` writes.
    fn map<V: serde::de::DeserializeOwned>(object: Json) -> BTreeMap<String, V> {
        serde_json::from_value(object).expect("a map is an object of its keys")
    }

    /// A merge of maps, as a vector writes it.
    fn merged<B, V>(merged: lunarlight_merge::Merged<String, B, V>) -> Json
    where
        B: Into<Json>,
        V: Into<Json>,
    {
        let conflicts: Vec<Json> = merged.conflicts.into_iter().map(conflict).collect();
        let settled: serde_json::Map<String, Json> = merged
            .merged
            .into_iter()
            .map(|(key, value)| (key, value.into()))
            .collect();
        json!({ "ok": { "merged": settled, "conflicts": conflicts } })
    }

    /// A conflict, as a vector writes it.
    fn conflict<B: Into<Json>, V: Into<Json>>(conflict: Conflict<String, B, V>) -> Json {
        let mut written = json!({ "key": conflict.key, "kind": conflict.kind.name() });
        if let Some(deleted) = conflict.kind.deleted() {
            written["deleted"] = json!(deleted.name());
        }
        if let Some(base) = conflict.base {
            written["base"] = base.into();
        }
        if let Some(ours) = conflict.ours {
            written["ours"] = ours.into();
        }
        if let Some(theirs) = conflict.theirs {
            written["theirs"] = theirs.into();
        }
        written
    }

    /// The vector's texts merged, and written with its markers.
    fn text(input: &Input) -> Json {
        assert!(input.judge.is_none());
        let of = |text: &Json| text.as_str().expect("a text is a string").to_owned();
        let (base, ours, theirs) = (of(&input.base), of(&input.ours), of(&input.theirs));
        let limits = input
            .limits
            .as_ref()
            .map_or_else(Limits::new, Bounds::limits);
        let markers = input.markers.as_ref().map_or_else(
            || Markers::new("ours", "theirs"),
            |labels| {
                let markers = Markers::new(&labels.ours, &labels.theirs);
                match &labels.base {
                    Some(base) => markers.base(base),
                    None => markers,
                }
            },
        );
        match merge_text(&base, &ours, &theirs, &TextOptions::new().limits(limits)) {
            Ok(merged) => {
                let hunks: Vec<Json> = merged.hunks.iter().map(hunk).collect();
                assert_eq!(merged.text().is_some(), merged.clean);
                json!({ "ok": {
                    "clean": merged.clean,
                    "hunks": hunks,
                    "written": merged.written(&markers),
                } })
            }
            Err(error) => json!({ "error": error.kind(), "version": error.version().name() }),
        }
    }

    /// A part of a merged text, as a vector writes it.
    fn hunk(hunk: &Hunk) -> Json {
        match hunk {
            Hunk::Clean(text) => json!({ "clean": text }),
            Hunk::Conflict { base, ours, theirs } => {
                json!({ "base": base, "ours": ours, "theirs": theirs })
            }
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/merge"),
            "merge",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
    #[test]
    fn an_integer_as_large_as_every_language_reads_is_compared() {
        as_written(&json!({ "k": [9_007_199_254_740_991_i64, -9_007_199_254_740_991_i64, 0] }));
    }

    #[test]
    #[should_panic(expected = "1.0 is kept out of the corpus")]
    fn a_float_is_kept_out_of_the_corpus() {
        as_written(&serde_json::from_str::<Json>(r#"{ "k": [1.0] }"#).unwrap());
    }

    #[test]
    #[should_panic(expected = "9007199254740992 is kept out of the corpus")]
    fn an_integer_past_what_every_language_reads_is_kept_out() {
        as_written(&json!([9_007_199_254_740_992_u64]));
    }

    #[test]
    #[should_panic(expected = "-9007199254740992 is kept out of the corpus")]
    fn a_negative_integer_past_what_every_language_reads_is_kept_out() {
        as_written(&json!({ "k": { "deep": -9_007_199_254_740_992_i64 } }));
    }
}
