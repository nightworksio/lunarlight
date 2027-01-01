//! What is wrong with what a catalog's messages say, and what of it is left
//! to translate.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use lunarlight_locale::{Direction, Tag};
use lunarlight_messageformat::{FindingKind as Compared, Message, Syntax};
use lunarlight_said::Marking;

use crate::fit::{fits, introduced, uses};
use crate::length::{Measure, longest, withheld};
use crate::settings::within;
use crate::translation::file_of;
use crate::{
    ArgumentKind, Catalog, Declared, Entry, Holds, SETTINGS, SOURCE, State, Translated, Translation,
};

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
    /// The message declares a text and does not say whose it is, so a
    /// sentence of our own could be handed over as one and stay in English
    /// in every language.
    UnsaidText,
    /// The message shows somebody else's words and does not introduce them,
    /// so they read as its own.
    BareWords,
    /// The message is one a stranger reads in English, and declares an
    /// argument that is private.
    PrivateInSentence,
    /// The message says the most characters it is, and writes a value
    /// whose length nobody says: an argument that declares no most of its
    /// own, or an expression of no value.
    Unmeasured,
    /// The message is longer at its longest than the most it says, in the
    /// English or in a translation.
    TooLong,
    /// The translation has other arguments or other markup than the English.
    OtherArguments,
    /// The settings name a group, and no message is in it.
    UnknownGroup,
    /// The id is retired, and is said again.
    RetiredId,
    /// The id said in the place of a retired one is no message of the
    /// catalog.
    LostSuccessor,
    /// The id was said or retired before, and the catalog lists it nowhere.
    DroppedId,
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
    /// Another catalog says the same English, and puts it into the language
    /// otherwise.
    Disagreed,
    /// A pair kept apart is of no two messages of one English that a
    /// language says otherwise.
    NeedlessApart,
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
            Self::UnsaidText => "unsaid_text",
            Self::BareWords => "bare_words",
            Self::PrivateInSentence => "private_in_sentence",
            Self::Unmeasured => "unmeasured",
            Self::TooLong => "too_long",
            Self::OtherArguments => "other_arguments",
            Self::UnknownGroup => "unknown_group",
            Self::RetiredId => "retired_id",
            Self::LostSuccessor => "lost_successor",
            Self::DroppedId => "dropped_id",
            Self::UnknownId => "unknown_id",
            Self::Unwritable => "unwritable",
            Self::Stale => "stale",
            Self::Missing => "missing",
            Self::Draft => "draft",
            Self::Disagreed => "disagreed",
            Self::NeedlessApart => "needless_apart",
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
/// order of its file, then the groups the settings name and the retired ids, then each translation in the
/// order of the English, with what is of no message of it last.
#[must_use]
pub fn check(catalog: &Catalog) -> Vec<Finding> {
    let mut checked = Checked {
        catalog,
        english: BTreeMap::new(),
        findings: Findings::of(Some(catalog)),
    };
    for entry in catalog.messages() {
        checked.entry(entry);
    }
    checked.groups();
    checked.retired();
    for translation in catalog.translations() {
        checked.translation(translation);
    }
    checked.findings.found
}

/// Everything about one message in another language someone should look at:
/// `translated`, held to `entry`, the English it is a translation of, in
/// `language`, with no catalog around the two. It is for whoever has one
/// text at hand, such as a page a translator writes it on.
///
/// What is found, its order and its sentences are what [`check`] finds of
/// that message in that language. Two things take a catalog and are left to
/// [`check`]: whether the message is there and whether its id is, as the
/// entry is given; and the prefix of the catalog, which no entry has, so
/// [`Finding::id`] is the entry's id alone. The English is taken as it is:
/// what is wrong with it is found in the catalog it is of.
///
/// ```
/// use lunarlight_catalog::{Catalog, Limits, State, Translated, check_translation};
///
/// let catalog = Catalog::read(
///     [
///         ("catalog.toml", "prefix = \"acme\""),
///         (
///             "en.toml",
///             "[asked]\nnote = \"On the door.\"\nmessage = \"{$who} is at the door\"\n\
///              arguments.who = { kind = \"text\", holds = \"name\", shown = \"public\" }",
///         ),
///     ],
///     Limits::new(),
/// )?;
/// let entry = &catalog.messages()[0];
/// let written = Translated::of(entry, "er staat iemand voor de deur", State::Reviewed);
/// let found = check_translation(entry, &"nl".parse()?, &written);
/// assert_eq!(
///     found[0].to_string(),
///     "nl.toml: asked: missing argument \"who\"",
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn check_translation(entry: &Entry, language: &Tag, translated: &Translated) -> Vec<Finding> {
    let english = Message::parse(entry.message(), Syntax::Two).ok();
    let mut findings = Findings::of(None);
    let file = file_of(language);
    findings.translated(&file, language, entry, english.as_ref(), translated);
    findings.found
}

