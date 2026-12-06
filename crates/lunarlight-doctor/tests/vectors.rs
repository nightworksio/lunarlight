//! The shared vectors of `vectors/doctor/`, run through this crate.
//!
//! A report writer exists in each language a project is written in, and a
//! tool that reads reports reads all of them. So each vector is one report
//! and the exact output of all six renderers for it, or texts and how
//! `Shown` or `ShownLines` writes each, and every implementation is held to
//! the same bytes (`vectors/README.md`).
//!
//! # The shape of a vector of text shown
//!
//! The vectors of `shown/` and `shown-lines/` hand over a list of texts,
//! under the name of what is asked of them:
//!
//! ```text
//! { "shown": [ "a\u001b[2J", … ] }    or    { "shown_lines": [ "a\r\nb", … ] }
//! ```
//!
//! `expect` is `{ "ok": { "<text>": "<as it is shown>", … } }`: each text
//! of the list, and what `Shown` (for `shown`) or `ShownLines` (for
//! `shown_lines`) writes for it. No text is in a list twice.
//!
//! # The shape of a vector of a report
//!
//! Every other vector's `input` is a report as it is built, with every key
//! present:
//!
//! ```text
//! { "name": "acme doctor",
//!   "checks": [ { "id": "cache.kind", "title": "The cache",
//!                 "status": "ok" | "warn" | "fail" | "skip",
//!                 "what": "…", "means": "…" | null, "todo": "…" | null,
//!                 "location": { "file": "app.toml", "line": 9 | null, "column": 1 | null } | null,
//!                 "evidence": [ { "name": "cache.url", "value": [ segment, … ] | null } ] } ],
//!   "within": 1048576,
//!   "unplaced": "doctor.toml" | null,
//!   "root": "/home/someone/acme" | null }
//! ```
//!
//! `within`, `unplaced` and `root` may be left out. `within` is the most
//! bytes the Markdown may take, 1048576 where it is left out; `unplaced` is
//! the file the SARIF log and the Code Quality report put a finding that
//! points at no file at, none where it is `null` or left out; and `root` is
//! the directory the SARIF log names as the root of its files, none where
//! it is `null` or left out.
//!
//! An evidence value of `null` is a value that was never handed over. One
//! that was is a list of segments in their order, each `{ "plain": "…" }`
//! or `{ "secret": "…", "name": "NAME" | null }`, which is how an
//! implementation is told which part of a value is a credential. A `warn`
//! or a `fail` always has its `means` and its `todo`. A line or a column of
//! zero, and a column with no line, are in the vectors on purpose: an
//! implementation takes them as this one does.
//!
//! `expect` is `{ "ok": { "text": "…", "json": "…", "github": "…",
//! "markdown": "…", "sarif": "…", "code_quality": "…" } }`: the six
//! renderings, each as the one string it is. The JSON report, the SARIF log
//! and the Code Quality report are each one line, compared as text, so the
//! order of their keys and the spelling of their escapes are held too: `"`
//! and `\` behind a backslash, `U+0000` to `U+001F` as `\b`, `\t`, `\n`,
//! `\f`, `\r` or `\u00xx` in lower case, and every other character as
//! itself, `/`, `U+007F` and `U+2028` among them.
//!
//! # How the vectors are read
//!
//! A core crate reads no file, tests included, so the whole of
//! `vectors/doctor/` is built into this test, and a vector added there is
//! run with no list to add it to. A file that is added while nothing else
//! changes is seen at the next clean build.

use std::fmt::Write as _;

use lunarlight_doctor::{Evidence, Finding, Location, Markdown, Report, Shown, ShownLines};
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;
use serde_json::Value;

#[cfg(test)]
mod directory {
    //! `vectors/doctor/`, read when the test runs.

    /// Every vector of `vectors/doctor/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/doctor");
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
    input: Asked,
    expect: Value,
}

/// What a vector asks: how texts are shown, or how a report is written.
#[derive(Deserialize)]
#[serde(untagged)]
enum Asked {
    Shown(Texts),
    Report(Input),
}

/// Texts, under the name of the wrapper that writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Texts {
    Shown(Vec<String>),
    ShownLines(Vec<String>),
}

/// The report a vector describes, and how its renderings for a CI are
/// asked for.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    name: String,
    checks: Vec<Checked>,
    #[serde(default = "step_summary")]
    within: usize,
    #[serde(default)]
    unplaced: Option<String>,
    #[serde(default)]
    root: Option<String>,
}

