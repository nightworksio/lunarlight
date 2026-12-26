//! The shared vectors of `vectors/prose/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Each vector hands over texts, under one of two keys, and may set
//! `thresholds` beside them.
//!
//! ```text
//! { "texts": [ "Save", "user_id", … ], "thresholds": { "least_words": 2 } }
//! { "built": [ [ ["1", 16383], ["abcde", 1] ], … ] }
//! ```
//!
//! - `texts` is a list of texts, and no text is in it twice. `expect` is
//!   `{ "ok": { "<text>": "<what it is>", … } }`: each text of the list,
//!   and what `kind` answers for it.
//! - `built` is a list of texts too long to write out. Each is a list of
//!   pieces, `["<piece>", <times>]`, and the text is every piece that many
//!   times over, in order. `expect` is `{ "ok": [ "<what it is>", … ] }`,
//!   an answer for each text, in the list's order.
//! - `thresholds` holds any of `least_letters`, `least_words` and
//!   `least_letter_share`. One that is left out is the default's.
//!
//! What a text is, is written as the name of its kind: `prose`, `url`,
//! `email`, `path`, `css_classes`, `number`, `mime`, `regex`, `symbol`,
//! `blank` or `other`. An identifier is written with its style after a
//! colon, `identifier:snake`, and a pattern with what it writes,
//! `pattern:date`.

use lunarlight_prose::{Kind, Thresholds, kind};
use lunarlight_testkit::vectors::Vector;
use serde::Deserialize;
use serde_json::{Value, json};

/// `vectors/prose/`, read when each test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/prose");

/// What a vector hands over: `texts` or `built`, and the thresholds it
/// sets.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    texts: Option<Vec<String>>,
    built: Option<Vec<Vec<(String, usize)>>>,
    #[serde(default)]
    thresholds: Given,
}

/// The thresholds a vector sets, each where it sets one.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(rename = "least_letters")]
    letters: Option<u32>,
    #[serde(rename = "least_words")]
    words: Option<u32>,
    #[serde(rename = "least_letter_share")]
    letter_share: Option<f64>,
}

impl Given {
    /// The default thresholds, with those the vector sets.
    fn thresholds(&self) -> Thresholds {
        let default = Thresholds::new();
        Thresholds {
            least_letters: self.letters.unwrap_or(default.least_letters),
            least_words: self.words.unwrap_or(default.least_words),
            least_letter_share: self.letter_share.unwrap_or(default.least_letter_share),
        }
    }
}

/// What `kind` is, as a vector writes it.
fn written(kind: Kind) -> String {
    match kind {
        Kind::Identifier(style) => format!("{}:{}", kind.name(), style.name()),
        Kind::Pattern(pattern) => format!("{}:{}", kind.name(), pattern.name()),
        _ => kind.name().to_owned(),
    }
}

/// What the vector expects under `ok`, in the shape this runner answers
/// in.
fn answer(input: &Input) -> Value {
    let thresholds = input.thresholds.thresholds();
    let is = |text: &str| written(kind(text, &thresholds));
    assert!(
        input.texts.is_some() != input.built.is_some(),
        "a vector holds `texts` or `built`, and not both"
    );
    if let Some(texts) = &input.texts {
        return texts
            .iter()
            .map(|text| (text.clone(), Value::from(is(text))))
            .collect::<serde_json::Map<_, _>>()
            .into();
    }
    input
        .built
        .iter()
        .flatten()
        .map(|pieces| {
            let text: String = pieces
                .iter()
                .map(|(piece, times)| piece.repeat(*times))
                .collect();
            is(&text)
        })
        .collect()
}

#[test]
fn every_vector_is_answered_as_it_expects() {
    lunarlight_testkit::vectors::answer_vectors(VECTORS, "prose", |vector: Vector<Input>| {
        (vector.expect, json!({ "ok": answer(&vector.input) }))
    })
    .unwrap();
}

#[test]
fn a_vector_holds_one_key_of_texts_and_the_thresholds_it_sets() {
    let answered = |text: &str| {
        serde_json::from_str::<Input>(text)
            .ok()
            .map(|input| answer(&input))
    };
    assert_eq!(
        answered(r#"{ "texts": ["ok", "user_id"] }"#),
        Some(json!({ "ok": "prose", "user_id": "identifier:snake" }))
    );
    assert_eq!(
        answered(r#"{ "texts": ["ok"], "thresholds": { "least_letters": 3 } }"#),
        Some(json!({ "ok": "other" }))
    );
    assert_eq!(
        answered(r#"{ "built": [[["%", 1], ["Y", 1]], [["ab", 2]]] }"#),
        Some(json!(["pattern:date", "prose"]))
    );
    assert_eq!(answered(r#"{ "text": ["ok"] }"#), None);
    assert_eq!(
        answered(r#"{ "texts": ["ok"], "thresholds": { "letters": 3 } }"#),
        None
    );
}

#[test]
#[should_panic(expected = "a vector holds `texts` or `built`, and not both")]
fn a_vector_that_holds_both_keys_is_refused() {
    let input: Input = serde_json::from_str(r#"{ "texts": [], "built": [] }"#).unwrap();
    let _ = answer(&input);
}

#[test]
fn the_directory_holds_vectors_of_every_kind_and_of_both_keys() {
    let vectors = lunarlight_testkit::vectors::read(VECTORS).unwrap();
    assert!(vectors.len() >= 16, "{}", vectors.len());
    for key in ["\"texts\"", "\"built\"", "\"thresholds\""] {
        assert!(vectors.iter().any(|(_, text)| text.contains(key)), "{key}");
    }
    let every = [
        "prose",
        "url",
        "email",
        "path",
        "identifier:snake",
        "identifier:screaming",
        "identifier:kebab",
        "identifier:camel",
        "identifier:pascal",
        "identifier:dotted",
        "css_classes",
        "number",
        "pattern:date",
        "pattern:printf",
        "mime",
        "regex",
        "symbol",
        "blank",
        "other",
    ];
    for name in every {
        let quoted = format!(": \"{name}\"");
        assert!(
            vectors.iter().any(|(_, text)| text.contains(&quoted)),
            "{name}"
        );
    }
}
