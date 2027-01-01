//! The shared vectors of `vectors/doctor/`, run through this crate.
//!
//! A report writer exists in each language a project is written in, and a
//! tool that reads reports reads all of them. So each vector is one report
//! and the exact output of all seven renderers for it, and every
//! implementation is held to the same bytes (`vectors/README.md`). How a
//! value is shown, which the text report writes by, is held by the vectors
//! of `vectors/shown/`.
//!
//! # The shape of a vector
//!
//! A vector's `input` is a report as it is built, with every key present:
//!
//! ```text
//! { "name": "acme doctor",
//!   "checks": [ { "id": "cache.kind", "title": "The cache",
//!                 "status": "ok" | "warn" | "fail" | "skip",
//!                 "what": "…", "means": "…" | null, "todo": "…" | null,
//!                 "location": { "file": "app.toml", "line": 9 | null, "column": 1 | null } | null,
//!                 "evidence": [ { "name": "cache.url", "value": [ segment, … ] | null } ],
//!                 "said": "{ \"what\": { \"id\": \"…\", \"arguments\": { … } } }" } ],
//!   "extension": "{ \"zone\": \"eu west\" }" | null,
//!   "within": 1048576,
//!   "unplaced": "doctor.toml" | null,
//!   "root": "/home/someone/acme" | null }
//! ```
//!
//! `extension` is the JSON text of the application's own object, as the
//! application hands it over, none where it is `null` or left out; the
//! JSON report and the SARIF log write it with the space between its
//! tokens taken out and nothing else changed, and a byte order mark before
//! it passed over. `extension`, `within`,
//! `unplaced` and `root` may be left out. `within` is the most
//! bytes the Markdown may take, 1048576 where it is left out; `unplaced` is
//! the file the SARIF log, the Code Quality report and the annotations of
//! a check run put a finding that
//! points at no file at, none where it is `null` or left out; and `root` is
//! the directory the SARIF log names as the root of its files, none where
//! it is `null` or left out.
//!
//! `said` is the JSON text of the messages the check's sentences are said
//! by, each under the name of its sentence, and is left out of a check said in
//! words alone. The JSON report writes it, and every other rendering says the
//! English of the check.
//!
//! An evidence value of `null` is a value that was never handed over. One
//! that was is a list of segments in their order, each `{ "plain": "…" }`
//! or `{ "secret": "…", "name": "NAME" | null }`, which is how an
//! implementation is told which part of a value is a credential. A `warn`
//! or a `fail` whose `means` and `todo` are both `null` was said in the one
//! sentence of its `what`, and one that has a `means` or a `todo` was said
//! in one sentence and told the rest after it. A line or a column of
//! zero, and a column with no line, are in the vectors on purpose: an
//! implementation takes them as this one does.
//!
//! `expect` is `{ "ok": { "text": "…", "json": "…", "github": "…",
//! "markdown": "…", "sarif": "…", "code_quality": "…",
//! "annotations": "…" } }`: the seven renderings, each as the one string
//! it is. The JSON report, the SARIF log, the Code Quality report and the
//! annotations of a check run are each one line, compared as text, so the
//! order of their keys and the spelling of their escapes are held too: `"`
//! and `\` behind a backslash, `U+0000` to `U+001F` as `\b`, `\t`, `\n`,
//! `\f`, `\r` or `\u00xx` in lower case, and every other character as
//! itself, `/`, `U+007F` and `U+2028` among them.
//!
//! # How the vectors are read
//!
//! The whole of `vectors/doctor/` is read when the test runs, through
//! testkit, so a vector added there is run with no list to add it to and
//! no build to make first.

use lunarlight_doctor::{Evidence, Finding, Location, Markdown, Report};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::vectors::{Vector, quoted};
use serde::Deserialize;
use serde_json::{Value, json};

/// `vectors/doctor/`, read when each test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/doctor");

/// The report a vector describes, and how its renderings for a CI are
/// asked for.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    name: String,
    checks: Vec<Checked>,
    #[serde(default)]
    extension: Option<String>,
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
    #[serde(default)]
    said: Option<String>,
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

impl From<Status> for lunarlight_doctor::Status {
    fn from(status: Status) -> Self {
        match status {
            Status::Ok => Self::Ok,
            Status::Warn => Self::Warn,
            Status::Fail => Self::Fail,
            Status::Skip => Self::Skip,
        }
    }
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
            Piece::Plain { plain } => value.and(plain),
            Piece::Secret {
                secret,
                name: Some(name),
            } => value.and_secret(Secret::named(name, secret.as_str())),
            Piece::Secret { secret, name: None } => value.and_secret(Secret::new(secret.as_str())),
        };
    }
    Evidence::shown(&seen.name, value)
}