/// The limit of the Markdown where a vector leaves it out.
const fn step_summary() -> usize {
    Markdown::STEP_SUMMARY
}

/// One check of the report and what it found.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checked {
    id: String,
    title: String,
    status: Status,
    what: String,
    means: Option<String>,
    todo: Option<String>,
    location: Option<Place>,
    evidence: Vec<Seen>,
}

/// How a check came out, as the vector spells it.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Status {
    Ok,
    Warn,
    Fail,
    Skip,
}

/// Where a finding points.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    file: String,
    line: Option<u32>,
    column: Option<u32>,
}

/// One piece of evidence: its name, and the segments of its value, or
/// `None` where no value was handed over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seen {
    name: String,
    value: Option<Vec<Piece>>,
}

/// One segment of a value: plain text, or a secret and the name it has.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Piece {
    Plain {
        plain: String,
    },
    Secret {
        secret: String,
        name: Option<String>,
    },
}

/// The evidence `seen` describes.
fn evidence(seen: &Seen) -> Evidence {
    let Some(pieces) = &seen.value else {
        return Evidence::withheld(&seen.name);
    };
    let mut value = SecretText::default();
    for piece in pieces {
        value = match piece {
            Piece::Plain { plain } => value.then(plain),
            Piece::Secret {
                secret,
                name: Some(name),
            } => value.then_secret(Secret::named(name, secret.as_str())),
            Piece::Secret { secret, name: None } => value.then_secret(Secret::new(secret.as_str())),
        };
    }
    Evidence::shown(&seen.name, value)
}

/// The finding `checked` describes, or `None` where it warns or fails
/// without saying what that means or what to do, which no finding can.
fn finding(checked: &Checked) -> Option<Finding> {
    let what = checked.what.as_str();
    let (means, todo) = (checked.means.clone(), checked.todo.clone());
    let mut finding = match checked.status {
        Status::Ok => Finding::ok(what),
        Status::Skip => Finding::skip(what),
        Status::Warn => Finding::warn(what, means.clone()?, todo.clone()?),
        Status::Fail => Finding::fail(what, means.clone()?, todo.clone()?),
    };
    if let Some(means) = means {
        finding = finding.with_means(means);
    }
    if let Some(todo) = todo {
        finding = finding.with_todo(todo);
    }
    if let Some(place) = &checked.location {
        let line = place.line.unwrap_or(0);
        let column = place.column.unwrap_or(0);
        finding = finding.at(Location::at_column(&place.file, line, column));
    }
    for seen in &checked.evidence {
        finding = finding.with(evidence(seen));
    }
    Some(finding)
}

/// The report `input` describes, where each of its findings can be made.
fn report(input: &Input) -> Option<Report> {
    let mut report = Report::new(&input.name);
    for checked in &input.checks {
        report.push(&checked.id, &checked.title, finding(checked)?);
    }
    Some(report)
}

/// Every secret value in `input`.
fn secrets(input: &Input) -> Vec<&str> {
    input
        .checks
        .iter()
        .flat_map(|checked| &checked.evidence)
        .filter_map(|seen| seen.value.as_ref())
        .flatten()
        .filter_map(|piece| match piece {
            Piece::Secret { secret, .. } => Some(secret.as_str()),
            Piece::Plain { .. } => None,
        })
        .collect()
}

