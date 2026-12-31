//! What was said, put into a language: the messages of several catalogs,
//! ready to be written.

use std::collections::{BTreeMap, BTreeSet};
use std::iter::once;

use lunarlight_locale::{Direction, Tag, fallbacks};
use lunarlight_messageformat::{
    Arguments, Call, Formatted, FormattedPart, Formatter, FunctionErrorKind, Input, Message,
    MessageFunction, Number, Resolved, Syntax, Value,
};
use lunarlight_said::{Argument, Decimal, Lasting, Said, TimeUnit};

use crate::{Catalog, Finding, Limits, MESSAGES, QUOTED, State, check, messages};

/// What stands in the place of a value its reader may not see, in every
/// language.
pub const WITHHELD: &str = "[withheld]";

/// The language every catalog's messages are written in first.
const ENGLISH: &str = "en";

/// The messages of an application and of what it is built with, each
/// catalog read and every message in it parsed once: what a [`Said`] is put
/// into its reader's language by.
///
/// ```
/// use lunarlight_catalog::{Catalog, Catalogs, Limits, source_of};
/// use lunarlight_said::Said;
///
/// let english = "[sent]\nnote = \"n\"\nmessage = \"Order {$order} was sent.\"\n\
///                arguments.order = { kind = \"text\", shown = \"public\", holds = \"name\" }";
/// let dutch = format!(
///     "[sent]\nmessage = \"Bestelling {{$order}} is verstuurd.\"\nstate = \"reviewed\"\nsource = \"{}\"",
///     source_of("Order {$order} was sent.")
/// );
/// let files = [("catalog.toml", "prefix = \"acme\""), ("en.toml", english), ("nl.toml", dutch.as_str())];
/// let catalogs = Catalogs::new()
///     .with(&Catalog::read(files, Limits::new())?)
///     .map_err(|found| found[0].to_string())?;
///
/// let said = Said::new("acme.sent").public("order", "7");
/// let written = catalogs.render(&said, &"nl-BE".parse()?).ok_or("it is in no catalog")?;
/// assert_eq!(written.text(), "Bestelling 7 is verstuurd.");
/// assert_eq!(written.language().as_str(), "nl");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Which language
///
/// A message is written in the language asked for, else in what is left of
/// that as a subtag is dropped (RFC 4647, section 3.4), and else in English.
/// A translation that is stale or a draft is passed over, as its reader
/// would be told something nobody stands for; [`Catalogs::drafts`] shows
/// them, for whoever reads them over in the application itself.
///
/// So is a message that cannot be written whole in a language: one that
/// gives a function what it does not take, or one with a length of time
/// or a size in a language whose words for its units no catalog holds.
///
/// # A length of time and a size
///
/// A length of time is said in the largest unit it is a whole number of,
/// `an hour` or `3 days`, as `lunarlight_said::Lasting` says it in English,
/// and a size in bytes. The words are messages of this crate's own
/// catalog, [`MESSAGES`](crate::MESSAGES), under `catalog.lasting` and
/// `catalog.size`, in every language it is translated into: each set of
/// catalogs holds them, and a catalog added with a message of the same id
/// words it as it likes.
#[derive(Debug, Clone)]
pub struct Catalogs {
    /// Each language a message is shown in, in the order they were found.
    languages: Vec<Tag>,
    /// Each message by its whole id, in each language by its tag.
    messages: BTreeMap<String, BTreeMap<String, Message>>,
    /// This crate's own messages, by their whole id and language, for the
    /// words of the units of a length of time and of a size: no language
    /// is shown in for them alone.
    own: BTreeMap<String, BTreeMap<String, Message>>,
    drafts: bool,
}

impl Default for Catalogs {
    fn default() -> Self {
        Self::new()
    }
}

/// A message, written in a language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered<'c> {
    text: String,
    language: &'c Tag,
}

impl Rendered<'_> {
    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The language it is written in, which may be another than was asked
    /// for: what a `Content-Language` or a `lang` says.
    #[must_use]
    pub const fn language(&self) -> &Tag {
        self.language
    }

    /// The text, handed over.
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }
}

impl Catalogs {
    /// No catalog, and no language: the words of the units of a length of
    /// time and of a size alone.
    #[must_use]
    pub fn new() -> Self {
        let empty = Self {
            languages: Vec::new(),
            messages: BTreeMap::new(),
            own: BTreeMap::new(),
            drafts: false,
        };
        // A test holds this crate's own catalog to read and to hold, so
        // none of it is left out but where that test fails.
        let own = Catalog::read(MESSAGES, Limits::new())
            .ok()
            .and_then(|catalog| empty.clone().with(&catalog).ok())
            .map_or_else(BTreeMap::new, |read| read.messages);
        Self { own, ..empty }
    }