/// The finding `checked` describes: made with its status and its `what`,
/// as `Finding::said` makes one, and told its `means` and its `todo` where
/// it has them, so a finding said in one sentence and one said in three
/// are both made as a caller makes them.
fn finding(checked: &Checked) -> Finding {
    let mut finding = Finding::said(checked.status.into(), checked.what.as_str());
    if let Some(means) = &checked.means {
        finding = finding.with_means(means);
    }
    if let Some(todo) = &checked.todo {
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
    finding
}

/// The report `input` describes, where its extension is one JSON object and
/// each `said` holds the messages of its check.
fn report(input: &Input) -> Option<Report> {
    let mut report = Report::new(&input.name);
    for checked in &input.checks {
        let (id, title, found) = (&checked.id, &checked.title, finding(checked));
        match &checked.said {
            Some(said) => report.push_said(id, title, found, said).ok()?,
            None => report.push(id, title, found),
        }
    }
    if let Some(object) = &input.extension {
        report.set_extension(object).ok()?;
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

/// The seven renderings of the report `input` describes, each under the
/// key a vector expects it at.
fn answers(input: &Input) -> Option<[(&'static str, String); 7]> {
    let report = report(input)?;
    let (mut sarif, mut code_quality) = (report.sarif(), report.code_quality());
    let mut annotated = report.annotated();
    if let Some(file) = &input.unplaced {
        (sarif, code_quality) = (sarif.unplaced_at(file), code_quality.unplaced_at(file));
        annotated = annotated.unplaced_at(file);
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
        ("annotations", annotated.to_string()),
    ])
}

/// Every vector of `vectors/doctor/` that can be read, by its case. One
/// that cannot fails `every_vector_is_answered_as_it_expects`.
#[cfg(test)]
fn reports() -> Vec<(String, Input, Value)> {
    lunarlight_testkit::vectors::read(VECTORS)
        .unwrap()
        .into_iter()
        .filter_map(|(case, text)| {
            let Vector { input, expect, .. } = serde_json::from_str::<Vector<Input>>(&text).ok()?;
            Some((case, input, expect))
        })
        .collect()
}

#[test]
fn every_vector_is_answered_as_it_expects() {
    lunarlight_testkit::vectors::answer_vectors(VECTORS, "doctor", |vector: Vector<Input>| {
        let expect = vector.expect["ok"].as_object().unwrap();
        assert_eq!(expect.len(), 7, "every rendering is expected");
        let mut expected = Vec::new();
        let mut answered = Vec::new();
        for (key, answer) in answers(&vector.input).unwrap() {
            expected.push((key, quoted(expect[key].as_str().unwrap())));
            answered.push((key, quoted(&answer)));
        }
        expected.sort();
        answered.sort();
        (json!(expected), json!(answered))
    })
    .unwrap();
}

#[test]
fn a_vector_that_asks_what_no_report_holds_is_refused() {
    let text = r#"{ "name": "doctor", "checks": [ { "id": "a", "title": "A", "status": "warn",
        "what": "what", "means": "means", "todo": null, "location": null, "evidence": [] } ] }"#;
    let told = answers(&serde_json::from_str(text).unwrap()).unwrap();
    assert!(told[0].1.contains("  means: means\n"), "{}", told[0].1);
    let unobject = text.replace("} ] }", r#"} ], "extension": "[]" }"#);
    assert!(answers(&serde_json::from_str(&unobject).unwrap()).is_none());
    let unsaid = text.replace("\"evidence\": []", r#""evidence": [], "said": "[]""#);
    assert!(answers(&serde_json::from_str(&unsaid).unwrap()).is_none());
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
    let vectors = lunarlight_testkit::vectors::read(VECTORS).unwrap();
    let cases: Vec<String> = vectors.into_iter().map(|(case, _)| case).collect();
    assert!(cases.len() >= 25, "{cases:?}");
    for case in [
        "empty",
        "every-status",
        "said-by-messages",
        "said-in-one-sentence",
        "secrets",
        "unseen-characters",
        "ci/markup",
        "ci/within-a-limit",
        "ci/unplaced",
        "ci/fingerprints",
        "ci/rooted",
        "extension",
        "extension-with-no-check",
        "extension-after-a-byte-order-mark",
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
fn an_extension_that_is_no_object_is_no_vector() {
    let input = |extension: &str| {
        serde_json::from_value::<Input>(
            json!({ "name": "doctor", "checks": [], "extension": extension }),
        )
        .unwrap()
    };
    assert!(answers(&input("{}")).is_some());
    for refused in ["[]", r#"{"a":1,"a":1}"#, "{"] {
        assert!(answers(&input(refused)).is_none(), "{refused}");
    }
}

#[test]
fn the_json_of_every_vector_is_a_document_that_names_what_the_text_counts() {
    for (case, input, expect) in reports() {
        let document: Value = serde_json::from_str(expect["ok"]["json"].as_str().unwrap()).unwrap();
        assert_eq!(document["version"], 1, "{case}");
        assert_eq!(document["name"], input.name.as_str(), "{case}");
        let checks = document["checks"].as_array().unwrap();
        assert_eq!(checks.len(), input.checks.len(), "{case}");
        assert_eq!(
            document.get("extension").map(Value::to_string),
            input.extension.as_deref().map(|object| {
                // A byte order mark before the object is no part of it.
                let unmarked = object.trim_start_matches('\u{feff}');
                serde_json::from_str::<Value>(unmarked).unwrap().to_string()
            }),
            "{case}"
        );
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
