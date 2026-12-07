//! The shared vectors of `vectors/shown/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Each vector hands over a list of texts, under the name of what is asked
//! of them: `value/…` asks how [`Shown`] writes each, and `lines/…` how
//! [`ShownLines`] does.
//!
//! ```text
//! { "shown": [ "a\u001b[2J", … ] }    or    { "shown_lines": [ "a\r\nb", … ] }
//! ```
//!
//! `expect` is `{ "ok": { "<text>": "<as it is shown>", … } }`: each text
//! of the list, and what `Shown` (for `shown`) or `ShownLines` (for
//! `shown_lines`) writes for it. No text is in a list twice.
//!
//! An answer is compared as the JSON string a vector holds it as, in
//! printable ASCII, so that where two answers differ a character nobody
//! sees is seen.

use std::fmt::Write as _;

use lunarlight_shown::{Shown, ShownLines};
use serde::Deserialize;
use serde_json::Value;

#[cfg(test)]
mod directory {
    //! `vectors/shown/`, read when the test runs.

    /// Every vector of `vectors/shown/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/shown");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

use directory::vectors;

/// A vector, as `vectors/README.md` defines one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    component: String,
    case: String,
    input: Texts,
    expect: Value,
}

/// Texts, under the name of the wrapper that writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Texts {
    Shown(Vec<String>),
    ShownLines(Vec<String>),
}

impl Texts {
    /// The directory below `vectors/shown/` that a vector asking this is
    /// in.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Shown(_) => "value",
            Self::ShownLines(_) => "lines",
        }
    }
}

/// Each text of `texts`, and how it is shown.
fn shown(texts: &Texts) -> Vec<(&str, String)> {
    match texts {
        Texts::Shown(texts) => texts
            .iter()
            .map(|text| (text.as_str(), Shown(text).to_string()))
            .collect(),
        Texts::ShownLines(texts) => texts
            .iter()
            .map(|text| (text.as_str(), ShownLines(text).to_string()))
            .collect(),
    }
}

/// `text` as the JSON string a vector holds it as, in printable ASCII as
/// the files are written, so that a character nobody sees is seen where two
/// answers differ.
fn held(text: &str) -> String {
    let mut held = String::new();
    for character in Value::from(text).to_string().chars() {
        if character.is_ascii() && !character.is_ascii_control() {
            held.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                let _ = write!(held, "\\u{unit:04x}");
            }
        }
    }
    held
}

#[test]
fn every_vector_is_answered_as_it_expects() {
    let mut expected = Vec::new();
    let mut answered = Vec::new();
    for (case, text) in vectors() {
        let vector: Vector = serde_json::from_str(&text).unwrap();
        assert_eq!(
            (vector.component.as_str(), vector.case.as_str()),
            ("shown", case.as_str())
        );
        assert!(
            case.starts_with(&format!("{}/", vector.input.kind())),
            "{case}"
        );
        let expect = vector.expect["ok"].as_object().unwrap();
        for (text, answer) in expect {
            let label = format!("vectors/shown/{case}.json: {}", held(text));
            expected.push((label, held(answer.as_str().unwrap())));
        }
        for (text, answer) in shown(&vector.input) {
            let label = format!("vectors/shown/{case}.json: {}", held(text));
            answered.push((label, held(&answer)));
        }
    }
    expected.sort();
    answered.sort();
    assert_eq!(answered, expected);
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
    assert_eq!(written(r#"{ "shown": ["a"], "shown_lines": ["b"] }"#), None);
    assert_eq!(written(r#"{ "shownlines": ["a"] }"#), None);
    assert_eq!(written(r#"{ "name": "doctor", "checks": [] }"#), None);
}

#[test]
fn a_character_outside_ascii_is_shown_as_a_vector_writes_it() {
    assert_eq!(held("a\"b\n"), r#""a\"b\n""#);
    assert_eq!(
        held("é \u{202e} \u{1f469} \u{7f}"),
        r#""\u00e9 \u202e \ud83d\udc69 \u007f""#
    );
}

#[test]
fn the_directory_holds_vectors_of_both_kinds_and_each_is_read_by_its_case() {
    let cases: Vec<String> = vectors().into_iter().map(|(case, _)| case).collect();
    assert!(cases.len() >= 11, "{cases:?}");
    for case in ["value/bidi", "value/controls", "lines/line-endings"] {
        assert!(cases.iter().any(|read| read == case), "{case}");
    }
}
