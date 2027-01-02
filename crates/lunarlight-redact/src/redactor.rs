//! The rules together, over text and over JSON.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::sync::Arc;

use lunarlight_lines::{Lines, Place};
#[cfg(doc)]
use lunarlight_secret::REDACTED_PREFIX;
use lunarlight_secret::{REDACTED, Secret};
use serde_json::{Map, Value};

use crate::drawn::MarkerKey;
use crate::error::{RuleError, TooMany};
use crate::keys::{Keys, is_count, means_otherwise};
use crate::report::Report;
use crate::rules::marked::Showing;
use crate::rules::{OVERLONG, Rules};
use crate::shape::Shape;
use crate::sighting::Sighting;
use crate::stream::Stream;

/// What a [`Redactor`] is made of.
///
/// It starts with everything that ships: the marker `[REDACTED]`, the keys of
/// [`Keys::credentials`] and [`Keys::private_content`], and the shapes of
/// [`Shape::standard`]. Forgetting to ask for a rule must not be how a token
/// is logged. Only the known values start empty, since they are the caller's.
///
/// Keep one and [`build`](Self::build) it again when a secret changes: a
/// redactor does not change, and building shares the shapes it was given.
#[derive(Debug, Clone)]
pub struct Builder {
    marker: String,
    named_known: bool,
    keys: Keys,
    shapes: Option<Vec<Shape>>,
    known: Vec<Secret<String>>,
    /// Known values that a text of their own replaces. The text may hold one,
    /// until it is refused, so it is held as a secret too.
    replaced: Vec<(Secret<String>, Vec<Secret<String>>)>,
    shortest_known: NonZeroUsize,
    references: Option<Keys>,
    marker_key: Option<MarkerKey>,
}

impl Default for Builder {
    fn default() -> Self {
        Redactor::builder()
    }
}

impl Builder {
    /// Writes `marker` in place of what is removed.
    ///
    /// One spelling per redactor, because a reader searches a log for it to
    /// check that the log was scrubbed. A known value written by its name,
    /// with [`named_known`](Self::named_known), is `[REDACTED:NAME]` whatever
    /// this is: the form a secret is shown in and a reference is read in.
    ///
    /// It is refused, as [`RuleError::Marker`], where it is not one line,
    /// is blank, is shorter than 3 bytes, or ends the way it or another
    /// marker the redactor writes begins, as `ab[` does before
    /// `[REDACTED:NAME]`: what is before such a one would be read as a
    /// marker of its own.
    #[must_use]
    pub fn marker(mut self, marker: &str) -> Self {
        marker.clone_into(&mut self.marker);
        self
    }

    /// Writes each known value that has a name as `[REDACTED:NAME]`, where
    /// `named` is so, the name it was learned under, so a log says which
    /// secret was withheld without showing it.
    ///
    /// A name is shown where it is one to 64 ASCII letters, digits, `-`, `.`
    /// and `_`. A value of any other name, or of none, is written as the
    /// marker, and so is a marker that stands for known values of different
    /// names: a name that could hold anything could hold a secret, or the end
    /// of a marker. What a key or a shape takes is written as the marker,
    /// unless it is a named value as well.
    ///
    /// A named marker is spelled as a secret is shown, whatever the marker,
    /// and opens with [`REDACTED_PREFIX`] as the marker that ships does, so
    /// one search finds them all. A named marker already in a text is left
    /// as it is, as the marker is.
    #[must_use]
    pub fn named_known(mut self, named: bool) -> Self {
        self.named_known = named;
        self
    }

