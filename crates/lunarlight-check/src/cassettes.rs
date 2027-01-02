//! The cassettes tier: no recording of a project's holds a secret its CI
//! has, or a credential in a header.
//!
//! A cassette is scrubbed as it is recorded, and committed after. What
//! scrubbing did not know stays, and a recording written elsewhere, or by
//! hand, was never scrubbed. The job knows the secrets it is handed, so it
//! names the variables that hold them, and each cassette is read through
//! `lunarlight-redact`'s leak gate for each value, as JSON, a URL, a form,
//! XML, HTML, Base64, hexadecimal, quoted-printable and UTF-16 write one.
//! Every header that carries a credential holds it masked, as
//! `lunarlight-http` masks one.

use std::fs::OpenOptions;
use std::io::Read as _;
use std::path::Path;

use lunarlight_cassette::{Cassette, Limits};
use lunarlight_ci::Variables;
use lunarlight_doctor::{Finding, Report};
use lunarlight_http::withheld::{carries, masked};
use lunarlight_redact::Gate;
use lunarlight_secret::Secret;

use crate::checks::{failed, missing};
use crate::{Tools, words};

/// The extensions of a cassette's file: its own, which Lunarlight's tests
/// name theirs with, and JSON's, which it is written in.
const EXTENSIONS: [&str; 2] = ["cassette", "json"];

/// Which cassettes the tier reads, and the secrets it looks for in them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cassettes {
    /// The variables of the job whose values no cassette may hold, by their
    /// names. A value is never kept here: it is read from the job as the
    /// tier runs.
    pub variables: Vec<String>,
    /// The directories of the cassettes, relative to the directory checked.
    /// Every `.cassette` and `.json` file git knows below one is a cassette.
    pub directories: Vec<String>,
}

/// A secret the tier looks for, and the variable that holds it.
struct Sought<'v> {
    variable: &'v str,
    gate: Gate,
}

/// The cassettes tier over the project `tools` run in, with the secrets of
/// the job `variables` describe: each directory is a check of its own, and
/// a variable it names that holds nothing, or a value too long to look
/// for, is a warning, as no cassette is read for it.
#[must_use]
pub fn cassettes(tools: &Tools, variables: &Variables, cassettes: &Cassettes) -> Report {
    let mut report = Report::new("lunarlight-check cassettes");
    let mut sought = Vec::new();
    let mut unread = Vec::new();
    for variable in &cassettes.variables {
        let value = variables.get(variable).map(str::trim);
        let value = value.filter(|value| !value.is_empty());
        // One value is looked for by each gate, so a value too long for
        // one is told apart from the others, and by its name alone.
        match value.map(|value| Gate::new(&[Secret::new(value)])) {
            Some(Ok(gate)) => sought.push(Sought { variable, gate }),
            _ => unread.push(variable.as_str()),
        }
    }
    if !unread.is_empty() {
        let finding = Finding::warn(
            words::cassettes_unsought_what(&unread.join(", ")),
            words::cassettes_unsought_means(),
            words::cassettes_unsought_todo(),
        );
        report.push("cassettes", words::title_sought(), finding);
    }
    for directory in &cassettes.directories {
        let finding = read(tools, directory, &sought);
        report.push("cassettes", directory.as_str(), finding);
    }
    report
}

/// What is said of the cassettes below `directory`.
fn read(tools: &Tools, directory: &str, sought: &[Sought<'_>]) -> Finding {
    let files = match files(tools, directory) {
        Ok(files) => files,
        Err(unlisted) => return *unlisted,
    };
    if files.is_empty() {
        return Finding::skip(words::cassettes_none(directory));
    }
    let mut found = Vec::new();
    for file in &files {
        let at = tools.directory().join(file);
        found.extend(
            held(&at, sought)
                .into_iter()
                .map(|place| format!("{file}: {place}")),
        );
    }
    if found.is_empty() {
        return Finding::ok(words::cassettes_hold(files.len(), directory));
    }
    Finding::fail(
        words::cassettes_leak_what(found.len()),
        words::cassettes_leak_means(),
        words::cassettes_leak_todo(),
    )
    .shown("places", found.join("\n"))
}

/// Each place in the cassette `file` that holds one of `sought`, or a
/// credential in a header, or why it cannot be read. It names the variable
/// and the header, and never a value.
fn held(file: &Path, sought: &[Sought<'_>]) -> Vec<String> {
    let text = match text(file) {
        Ok(text) => text,
        Err(why) => return vec![why],
    };
    let mut found: Vec<String> = sought
        .iter()
        .filter(|one| one.gate.finds(text.as_bytes()))
        .map(|one| format!("holds the value of {}", one.variable))
        .collect();
    match Cassette::from_json(&text, Limits::new()) {
        Ok(cassette) => found.extend(headers(&cassette)),
        Err(error) => found.push(format!("is no cassette: {error}")),
    }
    found
}

/// Each header of `cassette` that carries a credential and holds it
/// unmasked, by the exchange and the message it is of.
fn headers(cassette: &Cassette) -> Vec<String> {
    let mut found = Vec::new();
    for (index, exchange) in cassette.exchanges.iter().enumerate() {
        let response = exchange.answer.as_ref().ok().map(|answer| &answer.headers);
        let messages = [
            ("request", Some(&exchange.request.headers)),
            ("response", response),
        ];
        for (of, headers) in messages {
            let unmasked = headers
                .into_iter()
                .flatten()
                .filter(|(name, value)| carries(name) && masked(name, value) != *value);
            found.extend(unmasked.map(|(name, _)| {
                format!("exchange {index}, a header of the {of}, {name}, holds a credential")
            }));
        }
    }
    found
}

/// The text of `file`, of which no more is read than a cassette holds,
/// however long it is, or why it is not read.
fn text(file: &Path) -> Result<String, String> {
    let most = Limits::new().most_bytes();
    let more = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
    let mut held = Vec::new();
    OpenOptions::new()
        .read(true)
        .open(file)
        .and_then(|opened| opened.take(more).read_to_end(&mut held))
        .map_err(|error| format!("cannot be read: {error}"))?;
    if held.len() > most {
        return Err(format!("is longer than the {most} bytes a cassette holds"));
    }
    String::from_utf8(held).map_err(|_| "is no text of UTF-8".to_owned())
}

/// Every `.cassette` and `.json` file git knows below `directory`,
/// relative to the directory checked, in the order of their paths, or why
/// git cannot list them. A file that is new and not ignored is known too,
/// so a cassette is read before it is committed.
fn files(tools: &Tools, directory: &str) -> Result<Vec<String>, Box<Finding>> {
    // git names a file without the `./` it was asked for with.
    let directory = directory.trim_start_matches("./").trim_end_matches('/');
    let mut words = [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
    ]
    .map(str::to_owned)
    .to_vec();
    words.extend(
        EXTENSIONS
            .iter()
            .map(|extension| format!(":(glob){directory}/**/*.{extension}")),
    );
    let Some(ran) = tools.run("git", &words) else {
        return Err(Box::new(missing("git", &words::title_cassettes())));
    };
    let Some(listed) = ran.answer() else {
        let unlisted = Finding::fail(
            words::cassettes_unlisted_what(),
            words::cassettes_unlisted_means(),
            words::repository_todo(),
        );
        return Err(Box::new(failed(unlisted, &ran)));
    };
    let mut files: Vec<String> = listed
        .split('\0')
        .filter(|file| !file.is_empty())
        .map(str::to_owned)
        .collect();
    files.sort();
    Ok(files)
}
