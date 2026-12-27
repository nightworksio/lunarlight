//! What is wrong with what a catalog's messages say, and what of it is left
//! to translate.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use lunarlight_locale::Tag;
use lunarlight_messageformat::{FindingKind as Compared, Message, Syntax};

use crate::fit::{fits, uses};
use crate::{Catalog, Entry, SETTINGS, SOURCE, State, Translated, Translation};

/// Something about a catalog someone should look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum FindingKind {
    /// The message is not written in `MessageFormat` 2.
    BadMessage,
    /// The message can be read and is not whole in its language: it lacks a
    /// plural category, has one the language does not, or has markup that is
    /// not paired.
    Unsound,
    /// The message uses an argument it does not declare.
    UndeclaredArgument,
    /// The message declares an argument it does not use.
    UnusedArgument,
    /// The message writes an argument with a function for another kind of
    /// one.
    MisusedArgument,
    /// The translation has other arguments or other markup than the English.
    OtherArguments,
    /// The id is retired, and is said again.
    RetiredId,
    /// The id said in the place of a retired one is no message of the
    /// catalog.
    LostSuccessor,
    /// The translation is of no message of the catalog.
    UnknownId,
    /// The message cannot be written as code.
    Unwritable,
    /// The English was reworded after it was translated.
    Stale,
    /// Nobody has translated the message.
    Missing,
    /// No reader of the language has approved the translation.
    Draft,
}

impl FindingKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BadMessage => "bad_message",
            Self::Unsound => "unsound",
            Self::UndeclaredArgument => "undeclared_argument",
            Self::UnusedArgument => "unused_argument",
            Self::MisusedArgument => "misused_argument",
            Self::OtherArguments => "other_arguments",
            Self::RetiredId => "retired_id",
            Self::LostSuccessor => "lost_successor",
            Self::UnknownId => "unknown_id",
            Self::Unwritable => "unwritable",
            Self::Stale => "stale",
            Self::Missing => "missing",
            Self::Draft => "draft",
        }
    }

    /// Whether it is a fault, which is wrong whoever reads it, and not work
    /// a translator has yet to do. A message that is stale, missing or a
    /// draft is shown in English until somebody has done it, so the English
    /// can be reworded by whoever reads none of the other languages.
    #[must_use]
    pub const fn is_fault(self) -> bool {
        !matches!(self, Self::Stale | Self::Missing | Self::Draft)
    }
}

/// Something about one message of a catalog, or about one of its retired
/// ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    kind: FindingKind,
    file: String,
    id: String,
    what: String,
}

impl Finding {
    pub(crate) fn new(kind: FindingKind, file: &str, id: String, what: impl Into<String>) -> Self {
        Self {
            kind,
            file: file.to_owned(),
            id,
            what: what.into(),
        }
    }

    /// What it is.
    #[must_use]
    pub const fn kind(&self) -> FindingKind {
        self.kind
    }

    /// The file it is in, by its name in the catalog's directory.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The whole id of the message, the prefix before it.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// What is wrong, in a sentence without its full stop.
    #[must_use]
    pub fn what(&self) -> &str {
        &self.what
    }
}

/// `nl.toml: locale.tag.too_long: nobody has translated it`.
impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: {}", self.file, self.id, self.what)
    }
}

/// Everything about `catalog` someone should look at: the English in the
/// order of its file, then the retired ids, then each translation in the
/// order of the English, with what is of no message of it last.
#[must_use]
pub fn check(catalog: &Catalog) -> Vec<Finding> {
    let mut checked = Checked {
        catalog,
        english: BTreeMap::new(),
        found: Vec::new(),
    };
    for entry in catalog.messages() {
        checked.entry(entry);
    }
    checked.retired();
    for translation in catalog.translations() {
        checked.translation(translation);
    }
    checked.found
}

struct Checked<'c> {
    catalog: &'c Catalog,
    /// Each message of the English that can be read, by its id.
    english: BTreeMap<&'c str, Message>,
    found: Vec<Finding>,
}

impl<'c> Checked<'c> {
    fn find(&mut self, kind: FindingKind, file: &str, id: &str, what: impl Into<String>) {
        let id = self.catalog.whole_id(id);
        self.found.push(Finding::new(kind, file, id, what));
    }

    /// The message `text` writes, once what is wrong with it as one of
    /// `language` is found.
    fn read(
        &mut self,
        file: &str,
        id: &str,
        text: &str,
        language: Option<&Tag>,
    ) -> Option<Message> {
        let message = match Message::parse(text, Syntax::Two) {
            Ok(message) => message,
            Err(errors) => {
                for error in errors {
                    self.find(FindingKind::BadMessage, file, id, error.to_string());
                }
                return None;
            }
        };
        for unsound in language.map(|tag| message.check(tag)).unwrap_or_default() {
            let what = format!("{} {:?}", spelled(unsound.kind.name()), unsound.name);
            self.find(FindingKind::Unsound, file, id, what);
        }
        Some(message)
    }