    /// Draws each marker from the value it stands for, with `key`: the same
    /// value is written as the same `[REDACTED:~1f0c9ae2]` wherever it
    /// stands, so a reader sees that two places held one secret, and never
    /// which.
    ///
    /// **What it tells.** Two equal markers stand for one value, but for
    /// about one pair of values in four thousand million that share a
    /// marker by accident. So a reader learns how often a value came by, and
    /// where. Two markers that differ may still hold one secret: a value is
    /// drawn from as it is written, but for a scheme before it (`Bearer`),
    /// so one in Base64, or glued to more, has a marker of its own.
    ///
    /// **What it hides.** Without the key, a marker says nothing of its
    /// value, and no guess at a PIN or a password can be tried against it, as
    /// one can against a plain hash. With the key every guess can, so it is
    /// kept as a secret, and away from the logs. And whoever can have a text
    /// of their own redacted with the same key, and reads the outcome, tries
    /// a guess by writing it: where a stranger's text and its log are both
    /// theirs to see, draw no markers.
    ///
    /// A drawn marker is spelled so whatever the marker is, and opens with
    /// [`REDACTED_PREFIX`]. One already in a text is left as it is, by
    /// whichever key it was drawn. A known value shown by its name, with
    /// [`named_known`](Self::named_known), is written by its name.
    ///
    /// It is drawn from the longest text a rule took from where the marker
    /// starts, though the marker may stand for more where rules overlap: a
    /// [`Stream`] has not seen the rest. What says nothing of sameness is
    /// written as the marker: a private key that goes on past its line, as
    /// all of them begin alike, a line too long to be read, and in a
    /// document whatever is not a text.
    #[must_use]
    pub fn marker_key(mut self, key: MarkerKey) -> Self {
        self.marker_key = Some(key);
        self
    }

    /// Removes the values under `keys`, and under no others, in JSON and in
    /// text.
    #[must_use]
    pub fn keys(mut self, keys: Keys) -> Self {
        self.keys = keys;
        self
    }

    /// Leaves where a secret lives: a name under one of `keys`, and a marker
    /// that names a secret, as `[REDACTED:NAME]`, where it stands alone. A
    /// text that tells a person how to set a secret up names it, as
    /// `secret = "NAME"`, and one that shows a request the secrets of which
    /// are withheld writes `Authorization: Bearer [REDACTED:NAME]`.
    ///
    /// A name is told from a value by its form alone, which no random value
    /// takes: words of capitals, each with digits after it or none, or of
    /// digits, joined by `_` and beginning with a capital, a word at most 15
    /// long and the name at most 64 (`SERVER_TOKEN`, `S3_KEY`). What else is
    /// under one of `keys` goes as it would, and so does a marker with
    /// anything but such a name in it, or glued to what is around it, as
    /// `[REDACTED:A]x9` is the end of a value. A scheme before a marker,
    /// `Bearer` and the others that take one word, is left with it.
    ///
    /// Name only the keys whose value is a name in what is redacted:
    /// `secret` where a configuration writes `{ secret = "NAME" }`. Under
    /// one, a password written in capitals would be left as a name is. A
    /// known value is removed wherever it is, also as a name, and every
    /// shape is still looked for.
    ///
    /// Leaves none unless this is called. With no keys, markers alone are
    /// left.
    #[must_use]
    pub fn references(mut self, keys: Keys) -> Self {
        self.references = Some(keys);
        self
    }

    /// Removes what has one of `shapes`, and no other shape.
    #[must_use]
    pub fn shapes(mut self, shapes: Vec<Shape>) -> Self {
        self.shapes = Some(shapes);
        self
    }

    /// Removes these exact values, and no others, wherever they are written:
    /// as they are, and in each line as it reads with its escapes decoded, as
    /// a URL (`%2f` or `%2F`), a form (`+` for a space) and a JSON string
    /// (`\u00e9`, `\/`) write them. What an encoder chose to escape, and in
    /// which case it wrote the digits, does not matter.
    ///
    /// Hand over credentials and nothing beside them. An account's provider or
    /// its address is not a secret, and looking for it takes an ordinary word
    /// out of every line. A blank value is left out, and so is one shorter than
    /// [`shortest_known`](Self::shortest_known) says, which
    /// [`Redactor::left_out`] tells of.
    #[must_use]
    pub fn known(mut self, known: Vec<Secret<String>>) -> Self {
        self.known = known;
        self
    }