/// Each id `before` said or listed as retired that `now` lists nowhere:
/// `before` is the same catalog at an earlier version, such as the last one
/// released.
///
/// A message that is gone is listed as [`Retired`](crate::Retired) for
/// good, and a retired id is never taken off the list, since a log or a
/// client of the earlier version may hold it. One catalog alone cannot show
/// that an id was forgotten, so this is no part of [`check`].
#[must_use]
pub fn dropped(before: &Catalog, now: &Catalog) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut find = |id: &str, what: &str| {
        let kind = FindingKind::DroppedId;
        found.push(Finding::new(kind, SETTINGS, before.whole_id(id), what));
    };
    // Under another prefix every id is another.
    let same = before.settings().prefix() == now.settings().prefix();
    let retired = |id: &str| same && now.settings().is_retired(id);
    for entry in before.messages() {
        let id = entry.id();
        if !(retired(id) || (same && now.message(id).is_some())) {
            find(
                id,
                "it was said before, and is neither a message nor retired",
            );
        }
    }
    for (id, _) in before.settings().retired() {
        if !retired(id) {
            find(
                id,
                "it was retired before, and is no longer listed as retired",
            );
        }
    }
    found
}

/// Everything about `catalogs` together someone should look at: each
/// translation that puts an English text into its language otherwise than
/// an earlier catalog's message of that English does, and each pair kept
/// apart that is of no such two.
///
/// One English text is said in a language one way, so a person reads one
/// sentence for it whichever crate said it, and a sentence translated twice
/// drifts. A pair a catalog keeps [`Apart`](crate::Apart) is the exception.
/// A translation is held to the first earlier one of its English that it is
/// not kept apart from, so each that differs is found once. One catalog
/// alone cannot show any of it, as with [`dropped`], so this is no part of
/// [`check`]. A pair whose other message is of a catalog not given is left
/// as it is.
#[must_use]
pub fn agreed(catalogs: &[&Catalog]) -> Vec<Finding> {
    let said = said(catalogs);
    let apart = kept_apart(catalogs);
    let is_apart = |one: &str, other: &str| {
        let pair = |one: &str, other: &str| (one.to_owned(), other.to_owned());
        apart.contains(&pair(one, other)) || apart.contains(&pair(other, one))
    };
    let mut found = Vec::new();
    for holders in said.values() {
        for (at, mine) in holders.iter().enumerate() {
            for translation in mine.catalog.translations() {
                let Some(text) = translated(translation, mine.id) else {
                    continue;
                };
                let language = translation.language();
                let earlier = holders
                    .iter()
                    .take(at)
                    .filter(|other| !is_apart(&mine.whole, &other.whole));
                let first = earlier
                    .filter_map(|other| Some((other, other.translated(language)?)))
                    .next();
                let Some((other, theirs)) = first else {
                    continue;
                };
                if theirs != text {
                    let what = format!(
                        "{} says the same English, which this language says as {theirs:?}; say it one way, or keep the two apart in catalog.toml",
                        other.whole
                    );
                    let file = translation.file();
                    found.push(Finding::new(
                        FindingKind::Disagreed,
                        &file,
                        mine.whole.clone(),
                        what,
                    ));
                }
            }
        }
    }
    for catalog in catalogs {
        for (id, kept) in catalog.settings().apart() {
            if let Some(what) = needless(catalogs, &said, catalog, id, kept.from()) {
                let whole = catalog.whole_id(id);
                found.push(Finding::new(
                    FindingKind::NeedlessApart,
                    SETTINGS,
                    whole,
                    what,
                ));
            }
        }
    }
    found
}

/// A message of one of several catalogs.
struct Held<'c> {
    /// Its id, the prefix before it.
    whole: String,
    /// Its id without the prefix.
    id: &'c str,
    catalog: &'c Catalog,
}

impl Held<'_> {
    /// The message, as its catalog says it in `language`.
    fn translated(&self, language: &Tag) -> Option<&str> {
        let translations = self.catalog.translations().iter();
        let mut translations = translations;
        let translation = translations.find(|one| one.language() == language);
        translation.and_then(|one| translated(one, self.id))
    }
}