    /// The same, showing a translation that is stale or a draft of every
    /// catalog added after this.
    #[must_use]
    pub const fn drafts(mut self) -> Self {
        self.drafts = true;
        self
    }

    /// The same, with the messages of `catalog`. One whose whole id is there
    /// already takes its place, so an application words a message of a crate
    /// it is built with as it likes.
    ///
    /// # Errors
    ///
    /// Every fault [`check`] finds, so that a message that cannot be written
    /// is found as the application starts and not by its reader.
    pub fn with(mut self, catalog: &Catalog) -> Result<Self, Vec<Finding>> {
        let mut faults = check(catalog);
        faults.retain(|finding| finding.kind().is_fault());
        if !faults.is_empty() {
            return Err(faults);
        }
        for entry in catalog.messages() {
            let id = catalog.whole_id(entry.id());
            // Its translations go with the words they were made of.
            self.messages.remove(&id);
            self.keep(id, ENGLISH.parse().ok(), entry.message());
        }
        for translation in catalog.translations() {
            for message in translation.messages() {
                let source = catalog.message(message.id()).map(crate::Entry::source);
                let stands = message.state() == State::Reviewed
                    && source.as_deref() == Some(message.source());
                if stands || self.drafts {
                    let id = catalog.whole_id(message.id());
                    self.keep(id, Some(translation.language().clone()), message.message());
                }
            }
        }
        Ok(self)
    }

    /// Keeps the message `text` writes under `id` in `language`. The check
    /// read each, so none is left out here.
    fn keep(&mut self, id: String, language: Option<Tag>, text: &str) {
        let kept = language.zip(Message::parse(text, Syntax::Two).ok());
        let language = kept.as_ref().map(|(language, _)| language.clone());
        let unseen = language.filter(|language| !self.languages.contains(language));
        self.languages.extend(unseen);
        let named = kept.map(|(language, message)| (language.as_str().to_owned(), message));
        self.messages.entry(id).or_default().extend(named);
    }

    /// Each language some message is shown in, English first where there is
    /// a message at all: what the language of a reader is chosen from, by
    /// `lunarlight_locale::lookup`.
    #[must_use]
    pub fn languages(&self) -> &[Tag] {
        &self.languages
    }