    /// Also removes `known`, each written as `replacement` and not as the
    /// marker, beside the values of [`known`](Self::known) and of every other
    /// call: one fixed text for some values, in the same redactor.
    ///
    /// It is a marker as [`marker`](Self::marker) is: one already in a text is
    /// left as it is, and no rule reads into it or across it, so redacting
    /// twice is redacting once. It is written so whatever
    /// [`named_known`](Self::named_known) and [`marker_key`](Self::marker_key)
    /// say, and a report counts the value by its name.
    ///
    /// Where a marker stands for several matches, the replacement is written
    /// where every known value among them has that one, also with what a key or
    /// a shape took beside them. Where known values of two replacements, or of
    /// one and none, overlap, the marker is written: neither text is true of
    /// both. A value given here and to [`known`](Self::known) is one of these
    /// alone. Under a key in a document, the value is written as the marker, as
    /// the whole of it goes.
    ///
    /// [`build`](Self::build) refuses it, as [`RuleError::Replacement`], where
    /// a marker would be refused, where it and another marker the redactor
    /// writes begin or end as the other does, or where it holds a known value,
    /// escaped or not, which it would show wherever it is written.
    #[must_use]
    pub fn known_as(mut self, replacement: &str, known: Vec<Secret<String>>) -> Self {
        self.replaced.push((Secret::new(replacement), known));
        self
    }

    /// Looks for no known value shorter than `shortest` characters: one letter
    /// stands for every such letter of a text. One character, unless this is
    /// called.
    ///
    /// Such a value is **shown**, so a caller is told of each:
    /// [`Redactor::left_out`] names them. It bounds every known value, those of
    /// [`known_as`](Self::known_as) and those a [`Learned`](crate::Learned)
    /// adds too. A `Learned` leaves its own out by the length it was made
    /// with, silently and before these rules see them, so the longer of the
    /// two lengths holds for what is learned.
    #[must_use]
    pub fn shortest_known(mut self, shortest: NonZeroUsize) -> Self {
        self.shortest_known = shortest;
        self
    }

    /// Also removes `known`, beside the values it was given.
    pub(crate) fn add_known(&mut self, known: Vec<Secret<String>>) {
        self.known.extend(known);
    }

    /// The redactor these rules make.
    ///
    /// # Errors
    ///
    /// [`RuleError`] where the marker or a replacement cannot stand for a
    /// credential, or the known values are too many to look for.
    pub fn build(&self) -> Result<Redactor, RuleError> {
        let shapes = self.shapes.clone().map_or_else(Shape::standard, Ok)?;
        let replaced = self.replaced.iter().flat_map(|(text, known)| {
            let text = text.expose().as_str();
            known.iter().map(move |secret| (secret, Some(text)))
        });
        let own: BTreeSet<&str> = self
            .replaced
            .iter()
            .flat_map(|(_, known)| known)
            .map(|secret| secret.expose().as_str())
            .collect();
        let (long, short): (Vec<_>, Vec<_>) = self
            .known
            .iter()
            .filter(|secret| !own.contains(secret.expose().as_str()))
            .map(|secret| (secret, None))
            .chain(replaced)
            .partition(|(secret, _)| secret.expose().chars().count() >= self.shortest_known.get());
        // A blank one was never set, and is none to tell of.
        let left_out = short
            .into_iter()
            .filter(|(secret, _)| !secret.expose().trim().is_empty())
            .map(|(secret, _)| secret.name().map(str::to_owned))
            .collect();
        let known: Vec<Secret<String>> = long.iter().map(|(secret, _)| (*secret).clone()).collect();
        let replaced = long.into_iter().map(|(_, text)| text).collect();
        Ok(Redactor {
            left_out,
            rules: Arc::new(Rules::new(
                &self.marker,
                &known,
                Showing::by_name(self.named_known).replacing(replaced),
                self.keys.clone(),
                shapes,
                self.references.clone(),
                self.marker_key.clone(),
            )?),
        })
    }
}

/// Removes credentials, by every rule it was made with at once.
///
/// Cloning one is cheap and shares its rules. Its `Debug` names the rules and
/// shows no value.
#[derive(Debug, Clone)]
pub struct Redactor {
    rules: Arc<Rules>,
    left_out: Arc<[Option<String>]>,
}