/// Each message of `catalogs`, by its English, in the order they are given.
fn said<'c>(catalogs: &[&'c Catalog]) -> BTreeMap<&'c str, Vec<Held<'c>>> {
    let mut said: BTreeMap<&str, Vec<Held<'_>>> = BTreeMap::new();
    for &catalog in catalogs {
        for entry in catalog.messages() {
            let whole = catalog.whole_id(entry.id());
            let held = Held {
                whole,
                id: entry.id(),
                catalog,
            };
            said.entry(entry.message()).or_default().push(held);
        }
    }
    said
}

/// Each pair the catalogs keep apart, by their whole ids.
fn kept_apart(catalogs: &[&Catalog]) -> BTreeSet<(String, String)> {
    let mut apart = BTreeSet::new();
    for catalog in catalogs {
        for (id, kept) in catalog.settings().apart() {
            apart.insert((catalog.whole_id(id), kept.from().to_owned()));
        }
    }
    apart
}

/// The message `id`, without the prefix, as `translation` says it.
fn translated<'t>(translation: &'t Translation, id: &str) -> Option<&'t str> {
    let found = translation.messages().iter().find(|one| one.id() == id);
    found.map(Translated::message)
}

/// Why `catalog` keeps its message `id`, without the prefix, apart from
/// `from` for nothing; or nothing where the two are of one English and a
/// language says them otherwise, or where no catalog of `from` is given.
fn needless(
    catalogs: &[&Catalog],
    said: &BTreeMap<&str, Vec<Held<'_>>>,
    catalog: &Catalog,
    id: &str,
    from: &str,
) -> Option<String> {
    let Some(entry) = catalog.message(id) else {
        return Some("the catalog has no message of the id it keeps apart".to_owned());
    };
    let holders = said.get(entry.message()).map_or(&[][..], Vec::as_slice);
    let Some(other) = holders.iter().find(|other| other.whole == from) else {
        let prefix = from.split_once('.').map_or(from, |(prefix, _)| prefix);
        let given = catalogs.iter().any(|one| one.settings().prefix() == prefix);
        return given.then(|| format!("{from} is no message of the same English"));
    };
    let otherwise = catalog.translations().iter().any(|translation| {
        let mine = translated(translation, id);
        let theirs = other.translated(translation.language());
        mine.zip(theirs)
            .is_some_and(|(mine, theirs)| mine != theirs)
    });
    (!otherwise).then(|| {
        format!("{from} is said as this message is in every language; take the pair off the list")
    })
}

struct Checked<'c> {
    catalog: &'c Catalog,
    /// Each message of the English that can be read, by its id.
    english: BTreeMap<&'c str, Message>,
    findings: Findings<'c>,
}

/// What is found of messages, each held to its entry alone.
struct Findings<'c> {
    /// The catalog they are of, whose prefix is before each id, where there
    /// is one.
    catalog: Option<&'c Catalog>,
    found: Vec<Finding>,
}

impl<'c> Findings<'c> {
    /// Nothing yet, of the messages of `catalog`, or of one that is in none.
    const fn of(catalog: Option<&'c Catalog>) -> Self {
        Self {
            catalog,
            found: Vec::new(),
        }
    }

    fn find(&mut self, kind: FindingKind, file: &str, id: &str, what: impl Into<String>) {
        let id = self
            .catalog
            .map_or_else(|| id.to_owned(), |catalog| catalog.whole_id(id));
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
}

impl<'c> Checked<'c> {
    fn find(&mut self, kind: FindingKind, file: &str, id: &str, what: impl Into<String>) {
        self.findings.find(kind, file, id, what);
    }

    fn entry(&mut self, entry: &'c Entry) {
        let id = entry.id();
        if self.catalog.settings().is_retired(id) {
            let what = "the id is retired, and is never given to a message again";
            self.find(FindingKind::RetiredId, SOURCE, id, what);
        }
        if self.catalog.settings().is_sentence(id) {
            let private = |declared: &&Declared| declared.marking() == Marking::Private;
            for declared in entry.arguments().iter().filter(private) {
                let what = format!(
                    "a stranger reads it in English, and ${} is private",
                    declared.name()
                );
                self.find(FindingKind::PrivateInSentence, SOURCE, id, what);
            }
        }
        for declared in entry.arguments() {
            let text = matches!(declared.kind(), ArgumentKind::Text | ArgumentKind::List);
            if text && declared.holds().is_none() {
                let what = format!(
                    "${} is a text, and says neither that it holds a name nor somebody else's words; a sentence of our own is a message, and the application's own words a phrase",
                    declared.name()
                );
                self.find(FindingKind::UnsaidText, SOURCE, id, what);
            }
        }
        let english = "en".parse::<Tag>().ok();
        let read = self
            .findings
            .read(SOURCE, id, entry.message(), english.as_ref());
        let Some(message) = read else {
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
        self.findings.misused(SOURCE, entry, &message);
        self.findings.bare(SOURCE, entry, &message);
        if let Some(english) = &english {
            self.findings.measured(SOURCE, entry, &message, english);
        }
        self.english.insert(id, message);
    }
}

impl Findings<'_> {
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

