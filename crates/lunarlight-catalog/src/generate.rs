//! The code that says a catalog's messages in English.
//!
//! What a message can be written as here is less than what `MessageFormat`
//! 2 says: a value in a sentence, and a choice by a number's plural or by a
//! name. The code writes no locale's data, so a message that needs any, a
//! date or a currency, is refused as [`FindingKind::Unwritable`] and not
//! written some other way.

mod go;
mod java;
mod python;
mod rust;
mod sentence;
mod swift;
mod text;
mod typescript;

use std::collections::BTreeMap;

use lunarlight_codegen::Casing;
use lunarlight_messageformat::{Message, Syntax};

use crate::settings::within;
use crate::{Catalog, Entry, Finding, FindingKind, SETTINGS, SOURCE, Target, Written, check};

use sentence::Sentence;

/// What the comment at the head of every file of code says, on one line of
/// it, whatever the language. It names the generator and no tool that runs
/// it, as an application writes its code with a tool of its own.
const BY: &str = "`messages/en.toml` by `lunarlight-catalog`";

/// How many lines the comment at the head of a file is looked for in.
const HEAD_LINES: usize = 8;

/// A file of code written from a catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    file: String,
    text: String,
}

impl Code {
    /// The file, from the directory that holds the catalog's.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// What the file holds.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether `text` is a file some catalog's code was written to, as the
    /// comment at its head says. One that is not is somebody's own, and is
    /// not written over.
    #[must_use]
    pub fn is_written(text: &str) -> bool {
        text.lines().take(HEAD_LINES).any(|line| line.contains(BY))
    }
}

/// A message, as code is written of it.
struct Told<'c> {
    entry: &'c Entry,
    /// The whole id.
    id: String,
    sentence: Sentence,
    /// The features of the crate it is behind.
    features: Vec<&'c str>,
    /// Whether a stranger reads it in English, so that it is a `Sentence`
    /// and not a `Message`.
    open: bool,
}

impl Catalog {
    /// The code that says the messages in English, a [`Code`] for each file
    /// the settings name, in their order.
    ///
    /// It is laid out one way, which no formatter's settings change, so a
    /// test can hold the files that are kept to it: the module is declared
    /// under `#[rustfmt::skip]`, and Prettier told to pass it over. A module
    /// of Python and a file of Swift tell their formatter so themselves, and
    /// one of Go is as gofmt writes it.
    ///
    /// # Errors
    ///
    /// Every fault [`check`](crate::check) finds, and where it finds none,
    /// every message of one of those files that cannot be written as code, or
    /// not in the language of the file, every file of Go, Swift or Java whose
    /// path names no package or no type of its language, every two whose ids
    /// give one name, and every one two of whose arguments do. A message no
    /// file holds is rendered from the catalog alone, and may need a locale's
    /// data.
    pub fn code(&self) -> Result<Vec<Code>, Vec<Finding>> {
        let faults: Vec<Finding> = check(self)
            .into_iter()
            .filter(|finding| finding.kind().is_fault())
            .collect();
        if !faults.is_empty() {
            return Err(faults);
        }
        let written = self.settings().written();
        let asked = |entry: &&Entry| written.iter().any(|output| holds(output, entry));
        let mut told = Vec::new();
        let mut unwritable = Vec::new();
        for entry in self.messages().iter().filter(asked) {
            let id = self.whole_id(entry.id());
            match sentence(entry) {
                Ok(sentence) => told.push(Told {
                    entry,
                    id,
                    sentence,
                    features: self.settings().features(entry.id()),
                    open: self.settings().is_sentence(entry.id()),
                }),
                Err(why) => {
                    unwritable.push(Finding::new(FindingKind::Unwritable, SOURCE, id, why));
                }
            }
        }
        unwritable.extend(collided(&told));
        unwritable.extend(told.iter().filter_map(confused));
        unwritable.extend(written.iter().flat_map(|output| untold(output, &told)));
        if !unwritable.is_empty() {
            return Err(unwritable);
        }
        Ok(written.iter().map(|output| code(output, &told)).collect())
    }
}

fn sentence(entry: &Entry) -> Result<Sentence, String> {
    // The check read it, so what is refused here was refused before.
    let message =
        Message::parse(entry.message(), Syntax::Two).map_err(|_| "it cannot be read".to_owned())?;
    Sentence::of(entry, &message)
}

