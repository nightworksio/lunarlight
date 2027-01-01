//! The shared vectors of `vectors/shown/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Each vector hands over a list of texts, under the name of what is asked
//! of them, which is the directory it is in:
//!
//! ```text
//! value/    { "shown": [ "a\u001b[2J", … ] }
//! lines/    { "shown_lines": [ "a\r\nb", … ] }
//! bytes/    { "shown_bytes": [ "61ff", … ] }
//! columns/  { "columns": [ "\u540d", … ] }
//! within/   { "within": { "columns": 8, "texts": [ … ] } }
//! wrapped/  { "wrapped": { "columns": 8, "texts": [ … ] } }
//! ignorable/ { "default_ignorable": [ "\ufe0f", … ] }
//! ```
//!
//! `within` has `"middle": true` for a cut in the middle, and `"mark"` for
//! what stands in the place of what is left out, as [`Cut`] takes them;
//! `wrapped` has `"whole": true` for [`wrapped_whole`].
//!
//! `expect` is `{ "ok": { "<text>": <answer>, … } }`: each text of the list,
//! and what [`Shown`], [`ShownLines`] and [`ShownBytes`] write for it, its
//! [`columns`], what [`shown_within`] writes, or the list of the lines
//! [`wrapped`] breaks it into. Each text of `ignorable/` is one character,
//! and its answer whether it is [`is_default_ignorable`]. The bytes of
//! `bytes/` are in lower-case hexadecimal. No text is in a list twice.
//!
//! An answer is compared as the JSON string a vector holds it as, in
//! printable ASCII, so that where two answers differ a character nobody
//! sees is seen.

use lunarlight_shown::{
    Cut, Shown, ShownBytes, ShownLines, is_default_ignorable, shown_within, wrapped, wrapped_whole,
};
use lunarlight_testkit::vectors::{Vector, quoted, unhex};
use lunarlight_unicode::columns;
use serde::Deserialize;
use serde_json::{Value as Json, json};

/// `vectors/shown/`, read when each test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/shown");

/// Texts, under the name of what writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Texts {
    Shown(Vec<String>),
    ShownLines(Vec<String>),
    ShownBytes(Vec<String>),
    Columns(Vec<String>),
    Within(Within),
    Wrapped(Wrapped),
    DefaultIgnorable(Vec<String>),
}

/// Texts cut to a number of columns.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Within {
    columns: usize,
    #[serde(default)]
    middle: bool,
    mark: Option<String>,
    texts: Vec<String>,
}

impl Within {
    /// `text` cut as the vector asks.
    fn shown(&self, text: &str) -> String {
        let cut = match &self.mark {
            Some(mark) => Cut::new(self.columns).mark(mark),
            None if self.middle => Cut::new(self.columns),
            None => return shown_within(text, self.columns),
        };
        if self.middle { cut.middle() } else { cut }.shown(text)
    }
}

/// Texts wrapped to a number of columns.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wrapped {
    columns: usize,
    #[serde(default)]
    whole: bool,
    texts: Vec<String>,
}

impl Texts {
    /// The directory below `vectors/shown/` that a vector asking this is
    /// in.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Shown(_) => "value",
            Self::ShownLines(_) => "lines",
            Self::ShownBytes(_) => "bytes",
            Self::Columns(_) => "columns",
            Self::Within(_) => "within",
            Self::Wrapped(_) => "wrapped",
            Self::DefaultIgnorable(_) => "ignorable",
        }
    }

    /// The texts asked about.
    fn listed(&self) -> &[String] {
        match self {
            Self::Shown(texts)
            | Self::ShownLines(texts)
            | Self::ShownBytes(texts)
            | Self::Columns(texts)
            | Self::DefaultIgnorable(texts) => texts,
            Self::Within(held) => &held.texts,
            Self::Wrapped(held) => &held.texts,
        }
    }

    /// What is answered of `text`.
    fn answer(&self, text: &str) -> Json {
        match self {
            Self::Shown(_) => json!(Shown(text).to_string()),
            Self::ShownLines(_) => json!(ShownLines(text).to_string()),
            Self::ShownBytes(_) => json!(ShownBytes(&bytes(text)).to_string()),
            Self::Columns(_) => json!(columns(text)),
            Self::Within(held) => json!(held.shown(text)),
            Self::Wrapped(held) if held.whole => json!(wrapped_whole(text, held.columns)),
            Self::Wrapped(held) => json!(wrapped(text, held.columns)),
            Self::DefaultIgnorable(_) => json!(is_default_ignorable(character(text))),
        }
    }
}