    /// `said` in `language`, or in the nearest to it that has the message
    /// whole, English last. Nothing where no catalog has the message, or
    /// `said` lacks an argument it writes: whoever holds its English shows
    /// that.
    ///
    /// Every argument `said` holds is written, a private one too. What is
    /// for somebody who may not see those is [`Said::shown`], in which each
    /// is withheld: [`WITHHELD`] stands in its place.
    #[must_use]
    pub fn render(&self, said: &Said<'_>, language: &Tag) -> Option<Rendered<'_>> {
        self.nearest(language).into_iter().find_map(|language| {
            let text = self.render_in(said, language)?;
            Some(Rendered { text, language })
        })
    }

    /// The languages a reader of `language` is told something in, the nearest
    /// first: it, what is left of it as subtags are dropped (RFC 4647, 3.4),
    /// and English, each where some message is shown in it.
    ///
    /// Whoever tells several messages as one text tries each of these with
    /// all of them, by [`render_in`](Self::render_in): a reader of `nl-BE`,
    /// in which one is worded and the others are not, has them all in `nl`.
    #[must_use]
    pub fn nearest(&self, language: &Tag) -> Vec<&Tag> {
        let nearer = fallbacks(&[language.canonical()]);
        let tried = nearer.iter().map(Tag::as_str).chain(once(ENGLISH));
        let mut found: Vec<&Tag> = Vec::new();
        for tag in tried {
            let language = self.languages.iter().find(|one| one.as_str() == tag);
            found.extend(language.filter(|one| !found.contains(one)));
        }
        found
    }

    /// `said` in `language` alone, or nothing where no catalog has it there
    /// whole.
    #[must_use]
    pub fn render_in(&self, said: &Said<'_>, language: &Tag) -> Option<String> {
        let message = self.messages.get(said.id())?.get(language.as_str())?;
        self.written(message, said, language)
    }

    /// `message` with the arguments of `said`, or nothing where it cannot
    /// be written whole in `language`.
    fn written(&self, message: &Message, said: &Said<'_>, language: &Tag) -> Option<String> {
        let mut arguments = Arguments::new();
        let mut withheld = BTreeSet::new();
        for given in said.arguments() {
            match self.value(given.argument(), language)? {
                Shown::Value(value) => arguments = arguments.with(given.name(), value),
                Shown::Withheld => {
                    withheld.insert(format!("${}", given.name()));
                }
            }
        }
        let formatter = Formatter::new(language.clone())
            // In a line read from the right, a value read from the left has
            // to be kept from moving the words around it.
            .isolating(language.direction() == Direction::Rtl)
            .with(QUOTED, &Quoted);
        whole(formatter.format(message, &arguments), &withheld)
    }

    /// `argument` as a message is given it, in `language`: nothing where it
    /// cannot be written there.
    fn value(&self, argument: &Argument<'_>, language: &Tag) -> Option<Shown> {
        let value = match argument {
            Argument::Text(text) => Value::from(&**text),
            // The application's own words are the same in every language.
            Argument::Phrase(phrase) => Value::from(phrase.as_str()),
            Argument::Name(name) => Value::from(name.as_str()),
            Argument::Decimal(decimal) => Value::from(decimal.as_str()),
            Argument::Instant(instant) => Value::from(instant.as_str()),
            Argument::Whole(number) => {
                Value::from(number.get().to_string().parse::<Number>().ok()?)
            }
            Argument::List(list) => {
                Value::from(list.texts().map(str::to_owned).collect::<Vec<_>>())
            }
            // The units of these are words, which are messages of their own.
            Argument::Lasting(lasting) => {
                let seconds = lasting.seconds();
                let said = Said::from(words(*lasting, &seconds)?);
                Value::from(self.unit(&said, language)?)
            }
            Argument::Bytes(size) => {
                let said = Said::from(messages::size_bytes(size.get()));
                Value::from(self.unit(&said, language)?)
            }
            // One sentence is in one language, so a message within it that
            // is not in this one sends the whole to the next.
            Argument::Said(said) => {
                let message = self.messages.get(said.id())?.get(language.as_str())?;
                Value::from(self.written(message, said, language)?)
            }
            Argument::Withheld => return Some(Shown::Withheld),
        };
        Some(Shown::Value(value))
    }
}

impl Catalogs {
    /// `said`, the words of a unit, in `language`: as a catalog added words
    /// them, or as this crate's does.
    fn unit(&self, said: &Said<'_>, language: &Tag) -> Option<String> {
        let words = [&self.messages, &self.own].into_iter().find_map(|held| {
            held.get(said.id())
                .and_then(|languages| languages.get(language.as_str()))
        })?;
        self.written(words, said, language)
    }
}

/// The message that says `lasting`, whose `seconds` are those it writes
/// where it is a whole number of no unit.
fn words(lasting: Lasting, seconds: &str) -> Option<lunarlight_said::Message<'_>> {
    Some(match lasting.whole() {
        Some((count, TimeUnit::Week)) => messages::lasting_weeks(count),
        Some((count, TimeUnit::Day)) => messages::lasting_days(count),
        Some((count, TimeUnit::Hour)) => messages::lasting_hours(count),
        Some((count, TimeUnit::Minute)) => messages::lasting_minutes(count),
        Some((count, TimeUnit::Second)) => messages::lasting_seconds(count),
        None => messages::lasting_fraction(Decimal::written(seconds)?),
    })
}

/// What a message is given for an argument.
enum Shown {
    /// Its value.
    Value(Value),
    /// Nothing, as its reader may not see it.
    Withheld,
}

/// The text of `written`, [`WITHHELD`] in the place of each variable in
/// `withheld`, or nothing where any other could not be written.
fn whole(written: Formatted, withheld: &BTreeSet<String>) -> Option<String> {
    if withheld.is_empty() && !written.errors.is_empty() {
        return None;
    }
    let parts = written.parts.into_iter().map(|part| match part {
        FormattedPart::Fallback(source) if !withheld.contains(&source) => None,
        FormattedPart::Fallback(_) => Some(FormattedPart::Text(WITHHELD.to_owned())),
        part => Some(part),
    });
    let parts = parts.collect::<Option<Vec<_>>>()?;
    let errors = Vec::new();
    Some(Formatted { parts, errors }.to_string())
}

/// The function [`QUOTED`] names, for whoever writes a message by
/// `lunarlight-messageformat` themselves: a text in double quotes, with what
/// hides in it escaped.
#[derive(Debug, Clone, Copy, Default)]
pub struct Quoted;

impl MessageFunction for Quoted {
    fn format(&self, call: &Call) -> Result<Resolved, FunctionErrorKind> {
        let text = call.operand.and_then(Input::text);
        let text = text.ok_or(FunctionErrorKind::BadOperand)?;
        Ok(Resolved::from(format!("{text:?}")))
    }
}

#[cfg(test)]
mod tests;