    /// Finds each of somebody else's words that `message` shows as if they
    /// were its own. Words nobody is shown need no introduction.
    fn bare(&mut self, file: &str, entry: &Entry, message: &Message) {
        let shown = |declared: &&Declared| {
            declared.holds() == Some(Holds::Words) && declared.marking() == Marking::Public
        };
        for declared in entry.arguments().iter().filter(shown) {
            if !introduced(message, declared.name()) {
                let what = format!(
                    "${} is somebody else's words, and no colon or quote introduces them",
                    declared.name()
                );
                self.find(FindingKind::BareWords, file, entry.id(), what);
            }
        }
    }

    /// Finds where `message`, of `entry` in `language`, is longer at its
    /// longest than the most the entry says. What the English leaves
    /// unmeasured is found in the English alone: a translation is measured
    /// by the English's arguments, and one that writes a value the English
    /// does not is found as having other arguments.
    fn measured(&mut self, file: &str, entry: &Entry, message: &Message, language: &Tag) {
        let Some(most) = entry.most() else {
            return;
        };
        let english = file == SOURCE;
        let unmeasured = entry
            .arguments()
            .iter()
            .filter(|declared| declared.most().is_none());
        let mut whole = true;
        for declared in unmeasured {
            whole = false;
            if english {
                let what = format!(
                    "it is at most {most} characters, and ${} says no most of its own",
                    declared.name()
                );
                self.find(FindingKind::Unmeasured, file, entry.id(), what);
            }
        }
        if !whole {
            return;
        }
        // A private argument is written as what stands in its place for a
        // reader who may not see it.
        let of = |name: &str| {
            let declared = entry
                .arguments()
                .iter()
                .find(|declared| declared.name() == name)?;
            let most = declared.most()?;
            Some(match declared.marking() {
                Marking::Private => most.max(withheld()),
                Marking::Public => most,
            })
        };
        let measure = Measure {
            most: &of,
            isolated: language.direction() == Direction::Rtl,
        };
        match longest(message, &measure) {
            Some(longest) if longest > most => {
                let what = format!("it is {longest} characters at its longest, and at most {most}");
                self.find(FindingKind::TooLong, file, entry.id(), what);
            }
            None if english => {
                let what = format!(
                    "it is at most {most} characters, and writes a value of no known length"
                );
                self.find(FindingKind::Unmeasured, file, entry.id(), what);
            }
            // Within its most, or a translation the English already
            // found as other than it.
            Some(_) | None => {}
        }
    }
}

impl Checked<'_> {
    /// Finds each group that is misspelt: what is said of it would be said of
    /// no message, and nobody told.
    fn groups(&mut self) {
        for (key, group) in self.catalog.settings().groups() {
            let mut messages = self.catalog.messages().iter();
            if !messages.any(|entry| within(entry.id(), group)) {
                let what = format!("`{key}` names the group, and no message is in it");
                self.find(FindingKind::UnknownGroup, SETTINGS, group, what);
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
                let english = self.english.get(entry.id());
                let language = translation.language();
                self.findings
                    .translated(&file, language, entry, english, message);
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
}

impl Findings<'_> {
    /// Finds what is wrong with `translated`, in `language`, as a
    /// translation of `entry`, whose message is `english` where it can be
    /// read, and what of it is left to do.
    fn translated(
        &mut self,
        file: &str,
        language: &Tag,
        entry: &Entry,
        english: Option<&Message>,
        translated: &Translated,
    ) {
        let id = entry.id();
        if let Some(message) = self.read(file, id, translated.message(), Some(language)) {
            let compared = english.map(|english| message.compare(english));
            // What the English takes an argument for is what it declares, and
            // `misused` holds the translation to that: the English may write
            // a number plainly where another language has to say how.
            let others = compared.unwrap_or_default().into_iter();
            for other in others.filter(|other| other.kind != Compared::OtherArgumentKind) {
                let what = format!("{} {:?}", spelled(other.kind.name()), other.name);
                self.find(FindingKind::OtherArguments, file, id, what);
            }
            self.misused(file, entry, &message);
            self.bare(file, entry, &message);
            self.measured(file, entry, &message, language);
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