/// The bytes `text` says in hexadecimal.
#[cfg(test)]
fn bytes(text: &str) -> Vec<u8> {
    unhex(text).unwrap()
}

/// The one character `text` is.
#[cfg(test)]
fn character(text: &str) -> char {
    text.parse().unwrap()
}

/// Each text of `texts`, and how it is shown.
fn shown(texts: &Texts) -> Vec<(&str, Json)> {
    texts
        .listed()
        .iter()
        .map(|text| (text.as_str(), texts.answer(text)))
        .collect()
}

/// `answer` in printable ASCII: a text as a vector holds it, and any other
/// as its JSON is.
fn ascii(answer: &Json) -> String {
    match answer {
        Json::String(text) => quoted(text),
        other => quoted(&other.to_string()),
    }
}

#[test]
fn every_vector_is_answered_as_it_expects() {
    lunarlight_testkit::vectors::answer_vectors(VECTORS, "shown", |vector: Vector<Texts>| {
        let case = &vector.case;
        assert!(
            case.starts_with(&format!("{}/", vector.input.kind())),
            "{case}"
        );
        let expect = vector.expect["ok"].as_object().unwrap();
        let mut expected: Vec<(String, String)> = expect
            .iter()
            .map(|(text, answer)| (quoted(text), ascii(answer)))
            .collect();
        let mut answered: Vec<(String, String)> = shown(&vector.input)
            .into_iter()
            .map(|(text, answer)| (quoted(text), ascii(&answer)))
            .collect();
        expected.sort();
        answered.sort();
        (json!(expected), json!(answered))
    })
    .unwrap();
}

#[test]
fn a_vector_names_one_wrapper_and_nothing_else() {
    let written = |text: &str| {
        serde_json::from_str::<Texts>(text).ok().map(|texts| {
            shown(&texts)
                .into_iter()
                .map(|(_, answer)| answer)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(written(r#"{ "shown": ["a\r\nb"] }"#).unwrap(), [r"a\r\nb"]);
    assert_eq!(
        written(r#"{ "shown_lines": ["a\r\nb"] }"#).unwrap(),
        ["a\nb"]
    );
    assert_eq!(
        written(r#"{ "shown_bytes": ["61ff"] }"#).unwrap(),
        [r"a\xff"]
    );
    assert_eq!(written(r#"{ "columns": ["ab"] }"#).unwrap(), [2]);
    assert_eq!(
        written(r#"{ "within": { "columns": 2, "texts": ["abc"] } }"#).unwrap(),
        ["a\u{2026}"]
    );
    assert_eq!(
        written(r#"{ "wrapped": { "columns": 2, "texts": ["abc"] } }"#).unwrap(),
        [json!(["ab", "c"])]
    );
    assert_eq!(
        written(r#"{ "within": { "columns": 2, "middle": true, "texts": ["abc"] } }"#).unwrap(),
        ["a\u{2026}"]
    );
    assert_eq!(
        written(r#"{ "wrapped": { "columns": 2, "whole": true, "texts": ["abc"] } }"#).unwrap(),
        [json!(["abc"])]
    );
    assert_eq!(
        written(r#"{ "default_ignorable": ["a", "\ufe0f"] }"#).unwrap(),
        [false, true]
    );
    assert_eq!(written(r#"{ "within": { "texts": ["abc"] } }"#), None);
    assert_eq!(written(r#"{ "shown": ["a"], "shown_lines": ["b"] }"#), None);
    assert_eq!(written(r#"{ "shownlines": ["a"] }"#), None);
    assert_eq!(written(r#"{ "name": "doctor", "checks": [] }"#), None);
}

#[test]
fn the_directory_holds_vectors_of_every_kind_and_each_is_read_by_its_case() {
    let vectors = lunarlight_testkit::vectors::read(VECTORS).unwrap();
    let cases: Vec<String> = vectors.into_iter().map(|(case, _)| case).collect();
    assert!(cases.len() >= 17, "{cases:?}");
    for case in [
        "value/bidi",
        "value/controls",
        "lines/line-endings",
        "bytes/no-text",
        "columns/widths",
        "within/cut",
        "wrapped/words",
        "ignorable/characters",
    ] {
        assert!(cases.iter().any(|read| read == case), "{case}");
    }
}