impl Redactor {
    /// The rules of a new redactor, starting with everything that ships.
    #[must_use]
    pub fn builder() -> Builder {
        Builder {
            marker: REDACTED.to_owned(),
            named_known: false,
            keys: Keys::credentials().and(Keys::private_content()),
            shapes: None,
            known: Vec::new(),
            replaced: Vec::new(),
            shortest_known: NonZeroUsize::MIN,
            references: None,
            marker_key: None,
        }
    }

    /// The same redactor, leaving each of `handed` where it stands alone:
    /// values the caller shows a person on purpose, a token made for them or
    /// a link signed for them, which a key, a shape or a known value would
    /// take. None that this redactor left before is left.
    ///
    /// Each is matched as it is written, never by a pattern, and left only
    /// where it stands alone: with no letter, digit or sign that goes on a
    /// value (`%+-./:@_~`, and `=` after it) on either side. Where it is
    /// glued to more, it is part of another value and goes as that goes.
    /// What a rule takes within it is left, with the scheme of a header
    /// before it (`Bearer`). What a rule takes that reaches past it goes
    /// whole.
    ///
    /// A blank value is left out, and so is one of several lines. With a
    /// value handed, a [`Stream`] holds back the line that has not ended, as
    /// it does with keys or shapes.
    ///
    /// Building it shares the rules, and looks for the values handed as the
    /// known values are looked for, so a redactor for one text costs little.
    ///
    /// # Errors
    ///
    /// [`RuleError::Known`] where the values are too many to look for.
    pub fn handing(&self, handed: &[Secret<String>]) -> Result<Self, RuleError> {
        Ok(Self {
            rules: Arc::new(self.rules.handing(handed)?),
            left_out: Arc::clone(&self.left_out),
        })
    }

    /// The names of the known values this redactor does not look for, as each
    /// is shorter than [`Builder::shortest_known`] says: nothing for one
    /// without a name, and never a value. Each of them is shown wherever it is
    /// written, so a caller that finds any here warns of it, or refuses to go
    /// on. Those of [`Builder::known`] come first, in their order.
    ///
    /// A blank value is none of them: a credential that was never set. Nor is
    /// one that a [`Learned`](crate::Learned) left out by its own length.
    #[must_use]
    pub fn left_out(&self) -> &[Option<String>] {
        &self.left_out
    }

