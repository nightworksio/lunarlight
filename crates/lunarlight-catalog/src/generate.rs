//! The code that says a catalog's messages in English.
//!
//! What a message can be written as here is less than what `MessageFormat`
//! 2 says: a value in a sentence, and a choice by a number's plural or by a
//! name. The code writes no locale's data, so a message that needs any, a
//! date or a currency, is refused as [`FindingKind::Unwritable`] and not
//! written some other way.

mod rust;
mod sentence;
mod typescript;

use lunarlight_codegen::Casing;
use lunarlight_messageformat::{Message, Syntax};

use crate::settings::within;
use crate::{Catalog, Entry, Finding, FindingKind, SOURCE, Target, Written, check};

use sentence::Sentence;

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
}

/// A message, as code is written of it.
struct Told<'c> {
    entry: &'c Entry,
    /// The whole id.
    id: String,
    sentence: Sentence,
    /// The features of the crate it is behind.
    features: Vec<&'c str>,
}

impl Catalog {
    /// The code that says the messages in English, a [`Code`] for each file
    /// the settings name, in their order.
    ///
    /// It is laid out one way, which no formatter's settings change, so a
    /// test can hold the files that are kept to it: the module is declared
    /// under `#[rustfmt::skip]`, and Prettier told to pass it over.
    ///
    /// # Errors
    ///
    /// Every fault [`check`](crate::check) finds, and where it finds none,
    /// every message that cannot be written as code, and every two whose
    /// ids give one name.
    pub fn code(&self) -> Result<Vec<Code>, Vec<Finding>> {
        let faults: Vec<Finding> = check(self)
            .into_iter()
            .filter(|finding| finding.kind().is_fault())
            .collect();
        if !faults.is_empty() {
            return Err(faults);
        }
        let mut told = Vec::new();
        let mut unwritable = Vec::new();
        for entry in self.messages() {
            let id = self.whole_id(entry.id());
            match sentence(entry) {
                Ok(sentence) => told.push(Told {
                    entry,
                    id,
                    sentence,
                    features: self.settings().features(entry.id()),
                }),
                Err(why) => {
                    unwritable.push(Finding::new(FindingKind::Unwritable, SOURCE, id, why));
                }
            }
        }
        unwritable.extend(collided(&told));
        if !unwritable.is_empty() {
            return Err(unwritable);
        }
        let written = self.settings().written().iter();
        Ok(written.map(|output| code(output, &told)).collect())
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

fn code(output: &Written, told: &[Told<'_>]) -> Code {
    let chosen: Vec<&Told<'_>> = told
        .iter()
        .filter(|one| {
            let groups = output.groups();
            groups.is_empty() || groups.iter().any(|group| within(one.entry.id(), group))
        })
        .collect();
    let text = match output.target() {
        Target::Rust => rust::module(&chosen),
        Target::TypeScript => typescript::module(&chosen),
    };
    Code {
        file: output.file().to_owned(),
        text,
    }
}

/// The name of the function of the message `id` in Rust: `tag_too_long`.
fn snake(id: &str) -> String {
    id.replace('.', "_")
}

/// The name of the function of the message `id` in TypeScript:
/// `tagTooLong`.
fn camel(id: &str) -> String {
    Casing::Camel.of(&snake(id))
}

/// What the doc comment of the function of a message says.
fn doc(one: &Told<'_>) -> String {
    format!("{}\n\n`{}`", one.entry.note(), one.id)
}

#[cfg(test)]
mod tests;
