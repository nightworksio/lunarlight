//! That a request of the bridge names no rule and no bound as null.
//!
//! serde reads `null` as it reads a member that is not there, so a rule a
//! host lost on its way would be one nobody asked for. Each member of a
//! request that may be left out is held to `never_null` of
//! `bindings/bridge`, but for those [`NULLABLE`] names with why.

use std::fs;

use crate::glue::rust_files;
use crate::held::root;

/// The directory of the bridge's sources.
const BRIDGE: &str = "bindings/bridge/src";

/// Each member that may be null, by its file, its type and its name, and why:
/// it is what a host has to say, or has not, and never what is checked.
const NULLABLE: &[(&str, &str, &str, &str)] = &[
    ("cassette.rs", "Sent", "body", "a request may have none"),
    (
        "cassette.rs",
        "Received",
        "body",
        "one that was not kept is null in a cassette too",
    ),
    (
        "cloudevents.rs",
        "Parts",
        "datacontenttype",
        "CloudEvents' JSON writes an absent attribute so",
    ),
    (
        "cloudevents.rs",
        "Parts",
        "dataschema",
        "CloudEvents' JSON writes an absent attribute so",
    ),
    (
        "cloudevents.rs",
        "Parts",
        "subject",
        "CloudEvents' JSON writes an absent attribute so",
    ),
    (
        "cloudevents.rs",
        "Parts",
        "time",
        "CloudEvents' JSON writes an absent attribute so",
    ),
    (
        "cloudevents.rs",
        "Parts",
        "data",
        "an event may be about none",
    ),
    ("doctor.rs", "Given", "extension", "words of a report"),
    ("doctor.rs", "Checked", "means", "words of a report"),
    ("doctor.rs", "Checked", "todo", "words of a report"),
    (
        "doctor.rs",
        "Checked",
        "said",
        "a check whose words no message says",
    ),
    (
        "doctor.rs",
        "Checked",
        "location",
        "a finding may point at no file",
    ),
    (
        "doctor.rs",
        "Place",
        "line",
        "a finding may point at a whole file",
    ),
    (
        "doctor.rs",
        "Place",
        "column",
        "a finding may point at a whole line",
    ),
    (
        "doctor.rs",
        "Seen",
        "value",
        "evidence that was never handed over",
    ),
    (
        "http.rs",
        "Came",
        "asked",
        "the whole was asked for, which a part is refused for",
    ),
    (
        "http.rs",
        "Asked",
        "first",
        "a range as it is read, which has null for what it does not state",
    ),
    (
        "http.rs",
        "Asked",
        "last",
        "a range as it is read, which has null for what it does not state",
    ),
    (
        "http.rs",
        "Asked",
        "suffix",
        "a range as it is read, which has null for what it does not state",
    ),
    (
        "messageformat.rs",
        "Whole",
        "direction",
        "the vectors say so: it is then not there",
    ),
    (
        "openid.rs",
        "Presented",
        "jwks",
        "no keys, which every token is refused for",
    ),
    (
        "openid.rs",
        "About",
        "timing",
        "a refusal a host makes itself, about no time",
    ),
    (
        "problem.rs",
        "Retried",
        "draw",
        "a wait that is not spread, which is the longest it may be",
    ),
    (
        "session.rs",
        "Checked",
        "site",
        "a request that carries none, which is what is judged",
    ),
    (
        "session.rs",
        "Checked",
        "origin",
        "a request that carries none, which is what is judged",
    ),
    (
        "session.rs",
        "Tokens",
        "presented",
        "a request that carries none, which is refused",
    ),
    (
        "statement.rs",
        "Given",
        "format",
        "the vectors say so: it is then detected",
    ),
    (
        "token.rs",
        "Totping",
        "_step",
        "read apart, where null is refused as `bad_step`",
    ),
    (
        "token.rs",
        "Totping",
        "_after",
        "read apart, where null is refused as `bad_step`",
    ),
    (
        "trace/logger.rs",
        "Emitted",
        "context",
        "a record of no span",
    ),
    (
        "trace/mod.rs",
        "Scoped",
        "version",
        "a library that has none",
    ),
    (
        "trace/tracer.rs",
        "Begun",
        "parent",
        "a span that begins a trace",
    ),
    (
        "webhook.rs",
        "About",
        "timing",
        "a refusal a host makes itself, about no time",
    ),
    (
        "webhook/bot_framework.rs",
        "Framed",
        "jwks",
        "no keys, which every token is refused for",
    ),
];

/// Each member of a request that is an `Option`, by its type and its name,
/// and whether it is held to `never_null`.
fn optional(text: &str) -> Vec<(String, String, bool)> {
    let (mut found, mut held, mut reads) = (Vec::new(), "", false);
    let mut before = "";
    for line in text.lines().take_while(|line| *line != "mod tests {") {
        let words: Vec<&str> = line.split_whitespace().collect();
        if line.starts_with("#[derive(") {
            reads = line.contains("Deserialize");
        }
        if !line.starts_with([' ', '/'])
            && let Some((_, name)) = words
                .iter()
                .zip(words.iter().skip(1))
                .find(|(word, _)| ["struct", "enum"].contains(*word))
        {
            held = name.split(['(', '{', ';', '<']).next().unwrap_or_default();
        }
        if reads
            && line.starts_with(' ')
            && let Some((name, _)) = line.trim().split_once(": Option<")
            && !name.contains([' ', '/'])
        {
            found.push((
                held.to_owned(),
                name.to_owned(),
                before.contains("never_null"),
            ));
        }
        if line == "}" {
            reads = false;
        }
        before = line;
    }
    found
}

#[test]
fn every_member_of_a_request_that_may_be_null_is_named_with_why() {
    let root = root();
    let mut files = Vec::new();
    rust_files(&root, &root.join(BRIDGE), &mut files);
    files.retain(|file| !file.ends_with("/tests.rs"));
    let (mut nullable, mut held) = (Vec::new(), 0);
    for file in &files {
        let text = fs::read_to_string(root.join(file)).expect("a source can be read");
        let below = file.strip_prefix(BRIDGE).expect("below the bridge");
        for (kind, name, is_held) in optional(&text) {
            if is_held {
                held += 1;
            } else {
                nullable.push((below.trim_start_matches('/').to_owned(), kind, name));
            }
        }
    }
    let mut named: Vec<(String, String, String)> = NULLABLE
        .iter()
        .map(|(file, kind, name, _)| ((*file).into(), (*kind).into(), (*name).into()))
        .collect();
    nullable.sort();
    named.sort();
    assert_eq!(
        nullable, named,
        "hold the member to never_null, or name it with why"
    );
    assert!(held > 80, "{held} members are held to never_null");
}

#[test]
fn a_member_is_told_by_its_type_and_by_whether_it_is_held() {
    let text = "#[derive(Deserialize)]\nstruct Rules {\n    #[serde(default, deserialize_with = \"never_null\")]\n    nonce: Option<String>,\n    #[serde(default)]\n    said: Option<String>,\n}\n\nstruct Kept {\n    held: Option<String>,\n}\n";
    let told = |name: &str, held| ("Rules".to_owned(), name.to_owned(), held);
    assert_eq!(optional(text), [told("nonce", true), told("said", false)]);
}