/// The messages whose name in code is one another has: `a.b_c` and
/// `a_b.c` are both `aBC`, and two that differ in Rust alone are found too,
/// so that a catalog is written in every language or in none.
fn collided(told: &[Told<'_>]) -> Vec<Finding> {
    let names: Vec<String> = told.iter().map(|one| camel(one.entry.id())).collect();
    let mut found = Vec::new();
    for (at, (one, name)) in told.iter().zip(&names).enumerate() {
        let mut before = told.iter().zip(&names).take(at);
        if let Some((other, _)) = before.find(|(_, taken)| *taken == name) {
            let what = format!("its name in code is {name}, which {} has", other.id);
            found.push(Finding::new(
                FindingKind::Unwritable,
                SOURCE,
                one.id.clone(),
                what,
            ));
        }
    }
    found
}

/// What is wrong with a message two of whose arguments have one name in code:
/// `most_bytes` and `most__bytes` are both `mostBytes`, and `type` is `type_`
/// where a language keeps the word.
fn confused(one: &Told<'_>) -> Option<Finding> {
    let mut names = BTreeMap::new();
    one.entry.arguments().iter().find_map(|argument| {
        let name = camel(argument.name());
        let other = names.insert(name.clone(), argument.name())?;
        let what = format!(
            "the name of ${} in code is {name}, which ${other} has",
            argument.name()
        );
        let id = one.id.clone();
        Some(Finding::new(FindingKind::Unwritable, SOURCE, id, what))
    })
}

/// Whether `output` holds `entry`: it names a group the message is in, or
/// no group, and leaves out no group it is in.
fn holds(output: &Written, entry: &Entry) -> bool {
    let groups = output.groups();
    let named = groups.is_empty() || groups.iter().any(|group| within(entry.id(), group));
    named
        && !output
            .without()
            .iter()
            .any(|group| within(entry.id(), group))
}

/// Each message of `output` that its language cannot say, and the file itself
/// where its path does not name what the language needs a name for.
fn untold(output: &Written, told: &[Told<'_>]) -> Vec<Finding> {
    let file = output.file();
    let unnamed = match output.target() {
        Target::Rust | Target::TypeScript => return Vec::new(),
        Target::Python => None,
        Target::Go => go::package(file)
            .is_none()
            .then_some("the file is in no directory whose name a Go package can have"),
        Target::Swift => swift::holder(file).is_none().then_some(
            "the file is not named after a type Swift can have, as Messages.swift is",
        ),
        Target::Java => java::class(file).is_none().then_some(
            "the file is not a class in a package of Java's, as src/main/java/shop/Messages.java is",
        ),
    };
    let kind = FindingKind::Unwritable;
    let mut found = Vec::new();
    if let Some(what) = unnamed {
        found.push(Finding::new(kind, SETTINGS, file.to_owned(), what));
    }
    for one in told.iter().filter(|one| holds(output, one.entry)) {
        if let Some(why) = text::refused(one) {
            found.push(Finding::new(kind, SOURCE, one.id.clone(), why));
        }
    }
    found
}

fn code(output: &Written, told: &[Told<'_>]) -> Code {
    let chosen: Vec<&Told<'_>> = told.iter().filter(|one| holds(output, one.entry)).collect();
    let text = match output.target() {
        Target::Rust => rust::module(&chosen),
        Target::TypeScript => typescript::module(&chosen),
        Target::Python => python::module(&chosen),
        // A file that names no package or no type is refused before it is
        // written.
        Target::Go => go::module(go::package(output.file()).unwrap_or_default(), &chosen),
        Target::Swift => swift::module(swift::holder(output.file()).unwrap_or_default(), &chosen),
        Target::Java => {
            let (package, class) = java::class(output.file()).unwrap_or_default();
            java::module(&package, class, &chosen)
        }
    };
    Code {
        file: output.file().to_owned(),
        text,
    }
}

/// The name of the function of the message `id` in Rust and in Python:
/// `tag_too_long`.
fn snake(id: &str) -> String {
    id.replace('.', "_")
}

/// The name of the function of the message `id` in TypeScript, Go, Swift and
/// Java: `tagTooLong`.
fn camel(id: &str) -> String {
    Casing::Camel.of(&snake(id))
}

impl Told<'_> {
    /// The type of `lunarlight-said` its function answers, which has one
    /// name in every language.
    const fn answered(&self) -> &'static str {
        if self.open { "Sentence" } else { "Message" }
    }
}

/// What the doc comment of the function of a message says: its note. The id
/// is left to the code below it, as a comment that holds the word `todo`,
/// which an id may end in, is read as a task left open.
///
/// Its lines keep one space alone where they have more, as four begin a block
/// of code in Markdown.
fn note(one: &Told<'_>) -> String {
    let lines = one.entry.note().split(['\n', '\r']);
    let lines: Vec<String> = lines
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    lines.join("\n")
}

/// The note of a message where a doc comment is Markdown, and what reads one
/// runs a block of code in it as a test of the crate: a fence is written as
/// its marks.
fn doc(one: &Told<'_>) -> String {
    let note = note(one);
    note.replace("```", "\\`\\`\\`").replace("~~~", "\\~\\~\\~")
}

#[cfg(test)]
mod tests;