/// The six renderings of the report `input` describes, each under the
/// key a vector expects it at.
fn answers(input: &Input) -> Option<[(&'static str, String); 6]> {
    let report = report(input)?;
    let (mut sarif, mut code_quality) = (report.sarif(), report.code_quality());
    if let Some(file) = &input.unplaced {
        (sarif, code_quality) = (sarif.unplaced_at(file), code_quality.unplaced_at(file));
    }
    if let Some(directory) = &input.root {
        sarif = sarif.rooted_at(directory);
    }
    Some([
        ("text", report.text().to_string()),
        ("json", report.json().to_string()),
        ("github", report.github().to_string()),
        (
            "markdown",
            report.markdown().within(input.within).to_string(),
        ),
        ("sarif", sarif.to_string()),
        ("code_quality", code_quality.to_string()),
    ])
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

/// Every vector of `vectors/doctor/` that describes a report, by its case.
fn reports() -> Vec<(String, Input, Value)> {
    vectors()
        .into_iter()
        .filter_map(
            |(case, text)| match serde_json::from_str::<Vector>(&text).ok()? {
                Vector {
                    input: Asked::Report(input),
                    expect,
                    ..
                } => Some((case, input, expect)),
                Vector { .. } => None,
            },
        )
        .collect()
}

/// `text` as the JSON string a vector holds it as, in printable ASCII as
/// the files are written, so that a character nobody sees is seen where two answers
/// differ.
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
            ("doctor", case.as_str())
        );
        let expect = vector.expect["ok"].as_object().unwrap();
        match &vector.input {
            Asked::Report(input) => {
                assert_eq!(expect.len(), 6, "{case}");
                for (key, answer) in answers(input).unwrap() {
                    let label = format!("vectors/doctor/{case}.json: {key}");
                    expected.push((label.clone(), held(expect[key].as_str().unwrap())));
                    answered.push((label, held(&answer)));
                }
            }
            Asked::Shown(texts) => {
                for (text, answer) in expect {
                    let label = format!("vectors/doctor/{case}.json: {}", held(text));
                    expected.push((label, held(answer.as_str().unwrap())));
                }
                for (text, answer) in shown(texts) {
                    let label = format!("vectors/doctor/{case}.json: {}", held(text));
                    answered.push((label, held(&answer)));
                }
            }
        }
    }
    expected.sort();
    answered.sort();
    assert_eq!(answered, expected);
}

#[test]
fn a_vector_of_text_shown_names_one_wrapper_and_nothing_else() {
    let written = |text: &str| match serde_json::from_str::<Asked>(text) {
        Ok(Asked::Shown(texts)) => Some(
            shown(&texts)
                .into_iter()
                .map(|(_, answer)| answer)
                .collect(),
        ),
        Ok(Asked::Report(_)) | Err(_) => None::<Vec<String>>,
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
fn a_finding_that_warns_or_fails_without_its_sentences_is_no_vector() {
    let text = r#"{ "name": "doctor", "checks": [ { "id": "a", "title": "A", "status": "warn",
        "what": "what", "means": "means", "todo": null, "location": null, "evidence": [] } ] }"#;
    assert!(answers(&serde_json::from_str(text).unwrap()).is_none());
    let unknown = text.replace("\"warn\"", "\"error\"");
    // Each is refused for the one thing that is wrong with it.
    let refused = |text: &str| {
        serde_json::from_str::<Input>(text)
            .map(|_| ())
            .unwrap_err()
            .to_string()
    };
    assert!(
        refused(&unknown).starts_with("unknown variant `error`"),
        "{}",
        refused(&unknown)
    );
    let misspelled = text.replace("\"todo\"", "\"to_do\"");
    assert!(
        refused(&misspelled).starts_with("unknown field `to_do`"),
        "{}",
        refused(&misspelled)
    );
}

#[test]
fn the_directory_holds_vectors_and_each_is_read_by_its_case() {
    let cases: Vec<String> = vectors().into_iter().map(|(case, _)| case).collect();
    assert!(cases.len() >= 28, "{cases:?}");
    assert!(reports().len() >= 17, "{cases:?}");
    for case in [
        "empty",
        "every-status",
        "secrets",
        "unseen-characters",
        "shown/bidi",
        "shown-lines/line-endings",
        "ci/markup",
        "ci/within-a-limit",
        "ci/unplaced",
        "ci/fingerprints",
        "ci/rooted",
    ] {
        assert!(cases.iter().any(|read| read == case), "{case}");
    }
}

#[test]
fn no_answer_holds_a_secret_its_vector_handed_over() {
    let mut handed = 0;
    for (case, input, expect) in reports() {
        let expected = expect.to_string();
        for secret in secrets(&input) {
            handed += 1;
            assert!(!expected.contains(secret), "{case}");
        }
    }
    assert_eq!(handed, 7);
}

#[test]
fn the_json_of_every_vector_is_a_document_that_names_what_the_text_counts() {
    for (case, input, expect) in reports() {
        let document: Value = serde_json::from_str(expect["ok"]["json"].as_str().unwrap()).unwrap();
        assert_eq!(document["version"], 1, "{case}");
        assert_eq!(document["name"], input.name.as_str(), "{case}");
        let checks = document["checks"].as_array().unwrap();
        assert_eq!(checks.len(), input.checks.len(), "{case}");
        let last = expect["ok"]["text"]
            .as_str()
            .unwrap()
            .lines()
            .last()
            .unwrap();
        let status = document["status"].as_str().unwrap();
        assert!(last.starts_with(&format!("[{status}]")), "{case}: {last}");
    }
}