    fn entry(&mut self, entry: &'c Entry) {
        let id = entry.id();
        if self.catalog.settings().is_retired(id) {
            let what = "the id is retired, and is never given to a message again";
            self.find(FindingKind::RetiredId, SOURCE, id, what);
        }
        let english = "en".parse::<Tag>().ok();
        let Some(message) = self.read(SOURCE, id, entry.message(), english.as_ref()) else {
            return;
        };
        let used: BTreeSet<String> = message
            .arguments()
            .into_iter()
            .map(|argument| argument.name)
            .collect();
        for declared in entry.arguments() {
            if !used.contains(declared.name()) {
                let what = format!("it declares ${} and does not use it", declared.name());
                self.find(FindingKind::UnusedArgument, SOURCE, id, what);
            }
        }
        for name in &used {
            if entry
                .arguments()
                .iter()
                .all(|declared| declared.name() != name)
            {
                let what = format!("it uses ${name} and does not declare it");
                self.find(FindingKind::UndeclaredArgument, SOURCE, id, what);
            }
        }
        self.misused(SOURCE, entry, &message);
        self.english.insert(id, message);
    }

    /// Finds each argument of `entry` that `message` writes with a function
    /// for another kind of one.
    fn misused(&mut self, file: &str, entry: &Entry, message: &Message) {
        for (name, function) in uses(message) {
            let mut arguments = entry.arguments().iter();
            let declared = arguments.find(|declared| declared.name() == name);
            if let (Some(declared), Some(function)) = (declared, function)
                && !fits(declared.kind(), function)
            {
                let what = format!(
                    "${name} is a {}, which :{} does not write",
                    declared.kind().name(),
                    function.name
                );
                self.find(FindingKind::MisusedArgument, file, entry.id(), what);
            }
        }
    }

    fn retired(&mut self) {
        let settings = self.catalog.settings();
        for (id, retired) in settings.retired() {
            let Some(next) = retired.successor() else {
                continue;
            };
            let last = settings.successor(id);
            if last.is_none_or(|last| self.catalog.message(last).is_none()) {
                let what =
                    format!("it names {next} as said in its place, which leads to no message");
                self.find(FindingKind::LostSuccessor, SETTINGS, id, what);
            }
        }
    }

    fn translation(&mut self, translation: &Translation) {
        let file = translation.file();
        let translated: BTreeMap<&str, &Translated> = translation
            .messages()
            .iter()
            .map(|message| (message.id(), message))
            .collect();
        for entry in self.catalog.messages() {
            if let Some(message) = translated.get(entry.id()) {
                self.translated(&file, translation.language(), entry, message);
            } else {
                let what = "nobody has translated it";
                self.find(FindingKind::Missing, &file, entry.id(), what);
            }
        }
        for message in translation.messages() {
            if self.catalog.message(message.id()).is_none() {
                let what = match self.catalog.settings().successor(message.id()) {
                    Some(next) => {
                        format!("the message is retired, and {next} is said in its place")
                    }
                    None => "the catalog has no such message".to_owned(),
                };
                self.find(FindingKind::UnknownId, &file, message.id(), what);
            }
        }
    }

    fn translated(&mut self, file: &str, language: &Tag, entry: &Entry, translated: &Translated) {
        let id = entry.id();
        if let Some(message) = self.read(file, id, translated.message(), Some(language)) {
            let compared = self.english.get(id).map(|english| message.compare(english));
            // What the English takes an argument for is what it declares, and
            // `misused` holds the translation to that: the English may write
            // a number plainly where another language has to say how.
            let others = compared.unwrap_or_default().into_iter();
            for other in others.filter(|other| other.kind != Compared::OtherArgumentKind) {
                let what = format!("{} {:?}", spelled(other.kind.name()), other.name);
                self.find(FindingKind::OtherArguments, file, id, what);
            }
            self.misused(file, entry, &message);
        }
        let source = entry.source();
        if translated.source() != source {
            let what =
                format!("the English was reworded after it was translated; its source is {source}");
            self.find(FindingKind::Stale, file, id, what);
        }
        if translated.state() == State::Draft {
            let what = "no reader of the language has approved it";
            self.find(FindingKind::Draft, file, id, what);
        }
    }
}

/// The name of a kind as words: `missing category`.
fn spelled(name: &str) -> String {
    name.replace('_', " ")
}

#[cfg(test)]
mod tests;