    /// `text` without what its rules match, borrowed where there is nothing to
    /// remove.
    ///
    /// The keys are looked for as text writes them: `password=…`,
    /// `client_secret: "…"`, a query, a form, and JSON, also within a string.
    /// Use [`Redactor::value`] for a document that can be parsed. It knows
    /// where a value ends, and this has to read it.
    #[must_use]
    pub fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        self.text_reported(text, &mut Report::default())
    }

    /// The same as [`Redactor::text`], adding what fired to `report`.
    #[must_use]
    pub fn text_reported<'t>(&self, text: &'t str, report: &mut Report) -> Cow<'t, str> {
        // Lossy, because a caller's shape may match half a character.
        self.rules
            .redacted(text.as_bytes(), 0, report)
            .map_or(Cow::Borrowed(text), |redacted| {
                Cow::Owned(String::from_utf8_lossy(&redacted).into_owned())
            })
    }

    /// What [`Redactor::text`] takes out of `text`: the text each marker it
    /// writes stands for, in the order of the markers. A marker that was in
    /// `text` already stands for nothing taken, and is not among them.
    ///
    /// A caller that finds a secret where it is written plainly, as a path or
    /// a query does, can then look for the same value where it is not: echoed
    /// in a page, or in a header. The rules find it in one place, and the
    /// value, made a known one, finds it in the others.
    ///
    /// Each value is written lossily, as the text is, since a caller's shape
    /// may match half a character.
    #[must_use]
    pub fn taken(&self, text: &str) -> Vec<Secret<String>> {
        let bytes = text.as_bytes();
        let taken = self.rules.taken(bytes).into_iter();
        taken
            .map(|(range, _)| {
                let value = bytes.get(range).unwrap_or_default();
                Secret::new(String::from_utf8_lossy(value).into_owned())
            })
            .collect()
    }

    /// Every secret the rules find in `text`: the rule that found each, and
    /// where it starts, in the order they stand. It is what
    /// [`Redactor::taken`] takes, told without a part of it, so a check that
    /// refuses a recording, a log or a file says what leaked and may be read
    /// by anyone.
    ///
    /// A secret stands where one marker would, and is of the rule that
    /// marker counts for in a [`Report`]. The lines are those an editor
    /// shows. A marker that was in `text` already is no secret. A document
    /// is scanned as its text, where the places mean something.
    #[must_use]
    pub fn scan(&self, text: &str) -> Vec<Sighting> {
        let lines = Lines::new(text);
        let taken = self.rules.taken(text.as_bytes()).into_iter();
        taken
            .map(|(range, order)| {
                let place = Place::at(range.start, lines.line_of(range.start));
                Sighting::new(self.rules.name(order).to_owned(), place)
            })
            .collect()
    }

    /// Whether `text` is a marker and nothing else: the one this redactor
    /// writes, a text it replaces a known value by, or, where it draws its
    /// markers, a drawn one of any key. A host
    /// that walks a value of its own tells by it that a field was removed. A
    /// marker that names a secret is none of these.
    #[must_use]
    pub fn is_marker(&self, text: &str) -> bool {
        self.rules.is_marker(text)
    }

    /// Removes from `value` whatever is under one of its keys, as deep as a
    /// value is read, and what the rules over text match in every other
    /// string.
    ///
    /// What is under a key goes whole, a list or an object included: a client
    /// logs a header's value as a list of one. A number or a boolean under any
    /// other key is left as it is.
    ///
    /// A value is read [`MOST_DEPTH`] lists and objects deep. A list or an
    /// object further down goes whole, as `overlong` in a report: nobody can
    /// say what is in it, and whoever writes a value that deep chose its
    /// depth. However deep the value is, the reading takes no more of the
    /// stack than a flat one does.
    ///
    /// # Errors
    ///
    /// [`TooMany`] where more than [`MOST_VALUES`] values would be read.
    /// `value` is then the marker and nothing else, so a caller that passes
    /// the error over writes nothing that was not read.
    pub fn value(&self, value: &mut Value) -> Result<(), TooMany> {
        self.value_reported(value, &mut Report::default())
    }

    /// The same as [`Redactor::value`], adding what fired to `report`.
    ///
    /// # Errors
    ///
    /// [`TooMany`], as [`Redactor::value`] has it. `report` then holds what
    /// had fired before the reading stopped, which says nothing of the value
    /// as a whole.
    pub fn value_reported(&self, value: &mut Value, report: &mut Report) -> Result<(), TooMany> {
        // A loop over what is still to be read, and no call per level: a
        // value built in code is as deep as its author made it, and a stack
        // that runs out ends the process, which a wasm host cannot catch.
        let mut unread = vec![Unread::Held(&mut *value, 0)];
        let mut read = 0_usize;
        while let Some(next) = unread.pop() {
            if read == MOST_VALUES {
                unread.push(next);
                unread.into_iter().for_each(Unread::taken_apart);
                taken_apart(std::mem::replace(value, Value::from(self.rules.marker())));
                return Err(TooMany);
            }
            read = read.saturating_add(1);
            match next {
                Unread::Held(value, depth) => self.held(value, depth, report, &mut unread),
                Unread::Gone(value, depth) => self.gone(value, depth, report, &mut unread),
            }
        }
        Ok(())
    }

    /// The field `name` of an object and `value` under it, as
    /// [`Redactor::value`] reads one of an object, adding what fired to
    /// `report`.
    ///
    /// For a host that walks a value of its own, which is more than JSON: one
    /// question answers the name to show, whether a key removed what is under
    /// it, and what is left of it. A list or an object of the host's is asked
    /// about as an empty one, and is the host's to walk where it is left: a
    /// key that removes the empty one removes any, as nothing in a list or an
    /// object spares it.
    ///
    /// A `value` that holds more than [`MOST_VALUES`] goes whole, as what was
    /// not read is not shown.
    #[must_use]
    pub fn field(&self, name: &str, value: Value, report: &mut Report) -> Field {
        let (name, value) = self.judged(name, value, report);
        let value = match value {
            Ok(mut value) => match self.value_reported(&mut value, report) {
                Ok(()) => Under::Left(value),
                Err(TooMany) => Under::Removed(self.rules.marker().to_owned()),
            },
            Err(marker) => Under::Removed(marker),
        };
        Field { name, value }
    }

    /// Whether `other` is this redactor, or a clone of it.
    #[cfg(test)]
    pub(crate) fn shares(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.rules, &other.rules)
    }

    /// A stream that answers as [`Redactor::text`] does, for text that arrives
    /// in pieces.
    #[must_use]
    pub fn stream(&self) -> Stream {
        Stream::new(Arc::clone(&self.rules))
    }

    /// Redacts `value`, which has `depth` lists and objects around it, where
    /// it is, and leaves what is in it to be read.
    fn held<'v>(
        &self,
        value: &'v mut Value,
        depth: usize,
        report: &mut Report,
        unread: &mut Vec<Unread<'v>>,
    ) {
        match value {
            Value::String(text) => {
                if let Cow::Owned(redacted) = self.text_reported(text, report) {
                    *text = redacted;
                }
            }
            Value::Array(_) | Value::Object(_) if depth >= MOST_DEPTH => {
                self.rules.count(OVERLONG, report);
                taken_apart(std::mem::replace(value, Value::from(self.rules.marker())));
            }
            Value::Array(items) => {
                let within = depth.saturating_add(1);
                unread.extend(items.iter_mut().map(|item| Unread::Held(item, within)));
            }
            Value::Object(fields) => self.fields(fields, depth.saturating_add(1), report, unread),
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    /// Reads `value`, which is not answered, for what a report says of it.
    fn gone(&self, value: Value, depth: usize, report: &mut Report, unread: &mut Vec<Unread<'_>>) {
        match value {
            Value::String(text) => drop(self.text_reported(&text, report)),
            Value::Array(_) | Value::Object(_) if depth >= MOST_DEPTH => {
                self.rules.count(OVERLONG, report);
                taken_apart(value);
            }
            Value::Array(items) => {
                let within = depth.saturating_add(1);
                unread.extend(items.into_iter().map(|item| Unread::Gone(item, within)));
            }
            Value::Object(fields) => {
                let within = depth.saturating_add(1);
                for (name, value) in fields {
                    if let (_, Ok(value)) = self.judged(&name, value, report) {
                        unread.push(Unread::Gone(value, within));
                    }
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    /// The names of fields are text like any other: a map may be keyed by the
    /// very token it is about. Where two of them come out the same, what is
    /// under them is removed too, since which was whose cannot be said. What
    /// was under them is still read, so a report counts what was in it.
    fn fields<'v>(
        &self,
        fields: &'v mut Map<String, Value>,
        within: usize,
        report: &mut Report,
        unread: &mut Vec<Unread<'v>>,
    ) {
        // The names whose values are still to be read where they are.
        let mut kept = BTreeSet::new();
        for (name, value) in std::mem::take(fields) {
            let (shown, value) = self.judged(&name, value, report);
            if fields.contains_key(&shown) {
                let before = fields.insert(shown.clone(), Value::from(self.rules.marker()));
                let before = before.filter(|_| kept.remove(&shown));
                let gone = before.into_iter().chain(value.ok());
                unread.extend(gone.map(|value| Unread::Gone(value, within)));
            } else {
                let value = value.map_or_else(Value::from, |value| {
                    kept.insert(shown.clone());
                    value
                });
                fields.insert(shown, value);
            }
        }
        unread.extend(
            fields
                .iter_mut()
                .filter(|(name, _)| kept.contains(*name))
                .map(|(_, value)| Unread::Held(value, within)),
        );
    }

    /// The name a field is shown by, and its value where no key's rule
    /// removed it, or the marker that stands for it where one did, counted
    /// unless the value was a marker already.
    fn judged(
        &self,
        name: &str,
        value: Value,
        report: &mut Report,
    ) -> (String, Result<Value, String>) {
        let shown = self.text_reported(name, report).into_owned();
        let rule = self
            .rules
            .key(name)
            .map(|rule| (rule, name))
            .or_else(|| self.rules.key(&shown).map(|rule| (rule, shown.as_str())))
            // What is spared stays, and is read as text is. A setting's value
            // goes whatever it says, as the withholder takes it; a key of
            // another set keeps a count or a result.
            .filter(|(_, matched)| {
                !matches!(&value, Value::String(text) if self.rules.spares(matched, text))
            })
            .filter(|(_, matched)| {
                self.rules.is_setting(matched)
                    || match &value {
                        Value::String(text) => !means_otherwise(name.as_bytes(), text),
                        Value::Number(number) => !number
                            .as_f64()
                            .is_some_and(|number| is_count(name.as_bytes(), number)),
                        // A list or an object is written with a bracket first, which
                        // no result of a test and no directory begins with.
                        Value::Array(_) | Value::Object(_) => true,
                        other => !means_otherwise(name.as_bytes(), &other.to_string()),
                    }
            })
            .map(|(rule, _)| rule);
        let Some(rule) = rule else {
            return (shown, Ok(value));
        };
        let marker = match value {
            Value::String(text) if self.rules.is_marker(&text) => text,
            value => {
                report.add(&rule);
                let marker = match &value {
                    Value::String(text) => self.rules.marker_of(text),
                    _ => self.rules.marker().to_owned(),
                };
                taken_apart(value);
                marker
            }
        };
        (shown, Err(marker))
    }
}

/// A field of an object without what the rules match, as [`Redactor::field`]
/// answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Field {
    /// The name it is shown by: a name is text like any other.
    pub name: String,
    /// What is under it.
    pub value: Under,
}

/// What is under a field once the rules have read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Under {
    /// A key removed it, and this stands for it. It was not read, and is none
    /// of the [`MOST_VALUES`] a value may hold.
    Removed(String),
    /// No key did, and this is left of it.
    Left(Value),
}

/// The most lists and objects a value is read through. A list or an object
/// with this many around it is removed whole.
///
/// It is deeper than a document a program writes for another to read, and
/// the same in every language this engine is written in, so a value that is
/// too deep loses the same part everywhere.
pub const MOST_DEPTH: usize = 256;

/// The most values of one value that are read: the value itself, every item
/// of a list that is read and what is under every field of an object that is
/// read. A value that holds more is refused as [`TooMany`].
///
/// What a key removes is not read and does not count, and neither does what
/// is in a list or an object deeper than [`MOST_DEPTH`].
///
/// The bound is on the reading and not on the memory, because the two differ
/// where a language lets one list or object be held in many places: it is
/// read in each of them, so a value of a few hundred objects, each holding
/// the next one twice, is more reading than any machine finishes. A million
/// values written as JSON is megabytes of it, which is more than a line of a
/// log or the body of a request holds, and reading as many takes about a
/// second. The number is the same in every language this engine is written
/// in, so a value that is refused in one is refused in all.
pub const MOST_VALUES: usize = 1_000_000;

/// A value that is still to be read, with how many lists and objects are
/// around it.
enum Unread<'v> {
    /// A value that is answered, redacted where it is.
    Held(&'v mut Value, usize),
    /// A value that is not answered, read for the report alone.
    Gone(Value, usize),
}

impl Unread<'_> {
    /// Drops a value that is not answered a part at a time. One that is
    /// answered is its holder's to drop.
    fn taken_apart(self) {
        if let Self::Gone(value, _) = self {
            taken_apart(value);
        }
    }
}

/// Drops `value` a part at a time. Left to itself a value drops what is in
/// it by a call per level, and one that is deep enough runs out of stack.
fn taken_apart(value: Value) {
    let mut parts = vec![value];
    while let Some(part) = parts.pop() {
        match part {
            Value::Array(items) => parts.extend(items),
            Value::Object(fields) => parts.extend(fields.into_iter().map(|(_, value)| value)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
}

#[cfg(test)]
mod tests;
